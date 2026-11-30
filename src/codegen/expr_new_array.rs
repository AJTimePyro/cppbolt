use super::*;

impl<'a> Codegen<'a> {
    pub(super) fn compile_array_new(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::New {
            ty,
            args,
            array_size,
            is_global,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        let elem_size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("array element is too large"))?;
        if elem_size <= 0 {
            return Err(self.internal_error("array element has no size"));
        }
        let alloc_idx = self
            .find_alloc_func(ty, (true, *is_global), &[], &[])
            .map_or(self.func_indices["malloc"], |(idx, _)| idx);
        let has_struct = if let Type::Struct(sname) = ty.strip_const() {
            Some(sname.clone())
        } else {
            None
        };

        let align = ty.align_of(&self.sema.struct_aligns) as i32;
        let header = Self::array_header(align as usize);
        let count_slot = ctx.alloc_frame(4, 4)?;
        let base_slot = ctx.alloc_frame(4, 4)?;
        let size_slot = ctx.alloc_frame(4, 4)?;
        let idx_slot = ctx.alloc_frame(4, 4)?;
        let aligned_new_idx = if align > 8 {
            let align_ty = Type::Enum("align_val_t".to_string());
            self.find_user_aligned_alloc("operator new[]", &[Type::UnsignedInt, align_ty])
                .map(|(idx, _)| idx)
                .or_else(|| {
                    self.func_indices
                        .get("__cppbolt_default_allocate_aligned")
                        .copied()
                })
        } else {
            None
        };

        self.compile_array_new_count(array_size.as_deref(), count_slot, ctx, code)?;
        self.compile_array_new_size_check(elem_size, header, ctx, code)?;
        let slots = ArraySlots {
            elem_size,
            count_slot,
            base_slot,
            size_slot,
            idx_slot,
            alloc_idx,
            aligned_new_idx,
            header,
            align,
        };
        match has_struct {
            Some(sname) => {
                self.compile_array_new_struct(&sname, slots, args, ctx, code)?;
            }
            None => {
                self.compile_array_new_plain(ty, slots, args, ctx, code)?;
            }
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        Ok(())
    }

    fn compile_array_new_count(
        &mut self,
        array_size: Option<&Expr>,
        count_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(sz_expr) = array_size {
            let size_ty = self.get_expr_type(sz_expr, ctx);
            self.compile_expr(sz_expr, ctx, code)?;
            self.emit_conversion(&size_ty, &Type::UnsignedInt, code);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, 1);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2); // count
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, count_slot);

        // Reject negative element counts instead of letting the size wrap.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_I32_LT_S);
        code.push(OP_IF);
        code.push(0x40);
        self.emit_bad_array_new_length(ctx, code)?;
        code.push(OP_END);
        Ok(())
    }

    fn compile_array_new_struct(
        &mut self,
        sname: &str,
        slots: ArraySlots,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            header,
            base_slot,
            idx_slot,
            ..
        } = slots;
        self.emit_array_struct_alloc(&slots, ctx, code)?;
        let user_slot = ctx.alloc_frame(4, 4)?;
        Self::emit_slot_store(user_slot, ctx.fp_local, ctx.scratch1, code);
        // Elements constructed so far, used by the constructor-failure guard.
        Self::emit_slot_store(idx_slot, ctx.fp_local, ctx.scratch2, code);

        let guarded = self.find_constructor(sname, &[]).is_some() || !args.is_empty();
        if guarded {
            self.emit_array_ctor_guard_open(code);
        }
        self.emit_array_arg_constructors(sname, &slots, (args, user_slot), ctx, code)?;

        let ctor_idx = self.find_constructor(sname, &[]);
        let v_tables = self.vtable_installs(sname);
        if ctor_idx.is_some() || !v_tables.is_empty() || args.is_empty() {
            self.emit_array_element_loop(
                ArrayLoop {
                    sname: sname.to_string(),
                    v_tables,
                    slots,
                    start_idx: args.len() as i32,
                    user_slot,
                },
                ctx,
                code,
            )?;
        }
        if guarded {
            self.emit_array_ctor_guard_close(sname, &slots, user_slot, ctx, code);
        }
        self.emit_array_reload_user_ptr(base_slot, header, ctx, code);
        Ok(())
    }

    fn emit_array_struct_alloc(
        &mut self,
        slots: &ArraySlots,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            count_slot,
            base_slot,
            size_slot,
            alloc_idx,
            aligned_new_idx,
            header,
            align,
            ..
        } = *slots;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        Self::emit_slot_store(size_slot, ctx.fp_local, ctx.scratch2, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        if align > 8 {
            if let Some(idx) = aligned_new_idx {
                code.push(OP_I32_CONST);
                write_i32(code, align);
                code.push(OP_CALL);
                write_u32(code, idx);
            } else {
                self.emit_inline_aligned_alloc(align, ctx, code)?;
            }
        } else {
            code.push(OP_CALL);
            write_u32(code, alloc_idx);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, base_slot);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, count_slot);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Ok(())
    }

    pub(super) fn emit_array_elem_ptr(
        &self,
        user_slot: u32,
        elem_size: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, user_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);
    }

    fn emit_array_reload_user_ptr(
        &self,
        base_slot: u32,
        header: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
    }

    fn compile_array_new_plain(
        &mut self,
        ty: &Type,
        slots: ArraySlots,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            elem_size,
            base_slot,
            alloc_idx,
            ..
        } = slots;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_CALL);
        write_u32(code, alloc_idx);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        self.emit_new_null_check(code, ctx.scratch1, ctx)?;

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, base_slot);

        for (i, arg) in args.iter().enumerate() {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, base_slot);
            code.push(OP_I32_CONST);
            write_i32(code, (i as i32) * elem_size);
            code.push(OP_I32_ADD);

            let val_ty = self.get_expr_type(arg, ctx);
            self.compile_expr(arg, ctx, code)?;
            self.emit_conversion(&val_ty, ty, code);
            self.emit_store(ty, 0, code);
        }

        if !args.is_empty() {
            self.emit_array_plain_zero_loop(ty, &slots, args.len(), ctx, code);
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Ok(())
    }
}
