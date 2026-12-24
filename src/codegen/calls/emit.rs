use super::MemberAccess;
use crate::codegen::*;

enum MathIntrinsic {
    Opcode(u8, Type, usize),
    Import(&'static str, usize),
}

use MathIntrinsic::{Import, Opcode};

const MATH_INTRINSICS: &[(&str, MathIntrinsic)] = &[
    ("__cppbolt_sqrt_f64", Opcode(OP_F64_SQRT, Type::Double, 1)),
    ("__cppbolt_fabs_f64", Opcode(OP_F64_ABS, Type::Double, 1)),
    ("__cppbolt_floor_f64", Opcode(OP_F64_FLOOR, Type::Double, 1)),
    ("__cppbolt_ceil_f64", Opcode(OP_F64_CEIL, Type::Double, 1)),
    ("__cppbolt_sqrt_f32", Opcode(OP_F32_SQRT, Type::Float, 1)),
    ("__cppbolt_fabs_f32", Opcode(OP_F32_ABS, Type::Float, 1)),
    ("__cppbolt_floor_f32", Opcode(OP_F32_FLOOR, Type::Float, 1)),
    ("__cppbolt_ceil_f32", Opcode(OP_F32_CEIL, Type::Float, 1)),
    (
        "__cppbolt_copysign_f64",
        Opcode(OP_F64_COPYSIGN, Type::Double, 2),
    ),
    (
        "__cppbolt_copysign_f32",
        Opcode(OP_F32_COPYSIGN, Type::Float, 2),
    ),
    (
        "__cppbolt_bits_f64",
        Opcode(OP_I64_REINTERPRET_F64, Type::Double, 1),
    ),
    (
        "__cppbolt_bits_f32",
        Opcode(OP_I32_REINTERPRET_F32, Type::Float, 1),
    ),
    (
        "__cppbolt_from_bits_f64",
        Opcode(OP_F64_REINTERPRET_I64, Type::LongLong, 1),
    ),
    (
        "__cppbolt_from_bits_f32",
        Opcode(OP_F32_REINTERPRET_I32, Type::Int, 1),
    ),
    ("__cppbolt_sin_f64", Import("math_sin", 1)),
    ("__cppbolt_cos_f64", Import("math_cos", 1)),
    ("__cppbolt_tan_f64", Import("math_tan", 1)),
    ("__cppbolt_pow_f64", Import("math_pow", 2)),
    ("__cppbolt_exp_f64", Import("math_exp", 1)),
    ("__cppbolt_log_f64", Import("math_log", 1)),
];

fn math_intrinsic(name: &str) -> Option<&'static MathIntrinsic> {
    let name = QualifiedName::new(name).plain();
    if !name.starts_with("__cppbolt_") {
        return None;
    }
    let base = name.rsplit_once('_').map_or(name, |(base, _)| base);
    MATH_INTRINSICS
        .iter()
        .find(|(key, _)| *key == name || *key == base)
        .map(|(_, intrinsic)| intrinsic)
}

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
        if let Some(value) = self.sema.type_trait_builtin_int_value(name) {
            code.push(OP_I32_CONST);
            write_i32(code, value as i32);
            return Ok(true);
        }
        if let Some((_, literal)) = Sema::try_builtin_float_constant(name) {
            self.compile_literal(&literal, ctx, code)?;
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
        if name == "__builtin_va_start" {
            let Some(slot) = ctx.va_base_slot else {
                return Err(CompileError::new(
                    "va_start is only valid in a variadic function",
                    self.current_line,
                    self.current_col,
                ));
            };
            Self::emit_slot_load(slot, ctx.fp_local, code);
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
        if let Some(intrinsic) = math_intrinsic(name) {
            return self.compile_math_intrinsic(intrinsic, name, args, ctx, code);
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
        let plain = crate::name::QualifiedName::new(name).plain();
        if plain == "__cppbolt_memory_copy" || plain.starts_with("__cppbolt_memory_copy_") {
            return self.compile_memory_intrinsic(name, &[0xFC, 0x0A, 0x00, 0x00], args, ctx, code);
        }
        if plain == "__cppbolt_memory_fill" || plain.starts_with("__cppbolt_memory_fill_") {
            return self.compile_memory_intrinsic(name, &[0xFC, 0x0B, 0x00], args, ctx, code);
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

    pub(in crate::codegen) fn register_math_imports(&mut self, calls: &HashSet<String>) {
        let used: HashSet<_> = calls
            .iter()
            .filter_map(|name| match math_intrinsic(name) {
                Some(Import(import, _)) => Some(*import),
                _ => None,
            })
            .collect();
        for (_, intrinsic) in MATH_INTRINSICS {
            if let Import(import, arity) = intrinsic
                && used.contains(import)
            {
                let ty = self.module.add_type(vec![TYPE_F64; *arity], vec![TYPE_F64]);
                let idx = self.module.imports.len() as u32;
                self.module
                    .imports
                    .push(("env".into(), (*import).into(), ty));
                self.func_indices.insert((*import).into(), idx);
            }
        }
    }

    fn compile_math_intrinsic(
        &mut self,
        intrinsic: &MathIntrinsic,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (arity, operand) = match intrinsic {
            Opcode(_, operand, arity) => (*arity, operand),
            Import(_, arity) => (*arity, &Type::Double),
        };
        if args.len() != arity {
            let message = match intrinsic {
                Opcode(..) => format!("{} expects {} argument(s)", name, arity),
                Import(import, _) => format!("{} expects {} argument(s)", import, arity),
            };
            return Err(CompileError::new(
                message,
                self.current_line,
                self.current_col,
            ));
        }
        for arg in args {
            self.compile_expr(arg, ctx, code)?;
            let arg_ty = self.get_expr_type(arg, ctx);
            self.emit_conversion(&arg_ty, operand, code);
        }
        match intrinsic {
            Opcode(opcode, _, _) => code.push(*opcode),
            Import(import, _) => {
                let Some(&idx) = self.func_indices.get(*import) else {
                    return Err(self.internal_error("math import was not registered"));
                };
                code.push(OP_CALL);
                write_u32(code, idx);
            }
        }
        Ok(())
    }

    fn compile_memory_intrinsic(
        &mut self,
        name: &str,
        opcode: &[u8],
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if args.len() != 3 {
            return Err(CompileError::new(
                format!("{} expects 3 argument(s)", name),
                self.current_line,
                self.current_col,
            ));
        }
        for arg in args {
            self.compile_expr(arg, ctx, code)?;
            let arg_ty = self.get_expr_type(arg, ctx);
            self.emit_conversion(&arg_ty, &Type::Int, code);
        }
        code.extend_from_slice(opcode);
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
            self.compile_call_arguments_from(
                args,
                (&sig.param_types, sig.qualifiers.is_variadic),
                1,
                ctx,
                code,
            )?;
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
        self.compile_call_arguments_from(
            args,
            (&sig.param_types, sig.qualifiers.is_variadic),
            0,
            ctx,
            code,
        )?;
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
