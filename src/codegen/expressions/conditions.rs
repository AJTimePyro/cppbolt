use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Leaves a truthy `i32` on the stack (not necessarily exactly `1`).
    ///
    /// Uses a user-defined `operator bool` when present and compares floats to
    /// zero so NaN remains truthy, matching C++ semantics.
    pub(in crate::codegen) fn compile_cond(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = self.get_expr_type(expr, ctx);
        if let Type::Struct(sname) = ty.strip_const()
            && let Some((m_idx, sig)) = self.find_method(sname, "operator bool", &[])
        {
            self.compile_lvalue_addr(expr, ctx, code)?;
            self.emit_unary_method_receiver_adjustment(&sig, sname, code);
            code.push(OP_CALL);
            write_u32(code, m_idx);
            return Ok(());
        }
        if let Type::Struct(sname) = ty.strip_const()
            && let Some(sig) =
                self.sema
                    .find_conversion_to(sname, &Type::Bool, ty.strip_const().is_const())
            && let Some((m_idx, conv_sig)) = self.find_method(sname, &sig.name, &[])
        {
            // Any conversion whose result is truthy as an i32 works here.
            self.compile_lvalue_addr(expr, ctx, code)?;
            self.emit_unary_method_receiver_adjustment(&conv_sig, sname, code);
            code.push(OP_CALL);
            write_u32(code, m_idx);
            return Ok(());
        }
        self.compile_expr(expr, ctx, code)?;
        match ty.strip_const() {
            ty if ty.is_i64() => {
                code.push(OP_I64_EQZ);
                code.push(OP_I32_EQZ);
            }
            Type::Float => {
                code.push(OP_F32_CONST);
                code.extend_from_slice(&0.0f32.to_le_bytes());
                code.push(OP_F32_NE);
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_CONST);
                code.extend_from_slice(&0.0f64.to_le_bytes());
                code.push(OP_F64_NE);
            }
            Type::MemberPointer { member_type, .. } => {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    code.push(OP_I64_EQZ);
                    code.push(OP_I32_EQZ);
                } else {
                    code.push(OP_I32_CONST);
                    write_i32(code, -1);
                    code.push(OP_I32_NE);
                }
            }
            _ => {}
        }
        Ok(())
    }
}
