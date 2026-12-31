use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Adjusts an address already on the stack from `source` to `target`,
    /// which must be one of its base subobjects.
    pub(in crate::codegen) fn emit_base_adjustment(
        &self,
        target: &Type,
        source: &Type,
        code: &mut Vec<u8>,
    ) {
        if let (Type::Struct(s_target), Type::Struct(s_src)) =
            (target.strip_const(), source.strip_const())
        {
            // Upward conversion to a virtual base, or to a base of one:
            // the delta depends on the most-derived type, so load the
            // virtual base's offset from the vbtable through the source
            // subobject's vbptr, then apply the static offset within it.
            let anchor = self.sema.struct_layouts.get(s_src).and_then(|layout| {
                let vbptr_off = layout.vbptr_offset?;
                layout
                    .virtual_bases
                    .iter()
                    .enumerate()
                    .find_map(|(idx, vb)| {
                        if vb == s_target {
                            Some((idx, vbptr_off, 0usize))
                        } else {
                            self.sema
                                .base_subobject_offset(vb, s_target)
                                .map(|inner| (idx, vbptr_off, inner))
                        }
                    })
            });
            if let Some((idx, vbptr_off, inner)) = anchor
                && self.current_scratch1.get() != 0
            {
                code.push(OP_LOCAL_TEE);
                write_u32(code, self.current_scratch1.get());
                code.push(OP_I32_CONST);
                write_i32(code, vbptr_off as i32);
                code.push(OP_I32_ADD);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, 0);
                code.push(OP_I32_CONST);
                write_i32(code, (idx * 4) as i32);
                code.push(OP_I32_ADD);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, 0);
                code.push(OP_LOCAL_GET);
                write_u32(code, self.current_scratch1.get());
                code.push(OP_I32_ADD);
                if inner != 0 {
                    code.push(OP_I32_CONST);
                    write_i32(code, inner as i32);
                    code.push(OP_I32_ADD);
                }
                return;
            }
            if let Some(offset) = self.sema.base_subobject_offset(s_src, s_target)
                && offset != 0
            {
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
                code.push(OP_I32_ADD);
            } else if let Some(offset) = self.sema.base_subobject_offset(s_target, s_src)
                && offset != 0
            {
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
                code.push(OP_I32_SUB);
            }
        }
    }

    /// When `name` is declared in a virtual base of `cls`, the (owner,
    /// offset within the owner) the dynamic adjustment must reach.
    pub(in crate::codegen) fn virtual_field_owner(
        &self,
        cls: &str,
        name: &str,
    ) -> Option<(String, usize)> {
        let owner = self.sema.field_declaring_owner(cls, name)?;
        if owner == cls {
            return None;
        }
        let layout = self.sema.struct_layouts.get(cls)?;
        if !layout.virtual_bases.contains(&owner) {
            return None;
        }
        let fld = self.sema.find_field_in_class(&owner, name)?;
        Some((owner, fld.offset))
    }

    fn emit_reference_cast_adjustment(
        &self,
        target_type: &Type,
        expr: &Expr,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let aty = self.get_expr_type(expr, ctx);
        if let (Some(clean_target), Some(clean_src)) =
            (target_type.deref_type(), aty.deref_type().or(Some(&aty)))
        {
            self.emit_base_adjustment(clean_target, clean_src, code);
        }
        Ok(())
    }

    /// Lowers the address of an overloaded dereference result. A scalar
    /// prvalue has no address, so it must be materialized into a temporary.
    fn compile_lvalue_deref(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Unary { expr: inner, .. } = expr else {
            return self.compile_lvalue_addr(expr, ctx, code);
        };
        let ty = self.get_expr_type(inner, ctx);
        let member = match ty.strip_const().strip_reference() {
            Type::Struct(name) => self.find_method(name, "operator*", &[]),
            _ => None,
        };
        if let Some((idx, sig)) = member {
            if !sig.return_type.is_reference()
                && !matches!(sig.return_type.strip_const(), Type::Struct(_))
            {
                return self.compile_lvalue_value(expr, ctx, code);
            }
            self.compile_lvalue_addr(inner, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            Ok(())
        } else if let Some((idx, sig)) = self.find_free_operator("operator*", &ty) {
            if !sig.return_type.is_reference()
                && !matches!(sig.return_type.strip_const(), Type::Struct(_))
            {
                return self.compile_lvalue_value(expr, ctx, code);
            }
            self.compile_call_arg(inner, sig.param_types.first(), ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            Ok(())
        } else {
            self.compile_expr(inner, ctx, code)
        }
    }

    pub(in crate::codegen) fn compile_lvalue_addr(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        match expr {
            Expr::Identifier(name) => self.compile_lvalue_identifier(name, ctx, code),
            Expr::Unary {
                op: UnaryOp::Deref, ..
            } => self.compile_lvalue_deref(expr, ctx, code),
            Expr::ArraySubscript { array, index, .. } => {
                self.compile_lvalue_subscript(array, index, ctx, code)
            }
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => self.compile_lvalue_member(object, member, *is_arrow, ctx, code),
            Expr::Binary {
                op: op @ (BinaryOp::DotStar | BinaryOp::ArrowStar),
                left,
                right,
                ..
            } => self.compile_member_pointer_lvalue(
                left,
                right,
                *op == BinaryOp::ArrowStar,
                ctx,
                code,
            ),
            Expr::Assign { target, value, .. } => {
                self.compile_lvalue_assign(expr, target, value, ctx, code)
            }
            Expr::CompoundAssign { target, .. } => {
                self.compile_expr(expr, ctx, code)?;
                code.push(OP_DROP);
                self.compile_lvalue_addr(target, ctx, code)
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } if self.is_same_type_lvalue_ternary(then_expr, else_expr, ctx) => {
                self.compile_expr(cond, ctx, code)?;
                code.extend([OP_IF, TYPE_I32]);
                self.compile_lvalue_addr(then_expr, ctx, code)?;
                code.push(OP_ELSE);
                self.compile_lvalue_addr(else_expr, ctx, code)?;
                code.push(OP_END);
                Ok(())
            }
            Expr::Call { .. }
            | Expr::TypedInitList { .. }
            | Expr::Ternary { .. }
            | Expr::Binary { .. }
            | Expr::Unary { .. } => self.compile_lvalue_value(expr, ctx, code),
            Expr::Cast {
                kind: CastKind::Dynamic,
                target_type,
                expr,
            } => self.compile_cast(CastKind::Dynamic, target_type, expr, ctx, code),
            Expr::Cast {
                target_type, expr, ..
            } if target_type.is_reference() => {
                self.compile_lvalue_addr(expr, ctx, code)?;
                self.emit_reference_cast_adjustment(target_type, expr, ctx, code)
            }
            _ => self.compile_lvalue_temporary(expr, ctx, code),
        }
    }

    fn is_same_type_lvalue_ternary(
        &self,
        then_expr: &Expr,
        else_expr: &Expr,
        ctx: &FunctionContext,
    ) -> bool {
        self.is_expr_lvalue(then_expr, ctx)
            && self.is_expr_lvalue(else_expr, ctx)
            && self
                .get_expr_type(then_expr, ctx)
                .strip_reference()
                .strip_const()
                == self
                    .get_expr_type(else_expr, ctx)
                    .strip_reference()
                    .strip_const()
    }

    fn compile_lvalue_assign(
        &mut self,
        expr: &Expr,
        target: &Expr,
        value: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let target_ty = self.get_expr_type(target, ctx);
        if let Some((_, sig)) = self.assign_operator_sig(target, value, &target_ty, ctx) {
            if sig.return_type.is_reference()
                || matches!(sig.return_type.strip_const(), Type::Struct(_))
            {
                return self.compile_assign(expr, ctx, code);
            }
            if matches!(sig.return_type, Type::Void) {
                return Err(CompileError::new(
                    "cannot take the address of an expression of type 'void'",
                    expr.pos().line,
                    expr.pos().col,
                ));
            }
        }
        self.compile_expr(expr, ctx, code)?;
        code.push(OP_DROP);
        self.compile_lvalue_addr(target, ctx, code)
    }

    fn compile_lvalue_identifier(
        &mut self,
        name: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some((offset, ty)) = ctx.static_var_offsets.get(name) {
            code.push(OP_I32_CONST);
            write_i32(code, *offset as i32);
            Self::emit_reference_deref(ty, code);
            return Ok(());
        }
        if let Some(&offset) = ctx.var_offsets.get(name) {
            let ty = ctx.var_types.get(name).cloned().unwrap_or(Type::Int);
            let is_indirect = ctx.var_is_indirect.get(name).copied().unwrap_or(false);
            if ty.is_reference() || is_indirect {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, offset);
            } else {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
                code.push(OP_I32_ADD);
            }
            return Ok(());
        }
        if let Some(cls) = ctx.current_class.clone() {
            return self.compile_lvalue_class_member(&cls, name, code);
        }
        if let Some(sym) = self
            .sema
            .lookup_var_in_context(name, &ctx.current_func_name)
        {
            if sym.is_global {
                let offset = self
                    .global_offsets
                    .get(&sym.name)
                    .or_else(|| self.global_offsets.get(name))
                    .or_else(|| {
                        name.strip_prefix("::")
                            .and_then(|s| self.global_offsets.get(s))
                    })
                    .copied();
                if let Some(off) = offset {
                    code.push(OP_I32_CONST);
                    write_i32(code, off as i32);
                    Self::emit_reference_deref(&sym.ty, code);
                } else {
                    code.push(OP_I32_CONST);
                    write_i32(code, sym.stack_offset);
                    Self::emit_reference_deref(&sym.ty, code);
                }
            } else {
                code.push(OP_I32_CONST);
                write_i32(code, sym.stack_offset);
            }
            return Ok(());
        }
        if self.compile_lvalue_global_or_func(name, code) {
            return Ok(());
        }
        Err(CompileError::new(
            format!("Undefined variable for lvalue: {}", name),
            self.current_line,
            self.current_col,
        ))
    }

    /// A reference slot holds its referent's address; an lvalue use names the
    /// referent, not the slot.
    fn emit_reference_deref(ty: &Type, code: &mut Vec<u8>) {
        if ty.is_reference() {
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, 0);
        }
    }

    fn compile_lvalue_global_or_func(&self, name: &str, code: &mut Vec<u8>) -> bool {
        if let Some(&offset) = self.global_offsets.get(name) {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            return true;
        }
        let table_idx = self
            .func_table_indices
            .get(name)
            .or_else(|| {
                self.func_table_indices
                    .get(QualifiedName::new(name).plain())
            })
            .copied();
        if let Some(table_idx) = table_idx {
            code.push(OP_I32_CONST);
            write_i32(code, table_idx as i32);
            return true;
        }
        false
    }

    fn compile_lvalue_class_member(
        &mut self,
        cls: &str,
        name: &str,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(fld) = self.sema.find_field_in_class(cls, name) {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            if let Some((owner, inner)) = self.virtual_field_owner(cls, name) {
                self.emit_base_adjustment(
                    &Type::Struct(owner),
                    &Type::Struct(cls.to_string()),
                    code,
                );
                code.push(OP_I32_CONST);
                write_i32(code, inner as i32);
            } else {
                code.push(OP_I32_CONST);
                write_i32(code, fld.offset as i32);
            }
            code.push(OP_I32_ADD);
            if fld.ty.is_reference() {
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, 0);
            }
            return Ok(());
        }
        if let Some(&offset) = self
            .global_offsets
            .get(&format!("{}::{}", cls, name))
            .or_else(|| self.global_offsets.get(name))
        {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            return Ok(());
        }
        Err(CompileError::new(
            format!("Undefined variable for lvalue: {}", name),
            self.current_line,
            self.current_col,
        ))
    }

    fn compile_lvalue_subscript(
        &mut self,
        array: &Expr,
        index: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let arr_ty = self.get_expr_type(array, ctx);
        let clean_ty = arr_ty.strip_const();
        if let Type::Struct(sname) = clean_ty {
            let idx_ty = self.get_expr_type(index, ctx);
            let receiver_const = crate::sema::receiver_is_const_type(&arr_ty);
            if let Some((m_idx, sig)) = self.find_method_for_receiver_category(
                sname,
                "operator[]",
                &[idx_ty],
                Some(std::slice::from_ref(index)),
                (receiver_const, self.is_expr_lvalue(array, ctx)),
            ) {
                self.compile_lvalue_addr(array, ctx, code)?;
                let param_ty = sig.param_types.get(1);
                self.compile_call_arg(index, param_ty, ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, m_idx);
                self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                return Ok(());
            }
        }
        let elem_size = match clean_ty {
            Type::Array(elem, _) | Type::Pointer(elem) => {
                elem.size_of(&self.sema.struct_sizes) as i32
            }
            _ => 4,
        };
        self.compile_expr(array, ctx, code)?;
        let idx_ty = self.get_expr_type(index, ctx);
        self.compile_expr(index, ctx, code)?;
        if idx_ty.is_i64() {
            code.push(OP_I32_WRAP_I64);
        }
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);
        Ok(())
    }

    fn compile_lvalue_member(
        &mut self,
        object: &Expr,
        member: &str,
        is_arrow: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let obj_ty = self.get_expr_type_raw(object, ctx);
        let sname = self.member_class_name(&obj_ty, is_arrow);
        let Some(fld) = self.sema.find_field_in_class(&sname, member) else {
            if let Some(sym) = self.sema.find_static_member_symbol(&sname, member) {
                if is_arrow {
                    self.emit_arrow_chain(object, ctx, code)?;
                } else {
                    self.compile_expr(object, ctx, code)?;
                }
                code.push(OP_DROP);
                return self.compile_lvalue_identifier(&sym.name, ctx, code);
            }
            return Err(self.internal_error("missing field layout"));
        };
        let offset = fld.offset as i32;
        let is_ref = fld.ty.is_reference();

        if is_arrow {
            self.emit_arrow_chain(object, ctx, code)?;
        } else {
            self.compile_lvalue_addr(object, ctx, code)?;
        }
        if let Some((owner, inner)) = self.virtual_field_owner(&sname, member) {
            self.emit_base_adjustment(&Type::Struct(owner), &Type::Struct(sname.clone()), code);
            code.push(OP_I32_CONST);
            write_i32(code, inner as i32);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, offset);
        }
        code.push(OP_I32_ADD);
        if is_ref {
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, 0);
        }
        Ok(())
    }

    fn compile_lvalue_value(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = self.get_expr_type_raw(expr, ctx);
        if ty.is_reference() {
            if matches!(expr, Expr::Call { .. }) {
                // A call returning a reference yields the referenced object's
                // address; keep it untouched for an lvalue use.
                self.compile_call(expr, ctx, code)
            } else {
                self.compile_expr(expr, ctx, code)
            }
        } else if matches!(ty.strip_const(), Type::Struct(_)) {
            self.compile_expr(expr, ctx, code)
        } else {
            self.compile_lvalue_temporary(expr, ctx, code)
        }
    }

    fn compile_lvalue_temporary(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = self.get_expr_type(expr, ctx);
        self.compile_converted_lvalue_temporary(expr, (&ty, &ty), ctx, code)
    }

    pub(in crate::codegen) fn compile_converted_lvalue_temporary(
        &mut self,
        expr: &Expr,
        (from, ty): (&Type, &Type),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // A struct prvalue already materializes as a pointer to its object;
        // for a same-class binding that pointer is the result. Storing it
        // into a frame slot would publish the pointer bytes as the object.
        if let (Type::Struct(a), Type::Struct(b)) = (
            from.strip_reference().strip_const(),
            ty.strip_reference().strip_const(),
        ) && crate::name::QualifiedName::new(a).matches(crate::name::QualifiedName::new(b))
        {
            return self.compile_expr(expr, ctx, code);
        }
        let size = u32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("temporary is too large"))?;
        let align = u32::try_from(ty.align_of(&self.sema.struct_aligns))
            .unwrap_or(4)
            .max(4);
        let offset = ctx.alloc_frame(size, align)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        self.compile_expr(expr, ctx, code)?;
        self.emit_conversion(from, ty, code);
        self.emit_store(ty, offset, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_CONST);
        write_i32(code, offset as i32);
        code.push(OP_I32_ADD);
        Ok(())
    }
}
