use super::MemberAccess;
use crate::codegen::*;

enum RuntimeIntrinsic {
    Opcode(&'static [u8], Type, usize),
    Import(&'static str, usize),
}

use RuntimeIntrinsic::{Import, Opcode};

const RUNTIME_INTRINSICS: &[(&str, RuntimeIntrinsic)] = &[
    (
        "__cppbolt_sqrt_f64",
        Opcode(&[OP_F64_SQRT], Type::Double, 1),
    ),
    ("__cppbolt_fabs_f64", Opcode(&[OP_F64_ABS], Type::Double, 1)),
    (
        "__cppbolt_floor_f64",
        Opcode(&[OP_F64_FLOOR], Type::Double, 1),
    ),
    (
        "__cppbolt_ceil_f64",
        Opcode(&[OP_F64_CEIL], Type::Double, 1),
    ),
    ("__cppbolt_sqrt_f32", Opcode(&[OP_F32_SQRT], Type::Float, 1)),
    ("__cppbolt_fabs_f32", Opcode(&[OP_F32_ABS], Type::Float, 1)),
    (
        "__cppbolt_floor_f32",
        Opcode(&[OP_F32_FLOOR], Type::Float, 1),
    ),
    ("__cppbolt_ceil_f32", Opcode(&[OP_F32_CEIL], Type::Float, 1)),
    (
        "__cppbolt_copysign_f64",
        Opcode(&[OP_F64_COPYSIGN], Type::Double, 2),
    ),
    (
        "__cppbolt_copysign_f32",
        Opcode(&[OP_F32_COPYSIGN], Type::Float, 2),
    ),
    (
        "__cppbolt_bits_f64",
        Opcode(&[OP_I64_REINTERPRET_F64], Type::Double, 1),
    ),
    (
        "__cppbolt_bits_f32",
        Opcode(&[OP_I32_REINTERPRET_F32], Type::Float, 1),
    ),
    (
        "__cppbolt_from_bits_f64",
        Opcode(&[OP_F64_REINTERPRET_I64], Type::LongLong, 1),
    ),
    (
        "__cppbolt_from_bits_f32",
        Opcode(&[OP_F32_REINTERPRET_I32], Type::Int, 1),
    ),
    ("__cppbolt_sin_f64", Import("math_sin", 1)),
    ("__cppbolt_cos_f64", Import("math_cos", 1)),
    ("__cppbolt_tan_f64", Import("math_tan", 1)),
    ("__cppbolt_pow_f64", Import("math_pow", 2)),
    ("__cppbolt_exp_f64", Import("math_exp", 1)),
    ("__cppbolt_log_f64", Import("math_log", 1)),
    (
        "__cppbolt_memory_copy",
        Opcode(OP_MEMORY_COPY, Type::Int, 3),
    ),
    (
        "__cppbolt_memory_fill",
        Opcode(OP_MEMORY_FILL, Type::Int, 3),
    ),
];

fn runtime_intrinsic(name: &str) -> Option<&'static RuntimeIntrinsic> {
    let name = QualifiedName::new(name).plain();
    if !name.starts_with("__cppbolt_") {
        return None;
    }
    let base = name.rsplit_once('_').map_or(name, |(base, _)| base);
    RUNTIME_INTRINSICS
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
        if name == "__builtin_ctzg" {
            self.compile_builtin_ctzg(args, ctx, code)?;
            return Ok(true);
        }
        if name == "__builtin_mul_overflow" {
            self.compile_builtin_mul_overflow(args, ctx, code)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn emit_slot_load_i64(slot_offset: u32, fp_local: u32, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, fp_local);
        code.push(OP_I64_LOAD);
        write_u32(code, 3);
        write_u32(code, slot_offset);
    }

    fn emit_slot_store_i64(slot_offset: u32, fp_local: u32, val_local: u32, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, val_local);
        code.push(OP_I64_STORE);
        write_u32(code, 3);
        write_u32(code, slot_offset);
    }

    fn compile_builtin_ctzg(
        &mut self,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if args.is_empty() || args.len() > 2 {
            return Err(CompileError::new(
                "__builtin_ctzg requires 1 or 2 arguments",
                self.current_line,
                self.current_col,
            ));
        }
        let arg0_ty = self.get_expr_type(&args[0], ctx);
        let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
        Sema::validate_ctzg_args(&arg_types)
            .map_err(|msg| CompileError::new(msg, self.current_line, self.current_col))?;
        let is_64 = arg0_ty.is_i64();
        self.compile_expr(&args[0], ctx, code)?;
        match arg0_ty.strip_const() {
            Type::UnsignedChar => {
                code.push(OP_I32_CONST);
                write_i32(code, 0xff);
                code.push(OP_I32_AND);
            }
            Type::UnsignedShort => {
                code.push(OP_I32_CONST);
                write_i32(code, 0xffff);
                code.push(OP_I32_AND);
            }
            _ => {}
        }
        if is_64 {
            code.push(OP_I64_CTZ);
            code.push(OP_I32_WRAP_I64);
        } else {
            code.push(OP_I32_CTZ);
        }
        if args.len() == 2 {
            let (slot_ctz, slot_default) = if let Some(slots) = ctx.ctzg_slots {
                slots
            } else {
                let slots = (ctx.alloc_frame(4, 4)?, ctx.alloc_frame(4, 4)?);
                ctx.ctzg_slots = Some(slots);
                slots
            };
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            Self::emit_slot_store(slot_ctz, ctx.fp_local, ctx.scratch1, code);
            let arg1_ty = self.get_expr_type(&args[1], ctx);
            // A nested ctzg in arg1 must not reuse the slots holding our ctz.
            let saved_slots = ctx.ctzg_slots.take();
            let compiled = self.compile_expr(&args[1], ctx, code);
            ctx.ctzg_slots = saved_slots;
            compiled?;
            self.emit_conversion(&arg1_ty, &Type::Int, code);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            Self::emit_slot_store(slot_default, ctx.fp_local, ctx.scratch1, code);
            Self::emit_slot_load(slot_default, ctx.fp_local, code);
            Self::emit_slot_load(slot_ctz, ctx.fp_local, code);
            Self::emit_slot_load(slot_ctz, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, if is_64 { 64 } else { 32 });
            code.push(OP_I32_EQ);
            code.push(OP_SELECT);
        }
        Ok(())
    }

    fn compile_builtin_mul_overflow(
        &mut self,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if args.len() != 3 {
            return Err(CompileError::new(
                "__builtin_mul_overflow requires 3 arguments",
                self.current_line,
                self.current_col,
            ));
        }
        let (a_ty, b_ty, ptr_ty) = (
            self.get_expr_type(&args[0], ctx),
            self.get_expr_type(&args[1], ctx),
            self.get_expr_type(&args[2], ctx),
        );
        let res_ty = Sema::validate_mul_overflow_args(&[a_ty.clone(), b_ty.clone(), ptr_ty])
            .map_err(|msg| CompileError::new(msg, self.current_line, self.current_col))?
            .clone();
        let range_ty = crate::sema::constexpr::eval::unwrap_enum_type(&res_ty);
        let Some((min, max)) = crate::ast::types::integer_range(range_ty) else {
            return Err(CompileError::new(
                "__builtin_mul_overflow requires a pointer to an integer",
                self.current_line,
                self.current_col,
            ));
        };
        let slots = match ctx.mul_overflow_slots {
            Some(s) => s,
            None => {
                let s = (
                    ctx.alloc_frame(8, 8)?,
                    ctx.alloc_frame(8, 8)?,
                    ctx.alloc_frame(8, 8)?,
                    ctx.alloc_frame(4, 4)?,
                    ctx.alloc_frame(4, 4)?,
                );
                ctx.mul_overflow_slots = Some(s);
                s
            }
        };
        self.emit_mul_overflow_operands(args, (&a_ty, &b_ty), slots, ctx, code)?;
        Self::emit_mul_overflow_abs((&a_ty, &b_ty), slots, ctx, code);
        self.emit_mul_overflow_result((&res_ty, range_ty, (min, max)), slots, ctx, code);
        Ok(())
    }

    fn emit_mul_overflow_operands(
        &mut self,
        args: &[Expr],
        tys: (&Type, &Type),
        slots: (u32, u32, u32, u32, u32),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (slot_a, slot_b, _, slot_addr, _) = slots;
        for (index, (arg, ty, slot)) in [(&args[0], tys.0, slot_a), (&args[1], tys.1, slot_b)]
            .into_iter()
            .enumerate()
        {
            // Prevent a nested mul_overflow from reusing spilled slots.
            let saved = (index > 0).then(|| ctx.mul_overflow_slots.take()).flatten();
            let compiled = self.compile_expr(arg, ctx, code);
            if index > 0 {
                ctx.mul_overflow_slots = saved;
            }
            compiled?;
            let wide = if ty.is_signed() {
                &Type::LongLong
            } else {
                &Type::UnsignedLongLong
            };
            self.emit_conversion(ty, wide, code);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch_i64);
            Self::emit_slot_store_i64(slot, ctx.fp_local, ctx.scratch_i64, code);
        }
        let saved = ctx.mul_overflow_slots.take();
        let compiled = self.compile_expr(&args[2], ctx, code);
        ctx.mul_overflow_slots = saved;
        compiled?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(slot_addr, ctx.fp_local, ctx.scratch1, code);
        Ok(())
    }

    fn emit_mul_overflow_abs(
        tys: (&Type, &Type),
        slots: (u32, u32, u32, u32, u32),
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let (slot_a, slot_b, _, _, slot_neg) = slots;
        Self::emit_slot_zero(slot_neg, ctx.fp_local, code);
        for (ty, slot) in [(tys.0, slot_a), (tys.1, slot_b)] {
            if !ty.is_signed() {
                continue;
            }
            Self::emit_slot_load_i64(slot, ctx.fp_local, code);
            code.extend([OP_I64_CONST, 0, OP_I64_LT_S, OP_LOCAL_TEE]);
            write_u32(code, ctx.scratch1);
            Self::emit_slot_load(slot_neg, ctx.fp_local, code);
            code.extend([OP_I32_XOR, OP_LOCAL_SET]);
            write_u32(code, ctx.scratch2);
            Self::emit_slot_store(slot_neg, ctx.fp_local, ctx.scratch2, code);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.extend([OP_IF, 0x40, OP_I64_CONST, 0]);
            Self::emit_slot_load_i64(slot, ctx.fp_local, code);
            code.extend([OP_I64_SUB, OP_LOCAL_SET]);
            write_u32(code, ctx.scratch_i64);
            Self::emit_slot_store_i64(slot, ctx.fp_local, ctx.scratch_i64, code);
            code.push(OP_END);
        }
    }

    fn emit_mul_overflow_result(
        &self,
        result: (&Type, &Type, (i128, i128)),
        slots: (u32, u32, u32, u32, u32),
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let (res_ty, range_ty, (min, max)) = result;
        let (slot_a, slot_b, slot_mag, slot_addr, slot_neg) = slots;
        Self::emit_slot_load_i64(slot_a, ctx.fp_local, code);
        Self::emit_slot_load_i64(slot_b, ctx.fp_local, code);
        code.extend([OP_I64_MUL, OP_LOCAL_SET]);
        write_u32(code, ctx.scratch_i64);
        Self::emit_slot_store_i64(slot_mag, ctx.fp_local, ctx.scratch_i64, code);

        Self::emit_slot_load(slot_addr, ctx.fp_local, code);
        Self::emit_slot_load(slot_neg, ctx.fp_local, code);
        code.extend([OP_IF, TYPE_I64, OP_I64_CONST, 0]);
        Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
        code.extend([OP_I64_SUB, OP_ELSE]);
        Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
        code.push(OP_END);
        if !res_ty.is_i64() {
            code.push(OP_I32_WRAP_I64);
            if matches!(range_ty, Type::Bool) {
                code.extend([OP_I32_CONST, 1, OP_I32_AND]);
            }
        }
        self.emit_store(res_ty, 0, code);

        // Magnitude overflow iff `abs_a != 0 && (abs_a * abs_b) / abs_a != abs_b`.
        Self::emit_slot_load_i64(slot_a, ctx.fp_local, code);
        code.extend([OP_I64_EQZ, OP_IF, TYPE_I32, OP_I32_CONST, 0, OP_ELSE]);
        Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
        Self::emit_slot_load_i64(slot_a, ctx.fp_local, code);
        code.push(OP_I64_DIV_U);
        Self::emit_slot_load_i64(slot_b, ctx.fp_local, code);
        code.extend([OP_I64_NE, OP_END, OP_IF, TYPE_I32, OP_I32_CONST, 1, OP_ELSE]);
        Self::emit_slot_load(slot_neg, ctx.fp_local, code);
        Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
        code.extend([OP_I64_EQZ, OP_I32_EQZ, OP_I32_AND, OP_IF, TYPE_I32]);
        if res_ty.is_signed() {
            Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
            code.push(OP_I64_CONST);
            write_i64(code, min.unsigned_abs() as u64 as i64);
            code.push(OP_I64_GT_U);
        } else {
            code.extend([OP_I32_CONST, 1]);
        }
        code.push(OP_ELSE);
        Self::emit_slot_load_i64(slot_mag, ctx.fp_local, code);
        code.push(OP_I64_CONST);
        write_i64(code, max as u64 as i64);
        code.extend([OP_I64_GT_U, OP_END, OP_END]);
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
        if let Some(intrinsic) = runtime_intrinsic(name) {
            return self.compile_runtime_intrinsic(intrinsic, name, args, ctx, code);
        }
        if crate::name::is_printf(name) {
            return self.compile_printf_call(args, ctx, code);
        }
        if name == "__builtin_wasm_memory_size" {
            code.push(OP_MEMORY_SIZE);
            code.push(0);
            return Ok(());
        }
        let plain = QualifiedName::new(name).plain();
        if plain.starts_with("__cppbolt_uncaught_exceptions") {
            code.push(OP_GLOBAL_GET);
            write_u32(code, UNCAUGHT_COUNT_GLOBAL);
            return Ok(());
        }
        if self.sema.struct_layouts.contains_key(name) {
            return self.compile_struct_value_call(name, args, false, ctx, code);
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
            .filter_map(|name| match runtime_intrinsic(name) {
                Some(Import(import, _)) => Some(*import),
                _ => None,
            })
            .collect();
        for (_, intrinsic) in RUNTIME_INTRINSICS {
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

    fn compile_runtime_intrinsic(
        &mut self,
        intrinsic: &RuntimeIntrinsic,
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
            Opcode(bytes, _, _) => code.extend_from_slice(bytes),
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
