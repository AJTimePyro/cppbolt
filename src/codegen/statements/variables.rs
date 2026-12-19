use super::local_initializers::InitCursor;
use crate::codegen::objects::GlobalInit;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_var_decl(
        &mut self,
        stmt: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let StmtKind::VarDecl {
            name,
            ty,
            init,
            is_static,
            ..
        } = &stmt.kind
        else {
            return Err(self.internal_error("unexpected statement kind"));
        };

        if *is_static {
            self.compile_static_local(name, ty, stmt, ctx, code)?;
            return Ok(());
        }
        let (size, align) = self.local_size_and_align(ty, stmt)?;
        let offset = ctx.alloc_frame(size, align)?;
        ctx.bind_local(name.clone(), offset, ty.clone());

        if ty.is_reference() {
            if let Some(init_expr) = init {
                let temp_count_before = ctx.temp_objects.len();
                self.compile_reference_local(init_expr, ty, offset, ctx, code)?;
                if ctx.temp_objects.len() > temp_count_before {
                    let new_temps = ctx
                        .temp_objects
                        .drain(temp_count_before..)
                        .collect::<Vec<_>>();
                    if let Some(scope) = ctx.scope_objects.last_mut() {
                        for (_sname, temp_slot, _, clean_idx) in new_temps {
                            scope.push((
                                format!("{name}$ref_temp"),
                                ty.clone(),
                                temp_slot,
                                clean_idx,
                            ));
                        }
                    }
                }
            }
        } else if let Type::Struct(sname) = ty.strip_const() {
            let clean_idx = if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
                Some(ctx.register_cleanup(dtor_idx, offset, false)?)
            } else {
                None
            };
            let Some(scope) = ctx.scope_objects.last_mut() else {
                return Err(self.internal_error("missing object scope"));
            };
            scope.push((name.to_string(), ty.clone(), offset, clean_idx));
            self.emit_struct_local_init(sname, ty, (init.as_ref(), offset, clean_idx), ctx, code)?;
        } else if let Type::Array(elem_ty, count) = ty.strip_const() {
            self.compile_array_local(
                ArrayLocal {
                    elem_ty,
                    count: *count,
                    offset,
                    name,
                    init,
                    stmt,
                },
                ctx,
                code,
            )?;
        } else if let Some(init_expr) = init {
            self.compile_scalar_local(init_expr, ty, offset, ctx, code)?;
        }
        self.emit_clean_temporaries(ctx, code);

        Ok(())
    }

    fn local_size_and_align(&self, ty: &Type, stmt: &Stmt) -> Result<(u32, u32), CompileError> {
        let size = u32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| crate::internal_error!(stmt.line, stmt.col, "local is too large"))?;
        let align = u32::try_from(ty.align_of(&self.sema.struct_aligns))
            .unwrap_or(4)
            .max(4);
        Ok((size, align))
    }

    fn emit_struct_local_init(
        &mut self,
        sname: &str,
        ty: &Type,
        init_offset: (Option<&Expr>, u32, Option<usize>),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (init, offset, clean_idx) = init_offset;
        self.emit_vtable_install(sname, offset, ctx, code);
        if let Some(init_expr) = init {
            self.compile_aggregate_local(ty, init_expr, offset, ctx, code)?;
        } else {
            self.emit_default_ctor_call(sname, offset, ctx, code)?;
        }
        if let Some(idx) = clean_idx {
            self.emit_mark_cleanup_active(idx, ctx, code);
        }
        Ok(())
    }

    fn compile_static_local(
        &mut self,
        name: &str,
        ty: &Type,
        stmt: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let scope =
            crate::name::static_local_scope(ctx.current_class.as_deref(), &ctx.current_func_name);
        let gname = crate::name::static_local_name(&scope, stmt.line, stmt.col, name);
        let Some(&goff) = self.global_offsets.get(&gname) else {
            ctx.bind_type(name.to_string(), ty.clone());
            return Ok(());
        };
        ctx.bind_static(name.to_string(), goff, ty.clone());
        // The lowered body spells the storage under its mangled name; bind
        // the type there too so reference statics dereference on use.
        ctx.bind_static(gname.clone(), goff, ty.clone());

        let StmtKind::VarDecl { init, .. } = &stmt.kind else {
            return Ok(());
        };
        let needs_init = init.is_some()
            || matches!(ty.strip_const(), Type::Struct(_) | Type::Array(_, _))
            || ty.is_reference();
        if !needs_init {
            return Ok(());
        }
        let Some(guard_off) = self.static_local_guards.get(&gname).copied() else {
            return Ok(());
        };

        code.push(OP_I32_CONST);
        write_i32(code, guard_off as i32);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I32_EQZ);
        code.push(OP_IF);
        code.push(0x40);

        let global = GlobalInit {
            ty,
            init,
            offset: goff,
        };
        self.compile_static_local_init(&global, ctx, code)?;
        self.emit_clean_temporaries(ctx, code);

        code.push(OP_I32_CONST);
        write_i32(code, guard_off as i32);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);

        code.push(OP_END);
        Ok(())
    }

    fn compile_static_local_init(
        &mut self,
        global: &GlobalInit<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = global.ty;
        if self.sema.is_initializer_list_type(ty) {
            return self.compile_global_initializer_list(global, ctx, code);
        }
        if let Type::Struct(sname) = ty.strip_const() {
            return self.compile_global_struct_init(global, sname, ctx, code);
        }
        if let Type::Array(elem_ty, count) = ty.strip_const() {
            self.compile_global_array_init(global, elem_ty, ctx, code)?;
            if let Type::Struct(sname) = elem_ty.strip_const() {
                let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
                for i in 0..*count {
                    self.emit_register_global_dtor(
                        sname,
                        global.offset + (i as u32) * elem_size,
                        code,
                    );
                }
            }
            return Ok(());
        }
        if ty.is_reference() {
            if let Some(init_expr) = global.init {
                if self.is_expr_lvalue(init_expr, ctx) || self.is_expr_xvalue(init_expr, ctx) {
                    self.compile_lvalue_addr(init_expr, ctx, code)?;
                    let src_ty = self.get_expr_type(init_expr, ctx);
                    if let (Some(target), Some(source)) =
                        (ty.deref_type(), src_ty.deref_type().or(Some(&src_ty)))
                    {
                        self.emit_base_adjustment(target, source, code);
                    }
                    code.push(OP_LOCAL_SET);
                    write_u32(code, ctx.scratch1);
                    code.push(OP_I32_CONST);
                    write_i32(code, global.offset as i32);
                    code.push(OP_LOCAL_GET);
                    write_u32(code, ctx.scratch1);
                    code.push(OP_I32_STORE);
                    write_u32(code, 2);
                    write_u32(code, 0);
                } else {
                    let referent = ty.deref_type().cloned().unwrap_or_else(|| ty.clone());
                    self.compile_static_reference_binding(
                        global.offset,
                        &referent,
                        init_expr,
                        ctx,
                        code,
                    )?;
                }
            }
            return Ok(());
        }
        if let Some(init_expr) = global.init {
            self.compile_global_scalar_init(global, init_expr, ctx, code)?;
        }
        Ok(())
    }

    fn compile_reference_local(
        &mut self,
        init_expr: &Expr,
        declared_ty: &Type,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.compile_lvalue_addr(init_expr, ctx, code)?;
        let src_ty = self.get_expr_type(init_expr, ctx);
        if let (Some(target), Some(source)) = (
            declared_ty.deref_type(),
            src_ty.deref_type().or(Some(&src_ty)),
        ) {
            self.emit_base_adjustment(target, source, code);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, offset);

        Ok(())
    }

    fn compile_array_local(
        &mut self,
        decl: ArrayLocal<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let elem_size =
            u32::try_from(decl.elem_ty.size_of(&self.sema.struct_sizes)).map_err(|_| {
                crate::internal_error!(decl.stmt.line, decl.stmt.col, "array is too large")
            })?;
        if let Some(Expr::StringLiteral(s)) = decl.init
            && matches!(
                decl.elem_ty.strip_const(),
                Type::Char | Type::SignedChar | Type::UnsignedChar
            )
        {
            let bytes = s.as_bytes();
            for i in 0..decl.count {
                let byte = bytes.get(i).copied().unwrap_or(0);
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_CONST);
                write_i32(code, (decl.offset as usize + i) as i32);
                code.push(OP_I32_ADD);
                code.push(OP_I32_CONST);
                write_i32(code, byte as i32);
                code.push(OP_I32_STORE8);
                write_u32(code, 0);
                write_u32(code, 0);
            }
            return Ok(());
        }
        let init_list = match decl.init {
            Some(Expr::InitializerList { elements, .. })
            | Some(Expr::TypedInitList { elements, .. }) => Some(elements.as_slice()),
            _ => None,
        };
        let cursor = init_list.map(|list| InitCursor { list, idx: 0 });
        if matches!(decl.elem_ty.strip_const(), Type::Struct(_)) {
            self.compile_array_local_struct(&decl, elem_size, cursor, ctx, code)
        } else {
            self.compile_array_local_scalar(&decl, elem_size, cursor, ctx, code)
        }
    }

    fn compile_array_local_scalar(
        &mut self,
        decl: &ArrayLocal<'_>,
        elem_size: u32,
        mut cursor: Option<InitCursor<'_>>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let total_bytes = (decl.count as u32).checked_mul(elem_size).ok_or_else(|| {
            crate::internal_error!(decl.stmt.line, decl.stmt.col, "array is too large")
        })?;
        let init_len = cursor.as_ref().map_or(0, |cursor| cursor.list.len());
        if init_len < decl.count && total_bytes > 0 {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            if decl.offset != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, decl.offset as i32);
                code.push(OP_I32_ADD);
            }
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_I32_CONST);
            write_i32(code, total_bytes as i32);
            code.push(0xFC);
            code.push(0x0B);
            code.push(0x00);
        }
        if let Some(cur) = cursor.as_mut() {
            for i in 0..init_len.min(decl.count) {
                let elem_offset = decl.offset + (i as u32) * elem_size;
                self.compile_aggregate_field_elided(decl.elem_ty, cur, elem_offset, ctx, code)?;
            }
        }
        Ok(())
    }

    fn compile_array_local_struct(
        &mut self,
        decl: &ArrayLocal<'_>,
        elem_size: u32,
        mut cursor: Option<InitCursor<'_>>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let sname = match decl.elem_ty.strip_const() {
            Type::Struct(s) => s.as_str(),
            _ => "",
        };
        let mut scope_entries = Vec::new();
        for i in 0..decl.count {
            let elem_offset = decl
                .offset
                .checked_add((i as u32).checked_mul(elem_size).ok_or_else(|| {
                    crate::internal_error!(decl.stmt.line, decl.stmt.col, "array is too large")
                })?)
                .ok_or_else(|| {
                    crate::internal_error!(decl.stmt.line, decl.stmt.col, "array is too large")
                })?;
            let clean_idx = if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
                Some(ctx.register_cleanup(dtor_idx, elem_offset, false)?)
            } else {
                None
            };
            scope_entries.push((
                format!("{}[{}]", decl.name, i),
                decl.elem_ty.clone(),
                elem_offset,
                clean_idx,
            ));
            if let Some(cur) = cursor.as_mut()
                && !cur.is_empty()
            {
                self.compile_aggregate_field_elided(decl.elem_ty, cur, elem_offset, ctx, code)?;
            } else if !self.emit_default_ctor_call(sname, elem_offset, ctx, code)? {
                self.emit_zero_local(decl.elem_ty, elem_offset, ctx, code)?;
            }
            if let Some(idx) = clean_idx {
                self.emit_mark_cleanup_active(idx, ctx, code);
            }
        }
        if let Some(scope) = ctx.scope_objects.last_mut() {
            scope.extend(scope_entries);
        }
        Ok(())
    }

    fn compile_scalar_local(
        &mut self,
        init_expr: &Expr,
        ty: &Type,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        match init_expr {
            Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                if elements.is_empty() {
                    self.emit_zero_value(ty, code);
                } else if elements.len() == 1 {
                    let elem_ty = self.get_expr_type(&elements[0], ctx);
                    self.compile_expr(&elements[0], ctx, code)?;
                    self.emit_conversion(&elem_ty, ty, code);
                }
            }
            _ => {
                let init_ty = self.get_expr_type(init_expr, ctx);
                self.compile_expr(init_expr, ctx, code)?;
                self.emit_conversion(&init_ty, ty, code);
            }
        }
        self.emit_store(ty, offset, code);
        Ok(())
    }
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn emit_local_address(
        &self,
        offset: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        if offset != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(OP_I32_ADD);
        }
    }

    pub(crate) fn emit_slot_load(slot_offset: u32, fp_local: u32, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, slot_offset);
    }

    pub(crate) fn emit_slot_store(
        slot_offset: u32,
        fp_local: u32,
        val_local: u32,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, val_local);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, slot_offset);
    }

    pub(crate) fn emit_slot_zero(slot_offset: u32, fp_local: u32, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, fp_local);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, slot_offset);
    }

    /// Stores the vtable pointer at offset zero of a local object.
    fn emit_vtable_install(
        &self,
        sname: &str,
        offset: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        self.emit_vtable_stores(&self.vtable_installs(sname), code, |code| {
            self.emit_local_address(offset, ctx, code);
        });
    }
}

/// A local array declaration being lowered.
struct ArrayLocal<'e> {
    elem_ty: &'e Type,
    count: usize,
    offset: u32,
    name: &'e str,
    init: &'e Option<Expr>,
    stmt: &'e Stmt,
}
