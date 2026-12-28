use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_expr(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let _guard = self
            .depth
            .expressions()
            .enter(self.sema.current_line, self.sema.current_col)?;
        match expr {
            Expr::IntLiteral(..)
            | Expr::FloatLiteral(..)
            | Expr::BoolLiteral(..)
            | Expr::CharLiteral(..)
            | Expr::StringLiteral(..)
            | Expr::WideCharLiteral(..)
            | Expr::U16CharLiteral(..)
            | Expr::U32CharLiteral(..)
            | Expr::WideStringLiteral(..)
            | Expr::U16StringLiteral(..)
            | Expr::U32StringLiteral(..)
            | Expr::This
            | Expr::SizeofType(..)
            | Expr::AlignofType(..)
            | Expr::IsEmptyType(..)
            | Expr::SizeofExpr(..)
            | Expr::Noexcept(..) => self.compile_literal(expr, ctx, code)?,
            Expr::Throw(inner, _) => {
                let expr_ref = inner.as_deref().cloned();
                self.compile_throw_stmt(&expr_ref, ctx, code)?;
            }
            Expr::Identifier { .. } => self.compile_identifier(expr, ctx, code)?,
            Expr::Binary {
                op: BinaryOp::LogicalAnd,
                ..
            } => self.compile_logical_and(expr, ctx, code)?,
            Expr::Binary {
                op: BinaryOp::LogicalOr,
                ..
            } => self.compile_logical_or(expr, ctx, code)?,
            Expr::Binary {
                op: BinaryOp::DotStar | BinaryOp::ArrowStar,
                ..
            }
            | Expr::ArraySubscript { .. }
            | Expr::MemberAccess { .. } => self.compile_expr_lvalue_load(expr, ctx, code)?,
            Expr::Binary { .. } => self.compile_binary(expr, ctx, code)?,
            Expr::Unary { .. } => self.compile_unary(expr, ctx, code)?,
            Expr::Assign { .. } => {
                self.compile_assign(expr, ctx, code)?;
                self.load_if_scalar_reference(expr, ctx, code);
            }
            Expr::CompoundAssign { .. } => self.compile_compound_assign(expr, ctx, code)?,
            Expr::New { .. } => self.compile_new(expr, ctx, code)?,
            Expr::Delete { .. } => self.compile_delete(expr, ctx, code)?,
            Expr::Call { .. } => self.compile_expr_call(expr, ctx, code)?,
            Expr::Ternary { .. } => self.compile_ternary(expr, ctx, code)?,
            Expr::Cast {
                kind,
                target_type,
                expr,
            } => self.compile_cast(*kind, target_type, expr, ctx, code)?,
            Expr::TypedInitList { ty, elements, .. } => {
                if self.sema.is_initializer_list_type(ty) {
                    self.compile_initializer_list_value(ty, elements, ctx, code)?;
                } else {
                    self.compile_typed_init_list(ty, elements, ctx, code)?;
                }
            }
            Expr::InitializerList { elements, .. } => {
                if elements.is_empty() {
                    code.push(OP_I32_CONST);
                    write_i32(code, 0);
                } else if elements.len() == 1 {
                    self.compile_expr(&elements[0], ctx, code)?;
                }
            }
            _ => {
                return Err(CompileError::new(
                    format!("unsupported or unlowered expression in codegen: {expr:?}"),
                    expr.pos().line,
                    expr.pos().col,
                ));
            }
        }
        Ok(())
    }

    fn compile_expr_lvalue_load(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = self.get_expr_type(expr, ctx);
        self.compile_lvalue_addr(expr, ctx, code)?;
        if self.subscript_returns_value(expr, ctx) {
            return Ok(());
        }
        if !matches!(ty.strip_const(), Type::Struct(_) | Type::Array(_, _)) {
            self.emit_load(&ty, 0, code);
        }
        Ok(())
    }

    /// A user `operator[]` returning by value leaves the result on the stack;
    /// the lvalue path for a built-in subscript must not load through it.
    fn subscript_returns_value(&self, expr: &Expr, ctx: &FunctionContext) -> bool {
        let Expr::ArraySubscript { array, index, .. } = expr else {
            return false;
        };
        let arr_ty = self.get_expr_type(array, ctx);
        let Type::Struct(sname) = arr_ty.strip_const() else {
            return false;
        };
        let idx_ty = self.get_expr_type(index, ctx);
        let receiver_const = crate::sema::receiver_is_const_type(&arr_ty);
        self.find_method_for_receiver_category(
            sname,
            "operator[]",
            &[idx_ty],
            Some(std::slice::from_ref(index)),
            (receiver_const, self.is_expr_lvalue(array, ctx)),
        )
        .is_some_and(|(_, sig)| !sig.return_type.is_reference())
    }

    fn compile_expr_call(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.compile_call(expr, ctx, code)?;
        self.load_if_scalar_reference(expr, ctx, code);
        Ok(())
    }

    fn load_if_scalar_reference(&self, expr: &Expr, ctx: &FunctionContext, code: &mut Vec<u8>) {
        let ty = self.get_expr_type_raw(expr, ctx);
        let value_ty = ty.strip_const().strip_reference();
        if ty.is_reference() && !matches!(value_ty, Type::Struct(_) | Type::Array(_, _)) {
            self.emit_load(value_ty, 0, code);
        }
    }

    fn compile_cast(
        &mut self,
        kind: CastKind,
        target_type: &Type,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let src_ty = self.get_expr_type(expr, ctx);
        if kind == CastKind::Dynamic {
            // Pointer form (reference form is rejected in sema for now):
            // resolve the dynamic type through the RTTI side table and
            // adjust by the recorded complete-object offsets.
            let src_class = match src_ty.strip_const() {
                Type::Pointer(inner) => match inner.strip_const() {
                    Type::Struct(s) => s.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            let vptr_off = self
                .sema
                .struct_layouts
                .get(&src_class)
                .and_then(|l| l.vtables.first())
                .map(|t| t.vptr_offset)
                .unwrap_or(0);
            let src_id = self.rtti_type_ids.get(&src_class).copied().unwrap_or(-1);
            let tgt_id = match target_type.strip_const() {
                Type::Pointer(inner) => match inner.strip_const() {
                    Type::Struct(s) => self.rtti_type_ids.get(s).copied().unwrap_or(-1),
                    Type::Void => -1,
                    _ => -1,
                },
                _ => -1,
            };
            self.compile_expr(expr, ctx, code)?;
            code.push(OP_I32_CONST);
            write_i32(code, vptr_off as i32);
            code.push(OP_I32_CONST);
            write_i32(code, src_id);
            code.push(OP_I32_CONST);
            write_i32(code, tgt_id);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["__cppbolt_dynamic_cast"]);
            return Ok(());
        }
        if target_type.is_reference() {
            if target_type
                .deref_type()
                .is_some_and(|d| matches!(d.strip_const(), Type::Array(_, _)))
                && matches!(
                    expr,
                    Expr::StringLiteral { .. }
                        | Expr::WideStringLiteral { .. }
                        | Expr::U16StringLiteral { .. }
                        | Expr::U32StringLiteral { .. }
                )
            {
                self.compile_expr(expr, ctx, code)?;
            } else {
                self.compile_lvalue_addr(expr, ctx, code)?;
            }
            if let (Some(clean_target), Some(clean_src)) = (
                target_type.deref_type(),
                src_ty.deref_type().or(Some(&src_ty)),
            ) {
                self.emit_base_adjustment(clean_target, clean_src, code);
            }
            // A reference to a class or array object is represented by its
            // address; const on the referent is not part of the value category.
            let value_ty = target_type.clean_type();
            if !matches!(value_ty, Type::Struct(_) | Type::Array(_, _)) {
                self.emit_load(value_ty, 0, code);
            }
            return Ok(());
        }

        self.compile_expr(expr, ctx, code)?;
        if target_type == &Type::Void {
            if src_ty != Type::Void {
                code.push(OP_DROP);
            }
            return Ok(());
        }

        if kind == CastKind::Const {
            return Ok(());
        }

        if kind == CastKind::Reinterpret {
            self.emit_reinterpret_conversion(&src_ty, target_type, code);
            return Ok(());
        }

        self.emit_conversion(&src_ty, target_type, code);
        Ok(())
    }

    pub(in crate::codegen) fn compile_typed_init_list(
        &mut self,
        ty: &Type,
        elements: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let clean = ty.strip_const().strip_reference();
        if let Type::Struct(sname) = clean {
            self.compile_struct_value_call(sname, elements, ctx, code)?;
            return Ok(());
        }
        if elements.is_empty() {
            self.emit_zero_value(clean, code);
        } else if elements.len() == 1 {
            let elem_ty = self.get_expr_type(&elements[0], ctx);
            self.compile_expr(&elements[0], ctx, code)?;
            self.emit_conversion(&elem_ty, clean, code);
        }
        Ok(())
    }

    /// Emits literals, `this`, and the two `sizeof` forms.
    pub(in crate::codegen) fn compile_literal(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        match expr {
            Expr::IntLiteral(val, ty) => {
                if *ty == Type::Void {
                    // Empty void expression (e.g. empty fold over comma)
                } else if ty.to_wasm_type() == Some(crate::ast::types::WasmType::I64) {
                    code.push(OP_I64_CONST);
                    write_i64(code, *val as i64);
                } else {
                    code.push(OP_I32_CONST);
                    write_i32(code, *val as i32);
                }
            }
            Expr::FloatLiteral(val, ty) => {
                if matches!(ty, Type::Double | Type::LongDouble) {
                    code.push(OP_F64_CONST);
                    code.extend_from_slice(&val.to_le_bytes());
                } else {
                    code.push(OP_F32_CONST);
                    code.extend_from_slice(&(*val as f32).to_le_bytes());
                }
            }
            Expr::BoolLiteral(val) => {
                code.push(OP_I32_CONST);
                write_i32(code, if *val { 1 } else { 0 });
            }
            Expr::CharLiteral(val)
            | Expr::WideCharLiteral(val)
            | Expr::U16CharLiteral(val)
            | Expr::U32CharLiteral(val) => {
                code.push(OP_I32_CONST);
                write_i32(code, *val as i32);
            }
            Expr::StringLiteral(s) => {
                let offset = self.string_table.get(s).cloned().unwrap_or(0);
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
            }
            Expr::WideStringLiteral(s) | Expr::U32StringLiteral(s) => {
                let offset = self
                    .wide_string_table
                    .get(&(4, s.clone()))
                    .cloned()
                    .unwrap_or(0);
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
            }
            Expr::U16StringLiteral(s) => {
                let offset = self
                    .wide_string_table
                    .get(&(2, s.clone()))
                    .cloned()
                    .unwrap_or(0);
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
            }
            Expr::This => {
                code.push(OP_LOCAL_GET);
                write_u32(code, 0); // param 0 = this
            }
            Expr::SizeofType(inner) => {
                let size = inner.size_of(&self.sema.struct_sizes) as i32;
                code.push(OP_I32_CONST);
                write_i32(code, size);
            }
            Expr::AlignofType(inner) => {
                let align = inner.align_of(&self.sema.struct_aligns) as i32;
                code.push(OP_I32_CONST);
                write_i32(code, align);
            }
            Expr::IsEmptyType(inner) => {
                let is_empty = self.sema.is_empty_type(inner, (0, 0)).unwrap_or(false);
                code.push(OP_I32_CONST);
                write_i32(code, i32::from(is_empty));
            }
            Expr::SizeofExpr(inner) => {
                let ty = self.get_expr_type(inner, ctx);
                let size = ty.size_of(&self.sema.struct_sizes) as i32;
                code.push(OP_I32_CONST);
                write_i32(code, size);
            }
            Expr::Noexcept(inner, _) => {
                let throws = self
                    .sema
                    .is_potentially_throwing_with_types(inner, Some(&ctx.var_types));
                let val = if throws { 0 } else { 1 };
                code.push(OP_I32_CONST);
                write_i32(code, val);
            }
            _ => {}
        }
        Ok(())
    }

    /// Emits a conditional expression with a unified result type.
    fn compile_ternary(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        let result_ty = self.get_expr_type(expr, ctx);
        let wty = if result_ty == Type::Void {
            0x40
        } else {
            result_ty
                .to_wasm_type()
                .map(|w| match w {
                    WasmType::I32 => TYPE_I32,
                    WasmType::I64 => TYPE_I64,
                    WasmType::F32 => TYPE_F32,
                    WasmType::F64 => TYPE_F64,
                })
                .unwrap_or(TYPE_I32)
        };

        self.compile_cond(cond, ctx, code)?;
        code.push(OP_IF);
        code.push(wty);
        self.compile_converted_value(then_expr, &result_ty, ctx, code)?;
        code.push(OP_ELSE);
        self.compile_converted_value(else_expr, &result_ty, ctx, code)?;
        code.push(OP_END);
        Ok(())
    }
}
