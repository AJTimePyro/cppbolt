use super::*;

impl<'a> Codegen<'a> {
    /// Lowers one call argument.
    ///
    /// Reference parameters take an lvalue address; by-value structs may need
    /// a copy-constructor temporary, whose cleanup is transferred to the
    /// callee's owned parameter copy.
    pub(super) fn compile_call_arg(
        &mut self,
        a: &Expr,
        param_ty: Option<&Type>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let synthetic;
        let a = match (a, param_ty) {
            (Expr::InitializerList { elements, pos }, Some(pty)) => {
                synthetic = Expr::TypedInitList {
                    ty: pty.strip_reference().strip_const().clone(),
                    elements: elements.clone(),
                    pos: *pos,
                };
                &synthetic
            }
            _ => a,
        };

        if let Expr::TypedInitList { ty, .. } = a
            && self.sema.is_initializer_list_type(ty)
        {
            self.compile_expr(a, ctx, code)?;
            return Ok(());
        }

        let is_ref = param_ty.map(|p| p.is_reference()).unwrap_or(false);
        let is_byval_struct = param_ty
            .map(|p| matches!(p.strip_const(), Type::Struct(_)))
            .unwrap_or(false);

        if is_ref {
            self.compile_call_arg_ref(a, param_ty, ctx, code)?;
        } else {
            self.compile_call_arg_value(a, param_ty, is_byval_struct, ctx, code)?;
        }
        Ok(())
    }

    fn compile_call_arg_ref(
        &mut self,
        a: &Expr,
        param_ty: Option<&Type>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let aty = self.get_expr_type(a, ctx);
        let Some(param_ty) = param_ty else {
            return Err(CompileError::new(
                "internal compiler error: missing reference parameter type",
                self.current_line,
                self.current_col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Internal));
        };
        let Some(clean_p) = param_ty.deref_type() else {
            return Err(CompileError::new(
                "internal compiler error: invalid reference parameter type",
                self.current_line,
                self.current_col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Internal));
        };
        let clean_p = clean_p.strip_const();
        let clean_a = aty.strip_const();
        let is_same = if let (Type::Struct(s1), Type::Struct(s2)) = (&clean_p, &clean_a) {
            QualifiedName::new(s1).matches(QualifiedName::new(s2))
        } else {
            clean_p == clean_a
        };
        let is_derived = if let (Type::Struct(s1), Type::Struct(s2)) = (&clean_p, &clean_a) {
            self.sema.is_subclass(s2, s1)
        } else {
            false
        };
        if !is_same
            && !is_derived
            && matches!(clean_p, Type::Struct(_))
            && let Type::Struct(psname) = clean_p
            && let Some(ctor_idx) = self.find_constructor(psname, std::slice::from_ref(clean_a))
        {
            self.compile_call_arg_ref_temp(
                a,
                clean_p,
                CtorCall {
                    type_name: psname,
                    ctor_idx,
                },
                ctx,
                code,
            )?;
            return Ok(());
        }
        if !is_same && clean_p.is_scalar() && clean_a.is_scalar() {
            return self.compile_converted_lvalue_temporary(a, (clean_a, clean_p), ctx, code);
        }
        if matches!(clean_p, Type::Array(_, _)) && matches!(a, Expr::StringLiteral { .. }) {
            self.compile_expr(a, ctx, code)?;
        } else {
            self.compile_lvalue_addr(a, ctx, code)?;
        }
        if is_derived
            && let (Type::Struct(s1), Type::Struct(s2)) = (&clean_p, &clean_a)
            && let Some(offset) = self.sema.base_subobject_offset(s2, s1)
            && offset != 0
        {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(OP_I32_ADD);
        }
        Ok(())
    }

    /// Passes a reference parameter through a copy-constructed temporary so
    /// the callee can bind a converted object.
    fn compile_call_arg_ref_temp(
        &mut self,
        a: &Expr,
        clean_p: &Type,
        ctor: CtorCall<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let CtorCall {
            type_name: psname,
            ctor_idx,
        } = ctor;
        let size = i32::try_from(clean_p.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("object is too large"))?;
        let temp_ptr_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // temp_ptr
        Self::emit_slot_store(temp_ptr_slot, ctx.fp_local, ctx.scratch1, code);

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        self.compile_expr(a, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, ctor_idx);

        let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(psname, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, temp_slot);

        ctx.temp_objects
            .push((psname.to_string(), temp_slot, true, clean_idx));

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        Ok(())
    }

    fn compile_call_arg_value(
        &mut self,
        a: &Expr,
        param_ty: Option<&Type>,
        is_byval_struct: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let aty = self.get_expr_type(a, ctx);
        if is_byval_struct && let Some(pty) = param_ty {
            let clean_p = pty.strip_const().strip_reference();
            let clean_a = aty.strip_const().strip_reference();
            if let Type::Struct(psname) = clean_p {
                let is_same = if let Type::Struct(asname) = clean_a {
                    QualifiedName::new(psname).matches(QualifiedName::new(asname))
                } else {
                    false
                };
                if is_same {
                    let is_const = aty.strip_reference().is_const();
                    let is_xval = self.is_expr_xvalue(a, ctx);
                    if is_xval {
                        let ctor = self
                            .find_move_constructor(psname, true)
                            .or_else(|| self.find_copy_constructor(psname, is_const));
                        if let Some(ctor_idx) = ctor {
                            self.compile_call_arg_byval_temp(a, psname, ctor_idx, ctx, code)?;
                            return Ok(());
                        }
                    } else if self.is_struct_lvalue(a, ctx)
                        && let Some(ctor_idx) = self.find_copy_constructor(psname, is_const)
                    {
                        self.compile_call_arg_byval_temp(a, psname, ctor_idx, ctx, code)?;
                        return Ok(());
                    }
                } else if !is_same
                    && let Some(ctor_idx) =
                        self.find_constructor(psname, std::slice::from_ref(clean_a))
                {
                    self.compile_call_arg_ref_temp(
                        a,
                        clean_p,
                        CtorCall {
                            type_name: psname,
                            ctor_idx,
                        },
                        ctx,
                        code,
                    )?;
                    return Ok(());
                }
            }
        }
        self.compile_expr(a, ctx, code)?;
        if let Some(pty) = param_ty {
            self.emit_conversion(&aty, pty, code);
        }
        Ok(())
    }

    /// Copies a by-value struct argument into a temporary owned by the callee.
    fn compile_call_arg_byval_temp(
        &mut self,
        a: &Expr,
        sname: &str,
        ctor_idx: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let raw_size = self
            .sema
            .struct_sizes
            .get(sname)
            .copied()
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        let size =
            i32::try_from(raw_size).map_err(|_| self.internal_error("object is too large"))?;
        let temp_ptr_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(temp_ptr_slot, ctx.fp_local, ctx.scratch1, code);

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        self.compile_lvalue_addr(a, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, ctor_idx);

        let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(sname, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, temp_slot);

        ctx.temp_objects
            .push((sname.to_string(), temp_slot, true, clean_idx));

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        Ok(())
    }

    pub(super) fn compute_base_ptr_slot(
        &mut self,
        temp_ptr_slot: u32,
        base_off: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<u32, CompileError> {
        if base_off == 0 {
            return Ok(temp_ptr_slot);
        }
        let slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, temp_ptr_slot);
        code.push(OP_I32_CONST);
        write_i32(code, base_off as i32);
        code.push(OP_I32_ADD);
        self.emit_store(&Type::Pointer(Box::new(Type::Void)), slot, code);
        Ok(slot)
    }

    pub(super) fn compile_indirect_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let callee_ty = self.get_expr_type(callee, ctx);
        let param_types = match callee_ty.strip_const() {
            Type::Pointer(inner) => match inner.strip_const() {
                Type::Function { param_types, .. } => Some(param_types.clone()),
                _ => None,
            },
            Type::Function { param_types, .. } => Some(param_types.clone()),
            _ => None,
        };
        let mut params_wasm = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let aty = self.get_expr_type(a, ctx);
            let param_ty = param_types.as_ref().and_then(|params| params.get(i));
            params_wasm.push(super::call_types::wasm_value_type(param_ty.unwrap_or(&aty)));
        }
        self.compile_call_arguments_and_deactivate_byval(
            args,
            param_types.as_deref().unwrap_or_default(),
            0,
            ctx,
            code,
        )?;
        if let Expr::Unary {
            op: UnaryOp::Deref,
            expr,
            ..
        } = callee
        {
            self.compile_expr(expr, ctx, code)?;
        } else {
            self.compile_expr(callee, ctx, code)?;
        }
        let ret_ty = super::call_types::callee_return_type(&callee_ty);
        let results_wasm = super::call_types::wasm_result_types(&ret_ty);
        let type_idx = self.module.add_type(params_wasm, results_wasm);
        code.push(OP_CALL_INDIRECT);
        write_u32(code, type_idx);
        code.push(0);
        self.register_returned_struct_temp(&ret_ty, ctx, code)
    }
}
