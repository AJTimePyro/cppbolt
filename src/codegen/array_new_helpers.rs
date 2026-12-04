//! Array allocation, overflow and constructor-failure cleanup helpers.

use super::emit_context::{
    ArrayDeallocInfo, ArrayFailureDelete, ArrayNewSetup, ArrayPlacement, PLACE_NONE,
};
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
    ) -> Result<(), CompileError> {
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
        match &slots.failure_delete {
            ArrayFailureDelete::Placement(delete) => {
                self.emit_array_placement_delete(delete, slots.base_slot, ctx, code)?;
            }
            ArrayFailureDelete::Ordinary => self.emit_array_deallocate_from_slot(
                &Type::Struct(sname.to_string()),
                ArrayDeallocInfo {
                    size_slot: slots.size_slot,
                    base_slot: slots.base_slot,
                    nothrow: slots.nothrow,
                    is_global: slots.is_global,
                },
                ctx,
                code,
            ),
            ArrayFailureDelete::None => {}
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.unwind_exnref_local);
        code.push(OP_THROW_REF);
        code.push(OP_END);
        self.current_block_depth -= 1;
        Ok(())
    }

    fn emit_array_alloc_call(
        &mut self,
        ty: &Type,
        input: ArrayNewSetup,
        placement: ArrayPlacement<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<ArrayFailureDelete, CompileError> {
        let ArrayNewSetup {
            align,
            is_global,
            nothrow,
            nonallocating,
            ..
        } = input;
        let ArrayPlacement { exprs, types, .. } = placement;
        if nonallocating {
            code.push(OP_DROP);
            self.compile_expr(&exprs[0], ctx, code)?;
            return Ok(ArrayFailureDelete::None);
        }
        if exprs.is_empty() {
            self.emit_ordinary_array_alloc(ty, input, ctx, code)?;
            return Ok(ArrayFailureDelete::Ordinary);
        }
        let selected = self.find_alloc_func(ty, (true, is_global), exprs, types);
        let user = if nothrow
            && align > 8
            && selected
                .as_ref()
                .is_none_or(|(_, sig)| sig.declaring_class.is_none())
        {
            self.find_user_aligned_nothrow_array_new().or(selected)
        } else {
            selected
        };
        if let Some((idx, sig)) = user {
            return self.emit_selected_array_placement(ty, input, (idx, &sig, exprs), ctx, code);
        }
        let idx = {
            for expr in exprs {
                self.compile_expr(expr, ctx, code)?;
                code.push(OP_DROP);
            }
            let helper = if align > 8 {
                "__cppbolt_default_allocate_aligned_nothrow"
            } else {
                "__cppbolt_default_allocate_nothrow"
            };
            if nothrow && let Some(&idx) = self.func_indices.get(helper) {
                if align > 8 {
                    code.push(OP_I32_CONST);
                    write_i32(code, align);
                }
                idx
            } else if nothrow && align > 8 {
                self.emit_inline_aligned_alloc(align, true, ctx, code)?;
                return Ok(ArrayFailureDelete::Ordinary);
            } else {
                self.func_indices["malloc"]
            }
        };
        code.push(OP_CALL);
        write_u32(code, idx);
        Ok(ArrayFailureDelete::Ordinary)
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

    pub(super) fn emit_array_new_setup(
        &mut self,
        ty: &Type,
        input: ArrayNewSetup,
        placement: ArrayPlacement<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<ArraySlots, CompileError> {
        let ArrayNewSetup {
            elem_size,
            header,
            place_kind,
            nothrow,
            is_global,
            ..
        } = input;
        let count_slot = ctx.alloc_frame(4, 4)?;
        let base_slot = ctx.alloc_frame(4, 4)?;
        let size_slot = ctx.alloc_frame(4, 4)?;
        let idx_slot = ctx.alloc_frame(4, 4)?;
        self.compile_array_new_count(placement.array_size, count_slot, ctx, code)?;
        self.compile_array_new_size_check(elem_size, header, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_TEE);
        write_u32(code, ctx.scratch2);
        Self::emit_slot_store(size_slot, ctx.fp_local, ctx.scratch2, code);
        let failure_delete = self.emit_array_alloc_call(ty, input, placement, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        if place_kind == PLACE_NONE {
            self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        }
        Self::emit_slot_store(base_slot, ctx.fp_local, ctx.scratch1, code);
        Ok(ArraySlots {
            elem_size,
            count_slot,
            base_slot,
            size_slot,
            idx_slot,
            place_kind,
            nothrow,
            is_global,
            header,
            failure_delete,
        })
    }

    /// Selects the allocation function for an array new-expression.
    fn find_class_array_new(&self, ty: &Type, is_global: bool, aligned: bool) -> Option<u32> {
        if is_global {
            return None;
        }
        let Type::Struct(sname) = ty.strip_const() else {
            return None;
        };
        let params = if aligned { 2 } else { 1 };
        self.sema
            .find_method_overloads_in_class(sname, "operator new[]", false)
            .into_iter()
            .find(|sig| {
                sig.param_types.len() == params
                    && (!aligned || sig.param_types[1].to_c_type().contains("align_val_t"))
            })
            .and_then(|sig| self.func_indices.get(&sig.mangled_name).copied())
    }

    fn emit_ordinary_array_alloc(
        &mut self,
        ty: &Type,
        input: ArrayNewSetup,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArrayNewSetup {
            align, is_global, ..
        } = input;
        let class_ordinary = self.find_class_array_new(ty, is_global, false);
        let class_aligned = (align > 8)
            .then(|| self.find_class_array_new(ty, is_global, true))
            .flatten();
        let aligned = class_aligned.or_else(|| {
            if align <= 8 || class_ordinary.is_some() {
                return None;
            }
            let align_ty = Type::Enum("align_val_t".to_string());
            self.find_user_aligned_alloc("operator new[]", &[Type::UnsignedInt, align_ty])
                .map(|(idx, _)| idx)
                .or_else(|| {
                    self.func_indices
                        .get("__cppbolt_default_allocate_aligned")
                        .copied()
                })
        });
        let idx = if let Some(idx) = aligned {
            code.push(OP_I32_CONST);
            write_i32(code, align);
            idx
        } else if let Some(idx) = class_ordinary {
            idx
        } else if align > 8 {
            return self.emit_inline_aligned_alloc(align, false, ctx, code);
        } else {
            self.find_alloc_func(ty, (true, is_global), &[], &[])
                .map_or(self.func_indices["malloc"], |(idx, _)| idx)
        };
        code.push(OP_CALL);
        write_u32(code, idx);
        Ok(())
    }
}
