use super::*;

impl<'a> Codegen<'a> {
    /// Recognizes allocation function names, including mangled spellings.
    fn implicit_alloc_kind(name: &str) -> Option<&'static str> {
        if name.contains("operator new[]") {
            Some("operator new[]")
        } else if name.contains("operator new") {
            Some("operator new")
        } else if name.contains("operator delete[]") {
            Some("operator delete[]")
        } else if name.contains("operator delete") {
            Some("operator delete")
        } else {
            None
        }
    }
    fn try_compile_builtin_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let Expr::Identifier(name) = callee else {
            return Ok(false);
        };
        // Constant initializers bypass sema, so codegen lowers the intrinsic here.
        if let Some(value) = self.sema.type_trait_builtin_value(name) {
            code.push(OP_I32_CONST);
            write_i32(code, i32::from(value));
            return Ok(true);
        }
        if name == "__builtin_addressof" && args.len() == 1 {
            if let Expr::Identifier(fn_name) = &args[0]
                && let Some(&idx) = self.func_table_indices.get(fn_name.as_str())
            {
                code.push(OP_I32_CONST);
                write_i32(code, idx as i32);
            } else {
                self.compile_lvalue_addr(&args[0], ctx, code)?;
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Lowers direct, virtual, and indirect calls, plus `printf`, math
    /// builtins, and prvalue constructor calls.
    fn try_compile_nested_simple_call_chain(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        // Iterative compile for deep `f(g(h(...)))` single-arg ident call chains.
        let mut depth = 0usize;
        let mut cur = expr;
        loop {
            let Expr::Call { callee, args, .. } = cur else {
                return Ok(false);
            };
            if args.len() != 1 {
                return Ok(false);
            }
            let Expr::Identifier(_) = &**callee else {
                return Ok(false);
            };
            depth += 1;
            cur = &args[0];
            if !matches!(cur, Expr::Call { .. }) {
                break;
            }
        }
        if depth < 200 {
            return Ok(false);
        }

        // Collect outermost->innermost
        let mut chain: Vec<(&Expr, &str, &Expr)> = Vec::with_capacity(depth); // (call_expr, name, _)
        let mut cur = expr;
        loop {
            let Expr::Call { callee, args, .. } = cur else {
                return Ok(false);
            };
            let Expr::Identifier(name) = &**callee else {
                return Ok(false);
            };
            chain.push((cur, name.as_str(), &args[0]));
            if matches!(args[0], Expr::Call { .. }) {
                cur = &args[0];
            } else {
                cur = &args[0];
                break;
            }
        }
        // cur is innermost arg
        let mut arg_ty = self.get_expr_type(cur, ctx);
        self.compile_expr(cur, ctx, code)?;
        for (_call_expr, name, _arg) in chain.into_iter().rev() {
            let arg_types = [arg_ty.clone()];
            let Some((func_idx, sig)) = self.find_function(name, &arg_types) else {
                // Fallback: can't resolve simply; this is rare. Bail out safely by
                // recompiling as normal call on the whole expression - but we've
                // already emitted the innermost arg. Can't easily backtrack.
                // Return error to be safe.
                return Err(self.internal_error("nested call chain fast path: unresolved function"));
            };
            // Emit conversion/arg passing for single arg, assuming it is on stack.
            // compile_call_arguments_and_deactivate_byval expects Expr args; we need
            // to handle the already-on-stack case. For simple scalar params, just convert.
            let param_ty = sig.param_types.first().cloned();
            if let Some(pty) = param_ty {
                if pty.is_reference() {
                    // Reference param - we need an lvalue address, but value is on stack.
                    // Fall back.
                    return Err(self.internal_error("nested call chain fast path: ref param"));
                }
                self.emit_conversion(&arg_ty, &pty, code);
            }
            code.push(OP_CALL);
            write_u32(code, func_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            arg_ty = sig.return_type.clone();
        }
        Ok(true)
    }

    pub(super) fn compile_call(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if self.try_compile_nested_simple_call_chain(expr, ctx, code)? {
            return Ok(());
        }
        let Expr::Call { callee, args, .. } = expr else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        if self.try_compile_builtin_call(callee, args, ctx, code)? {
            return Ok(());
        }

        let mut arg_types = Vec::new();
        for a in args {
            arg_types.push(self.get_expr_type(a, ctx));
        }

        match &**callee {
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => self.compile_member_call(
                MemberAccess {
                    object,
                    member,
                    is_arrow: *is_arrow,
                },
                args,
                ctx,
                code,
            ),
            Expr::Identifier(name) => self.compile_named_call(
                NamedCall {
                    callee,
                    name,
                    class_name: None,
                },
                args,
                &arg_types,
                ctx,
                code,
            ),
            Expr::Binary {
                op: op @ (BinaryOp::DotStar | BinaryOp::ArrowStar),
                left,
                right,
                ..
            } => self.compile_member_pointer_call(
                MemberPointerCall {
                    left,
                    right,
                    is_arrow: *op == BinaryOp::ArrowStar,
                    args,
                },
                ctx,
                code,
            ),
            _ => self.compile_indirect_call(callee, args, ctx, code),
        }
    }

    fn compile_named_call(
        &mut self,
        call: NamedCall<'_>,
        args: &[Expr],
        arg_types: &[Type],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let NamedCall {
            callee,
            name,
            class_name,
        } = call;
        let math_opcode = match name {
            "sqrt_d" | "std::sqrt_d" | "sqrt" | "std::sqrt" => Some(OP_F64_SQRT),
            "floor_d" | "std::floor_d" | "floor" | "std::floor" => Some(OP_F64_FLOOR),
            "ceil_d" | "std::ceil_d" | "ceil" | "std::ceil" => Some(OP_F64_CEIL),
            "fabs_d" | "std::fabs_d" | "fabs" | "std::fabs" => Some(OP_F64_ABS),
            _ => None,
        };
        if let Some(opcode) = math_opcode {
            return self.compile_math_builtin(opcode, name, args, ctx, code);
        }
        if crate::name::is_printf(name) {
            return self.compile_printf_call(args, ctx, code);
        }
        if name == "__builtin_wasm_memory_size" {
            code.push(OP_MEMORY_SIZE);
            code.push(0);
            return Ok(());
        }
        if crate::name::QualifiedName::new(name)
            .plain()
            .starts_with("__cppbolt_uncaught_exceptions")
        {
            code.push(OP_GLOBAL_GET);
            write_u32(code, UNCAUGHT_COUNT_GLOBAL);
            return Ok(());
        }
        if self.sema.struct_layouts.contains_key(name) {
            return self.compile_struct_value_call(name, args, ctx, code);
        }
        if ctx.var_offsets.contains_key(name) || self.global_offsets.contains_key(name) {
            return self.compile_indirect_call(callee, args, ctx, code);
        }
        if let Some(cls) = ctx.current_class.clone()
            && class_name.is_none()
        {
            return self.compile_in_class_call(
                NamedCall {
                    callee,
                    name,
                    class_name: Some(&cls),
                },
                args,
                arg_types,
                ctx,
                code,
            );
        }
        let lookup_name = name.strip_prefix("::").unwrap_or(name);
        if let Some(kind) = Self::implicit_alloc_kind(lookup_name) {
            if let Some((idx, sig)) = self.find_user_allocation(kind, arg_types) {
                return self.emit_direct_call(idx, &sig, args, ctx, code);
            }
            return self.compile_implicit_alloc_call(kind, args, ctx, code);
        }
        if let Some((func_idx, sig)) =
            self.find_function_with_args(lookup_name, arg_types, Some(args))
        {
            return self.emit_direct_call(func_idx, &sig, args, ctx, code);
        }
        Err(CompileError::new(
            format!("Undefined function '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    fn compile_math_builtin(
        &mut self,
        opcode: u8,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if args.len() != 1 {
            return Err(CompileError::new(
                format!("{} expects one argument", name),
                self.current_line,
                self.current_col,
            ));
        }
        self.compile_expr(&args[0], ctx, code)?;
        code.push(opcode);
        Ok(())
    }

    pub(super) fn compile_call_arguments_and_deactivate_byval(
        &mut self,
        args: &[Expr],
        param_types: &[Type],
        offset: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut byval_indices = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let param_ty = param_types.get(i + offset);
            let before = ctx.temp_objects.len();
            self.compile_call_arg(a, param_ty, ctx, code)?;
            let after = ctx.temp_objects.len();
            if param_ty
                .map(|p| matches!(p.strip_const(), Type::Struct(_)))
                .unwrap_or(false)
                && after > before
            {
                byval_indices.push(after - 1);
            }
        }
        for idx in byval_indices {
            let clean_idx = ctx.temp_objects[idx].3;
            ctx.temp_objects[idx].2 = false;
            if let Some(c_idx) = clean_idx {
                self.emit_mark_cleanup_inactive(c_idx, ctx, code);
            }
        }
        Ok(())
    }

    fn compile_in_class_call(
        &mut self,
        call: NamedCall<'_>,
        args: &[Expr],
        arg_types: &[Type],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let NamedCall {
            name, class_name, ..
        } = call;
        let cls = class_name.unwrap_or("");
        if let Some((m_idx, sig)) = self.find_method(cls, name, arg_types) {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            self.compile_call_arguments_and_deactivate_byval(args, &sig.param_types, 1, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, m_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            return Ok(());
        }
        let lookup_name = name.strip_prefix("::").unwrap_or(name);
        if let Some(kind) = Self::implicit_alloc_kind(lookup_name) {
            if let Some((idx, sig)) = self.find_user_allocation(kind, arg_types) {
                return self.emit_direct_call(idx, &sig, args, ctx, code);
            }
            return self.compile_implicit_alloc_call(kind, args, ctx, code);
        }
        if let Some((func_idx, sig)) =
            self.find_function_with_args(lookup_name, arg_types, Some(args))
        {
            return self.emit_direct_call(func_idx, &sig, args, ctx, code);
        }
        Err(CompileError::new(
            format!("Undefined function '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    fn emit_direct_call(
        &mut self,
        func_idx: u32,
        sig: &FunctionSig,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.compile_call_arguments_and_deactivate_byval(args, &sig.param_types, 0, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, func_idx);
        self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
        Ok(())
    }

    pub(super) fn compile_struct_value_call(
        &mut self,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // A struct-valued call such as `Item(args)` produces a prvalue
        // in a heap temporary; the caller materializes and cleans it up.
        let size = i32::try_from(self.sema.struct_layouts[name].size)
            .map_err(|_| self.internal_error("object is too large"))?;
        let temp_ptr_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // temp_ptr
        Self::emit_slot_store(temp_ptr_slot, ctx.fp_local, ctx.scratch1, code);

        for (vptr_offset, v_off) in self.vtable_installs(name) {
            Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, v_off as i32);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, vptr_offset);
        }

        self.compile_struct_value_ctor(name, temp_ptr_slot, args, ctx, code)?;

        // Save the temporary pointer in a frame slot so statement
        // cleanup can destroy and free it after the full expression.
        let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(name, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, temp_slot);
        ctx.temp_objects
            .push((name.to_string(), temp_slot, true, clean_idx));

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        Ok(())
    }

    pub(super) fn compile_struct_value_ctor(
        &mut self,
        name: &str,
        temp_ptr_slot: u32,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
        let is_same_struct = match arg_types.first() {
            Some(ty) => matches!(
            ty.strip_const().strip_reference(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(name))
            ),
            None => false,
        };
        if let [only] = args
            && is_same_struct
        {
            let is_const = arg_types[0].strip_reference().is_const();
            if let Some(ctor_idx) = self.find_copy_constructor(name, is_const) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, temp_ptr_slot); // this
                self.compile_expr(only, ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, ctor_idx);
            } else {
                let raw_size = self.sema.struct_layouts[name].size;
                self.compile_expr(only, ctx, code)?;
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                super::raii::emit_struct_byte_copy(
                    raw_size,
                    0,
                    super::raii::ByteCopyAddr::Slot {
                        fp_local: ctx.fp_local,
                        slot: temp_ptr_slot,
                    },
                    super::raii::ByteCopyAddr::Local(ctx.scratch1),
                    code,
                );
            }
        } else if let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(name, &arg_types, Some(args))
        {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            let full_args = self.constructor_arguments(&sig, args);
            self.compile_call_arguments_and_deactivate_byval(
                &full_args,
                &sig.param_types,
                1,
                ctx,
                code,
            )?;
            code.push(OP_CALL);
            write_u32(code, ctor_idx);
        } else if self.sema.struct_layouts.contains_key(name) {
            self.compile_struct_value_aggregate(name, temp_ptr_slot, args, ctx, code)?;
        }
        Ok(())
    }

    fn compile_struct_value_aggregate(
        &mut self,
        name: &str,
        temp_ptr_slot: u32,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Some(layout) = self.sema.struct_layouts.get(name).cloned() else {
            return Ok(());
        };
        let mut field_idx = 0;
        let mut elem_idx = 0;
        for (base_name, base_off) in &layout.base_offsets {
            if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                && elem_idx < args.len()
                && matches!(
                    &args[elem_idx],
                    Expr::InitializerList { .. } | Expr::TypedInitList { .. }
                )
            {
                let sub_elements = match &args[elem_idx] {
                    Expr::InitializerList { elements, .. }
                    | Expr::TypedInitList { elements, .. } => elements.as_slice(),
                    _ => &[],
                };
                let base_slot = self.compute_base_ptr_slot(temp_ptr_slot, *base_off, ctx, code)?;
                self.compile_struct_value_ctor(base_name, base_slot, sub_elements, ctx, code)?;
                elem_idx += 1;
                field_idx += base_layout.fields.len();
            }
        }
        while elem_idx < args.len() {
            let a = &args[elem_idx];
            if let Some(fld) = layout.fields.get(field_idx) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, temp_ptr_slot); // this
                let a_ty = self.get_expr_type(a, ctx);
                self.compile_expr(a, ctx, code)?;
                self.emit_conversion(&a_ty, &fld.ty, code);
                self.emit_store(&fld.ty, fld.offset as u32, code);
                field_idx += 1;
            }
            elem_idx += 1;
        }
        while field_idx < layout.fields.len() {
            let fld = &layout.fields[field_idx];
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            self.emit_field_init_or_zero(fld, ctx, code)?;
            self.emit_store(&fld.ty, fld.offset as u32, code);
            field_idx += 1;
        }
        Ok(())
    }
}
