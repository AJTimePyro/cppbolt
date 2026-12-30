use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Emits `expr` converted to `target`, calling a user-defined conversion
    /// operator first when the source is a class type.
    pub(in crate::codegen) fn compile_converted_value(
        &mut self,
        expr: &Expr,
        target: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let from = self.get_expr_type(expr, ctx);
        if let Type::Struct(sname) = from.strip_reference().strip_const()
            && !matches!(target.strip_reference().strip_const(), Type::Struct(_))
            && let Some(sig) = self.sema.find_conversion_to(
                sname,
                target.strip_reference().strip_const(),
                from.strip_reference().is_const(),
            )
            && let Some((m_idx, _)) = self.find_method(sname, &sig.name, &[])
        {
            self.compile_lvalue_addr(expr, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, m_idx);
            self.emit_conversion(&sig.return_type, target, code);
            return Ok(());
        }
        // A conversion operator exists but was not instantiated: passing
        // the source object through as the target value would silently
        // corrupt every such argument, so fail loudly instead.
        if let Type::Struct(sname) = from.strip_reference().strip_const()
            && !matches!(target.strip_reference().strip_const(), Type::Struct(_))
            && self
                .sema
                .find_conversion_to(
                    sname,
                    target.strip_reference().strip_const(),
                    from.strip_reference().is_const(),
                )
                .is_some()
        {
            return Err(self.internal_error("conversion operator not instantiated"));
        }
        self.compile_expr(expr, ctx, code)?;
        self.emit_conversion(&from, target, code);
        Ok(())
    }

    /// Lowers one call argument.
    ///
    /// Reference parameters take an lvalue address; by-value structs may need
    /// a copy-constructor temporary, which the caller destroys at the end of
    /// the full-expression.
    pub(in crate::codegen) fn compile_call_arg(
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

        if !is_ref
            && let Some(pty) = param_ty
            && !matches!(pty.strip_const(), Type::Struct(_))
            && matches!(
                self.get_expr_type(a, ctx).strip_reference().strip_const(),
                Type::Struct(_)
            )
        {
            return self.compile_converted_value(a, pty, ctx, code);
        }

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
            && let Type::Struct(psname) = clean_p
        {
            match self.find_converting_constructor(psname, clean_a) {
                Some((ctor_idx, ctor_sig)) => {
                    self.compile_call_arg_ref_temp(
                        a,
                        CtorCall {
                            type_name: psname,
                            ctor_idx,
                            ctor_sig: &ctor_sig,
                        },
                        ctx,
                        code,
                    )?;
                    return Ok(());
                }
                None => {
                    // Only the bogus self-copy shape is a hard error; other
                    // misses keep the lvalue fallthrough (typedef-spelled
                    // derived-to-base bindings rely on it).
                    if self.only_self_ctor_viable(psname, clean_a) {
                        return Err(CompileError::new(
                            format!("no matching constructor for conversion to '{psname}'"),
                            self.current_line,
                            self.current_col,
                        ));
                    }
                }
            }
        }
        if !is_same
            && clean_p.is_scalar()
            && (clean_a.is_scalar() || matches!(clean_a, Type::Array(_, _)))
        {
            return self.compile_converted_lvalue_temporary(a, (clean_a, clean_p), ctx, code);
        }
        if matches!(clean_p, Type::Array(_, _))
            && matches!(
                a,
                Expr::StringLiteral { .. }
                    | Expr::WideStringLiteral { .. }
                    | Expr::U16StringLiteral { .. }
                    | Expr::U32StringLiteral { .. }
            )
        {
            self.compile_expr(a, ctx, code)?;
        } else {
            self.compile_lvalue_addr(a, ctx, code)?;
        }
        if is_derived {
            self.emit_base_adjustment(&clean_p, &clean_a, code);
        }
        Ok(())
    }

    /// Finds a constructor of `psname` accepting `arg_ty`. A string literal is
    /// an array, so an array argument also tries the decayed pointer
    /// (`string(const char*)`). The target's own copy/move constructors are
    /// excluded: they are never a conversion between distinct types, and
    /// scoring can bogusly accept them (const proxy -> mutable proxy),
    /// which recursed forever through `compile_call_arg_ref_temp`.
    fn find_converting_constructor(
        &mut self,
        psname: &str,
        arg_ty: &Type,
    ) -> Option<(u32, FunctionSig)> {
        self.find_constructor_sig_excluding_self(psname, std::slice::from_ref(arg_ty))
            .or_else(|| match arg_ty {
                Type::Array(inner, _) => self
                    .find_constructor_sig_excluding_self(psname, &[Type::Pointer(inner.clone())]),
                _ => None,
            })
    }

    /// Whether the unfiltered constructor search finds only the target's
    /// own copy/move constructor for `arg_ty` (the shape that used to
    /// recurse forever).
    fn only_self_ctor_viable(&self, psname: &str, arg_ty: &Type) -> bool {
        self.find_constructor_sig(psname, std::slice::from_ref(arg_ty))
            .and_then(|(_, sig)| sig.param_types.get(1).cloned())
            .is_some_and(|p| {
                matches!(
                    p.strip_reference().strip_const(),
                    Type::Struct(pname)
                        if QualifiedName::new(&pname).matches(QualifiedName::new(psname))
                )
            })
    }

    /// Passes a reference parameter through a copy-constructed temporary so
    /// the callee can bind a converted object.
    fn compile_call_arg_ref_temp(
        &mut self,
        a: &Expr,
        ctor: CtorCall<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let CtorCall {
            type_name: psname,
            ctor_idx,
            ctor_sig,
        } = ctor;
        if self.call_arg_temp_depth >= 32 {
            return Err(CompileError::new(
                "internal compiler error: converting-constructor recursion too deep",
                self.current_line,
                self.current_col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Internal));
        }
        self.call_arg_temp_depth += 1;
        let result =
            self.compile_guarded_heap_temp(psname, ctx, code, |cg, ctx, code, temp_ptr_slot| {
                Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
                let full_args = cg.constructor_arguments(ctor_sig, std::slice::from_ref(a));
                cg.compile_call_arguments_from(
                    &full_args,
                    (&ctor_sig.param_types, ctor_sig.qualifiers.is_variadic),
                    1,
                    ctx,
                    code,
                )?;
                code.push(OP_CALL);
                write_u32(code, ctor_idx);
                Ok(())
            });
        self.call_arg_temp_depth -= 1;
        result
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
                        self.compile_call_arg_byval_temp(a, psname, ctor, ctx, code)?;
                        return Ok(());
                    } else if self.is_struct_lvalue(a, ctx) {
                        let ctor_idx = self.find_copy_constructor(psname, is_const);
                        self.compile_call_arg_byval_temp(a, psname, ctor_idx, ctx, code)?;
                        return Ok(());
                    }
                } else if !is_same {
                    match self.find_converting_constructor(psname, clean_a) {
                        Some((ctor_idx, ctor_sig)) => {
                            self.compile_call_arg_ref_temp(
                                a,
                                CtorCall {
                                    type_name: psname,
                                    ctor_idx,
                                    ctor_sig: &ctor_sig,
                                },
                                ctx,
                                code,
                            )?;
                            return Ok(());
                        }
                        None if matches!(clean_a, Type::Struct(_))
                            && self.only_self_ctor_viable(psname, clean_a) =>
                        {
                            return Err(CompileError::new(
                                format!("no matching constructor for conversion to '{psname}'"),
                                self.current_line,
                                self.current_col,
                            ));
                        }
                        None => {}
                    }
                }
            }
        }
        if !is_byval_struct
            && let Some(pty) = param_ty
            && pty.strip_const().is_scalar()
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } = a
            && elements.len() == 1
        {
            return self.compile_converted_value(&elements[0], pty, ctx, code);
        }
        self.compile_expr(a, ctx, code)?;
        if let Some(pty) = param_ty {
            self.emit_conversion(&aty, pty, code);
        }
        Ok(())
    }

    /// Copies a by-value struct into caller-owned storage. A trivial copy can
    /// use a frame slot with no destructor cleanup.
    fn compile_call_arg_byval_temp(
        &mut self,
        a: &Expr,
        sname: &str,
        ctor_idx: Option<u32>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let raw_size = self
            .sema
            .struct_sizes
            .get(sname)
            .copied()
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        let Some(ctor_idx) = ctor_idx else {
            return self.compile_call_arg_byval_frame_copy(a, sname, raw_size, ctx, code);
        };
        self.compile_guarded_heap_temp(sname, ctx, code, |cg, ctx, code, temp_ptr_slot| {
            Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
            cg.compile_lvalue_addr(a, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, ctor_idx);
            Ok(())
        })
    }

    /// Byte-copies a trivially copyable argument into a caller frame slot and
    /// pushes its address.
    fn compile_call_arg_byval_frame_copy(
        &mut self,
        a: &Expr,
        sname: &str,
        raw_size: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let size =
            u32::try_from(raw_size).map_err(|_| self.internal_error("object is too large"))?;
        let align = u32::try_from(self.sema.struct_aligns.get(sname).copied().unwrap_or(4))
            .unwrap_or(4)
            .max(4);
        let offset = ctx.alloc_frame(size, align)?;
        self.compile_lvalue_addr(a, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        crate::codegen::objects::cleanup::emit_struct_byte_copy(
            raw_size,
            offset,
            crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.fp_local),
            crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.scratch1),
            code,
        );
        self.emit_local_address(offset, ctx, code);
        Ok(())
    }

    pub(in crate::codegen) fn compute_base_ptr_slot(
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

    pub(in crate::codegen) fn compile_call_arguments_from(
        &mut self,
        args: &[Expr],
        params: (&[Type], bool),
        offset: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.compile_call_arguments(args, (params.0, params.1, offset), &[], ctx, code)
    }

    pub(in crate::codegen) fn compile_call_arguments(
        &mut self,
        args: &[Expr],
        (param_types, is_variadic, offset): (&[Type], bool, usize),
        saved_args: &[(u32, Type)],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let fixed_args = param_types.len().saturating_sub(offset);
        let extras = if is_variadic {
            args.get(fixed_args..).unwrap_or_default()
        } else {
            &[]
        };
        let block = if is_variadic {
            Some(self.begin_varargs_block(extras, ctx)?)
        } else {
            None
        };
        for (i, a) in args.iter().enumerate() {
            if let Some((block_off, layout)) = &block
                && i >= fixed_args
            {
                self.compile_vararg_extra(a, &layout[i - fixed_args], *block_off, ctx, code)?;
                continue;
            }
            let param_ty = param_types.get(i + offset);
            if let (Some(saved), Some(param)) = (saved_args.get(i), param_ty) {
                self.compile_saved_placement_argument(a, (param, saved), ctx, code)?;
            } else {
                self.compile_call_arg(a, param_ty, ctx, code)?;
            }
        }
        if let Some((block_off, _)) = block {
            self.emit_local_address(block_off, ctx, code);
        }
        Ok(())
    }

    /// Lays out the extras of a variadic call in the caller frame.
    ///
    /// Returns the block offset and one `(offset, promoted type)` per extra
    /// argument; every slot is 8-byte aligned and at least 8 bytes, matching
    /// the `va_arg` stride.
    fn begin_varargs_block(
        &mut self,
        extras: &[Expr],
        ctx: &mut FunctionContext,
    ) -> Result<(u32, Vec<(u32, Type)>), CompileError> {
        let mut slots = Vec::new();
        let mut size = 0u32;
        for a in extras {
            let ty = super::abi::default_arg_promotion(&self.get_expr_type(a, ctx));
            let raw = u32::try_from(ty.size_of(&self.sema.struct_sizes)).unwrap_or(4);
            let slot = (raw.max(8) + 7) & !7;
            slots.push((size, ty));
            size = size
                .checked_add(slot)
                .ok_or_else(|| self.internal_error("varargs block is too large"))?;
        }
        // Always reserve the block: the callee receives a valid pointer even
        // when no extra argument is passed.
        let block_off = ctx.alloc_frame(size.max(8), 8)?;
        Ok((block_off, slots))
    }

    fn compile_vararg_extra(
        &mut self,
        a: &Expr,
        (slot_off, ty): &(u32, Type),
        block_off: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let aty = self.get_expr_type(a, ctx);
        if matches!(ty.strip_const(), Type::Struct(_)) {
            self.compile_expr(a, ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            let size = ty.size_of(&self.sema.struct_sizes);
            crate::codegen::objects::cleanup::emit_struct_byte_copy(
                size,
                block_off + *slot_off,
                crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.fp_local),
                crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                code,
            );
            return Ok(());
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        self.compile_expr(a, ctx, code)?;
        if !matches!(aty.strip_const(), Type::Array(..) | Type::Function { .. }) {
            self.emit_conversion(&aty, ty, code);
        }
        self.emit_store(ty, block_off + *slot_off, code);
        Ok(())
    }
}

/// The constructor of a temporary value.
struct CtorCall<'e> {
    type_name: &'e str,
    ctor_idx: u32,
    ctor_sig: &'e FunctionSig,
}
