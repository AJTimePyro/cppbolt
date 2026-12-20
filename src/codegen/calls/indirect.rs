//! Calls through function pointers.

use crate::codegen::*;

impl Codegen<'_> {
    pub(in crate::codegen) fn compile_indirect_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let callee_ty = self.get_expr_type(callee, ctx);
        let (param_types, is_variadic) = match callee_ty.strip_const() {
            Type::Pointer(inner) => match inner.strip_const() {
                Type::Function {
                    param_types,
                    qualifiers,
                    ..
                } => (Some(param_types.clone()), qualifiers.is_variadic),
                _ => (None, false),
            },
            Type::Function {
                param_types,
                qualifiers,
                ..
            } => (Some(param_types.clone()), qualifiers.is_variadic),
            _ => (None, false),
        };
        let mut params_wasm = match &param_types {
            Some(params) => super::abi::wasm_params_from_types(params),
            None => args
                .iter()
                .map(|a| super::abi::wasm_value_type(&self.get_expr_type(a, ctx)))
                .collect(),
        };
        if is_variadic {
            params_wasm.push(TYPE_I32); // hidden varargs block
        }
        self.compile_call_arguments_from(
            args,
            (param_types.as_deref().unwrap_or_default(), is_variadic),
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
        let ret_ty = super::abi::callee_return_type(&callee_ty);
        let results_wasm = super::abi::wasm_result_types(&ret_ty);
        let type_idx = self.module.add_type(params_wasm, results_wasm);
        code.push(OP_CALL_INDIRECT);
        write_u32(code, type_idx);
        code.push(0);
        self.register_returned_struct_temp(&ret_ty, ctx, code)
    }
}
