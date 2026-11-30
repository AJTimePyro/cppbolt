//! Array allocation, overflow and constructor-failure cleanup helpers.

use super::emit_context::{
    ArrayDeallocInfo, ArrayNewSetup, ArrayPlacement, PLACE_NONALLOCATING, PLACE_NONE,
    PLACE_NOTHROW, PLACE_USER,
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
        self.emit_array_deallocate_from_slot(
            &inner,
            ArrayDeallocInfo {
                size_slot: slots.size_slot,
                base_slot: slots.base_slot,
                nothrow: slots.nothrow,
            },
            ctx,
            code,
        );
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.unwind_exnref_local);
        code.push(OP_THROW_REF);
        code.push(OP_END);
        self.current_block_depth -= 1;
    }

    /// Emits the selected allocation call for an array. The total size is on
    /// the stack on entry; the allocation result is left on the stack.
    pub(super) fn emit_array_alloc_call(
        &mut self,
        slots: ArraySlots,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            alloc_idx,
            aligned_new_idx,
            place_slot,
            place_kind,
            drop_tag,
            align,
            ..
        } = slots;
        match place_kind {
            PLACE_NONALLOCATING => {
                Self::emit_slot_load(place_slot, ctx.fp_local, code);
            }
            PLACE_NOTHROW | PLACE_USER => {
                if align > 8 {
                    code.push(OP_I32_CONST);
                    write_i32(code, align);
                }
                Self::emit_slot_load(place_slot, ctx.fp_local, code);
                if place_kind == PLACE_NOTHROW && drop_tag {
                    code.push(OP_DROP);
                }
                code.push(OP_CALL);
                write_u32(code, alloc_idx);
            }
            _ => {
                if let Some(idx) = aligned_new_idx {
                    code.push(OP_I32_CONST);
                    write_i32(code, align);
                    code.push(OP_CALL);
                    write_u32(code, idx);
                } else if align > 8 {
                    self.emit_inline_aligned_alloc(align, ctx, code)?;
                } else {
                    code.push(OP_CALL);
                    write_u32(code, alloc_idx);
                }
            }
        }
        Ok(())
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

    /// Classifies an array placement list into allocation kind and flags.
    /// Allocates frame slots, selects the allocation function and emits the
    /// count/size checks for an array new-expression.
    pub(super) fn emit_array_new_setup(
        &mut self,
        ty: &Type,
        input: ArrayNewSetup,
        placement: ArrayPlacement<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<ArraySlots, CompileError> {
        let ArrayPlacement {
            exprs: placement,
            types: placement_types,
            array_size,
        } = placement;
        let ArrayNewSetup {
            elem_size,
            align,
            header,
            place_kind,
            nothrow,
            nonallocating: _,
            is_global: _,
        } = input;
        let count_slot = ctx.alloc_frame(4, 4)?;
        let base_slot = ctx.alloc_frame(4, 4)?;
        let size_slot = ctx.alloc_frame(4, 4)?;
        let idx_slot = ctx.alloc_frame(4, 4)?;
        let place_slot = ctx.alloc_frame(4, 4)?;
        let (alloc_idx, aligned_new_idx, drop_tag) =
            self.select_array_alloc(ty, input, placement, placement_types);
        if !placement.is_empty() {
            self.compile_expr(&placement[0], ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);
            Self::emit_slot_store(place_slot, ctx.fp_local, ctx.scratch2, code);
        }
        self.compile_array_new_count(array_size, count_slot, ctx, code)?;
        self.compile_array_new_size_check(elem_size, header, ctx, code)?;
        Ok(ArraySlots {
            elem_size,
            count_slot,
            base_slot,
            size_slot,
            idx_slot,
            alloc_idx,
            aligned_new_idx,
            place_slot,
            place_kind,
            nothrow,
            drop_tag,
            header,
            align,
        })
    }

    pub(super) fn classify_array_placement(
        &self,
        placement: &[Expr],
        ctx: &FunctionContext,
    ) -> (u8, bool, bool) {
        let types: Vec<Type> = placement
            .iter()
            .map(|p| self.get_expr_type(p, ctx))
            .collect();
        let nothrow = placement.len() == 1 && types[0].to_c_type().contains("nothrow_t");
        let nonallocating = placement.len() == 1
            && matches!(types[0].strip_const().strip_reference(), Type::Pointer(_));
        let kind = if nonallocating {
            PLACE_NONALLOCATING
        } else if nothrow {
            PLACE_NOTHROW
        } else if !placement.is_empty() {
            PLACE_USER
        } else {
            PLACE_NONE
        };
        (kind, nothrow, nonallocating)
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

    pub(super) fn select_array_alloc(
        &self,
        ty: &Type,
        input: ArrayNewSetup,
        placement: &[Expr],
        placement_types: &[Type],
    ) -> (u32, Option<u32>, bool) {
        let ArrayNewSetup {
            align,
            nonallocating,
            nothrow,
            is_global,
            ..
        } = input;
        let mut drop_tag = false;
        let align_ty = Type::Enum("align_val_t".to_string());
        let (alloc_idx, aligned_new_idx) = if nonallocating {
            (0, None)
        } else if nothrow {
            let user = if align > 8 {
                self.find_user_aligned_nothrow_array_new()
            } else {
                self.find_user_allocation(
                    "operator new[]",
                    &[Type::UnsignedInt, placement_types[0].clone()],
                )
            };
            drop_tag = user.is_none();
            let fallback = if align > 8 {
                self.func_indices
                    .get("__cppbolt_default_allocate_aligned_nothrow")
                    .copied()
            } else {
                self.func_indices
                    .get("__cppbolt_default_allocate_nothrow")
                    .copied()
            };
            (
                user.map(|(idx, _)| idx)
                    .or(fallback)
                    .unwrap_or(self.func_indices["malloc"]),
                None,
            )
        } else if !placement.is_empty() {
            let found = self
                .find_alloc_func(ty, (true, is_global), placement, placement_types)
                .map_or(self.func_indices["malloc"], |(idx, _)| idx);
            (found, None)
        } else {
            let class_alloc = self.find_class_array_new(ty, is_global, false);
            let found = class_alloc.unwrap_or_else(|| {
                self.find_alloc_func(ty, (true, is_global), &[], &[])
                    .map_or(self.func_indices["malloc"], |(idx, _)| idx)
            });
            let aligned = if align > 8 {
                let class_aligned = self.find_class_array_new(ty, is_global, true);
                class_aligned
                    .or_else(|| {
                        self.find_user_aligned_alloc(
                            "operator new[]",
                            &[Type::UnsignedInt, align_ty.clone()],
                        )
                        .map(|(idx, _)| idx)
                    })
                    .or_else(|| {
                        self.func_indices
                            .get("__cppbolt_default_allocate_aligned")
                            .copied()
                    })
            } else {
                None
            };
            (found, aligned)
        };
        (alloc_idx, aligned_new_idx, drop_tag)
    }
}
