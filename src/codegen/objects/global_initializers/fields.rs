use super::*;

impl<'a> Codegen<'a> {
    /// Emits the field-wise initialization of one object and reports whether
    /// any code was emitted.
    pub(super) fn compile_global_field_init(
        &mut self,
        global: &GlobalInit<'_>,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let list = match global.init.as_ref() {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => elements,
            _ => return Ok(false),
        };
        let Some(layout) = self.sema.struct_layouts.get(sname).cloned() else {
            return Ok(false);
        };
        let mut field_idx = 0;
        let mut cursor = InitCursor { list, idx: 0 };
        for (base_name, base_off) in &layout.base_offsets {
            if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                && matches!(
                    cursor.peek(),
                    Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
                )
            {
                let base_ty = Type::Struct(base_name.clone());
                let base_global_offset = global.offset + *base_off as u32;
                self.compile_global_field_elided(
                    &base_ty,
                    &mut cursor,
                    base_global_offset,
                    ctx,
                    code,
                )?;
                field_idx += base_layout.fields.len();
            }
        }
        while field_idx < layout.fields.len() {
            let fld = &layout.fields[field_idx];
            let field_offset = global.offset + fld.offset as u32;
            if !cursor.is_empty() {
                self.compile_global_field_elided(&fld.ty, &mut cursor, field_offset, ctx, code)?;
            } else if let Some(default_init) = &fld.default_init {
                self.compile_global_field_scalar(&fld.ty, default_init, field_offset, ctx, code)?;
            } else {
                let mut constructed = false;
                if let Type::Struct(member_class) = fld.ty.strip_const() {
                    constructed =
                        self.emit_default_ctor_call(member_class, field_offset, ctx, code)?;
                }
                if !constructed {
                    code.push(OP_I32_CONST);
                    write_i32(code, field_offset as i32);
                    self.emit_zero_value(&fld.ty, code);
                    self.emit_store(&fld.ty, 0, code);
                }
            }
            field_idx += 1;
        }
        Ok(true)
    }

    pub(super) fn compile_global_field_scalar(
        &mut self,
        target_ty: &Type,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut cur = init;
        while let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
            cur
        {
            if let Some(first) = elements.first() {
                cur = first;
            } else {
                code.push(OP_I32_CONST);
                write_i32(code, offset as i32);
                self.emit_zero_value(target_ty, code);
                self.emit_store(target_ty, 0, code);
                return Ok(());
            }
        }
        if let Type::Struct(sname) = target_ty.strip_const()
            && self.emit_global_ctor(offset, sname, std::slice::from_ref(cur), ctx, code)?
        {
            return Ok(());
        }
        let item_ty = self.get_expr_type(cur, ctx);
        code.push(OP_I32_CONST);
        write_i32(code, offset as i32);
        self.compile_expr(cur, ctx, code)?;
        self.emit_conversion(&item_ty, target_ty, code);
        self.emit_store(target_ty, 0, code);
        Ok(())
    }

    fn compile_global_field_braced(
        &mut self,
        target_ty: &Type,
        elements: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut sub = InitCursor {
            list: elements,
            idx: 0,
        };
        if let Type::Array(elem_ty, len) = target_ty.strip_const() {
            let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            for i in 0..*len {
                let elem_offset = offset + (i as u32) * elem_size;
                self.compile_global_field_elided(elem_ty, &mut sub, elem_offset, ctx, code)?;
            }
        } else if let Type::Struct(sname) = target_ty.strip_const()
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            let mut f_idx = 0;
            for (base_name, base_off) in &layout.base_offsets {
                if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                    && matches!(
                        sub.peek(),
                        Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
                    )
                {
                    let base_ty = Type::Struct(base_name.clone());
                    let base_offset = offset + *base_off as u32;
                    self.compile_global_field_elided(&base_ty, &mut sub, base_offset, ctx, code)?;
                    f_idx += base_layout.fields.len();
                }
            }
            while f_idx < layout.fields.len() {
                let fld = &layout.fields[f_idx];
                let fld_offset = offset + fld.offset as u32;
                self.compile_global_field_elided(&fld.ty, &mut sub, fld_offset, ctx, code)?;
                f_idx += 1;
            }
        }
        Ok(())
    }

    pub(super) fn compile_global_field_elided(
        &mut self,
        target_ty: &Type,
        cursor: &mut InitCursor<'_>,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if cursor.is_empty() {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            self.emit_zero_value(target_ty, code);
            self.emit_store(target_ty, 0, code);
            return Ok(());
        }
        if target_ty.is_reference() {
            let referent = target_ty
                .deref_type()
                .cloned()
                .unwrap_or_else(|| target_ty.clone());
            let item = cursor.next().cloned();
            if let Some(item) = item {
                return self.compile_static_reference_binding(offset, &referent, &item, ctx, code);
            }
        }
        let next = cursor.peek();
        let braced = match next {
            Some(Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }) => {
                Some(elements)
            }
            _ => None,
        };
        if let Type::Array(elem_ty, len) = target_ty.strip_const()
            && (braced.is_none()
                || next.is_some_and(|item| self.sema.is_subaggregate_element_init(elem_ty, item)))
        {
            let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            for i in 0..*len {
                let elem_offset = offset + (i as u32) * elem_size;
                self.compile_global_field_elided(elem_ty, cursor, elem_offset, ctx, code)?;
            }
            return Ok(());
        }
        if let Some(elements) = braced {
            if !matches!(target_ty.strip_const(), Type::Array(..) | Type::Struct(..))
                && let Some(item) = cursor.next()
            {
                return self.compile_global_field_scalar(target_ty, item, offset, ctx, code);
            }
            let res = self.compile_global_field_braced(target_ty, elements, offset, ctx, code);
            cursor.next();
            return res;
        }
        if let Type::Struct(sname) = target_ty.strip_const()
            && self.sema.is_cxx17_aggregate(sname)
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            for fld in &layout.fields {
                let fld_offset = offset + fld.offset as u32;
                self.compile_global_field_elided(&fld.ty, cursor, fld_offset, ctx, code)?;
            }
            return Ok(());
        }
        if let Some(item) = cursor.next() {
            self.compile_global_field_scalar(target_ty, item, offset, ctx, code)?;
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            self.emit_zero_value(target_ty, code);
            self.emit_store(target_ty, 0, code);
        }
        Ok(())
    }
}
