use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn wrap_assign_init_list(
        target_ty: &Type,
        value: &Expr,
    ) -> Option<Expr> {
        let Expr::InitializerList { elements, pos } = value else {
            return None;
        };
        Some(Expr::TypedInitList {
            ty: target_ty.strip_reference().strip_const().clone(),
            elements: elements.clone(),
            pos: *pos,
        })
    }

    pub(in crate::codegen) fn assign_operator_sig(
        &self,
        target: &Expr,
        value: &Expr,
        target_ty: &Type,
        ctx: &FunctionContext,
    ) -> Option<(u32, FunctionSig)> {
        let Type::Struct(sname) = target_ty.strip_reference().strip_const() else {
            return None;
        };
        let wrapped = Self::wrap_assign_init_list(target_ty, value);
        let rhs = wrapped.as_ref().unwrap_or(value);
        let val_ty = self.get_expr_type_raw(rhs, ctx);
        self.find_method_for_receiver_category(
            sname,
            "operator=",
            std::slice::from_ref(&val_ty),
            Some(std::slice::from_ref(rhs)),
            (false, self.is_expr_lvalue(target, ctx)),
        )
    }

    /// Lowers assignment. The destination address is computed first and
    /// spilled to a frame slot so evaluating the RHS cannot change the target.
    pub(in crate::codegen) fn compile_assign(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Assign { target, value, .. } = expr else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        let target_ty = self.get_expr_type(target, ctx);
        let wrapped = Self::wrap_assign_init_list(&target_ty, value);
        let value: &Expr = wrapped.as_ref().unwrap_or(value);

        if let Type::Struct(sname) = target_ty.strip_const() {
            return self.compile_assign_struct(target, value, sname, ctx, code);
        }

        let val_ty = self.get_expr_type(value, ctx);
        let dest_slot = ctx.alloc_frame(4, 4)?;
        self.compile_lvalue_addr(target, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // dest addr
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, dest_slot);

        self.compile_expr(value, ctx, code)?;

        self.emit_conversion(&val_ty, &target_ty, code);

        self.emit_assign_store(&target_ty, dest_slot, ctx, code);

        Ok(())
    }

    fn compile_assign_struct(
        &mut self,
        target: &Expr,
        value: &Expr,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let val_ty = self.get_expr_type(value, ctx);
        let val_raw_ty = self.get_expr_type_raw(value, ctx);
        if let Some((assign_idx, sig)) = self.find_method_for_receiver_category(
            sname,
            "operator=",
            std::slice::from_ref(&val_raw_ty),
            Some(std::slice::from_ref(value)),
            (false, self.is_expr_lvalue(target, ctx)),
        ) {
            self.compile_lvalue_addr(target, ctx, code)?; // this
            let is_r = sig
                .param_types
                .get(1)
                .map(|p| p.is_reference())
                .unwrap_or(false);
            if is_r {
                self.compile_lvalue_addr(value, ctx, code)?;
            } else {
                self.compile_expr(value, ctx, code)?;
                if let Some(param_ty) = sig.param_types.get(1) {
                    self.emit_conversion(&val_ty, param_ty, code);
                }
            }
            code.push(OP_CALL);
            write_u32(code, assign_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            return Ok(());
        }
        self.compile_assign_struct_copy(target, value, sname, ctx, code)
    }

    /// Implicit copy assignment is bytewise for this subset's layout; every
    /// byte in the record is part of the object.
    fn compile_assign_struct_copy(
        &mut self,
        target: &Expr,
        value: &Expr,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let dest_slot = ctx.alloc_frame(4, 4)?;
        let src_slot = ctx.alloc_frame(4, 4)?;
        self.compile_lvalue_addr(target, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2); // dest addr
        Self::emit_slot_store(dest_slot, ctx.fp_local, ctx.scratch2, code);

        let value_ty = self.get_expr_type(value, ctx);
        let target_ty = Type::Struct(sname.to_string());
        if *value_ty.strip_reference().strip_const() == target_ty {
            self.compile_lvalue_addr(value, ctx, code)?;
        } else {
            // The implicit copy assignment accepts a value converted to the
            // class, so materialize that temporary and copy from it.
            self.compile_converted_lvalue_temporary(value, (&value_ty, &target_ty), ctx, code)?;
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // src addr
        Self::emit_slot_store(src_slot, ctx.fp_local, ctx.scratch1, code);

        let size = self
            .sema
            .struct_layouts
            .get(sname)
            .map(|l| l.size)
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        crate::codegen::objects::cleanup::emit_struct_byte_copy(
            size,
            0,
            crate::codegen::objects::cleanup::ByteCopyAddr::Slot {
                fp_local: ctx.fp_local,
                slot: dest_slot,
            },
            crate::codegen::objects::cleanup::ByteCopyAddr::Slot {
                fp_local: ctx.fp_local,
                slot: src_slot,
            },
            code,
        );
        Self::emit_slot_load(dest_slot, ctx.fp_local, code);
        Ok(())
    }

    /// Stores the converted value into the spilled destination address and
    /// leaves the assigned value on the stack.
    fn emit_assign_store(
        &mut self,
        target_ty: &Type,
        dest_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let target_raw = target_ty.strip_const();
        let is_pmf = matches!(
        target_raw,
        Type::MemberPointer { member_type, .. }
        if matches!(member_type.strip_const(), Type::Function { .. })
        );
        if target_raw.is_i64() || is_pmf {
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch_i64);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, dest_slot);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_i64);
            self.emit_store(target_ty, 0, code);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_i64);
        } else if matches!(target_raw, Type::Double | Type::LongDouble) {
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch_f64);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, dest_slot);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_f64);
            self.emit_store(target_ty, 0, code);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_f64);
        } else if matches!(target_raw, Type::Float) {
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch_f32);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, dest_slot);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_f32);
            self.emit_store(target_ty, 0, code);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch_f32);
        } else {
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, dest_slot);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch2);
            self.emit_store(target_ty, 0, code);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch2);
        }
    }

    /// Lowers compound assignment without evaluating the target twice.
    ///
    /// The lvalue address is spilled to a frame slot, then the current value is
    /// loaded, combined in the usual arithmetic common type, and stored back.
    pub(in crate::codegen) fn compile_compound_assign(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::CompoundAssign {
            op, target, value, ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        let ty = self.get_expr_type(target, ctx);
        let val_ty = self.get_expr_type(value, ctx);
        let op_name = crate::codegen::program::reachability::compound_assign_operator_name(op);
        if let Type::Struct(sname) = ty.strip_const()
            && let Some((m_idx, sig)) =
                self.find_method(sname, &op_name, std::slice::from_ref(&val_ty))
        {
            self.compile_lvalue_addr(target, ctx, code)?;
            let is_r = sig
                .param_types
                .get(1)
                .map(|p| p.is_reference())
                .unwrap_or(false);
            if is_r {
                self.compile_lvalue_addr(value, ctx, code)?;
            } else {
                self.compile_expr(value, ctx, code)?;
                if let Some(param_ty) = sig.param_types.get(1) {
                    self.emit_conversion(&val_ty, param_ty, code);
                }
            }
            code.push(OP_CALL);
            write_u32(code, m_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            return Ok(());
        }
        self.compile_compound_assign_scalar(
            target,
            value,
            ScalarAssign {
                op,
                ty: &ty,
                value_ty: &val_ty,
            },
            ctx,
            code,
        )
    }

    fn compile_compound_assign_scalar(
        &mut self,
        target: &Expr,
        value: &Expr,
        assign: ScalarAssign<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ScalarAssign {
            op,
            ty,
            value_ty: val_ty,
        } = assign;
        let is_pointer_arithmetic =
            ty.is_pointer() && (op == &BinaryOp::Add || op == &BinaryOp::Sub);
        let arithmetic_ty = if is_pointer_arithmetic {
            ty.clone()
        } else if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
            promote_integer(ty)
        } else {
            arithmetic_common_type(ty, val_ty)
        };
        let dest_slot = ctx.alloc_frame(4, 4)?;
        self.compile_lvalue_addr(target, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, dest_slot);

        Self::emit_slot_load(dest_slot, ctx.fp_local, code);

        Self::emit_slot_load(dest_slot, ctx.fp_local, code);
        self.emit_load(ty, 0, code);
        self.emit_conversion(ty, &arithmetic_ty, code);
        self.compile_expr(value, ctx, code)?;

        if is_pointer_arithmetic {
            self.emit_conversion(val_ty, &Type::UnsignedInt, code);
            let esize = ty
                .deref_type()
                .map(|d| d.size_of(&self.sema.struct_sizes))
                .unwrap_or(4)
                .max(1) as i32;
            code.push(OP_I32_CONST);
            write_i32(code, esize);
            code.push(OP_I32_MUL);
        } else {
            self.emit_conversion(val_ty, &arithmetic_ty, code);
        }

        Self::emit_binary_op(op, &arithmetic_ty, code);

        self.emit_conversion(&arithmetic_ty, ty, code);
        self.emit_store(ty, 0, code);

        Self::emit_slot_load(dest_slot, ctx.fp_local, code);
        self.emit_load(ty, 0, code);

        Ok(())
    }
}

/// The types of a scalar compound assignment.
struct ScalarAssign<'e> {
    op: &'e BinaryOp,
    ty: &'e Type,
    value_ty: &'e Type,
}
