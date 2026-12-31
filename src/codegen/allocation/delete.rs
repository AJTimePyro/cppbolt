use super::ArrayDeallocInfo;
use crate::codegen::*;

struct VirtualDeleteTarget<'a> {
    sname: &'a str,
    slot_idx: usize,
    vptr_offset: u32,
    virtual_owner: &'a Option<(String, u32)>,
}

impl<'a> Codegen<'a> {
    /// Lowers scalar and array `delete`.
    ///
    /// Class arrays read their element count from a four-byte cookie before
    /// the user pointer. Virtual scalar deletes dispatch through the deleting
    /// destructor slot, which also releases the object.
    pub(in crate::codegen) fn compile_delete(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Delete {
            expr,
            is_array,
            is_global,
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        let ty = self.get_expr_type(expr, ctx);
        self.compile_expr(expr, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // ptr

        if *is_array {
            self.compile_delete_array(&ty, *is_global, ctx, code)?;
        } else {
            self.compile_delete_scalar(&ty, *is_global, ctx, code)?;
        }

        Ok(())
    }

    pub(in crate::codegen) fn emit_deallocate_stack_ptr(
        &self,
        ty: &Type,
        is_array: bool,
        is_global: bool,
        code: &mut Vec<u8>,
    ) {
        let inner = ty.deref_type().unwrap_or(ty);
        let align = inner.align_of(&self.sema.struct_aligns);
        let flags = (is_array, is_global);
        let ordinary = || self.find_dealloc_func(inner, flags, &[]);
        let dealloc = if align > 8 {
            let aligned = |global| {
                let align_ty = Type::enum_fixed("align_val_t", Type::UnsignedInt);
                let flags = (is_array, global);
                self.find_dealloc_func(inner, flags, std::slice::from_ref(&align_ty))
                    .or_else(|| {
                        self.find_dealloc_func(inner, flags, &[Type::UnsignedInt, align_ty])
                    })
            };
            if is_global {
                aligned(true)
            } else {
                let class_member = |(_, sig): &(u32, FunctionSig)| sig.declaring_class.is_some();
                aligned(false)
                    .filter(class_member)
                    .or_else(|| ordinary().filter(class_member))
                    .or_else(|| aligned(true))
            }
        } else {
            ordinary()
        };
        if let Some((idx, sig)) = dealloc {
            for param in &sig.param_types[1..] {
                let value = if param.to_c_type().contains("align_val_t") {
                    align
                } else {
                    inner.size_of(&self.sema.struct_sizes)
                };
                code.push(OP_I32_CONST);
                write_i32(code, value as i32);
            }
            code.push(OP_CALL);
            write_u32(code, idx);
        } else if align > 8 {
            self.emit_default_aligned_deallocate(code);
        } else {
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
        }
    }

    fn compile_delete_array(
        &mut self,
        ty: &Type,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(inner) = ty.deref_type()
            && let Type::Struct(sname) = inner.strip_const()
        {
            self.compile_delete_class_array(sname, inner, is_global, ctx, code)?;
            return Ok(());
        }
        self.emit_delete_nonnull(ty, true, is_global, ctx, code);
        Ok(())
    }

    fn emit_delete_nonnull(
        &self,
        ty: &Type,
        is_array: bool,
        is_global: bool,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_IF);
        code.push(0x40);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        self.emit_deallocate_stack_ptr(ty, is_array, is_global, code);
        code.push(OP_END);
    }

    fn compile_delete_class_array(
        &mut self,
        sname: &str,
        inner: &Type,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let elem_size = i32::try_from(inner.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("array element is too large"))?;
        let dtor_idx = self.lookup_struct_dtor(sname);
        let header = Self::array_header(inner.align_of(&self.sema.struct_aligns));
        let base_slot = ctx.alloc_frame(4, 4)?;
        let size_slot = ctx.alloc_frame(4, 4)?;

        // Skip the whole operation for a null pointer, including the
        // cookie lookup and the destructor calls.
        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_EQZ);
        code.push(OP_BR_IF);
        write_u32(code, 0);

        if let Some(di) = dtor_idx {
            self.emit_class_array_dtor_loop(di, elem_size, header as u32, ctx, code);
        }

        // The count cookie sits at the allocation result; the user pointer
        // follows the alignment-sized header.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_SUB);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(base_slot, ctx.fp_local, ctx.scratch1, code);

        Self::emit_slot_load(base_slot, ctx.fp_local, code);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I64_EXTEND_I32_U);
        code.push(OP_I64_CONST);
        write_i64(code, elem_size as i64);
        code.push(OP_I64_MUL);
        code.push(OP_I64_CONST);
        write_i64(code, header as i64);
        code.push(OP_I64_ADD);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(size_slot, ctx.fp_local, ctx.scratch1, code);

        self.emit_array_deallocate_from_slot(
            inner,
            ArrayDeallocInfo {
                size_slot,
                base_slot,
                nothrow: false,
                is_global,
            },
            ctx,
            code,
        );
        code.push(OP_END);

        Ok(())
    }

    fn emit_class_array_dtor_loop(
        &mut self,
        dtor_idx: u32,
        elem_size: i32,
        header: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        // count = load i32 from (scratch1 - header)
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_CONST);
        write_i32(code, header as i32);
        code.push(OP_I32_SUB);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2); // count

        // Destroy elements from last to first. The loop counter starts at
        // `count` and is decremented before each call.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32); // i = count

        Self::emit_reverse_array_dtor_loop(dtor_idx, elem_size, ctx, code, |code| {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
        });
    }

    pub(in crate::codegen) fn emit_reverse_array_dtor_loop(
        dtor_idx: u32,
        elem_size: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
        emit_base: impl FnOnce(&mut Vec<u8>),
    ) {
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

        emit_base(code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD); // this
        code.push(OP_CALL);
        write_u32(code, dtor_idx);

        code.push(OP_BR);
        write_u32(code, 0);

        code.push(OP_END);
        code.push(OP_END);
    }

    fn compile_delete_scalar(
        &mut self,
        ty: &Type,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(inner) = ty.deref_type()
            && let Type::Struct(sname) = inner.strip_const()
            && self.compile_delete_class_scalar(sname, ctx, code)?
        {
            return Ok(());
        }

        self.emit_delete_nonnull(ty, false, is_global, ctx, code);

        Ok(())
    }
    /// Pushes the address of the vptr cell for the deleted subobject.
    /// `scratch1` holds the object pointer (a `sname` subobject pointer).
    /// Mirrors direct dispatch (`emit_this_address`): a shared virtual
    /// base's cell is reached dynamically through the vbptr instead of a
    /// static offset, which only holds in a standalone `sname` object.
    fn emit_delete_vptr_cell(
        &self,
        sname: &str,
        vptr_offset: u32,
        virtual_owner: &Option<(String, u32)>,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        if let Some((owner, inner)) = virtual_owner {
            self.emit_base_adjustment(
                &Type::Struct(owner.clone()),
                &Type::Struct(sname.to_string()),
                code,
            );
            if *inner != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, *inner as i32);
                code.push(OP_I32_ADD);
            }
        } else if vptr_offset != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, vptr_offset as i32);
            code.push(OP_I32_ADD);
        }
    }

    /// Loads the deleting destructor from the subobject's vtable and calls it.
    /// `scratch1` holds the object pointer (possibly a base subobject pointer).
    fn emit_virtual_delete_dispatch(
        &mut self,
        target: &VirtualDeleteTarget<'_>,
        fn_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let VirtualDeleteTarget {
            sname,
            slot_idx,
            vptr_offset,
            virtual_owner,
        } = *target;
        // scratch2 holds the vptr loaded from the subobject's vptr cell.
        self.emit_delete_vptr_cell(sname, vptr_offset, virtual_owner, ctx, code);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        // entry[0]: function table index.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, (slot_idx * 12) as i32);
        code.push(OP_I32_ADD);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, fn_slot);
        // entry[1]: adjustment from the vptr cell to the final overrider's
        // subobject (same arithmetic as direct dispatch).
        self.emit_delete_vptr_cell(sname, vptr_offset, virtual_owner, ctx, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, (slot_idx * 12 + 4) as i32);
        code.push(OP_I32_ADD);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, fn_slot);
        code.push(OP_CALL_INDIRECT);
        write_u32(code, self.t_i32_v);
        code.push(0);
    }

    /// Returns `true` when the object was released by a virtual destructor.
    fn compile_delete_class_scalar(
        &mut self,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let layout = self.sema.struct_layouts.get(sname);
        let is_virtual_dtor = layout.and_then(|l| {
            l.vtables.iter().find_map(|t| {
                t.slots.iter().position(|s| s.is_deleting_dtor).map(|idx| {
                    // Same virtual-owner computation as find_virtual_slot:
                    // a table owned by a virtual base is reached through
                    // the vbptr, not at its standalone offset.
                    let virtual_owner = l.virtual_bases.contains(&t.owner).then(|| {
                        let standalone = l
                            .virtual_base_offsets
                            .iter()
                            .find(|(n, _)| n == &t.owner)
                            .map(|(_, o)| *o as u32)
                            .unwrap_or(0);
                        (t.owner.clone(), t.vptr_offset as u32 - standalone)
                    });
                    (idx, t.vptr_offset as u32, virtual_owner)
                })
            })
        });
        if let Some((slot_idx, vptr_offset, virtual_owner)) = is_virtual_dtor {
            // Virtual deleting destructor dispatch via vtable slot. The
            // deleting destructor releases the object itself.
            code.push(OP_BLOCK);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_EQZ);
            code.push(OP_BR_IF);
            write_u32(code, 0);

            let fn_slot = ctx.alloc_frame(4, 4)?;
            let target = VirtualDeleteTarget {
                sname,
                slot_idx,
                vptr_offset,
                virtual_owner: &virtual_owner,
            };
            self.emit_virtual_delete_dispatch(&target, fn_slot, ctx, code);
            code.push(OP_END);

            return Ok(true);
        }

        // Non-virtual destructor call. Guard the null case; free below
        // already accepts null.
        if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
            code.push(OP_BLOCK);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_EQZ);
            code.push(OP_BR_IF);
            write_u32(code, 0);

            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1); // this
            code.push(OP_CALL);
            write_u32(code, dtor_idx);
            code.push(OP_END);
        }

        Ok(false)
    }
}
