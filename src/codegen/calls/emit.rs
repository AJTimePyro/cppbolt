use super::MemberAccess;
use crate::codegen::*;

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
        if let Some((ty, Expr::FloatLiteral(value, _))) = Sema::try_builtin_float_constant(name) {
            if ty == Type::Double {
                code.push(OP_F64_CONST);
                code.extend_from_slice(&value.to_le_bytes());
            } else {
                code.push(OP_F32_CONST);
                code.extend_from_slice(&(value as f32).to_le_bytes());
            }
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
                || Self::intrinsic_opcode(name).is_some()
                || Self::math_import_name(name).is_some()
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

    pub(in crate::codegen) fn compile_call(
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
        if let Some(import) = Self::math_import_name(name) {
            return self.compile_math_import(import, args, ctx, code);
        }
        if let Some(opcode) = Self::intrinsic_opcode(name) {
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
        self.compile_free_call(name, args, arg_types, ctx, code)
    }

    fn compile_free_call(
        &mut self,
        name: &str,
        args: &[Expr],
        arg_types: &[Type],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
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

    fn intrinsic_opcode(name: &str) -> Option<u8> {
        match crate::name::math_intrinsic(name)? {
            "__cppbolt_sqrt_f64" => Some(OP_F64_SQRT),
            "__cppbolt_fabs_f64" => Some(OP_F64_ABS),
            "__cppbolt_floor_f64" => Some(OP_F64_FLOOR),
            "__cppbolt_ceil_f64" => Some(OP_F64_CEIL),
            "__cppbolt_sqrt_f32" => Some(OP_F32_SQRT),
            "__cppbolt_fabs_f32" => Some(OP_F32_ABS),
            "__cppbolt_floor_f32" => Some(OP_F32_FLOOR),
            "__cppbolt_ceil_f32" => Some(OP_F32_CEIL),
            "__cppbolt_bits_f64" => Some(OP_I64_REINTERPRET_F64),
            "__cppbolt_bits_f32" => Some(OP_I32_REINTERPRET_F32),
            "__cppbolt_from_bits_f64" => Some(OP_F64_REINTERPRET_I64),
            "__cppbolt_from_bits_f32" => Some(OP_F32_REINTERPRET_I32),
            _ => None,
        }
    }

    pub(in crate::codegen) fn math_import_name(name: &str) -> Option<&'static str> {
        match crate::name::math_intrinsic(name)? {
            "__cppbolt_sin_f64" => Some("math_sin"),
            "__cppbolt_cos_f64" => Some("math_cos"),
            "__cppbolt_tan_f64" => Some("math_tan"),
            "__cppbolt_pow_f64" => Some("math_pow"),
            "__cppbolt_exp_f64" => Some("math_exp"),
            "__cppbolt_log_f64" => Some("math_log"),
            _ => None,
        }
    }

    /// Registers a host math import on first use and returns its call index.
    ///
    /// Appending after the fixed runtime imports keeps their indices stable,
    /// and programs that never call the function import nothing.
    pub(in crate::codegen) fn math_import_index(&mut self, name: &'static str) -> u32 {
        if let Some(&idx) = self.func_indices.get(name) {
            return idx;
        }
        let ty = if name == "math_pow" {
            self.module
                .add_type(vec![TYPE_F64, TYPE_F64], vec![TYPE_F64])
        } else {
            self.module.add_type(vec![TYPE_F64], vec![TYPE_F64])
        };
        let idx = self.module.imports.len() as u32;
        self.module
            .imports
            .push(("env".to_string(), name.to_string(), ty));
        self.func_indices.insert(name.to_string(), idx);
        idx
    }

    fn compile_math_import(
        &mut self,
        import: &'static str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let arity = if import == "math_pow" { 2 } else { 1 };
        if args.len() != arity {
            return Err(CompileError::new(
                format!("{} expects {} argument(s)", import, arity),
                self.current_line,
                self.current_col,
            ));
        }
        for arg in args {
            self.compile_expr(arg, ctx, code)?;
            let arg_ty = self.get_expr_type(arg, ctx);
            self.emit_conversion(&arg_ty, &Type::Double, code);
        }
        let Some(&idx) = self.func_indices.get(import) else {
            return Err(self.internal_error("math import was not registered"));
        };
        code.push(OP_CALL);
        write_u32(code, idx);
        Ok(())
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
        let arg_ty = self.get_expr_type(&args[0], ctx);
        let want = match opcode {
            OP_F32_SQRT | OP_F32_ABS | OP_F32_FLOOR | OP_F32_CEIL | OP_I32_REINTERPRET_F32 => {
                Type::Float
            }
            OP_F64_REINTERPRET_I64 => Type::LongLong,
            OP_F32_REINTERPRET_I32 => Type::Int,
            _ => Type::Double,
        };
        self.emit_conversion(&arg_ty, &want, code);
        code.push(opcode);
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
        self.compile_free_call(name, args, arg_types, ctx, code)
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

/// A call to a named function.
struct NamedCall<'e> {
    callee: &'e Expr,
    name: &'e str,
    class_name: Option<&'e str>,
}
