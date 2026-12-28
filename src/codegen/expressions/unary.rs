use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_unary(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Unary { op, expr, .. } = expr else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        let ty = self.get_expr_type(expr, ctx);
        match op {
            UnaryOp::Not => self.compile_unary_not(expr, &ty, ctx, code)?,
            UnaryOp::BitNot => self.compile_unary_bitnot(expr, &ty, ctx, code)?,
            UnaryOp::Neg => self.compile_unary_neg(expr, &ty, ctx, code)?,
            UnaryOp::Plus => self.compile_unary_plus(expr, &ty, ctx, code)?,
            UnaryOp::AddrOf => self.compile_unary_addrof(expr, &ty, ctx, code)?,
            UnaryOp::Deref => self.compile_unary_deref(expr, &ty, ctx, code)?,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec => {
                self.compile_unary_incdec(expr, &ty, *op, ctx, code)?;
            }
        }

        Ok(())
    }

    /// Adjusts `this` (already on the stack) from the operand's class to the
    /// method's declaring class, dynamically through a virtual base when the
    /// method lives under one.
    pub(in crate::codegen) fn emit_unary_method_receiver_adjustment(
        &self,
        sig: &crate::sema::FunctionSig,
        sname: &str,
        code: &mut Vec<u8>,
    ) {
        if let Some(Type::Pointer(inner)) = sig.param_types.first()
            && let Type::Struct(method_class) = inner.strip_const()
            && method_class != sname
        {
            self.emit_base_adjustment(
                &Type::Struct(method_class.clone()),
                &Type::Struct(sname.to_string()),
                code,
            );
        }
    }

    fn compile_unary_not(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            if let Some((m_idx, sig)) = self.find_method(sname, "operator!", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                return Ok(());
            } else if let Some((m_idx, sig)) = self.find_method(sname, "operator bool", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                code.push(OP_I32_EQZ);
                return Ok(());
            } else if let Some((f_idx, sig)) = self.find_free_operator("operator!", ty) {
                self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, f_idx);
                return Ok(());
            }
        }
        self.compile_cond(expr, ctx, code)?;
        code.push(OP_I32_EQZ);
        Ok(())
    }

    fn compile_unary_bitnot(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            if let Some((m_idx, sig)) = self.find_method(sname, "operator~", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
            if let Some((f_idx, sig)) = self.find_free_operator("operator~", ty) {
                self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, f_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }
        self.compile_expr(expr, ctx, code)?;
        if ty.is_i64() {
            code.push(OP_I64_CONST);
            write_i64(code, -1);
            code.push(OP_I64_XOR);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, -1);
            code.push(OP_I32_XOR);
        }
        Ok(())
    }

    fn compile_unary_neg(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            if let Some((m_idx, sig)) = self.find_method(sname, "operator-", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
            if let Some((f_idx, sig)) = self.find_free_operator("operator-", ty) {
                self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, f_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }
        if matches!(ty.strip_const(), Type::Double | Type::LongDouble) {
            self.compile_expr(expr, ctx, code)?;
            code.push(OP_F64_NEG);
        } else if matches!(ty.strip_const(), Type::Float) {
            self.compile_expr(expr, ctx, code)?;
            code.push(OP_F32_NEG);
        } else if ty.is_i64() {
            code.push(OP_I64_CONST);
            write_i64(code, 0);
            self.compile_expr(expr, ctx, code)?;
            code.push(OP_I64_SUB);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            self.compile_expr(expr, ctx, code)?;
            code.push(OP_I32_SUB);
        }
        Ok(())
    }

    fn compile_unary_plus(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            if let Some((m_idx, sig)) = self.find_method(sname, "operator+", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
            if let Some((f_idx, sig)) = self.find_free_operator("operator+", ty) {
                self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, f_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }
        self.compile_expr(expr, ctx, code)
    }

    fn compile_unary_addrof(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            if let Some((m_idx, sig)) = self.find_method(sname, "operator&", &[]) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_unary_method_receiver_adjustment(&sig, sname, code);
                code.push(OP_CALL);
                write_u32(code, m_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
            if let Some((f_idx, sig)) = self.find_free_operator("operator&", ty) {
                self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, f_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }
        if let Expr::Identifier(name) = expr
            && self.try_compile_member_pointer_addrof(name, code)?
        {
            return Ok(());
        }
        if let Expr::Identifier(name) = expr
            && let Some(&table_idx) = self.func_table_indices.get(name.as_str())
        {
            code.push(OP_I32_CONST);
            write_i32(code, table_idx as i32);
            return Ok(());
        }
        self.compile_lvalue_addr(expr, ctx, code)?;
        Ok(())
    }

    fn compile_unary_deref(
        &mut self,
        expr: &Expr,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const()
            && let Some((m_idx, sig)) = self.find_method(sname, "operator*", &[])
        {
            self.compile_lvalue_addr(expr, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, m_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            if sig.return_type.is_reference() {
                let val_ty = sig.return_type.strip_const().strip_reference();
                if !matches!(val_ty, Type::Struct(_) | Type::Array(_, _)) {
                    self.emit_load(val_ty, 0, code);
                }
            }
            return Ok(());
        }
        if let Some((f_idx, sig)) = self.find_free_operator("operator*", ty) {
            self.compile_call_arg(expr, sig.param_types.first(), ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, f_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            if sig.return_type.is_reference() {
                let val_ty = sig.return_type.strip_const().strip_reference();
                if !matches!(val_ty, Type::Struct(_) | Type::Array(_, _)) {
                    self.emit_load(val_ty, 0, code);
                }
            }
            return Ok(());
        }
        self.compile_expr(expr, ctx, code)?;
        let elem_ty = ty.deref_type().cloned().unwrap_or(Type::Int);
        if !matches!(elem_ty.strip_const(), Type::Struct(_) | Type::Array(_, _)) {
            self.emit_load(&elem_ty, 0, code);
        }
        Ok(())
    }

    fn compile_unary_incdec(
        &mut self,
        expr: &Expr,
        ty: &Type,
        op: UnaryOp,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let is_inc = matches!(op, UnaryOp::PreInc | UnaryOp::PostInc);
        let postfix = matches!(op, UnaryOp::PostInc | UnaryOp::PostDec);
        if let Type::Struct(sname) = ty.strip_const() {
            let method = if is_inc { "operator++" } else { "operator--" };
            let params: &[Type] = if postfix { &[Type::Int] } else { &[] };
            if let Some((idx, sig)) = self.find_method(sname, method, params) {
                self.compile_lvalue_addr(expr, ctx, code)?;
                if postfix {
                    code.push(OP_I32_CONST);
                    write_i32(code, 0);
                }
                code.push(OP_CALL);
                write_u32(code, idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }

        self.compile_lvalue_addr(expr, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        self.emit_load(ty, 0, code);

        let value_local = match ty.strip_const() {
            _ if ty.is_i64() => ctx.scratch_i64,
            Type::Double | Type::LongDouble => ctx.scratch_f64,
            Type::Float => ctx.scratch_f32,
            _ => ctx.scratch2,
        };
        // Save the value the expression returns: before the update for postfix,
        // after it for prefix.
        if !postfix {
            self.emit_incdec_delta(ty, is_inc, code);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, value_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, value_local);
        if postfix {
            self.emit_incdec_delta(ty, is_inc, code);
        }
        self.emit_store(ty, 0, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, value_local);
        Ok(())
    }

    fn emit_incdec_delta(&self, ty: &Type, is_inc: bool, code: &mut Vec<u8>) {
        let (add, sub) = match ty.strip_const() {
            ty if ty.is_i64() => {
                code.push(OP_I64_CONST);
                write_i64(code, 1);
                (OP_I64_ADD, OP_I64_SUB)
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_CONST);
                code.extend_from_slice(&1.0f64.to_le_bytes());
                (OP_F64_ADD, OP_F64_SUB)
            }
            Type::Float => {
                code.push(OP_F32_CONST);
                code.extend_from_slice(&1.0f32.to_le_bytes());
                (OP_F32_ADD, OP_F32_SUB)
            }
            _ => {
                let step = if ty.is_pointer() {
                    ty.deref_type()
                        .map_or(1, |d| d.size_of(&self.sema.struct_sizes).max(1))
                        as i32
                } else {
                    1
                };
                code.push(OP_I32_CONST);
                write_i32(code, step);
                (OP_I32_ADD, OP_I32_SUB)
            }
        };
        code.push(if is_inc { add } else { sub });
    }
}
