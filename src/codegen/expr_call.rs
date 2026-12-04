use super::*;

impl<'a> Codegen<'a> {
    /// Recognizes allocation function names, including mangled spellings.
    fn implicit_alloc_kind(name: &str) -> Option<&'static str> {
        match name.split_once('_').map_or(name, |(head, _)| head) {
            "operator new" => Some("operator new"),
            "operator new[]" => Some("operator new[]"),
            "operator delete" => Some("operator delete"),
            "operator delete[]" => Some("operator delete[]"),
            _ => None,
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
        // Resolve the entire chain before writing instructions. Unsupported
        // calls use the ordinary path with their original argument expressions.
        if ctx.current_class.is_some() {
            return Ok(false);
        }
        let mut chain = Vec::new();
        let mut inner = expr;
        while let Expr::Call { callee, args, .. } = inner {
            let ([arg], Expr::Identifier(name)) = (args.as_slice(), &**callee) else {
                break;
            };
            chain.push((name.as_str(), arg));
            inner = arg;
        }
        if chain.len() < 200 {
            return Ok(false);
        }
        let mut arg_ty = self.get_expr_type(inner, ctx);
        let mut calls = Vec::with_capacity(chain.len());
        for (name, arg) in chain.into_iter().rev() {
            if ctx.var_offsets.contains_key(name)
                || self.global_offsets.contains_key(name)
                || self.sema.struct_layouts.contains_key(name)
                || Self::implicit_alloc_kind(name).is_some()
                || crate::name::is_printf(name)
                || Self::math_builtin_opcode(name).is_some()
                || QualifiedName::new(name).plain().starts_with("__")
            {
                return Ok(false);
            }
            let lookup = name.strip_prefix("::").unwrap_or(name);
            let Some((idx, sig)) = self.find_function_with_args(
                lookup,
                std::slice::from_ref(&arg_ty),
                Some(std::slice::from_ref(arg)),
            ) else {
                return Ok(false);
            };
            let [param] = sig.param_types.as_slice() else {
                return Ok(false);
            };
            if sig.declaring_class.is_some()
                || sig.qualifiers.is_variadic
                || !param.is_scalar()
                || param.is_reference()
                || !sig.return_type.is_scalar()
                || sig.return_type.is_reference()
                || !arg_ty.is_scalar()
            {
                return Ok(false);
            }
            calls.push((idx, arg_ty, param.clone()));
            arg_ty = sig.return_type;
        }
        self.compile_expr(inner, ctx, code)?;
        for (idx, from, to) in calls {
            self.emit_conversion(&from, &to, code);
            code.push(OP_CALL);
            write_u32(code, idx);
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
        if let Some(opcode) = Self::math_builtin_opcode(name) {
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

    fn math_builtin_opcode(name: &str) -> Option<u8> {
        match name {
            "sqrt_d" | "std::sqrt_d" | "sqrt" | "std::sqrt" => Some(OP_F64_SQRT),
            "floor_d" | "std::floor_d" | "floor" | "std::floor" => Some(OP_F64_FLOOR),
            "ceil_d" | "std::ceil_d" | "ceil" | "std::ceil" => Some(OP_F64_CEIL),
            "fabs_d" | "std::fabs_d" | "fabs" | "std::fabs" => Some(OP_F64_ABS),
            _ => None,
        }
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
        self.compile_call_arguments(args, (param_types, offset), &[], ctx, code)
    }

    pub(super) fn compile_call_arguments(
        &mut self,
        args: &[Expr],
        (param_types, offset): (&[Type], usize),
        saved_args: &[(u32, Type)],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut byval_indices = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let param_ty = param_types.get(i + offset);
            let before = if let (Some(saved), Some(param)) = (saved_args.get(i), param_ty) {
                self.compile_saved_placement_argument(a, (param, saved), ctx, code)?
            } else {
                let before = ctx.temp_objects.len();
                self.compile_call_arg(a, param_ty, ctx, code)?;
                before
            };
            let after = ctx.temp_objects.len();
            if param_ty
                .map(|p| matches!(p.strip_const(), Type::Struct(_)))
                .unwrap_or(false)
                && after > before
            {
                byval_indices.push(after - 1);
            }
        }
        self.deactivate_byval_arguments(byval_indices, ctx, code);
        Ok(())
    }

    pub(super) fn deactivate_byval_arguments(
        &mut self,
        indices: Vec<usize>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        for idx in indices {
            let clean_idx = ctx.temp_objects[idx].3;
            ctx.temp_objects[idx].2 = false;
            if let Some(c_idx) = clean_idx {
                self.emit_mark_cleanup_inactive(c_idx, ctx, code);
            }
        }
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
}
