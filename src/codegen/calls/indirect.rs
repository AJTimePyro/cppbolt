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
            params_wasm.push(super::abi::wasm_value_type(param_ty.unwrap_or(&aty)));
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
        let ret_ty = super::abi::callee_return_type(&callee_ty);
        let results_wasm = super::abi::wasm_result_types(&ret_ty);
        let type_idx = self.module.add_type(params_wasm, results_wasm);
        code.push(OP_CALL_INDIRECT);
        write_u32(code, type_idx);
        code.push(0);
        self.register_returned_struct_temp(&ret_ty, ctx, code)
    }
}
