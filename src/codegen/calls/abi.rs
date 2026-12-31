//! Helpers that map C++ types onto the Wasm value types used at call sites.

use crate::codegen::*;

/// The Wasm value type used to pass a value of `ty`.
pub(crate) fn wasm_value_type(ty: &Type) -> u8 {
    ty.to_wasm_type()
        .map(|w| match w {
            WasmType::I32 => TYPE_I32,
            WasmType::I64 => TYPE_I64,
            WasmType::F32 => TYPE_F32,
            WasmType::F64 => TYPE_F64,
        })
        .unwrap_or(TYPE_I32)
}

/// The Wasm result types of a function returning `ty`.
pub(crate) fn wasm_result_types(ty: &Type) -> Vec<u8> {
    ty.to_wasm_type()
        .map(|w| match w {
            WasmType::I32 => vec![TYPE_I32],
            WasmType::I64 => vec![TYPE_I64],
            WasmType::F32 => vec![TYPE_F32],
            WasmType::F64 => vec![TYPE_F64],
        })
        .unwrap_or_default()
}

/// The Wasm parameter types of a function with the given parameter types.
pub(crate) fn wasm_params_from_types(params: &[Type]) -> Vec<u8> {
    params.iter().map(wasm_value_type).collect()
}

/// The type an argument passed through `...` has after the default argument
/// promotions ([expr.call]/9).
pub(crate) fn default_arg_promotion(ty: &Type) -> Type {
    match ty.strip_const() {
        Type::Float => Type::Double,
        Type::Nullptr => Type::Pointer(Box::new(Type::Void)),
        Type::Array(elem, _) => Type::Pointer(elem.clone()),
        Type::Function { .. } => Type::Pointer(Box::new(ty.strip_const().clone())),
        other if other.is_integer() => other.integer_promotion(),
        other => other.clone(),
    }
}

/// Applies an overrider's covariant-return adjustment to a returned
/// pointer/reference value on the stack.
pub(crate) fn emit_return_adjustment(adjust_slot: u32, ctx: &FunctionContext, code: &mut Vec<u8>) {
    // A null return must stay null: adding the base offset would turn it into
    // a pointer to an object that was never constructed there.
    code.push(OP_LOCAL_TEE);
    write_u32(code, ctx.scratch1);
    code.push(OP_LOCAL_GET);
    write_u32(code, ctx.fp_local);
    code.push(OP_I32_LOAD);
    write_u32(code, 2);
    write_u32(code, adjust_slot);
    code.push(OP_I32_ADD);
    code.push(OP_I32_CONST);
    write_i32(code, 0);
    code.push(OP_LOCAL_GET);
    write_u32(code, ctx.scratch1);
    code.push(OP_SELECT);
}

/// The return type of a callable value: a function, a function pointer, a
/// pointer to member function, or a bound member function.
pub(crate) fn callee_return_type(callee_ty: &Type) -> Type {
    match callee_ty.strip_reference().strip_const() {
        Type::Pointer(inner) | Type::Reference(inner) => match &**inner {
            Type::Function { return_type, .. } => (**return_type).clone(),
            _ => Type::Int,
        },
        Type::Function { return_type, .. } => (**return_type).clone(),
        Type::MemberPointer { member_type, .. } | Type::BoundMemberFunction { member_type, .. } => {
            callee_return_type(member_type)
        }
        _ => Type::Int,
    }
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn type_of_unresolved_named_call(
        &self,
        name: &str,
        args: &[Expr],
        ctx: &FunctionContext,
    ) -> Type {
        if ctx.current_class.is_none()
            && let Some(sigs) = self.sema.functions.get(name)
            && let [sig] = sigs.as_slice()
        {
            return sig.return_type.clone();
        }
        let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
        let mut found_ret = None;
        if let Some(cls) = &ctx.current_class {
            let receiver_const = ctx
                .var_types
                .get("this")
                .is_some_and(crate::sema::receiver_is_const_type);
            if let Some((_, sig)) = self.find_method_for_receiver_category(
                cls,
                name,
                &arg_types,
                Some(args),
                (receiver_const, true),
            ) {
                found_ret = Some(sig.return_type);
            } else if let Some(sig) = self.sema.find_method_in_class_for_receiver_category(
                cls,
                name,
                receiver_const,
                true,
            ) {
                found_ret = Some(sig.return_type.clone());
            }
        }
        if found_ret.is_none() {
            let lookup_name = name.strip_prefix("::").unwrap_or(name);
            if let Some((_, sig)) =
                self.find_function_with_args(lookup_name, &arg_types, Some(args))
            {
                found_ret = Some(sig.return_type);
            } else if let Some(cands) = self
                .sema
                .functions
                .get(name)
                .or_else(|| self.sema.functions.get(&format!("std::{}", name)))
                .or_else(|| self.sema.functions.get(QualifiedName::new(name).plain()))
            {
                found_ret = Some(cands[0].return_type.clone());
            }
        }
        found_ret.unwrap_or(Type::Int)
    }
}
