use crate::codegen::*;

fn is_literal_expr(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::IntLiteral(..)
            | Expr::FloatLiteral(..)
            | Expr::BoolLiteral(..)
            | Expr::CharLiteral(..)
            | Expr::StringLiteral(..)
            | Expr::FuncName { .. }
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
            | Expr::Noexcept(..)
    )
}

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
        if is_literal_expr(expr) {
            return self.compile_literal(expr, ctx, code);
        }
        match expr {
            Expr::Throw(inner, _) => {
                self.compile_throw_stmt(&inner.as_deref().cloned(), ctx, code)?
            }
            Expr::TypeidExpr(operand) => self.compile_typeid_expr(operand, ctx, code)?,
            Expr::TypeidType(ty) => {
                let rec = self.rtti_static_record(ty);
                code.push(OP_I32_CONST);
                write_i32(code, rec as i32);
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
            Expr::TypedInitList { ty, elements, .. } if self.sema.is_initializer_list_type(ty) => {
                self.compile_initializer_list_value(ty, elements, ctx, code)?
            }
            Expr::TypedInitList { ty, elements, .. } => {
                self.compile_typed_init_list(ty, elements, ctx, code)?
            }
            Expr::InitializerList { elements, .. } if elements.is_empty() => {
                code.extend([OP_I32_CONST, 0]);
            }
            Expr::InitializerList { elements, .. } if elements.len() == 1 => {
                self.compile_expr(&elements[0], ctx, code)?
            }
            Expr::InitializerList { .. } => {}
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

    /// Allocates (once) an RTTI record for a non-class type_id type and
    /// returns its address. Ids continue after the class ids.
    pub(in crate::codegen) fn rtti_intern_type_record(&mut self, key: &str) -> u32 {
        if let Some(addr) = self.rtti_extra_records.get(key).copied() {
            return addr;
        }
        let id = self.rtti_next_id;
        self.rtti_next_id += 1;
        let name_addr = self.next_data_offset;
        let mut name_bytes = key.as_bytes().to_vec();
        name_bytes.push(0);
        self.next_data_offset += name_bytes.len() as u32;
        self.module.data.push((name_addr, name_bytes));
        self.next_data_offset = (self.next_data_offset + 3) & !3;
        let rec_addr = self.next_data_offset;
        let mut rec: Vec<u8> = Vec::new();
        rec.extend_from_slice(&(name_addr as i32).to_le_bytes());
        rec.extend_from_slice(&id.to_le_bytes());
        rec.extend_from_slice(&0i32.to_le_bytes());
        self.next_data_offset += rec.len() as u32;
        self.module.data.push((rec_addr, rec));
        self.rtti_extra_records.insert(key.to_string(), rec_addr);
        rec_addr
    }

    fn rtti_static_record(&mut self, ty: &Type) -> u32 {
        match ty.strip_reference().strip_const() {
            Type::Struct(s) => {
                if let Some(addr) = self.rtti_record_addrs.get(s).copied() {
                    return addr;
                }
                // Class not in struct_order (never completed as a layout):
                // fall back to an interned record keyed by the class name,
                // which still compares equal only to itself.
                self.rtti_intern_type_record(s)
            }
            other => {
                let key = other.to_c_type();
                self.rtti_intern_type_record(&key)
            }
        }
    }

    fn compile_typeid_expr(
        &mut self,
        operand: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let operand_ty = self.get_expr_type(operand, ctx);
        let clean = operand_ty.strip_reference().strip_const();
        // Dynamic type only for a glvalue of polymorphic class type
        // ([expr.typeid]): glvalue-ness and polymorphism are static facts.
        let dynamic_class = match clean {
            Type::Struct(s) if self.is_expr_lvalue(operand, ctx) => self
                .sema
                .struct_layouts
                .get(s)
                .filter(|l| l.has_vtable)
                .and_then(|l| {
                    let first = l.vtables.first()?;
                    let virtual_owner =
                        self.virtual_owner_offset(l, &first.owner, first.vptr_offset);
                    Some((s.clone(), first.vptr_offset as u32, virtual_owner))
                }),
            _ => None,
        };
        if let Some((cls, vptr_off, virtual_owner)) = dynamic_class {
            self.compile_lvalue_addr(operand, ctx, code)?;
            let call_off = if let Some((owner, inner)) = virtual_owner {
                code.push(OP_LOCAL_TEE);
                write_u32(code, ctx.scratch2);
                code.extend([OP_I32_EQZ, OP_IF, 0x40]);
                self.emit_allocation_exception("std::bad_typeid", ctx, code)?;
                code.extend([OP_UNREACHABLE, OP_END, OP_LOCAL_GET]);
                write_u32(code, ctx.scratch2);
                self.emit_base_adjustment(&Type::Struct(owner), &Type::Struct(cls), code);
                inner
            } else {
                vptr_off
            };
            code.push(OP_I32_CONST);
            write_i32(code, call_off as i32);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["__cppbolt_typeid_of"]);
            code.push(OP_LOCAL_TEE);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_EQZ);
            code.push(OP_IF);
            code.push(0x40);
            self.emit_allocation_exception("std::bad_typeid", ctx, code)?;
            code.push(OP_UNREACHABLE);
            code.push(OP_END);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            return Ok(());
        }
        let rec = self.rtti_static_record(&operand_ty);
        code.push(OP_I32_CONST);
        write_i32(code, rec as i32);
        Ok(())
    }

    fn emit_dynamic_cast_vptr_off(
        &self,
        src_class: &str,
        scratch2: u32,
        code: &mut Vec<u8>,
    ) {
        let (vptr_off, virtual_owner) = self
            .sema
            .struct_layouts
            .get(src_class)
            .and_then(|l| {
                let first = l.vtables.first()?;
                let virtual_owner = self.virtual_owner_offset(l, &first.owner, first.vptr_offset);
                Some((first.vptr_offset as i32, virtual_owner))
            })
            .unwrap_or((0, None));
        let Some((owner, inner)) = virtual_owner else {
            code.push(OP_I32_CONST);
            write_i32(code, vptr_off);
            return;
        };
        // Keep the original `src` in scratch2 and compute `vb_cell - src` when `src != 0`.
        code.push(OP_LOCAL_TEE);
        write_u32(code, scratch2);
        code.push(OP_LOCAL_GET);
        write_u32(code, scratch2);
        code.extend([OP_I32_EQZ, OP_IF, TYPE_I32, OP_I32_CONST, 0, OP_ELSE]);
        code.push(OP_LOCAL_GET);
        write_u32(code, scratch2);
        self.emit_base_adjustment(
            &Type::Struct(owner),
            &Type::Struct(src_class.to_string()),
            code,
        );
        code.push(OP_I32_CONST);
        write_i32(code, inner as i32);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_GET);
        write_u32(code, scratch2);
        code.push(OP_I32_SUB);
        code.push(OP_END);
    }

    fn compile_dynamic_cast(
        &mut self,
        target_type: &Type,
        expr: &Expr,
        src_ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Resolve the dynamic type through the RTTI side table and
        // adjust by the recorded complete-object offsets. The
        // reference form throws std::bad_cast on failure.
        let src_class = match src_ty.strip_reference().strip_const() {
            Type::Pointer(inner) => match inner.strip_const() {
                Type::Struct(s) => s.clone(),
                _ => String::new(),
            },
            Type::Struct(s) => s.clone(),
            _ => String::new(),
        };
        let src_id = self.rtti_type_ids.get(&src_class).copied().unwrap_or(-1);
        let tgt_id = match target_type.strip_reference().strip_const() {
            Type::Pointer(inner) => match inner.strip_const() {
                Type::Struct(s) => self.rtti_type_ids.get(s).copied(),
                Type::Void => Some(-1),
                _ => None,
            },
            Type::Struct(s) => self.rtti_type_ids.get(s).copied(),
            _ => None,
        };
        let scratch2 = ctx.scratch2;
        let emit_call = |this: &Self, code: &mut Vec<u8>, tgt_id: i32, helper_idx: u32| {
            this.emit_dynamic_cast_vptr_off(&src_class, scratch2, code);
            code.push(OP_I32_CONST);
            write_i32(code, src_id);
            code.push(OP_I32_CONST);
            write_i32(code, tgt_id);
            code.push(OP_CALL);
            write_u32(code, helper_idx);
        };
        let helper_idx = self.func_indices["__cppbolt_dynamic_cast"];
        if target_type.is_reference() {
            self.compile_lvalue_addr(expr, ctx, code)?;
            let Some(tgt_id) = tgt_id else {
                // Target class has no RTTI record, so the cast always fails.
                code.push(OP_DROP);
                self.emit_allocation_exception("std::bad_cast", ctx, code)?;
                code.push(OP_UNREACHABLE);
                return Ok(());
            };
            emit_call(self, code, tgt_id, helper_idx);
            code.push(OP_LOCAL_TEE);
            write_u32(code, ctx.scratch1);
            code.extend([OP_I32_EQZ, OP_IF, 0x40]);
            self.emit_allocation_exception("std::bad_cast", ctx, code)?;
            code.extend([OP_UNREACHABLE, OP_END, OP_LOCAL_GET]);
            write_u32(code, ctx.scratch1);
            return Ok(());
        }
        self.compile_expr(expr, ctx, code)?;
        let Some(tgt_id) = tgt_id else {
            code.extend([OP_DROP, OP_I32_CONST, 0]);
            return Ok(());
        };
        emit_call(self, code, tgt_id, helper_idx);
        Ok(())
    }

    pub(in crate::codegen) fn compile_cast(
        &mut self,
        kind: CastKind,
        target_type: &Type,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let src_ty = self.get_expr_type(expr, ctx);
        if kind == CastKind::Dynamic {
            return self.compile_dynamic_cast(target_type, expr, &src_ty, ctx, code);
        }
        if target_type.is_reference() {
            if target_type
                .deref_type()
                .is_some_and(|d| matches!(d.strip_const(), Type::Array(_, _)))
                && expr.is_string_literal()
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
            self.compile_struct_value_call(sname, elements, true, ctx, code)?;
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
        let emit_i32 = |code: &mut Vec<u8>, v: i32| {
            code.push(OP_I32_CONST);
            write_i32(code, v);
        };
        match expr {
            Expr::IntLiteral(_, Type::Void) => {}
            Expr::IntLiteral(val, ty)
                if ty.to_wasm_type() == Some(crate::ast::types::WasmType::I64) =>
            {
                code.push(OP_I64_CONST);
                write_i64(code, *val as i64);
            }
            Expr::IntLiteral(val, _) => emit_i32(code, *val as i32),
            Expr::FloatLiteral(val, Type::Double | Type::LongDouble) => {
                code.push(OP_F64_CONST);
                code.extend_from_slice(&val.to_le_bytes());
            }
            Expr::FloatLiteral(val, _) => {
                code.push(OP_F32_CONST);
                code.extend_from_slice(&(*val as f32).to_le_bytes());
            }
            Expr::BoolLiteral(val) => emit_i32(code, i32::from(*val)),
            Expr::CharLiteral(v)
            | Expr::WideCharLiteral(v)
            | Expr::U16CharLiteral(v)
            | Expr::U32CharLiteral(v) => emit_i32(code, *v as i32),
            Expr::StringLiteral(s) => {
                emit_i32(code, self.string_table.get(s).copied().unwrap_or(0) as i32)
            }
            Expr::FuncName { owner, .. } => emit_i32(
                code,
                self.func_name_table
                    .get(owner)
                    .map(|(_, offset)| *offset)
                    .unwrap_or(0) as i32,
            ),
            Expr::WideStringLiteral(s) | Expr::U32StringLiteral(s) => {
                emit_i32(
                    code,
                    self.wide_string_table
                        .get(&(4, s.clone()))
                        .copied()
                        .unwrap_or(0) as i32,
                );
            }
            Expr::U16StringLiteral(s) => {
                emit_i32(
                    code,
                    self.wide_string_table
                        .get(&(2, s.clone()))
                        .copied()
                        .unwrap_or(0) as i32,
                );
            }
            Expr::This => code.extend([OP_LOCAL_GET, 0]),
            Expr::SizeofType(inner) => {
                emit_i32(code, inner.size_of(&self.sema.struct_sizes) as i32)
            }
            Expr::AlignofType(inner) => {
                emit_i32(code, inner.align_of(&self.sema.struct_aligns) as i32)
            }
            Expr::IsEmptyType(inner) => emit_i32(
                code,
                i32::from(self.sema.is_empty_type(inner, (0, 0)).unwrap_or(false)),
            ),
            Expr::SizeofExpr(inner) => {
                let ty = self.get_expr_type(inner, ctx);
                emit_i32(code, ty.size_of(&self.sema.struct_sizes) as i32);
            }
            Expr::Noexcept(inner, _) => {
                let throws = self
                    .sema
                    .is_potentially_throwing_with_types(inner, Some(&ctx.var_types));
                emit_i32(code, i32::from(!throws));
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
