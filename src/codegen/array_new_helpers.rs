//! Array allocation, overflow and constructor-failure cleanup helpers.

use super::*;

impl<'a> Codegen<'a> {
    pub(super) fn emit_bad_array_new_length(
        &mut self,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let bad_ty = Type::Struct("std::bad_array_new_length".to_string());
        if self
            .sema
            .struct_layouts
            .contains_key("std::bad_array_new_length")
        {
            let expr = Expr::TypedInitList {
                ty: bad_ty,
                elements: Vec::new(),
                pos: ExprPos::default(),
            };
            self.compile_throw_stmt(&Some(expr), ctx, code)?;
        } else {
            let type_id = self
                .sema
                .get_class_type_id("std::bad_array_new_length")
                .unwrap_or(crate::sema::exception_types::TYPE_ID_CLASS_BASE);
            self.emit_canonical_exception(type_id, ctx, code)?;
        }
        Ok(())
    }

    pub(super) fn compile_array_new_size_check(
        &mut self,
        elem_size: i32,
        header: i32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I64_EXTEND_I32_U);
        code.push(OP_I64_CONST);
        write_i64(code, elem_size as i64);
        code.push(OP_I64_MUL);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I64_CONST);
        write_i64(code, i32::MAX as i64 - header as i64);
        code.push(OP_I64_GT_U);
        code.push(OP_IF);
        code.push(0x40);
        self.emit_bad_array_new_length(ctx, code)?;
        code.push(OP_END);
        Ok(())
    }

    pub(super) fn emit_array_arg_constructors(
        &mut self,
        sname: &str,
        slots: &ArraySlots,
        target: (&[Expr], u32),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (args, user_slot) = target;
        let elem_size = slots.elem_size;
        for (i, arg) in args.iter().enumerate() {
            let elem_slot = ctx.alloc_frame(4, 4)?;
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, user_slot);
            code.push(OP_I32_CONST);
            write_i32(code, (i as i32) * elem_size);
            code.push(OP_I32_ADD);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, elem_slot);

            for (vptr_offset, v_off) in self.vtable_installs(sname) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, elem_slot);
                code.push(OP_I32_CONST);
                write_i32(code, v_off as i32);
                code.push(OP_I32_STORE);
                write_u32(code, 2);
                write_u32(code, vptr_offset);
            }

            self.compile_struct_value_ctor(sname, elem_slot, std::slice::from_ref(arg), ctx, code)?;
            code.push(OP_I32_CONST);
            write_i32(code, (i + 1) as i32);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);
            Self::emit_slot_store(slots.idx_slot, ctx.fp_local, ctx.scratch2, code);
        }
        Ok(())
    }

    pub(super) fn emit_array_ctor_guard_open(&mut self, code: &mut Vec<u8>) {
        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_BLOCK);
        code.push(TYPE_EXNREF);
        code.push(OP_TRY_TABLE);
        code.push(0x40);
        write_u32(code, 1);
        code.push(0x03);
        write_u32(code, 0);
        self.current_block_depth += 3;
    }

    /// Destroys the elements constructed before a constructor threw, then
    /// releases the original allocation result through the matching delete.
    pub(super) fn emit_array_ctor_guard_close(
        &mut self,
        sname: &str,
        slots: &ArraySlots,
        user_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_END);
        code.push(OP_BR);
        write_u32(code, 1);
        code.push(OP_END);
        self.current_block_depth -= 2;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.unwind_exnref_local);

        if let Some(di) = self.lookup_struct_dtor(sname) {
            Self::emit_slot_load(slots.idx_slot, ctx.fp_local, code);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_BLOCK);
            code.push(0x40);
            code.push(OP_LOOP);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_I32_EQZ);
            code.push(OP_BR_IF);
            write_u32(code, 1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_I32_CONST);
            write_i32(code, 1);
            code.push(OP_I32_SUB);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.ret_temp_i32);
            self.emit_array_elem_ptr(user_slot, slots.elem_size, ctx, code);
            code.push(OP_CALL);
            write_u32(code, di);
            code.push(OP_BR);
            write_u32(code, 0);
            code.push(OP_END);
            code.push(OP_END);
        }
        let inner = Type::Struct(sname.to_string());
        self.emit_array_deallocate_from_slot(&inner, slots.size_slot, slots.base_slot, ctx, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.unwind_exnref_local);
        code.push(OP_THROW_REF);
        code.push(OP_END);
        self.current_block_depth -= 1;
    }
    pub(super) fn emit_array_element_loop(
        &mut self,
        loop_info: ArrayLoop,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArrayLoop {
            sname,
            v_tables,
            slots,
            start_idx,
            user_slot,
        } = loop_info;
        let elem_size = slots.elem_size;
        let idx_slot = slots.idx_slot;
        let elem_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_CONST);
        write_i32(code, start_idx);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, idx_slot);

        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_LOOP);
        code.push(0x40);

        Self::emit_slot_load(idx_slot, ctx.fp_local, code);
        Self::emit_slot_load(slots.count_slot, ctx.fp_local, code);
        code.push(OP_I32_GE_S);
        code.push(OP_BR_IF);
        write_u32(code, 1);

        Self::emit_slot_load(idx_slot, ctx.fp_local, code);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);

        for (vptr_offset, vo) in v_tables {
            self.emit_array_elem_ptr(user_slot, elem_size, ctx, code);
            code.push(OP_I32_CONST);
            write_i32(code, vo as i32);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, vptr_offset);
        }

        if self.find_constructor(&sname, &[]).is_some() {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            self.emit_array_elem_ptr(user_slot, elem_size, ctx, code);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, elem_slot);
            self.compile_struct_value_ctor(&sname, elem_slot, &[], ctx, code)?;
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(idx_slot, ctx.fp_local, code);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_ADD);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, idx_slot);

        code.push(OP_BR);
        write_u32(code, 0);

        code.push(OP_END);
        code.push(OP_END);
        Ok(())
    }

    pub(super) fn emit_array_plain_zero_loop(
        &mut self,
        ty: &Type,
        slots: &ArraySlots,
        start_idx: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let ArraySlots {
            elem_size,
            count_slot,
            base_slot,
            ..
        } = *slots;
        code.push(OP_I32_CONST);
        write_i32(code, start_idx as i32);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);

        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_LOOP);
        code.push(0x40);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, count_slot);
        code.push(OP_I32_GE_S);
        code.push(OP_BR_IF);
        write_u32(code, 1);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);

        self.emit_zero_value(ty, code);
        self.emit_store(ty, 0, code);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);

        code.push(OP_BR);
        write_u32(code, 0);

        code.push(OP_END);
        code.push(OP_END);
    }
}
