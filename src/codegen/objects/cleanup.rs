use crate::codegen::*;

impl<'a> Codegen<'a> {
    fn emit_if_cleanup_bit_set(idx: usize, ctx: &FunctionContext, code: &mut Vec<u8>) {
        let word = idx / 64;
        let bit = 1_u64 << (idx % 64);
        Self::emit_cleanup_mask_load(word, ctx, code);
        code.push(OP_I64_CONST);
        crate::wasm::write_i64(code, bit as i64);
        code.push(OP_I64_AND);
        code.push(OP_I64_EQZ);
        code.push(OP_I32_EQZ);
        code.push(OP_IF);
        code.push(0x40);
    }

    fn emit_destroy_and_free_slot(
        slot: u32,
        dtor_idx: Option<u32>,
        free_idx: Option<u32>,
        fp_local: u32,
        code: &mut Vec<u8>,
    ) {
        Self::emit_slot_load(slot, fp_local, code);
        code.push(OP_IF);
        code.push(0x40);
        if let Some(dtor) = dtor_idx {
            Self::emit_slot_load(slot, fp_local, code);
            code.push(OP_CALL);
            write_u32(code, dtor);
        }
        if let Some(free) = free_idx {
            Self::emit_slot_load(slot, fp_local, code);
            code.push(OP_CALL);
            write_u32(code, free);
        }
        Self::emit_slot_zero(slot, fp_local, code);
        code.push(OP_END);
    }

    pub(in crate::codegen) fn emit_clean_temporaries(
        &mut self,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let temps = std::mem::take(&mut ctx.temp_objects);
        self.emit_clean_temp_list(temps, ctx, code);
        let list_temps = std::mem::take(&mut ctx.initializer_list_temps);
        for (sname, offset) in list_temps.iter().rev() {
            if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
                self.emit_local_address(*offset, ctx, code);
                code.push(OP_CALL);
                write_u32(code, dtor_idx);
            }
        }
    }

    /// Cleans only the temporaries registered since `before`, leaving earlier
    /// ones for the end of their full expression.
    pub(in crate::codegen) fn emit_clean_temporaries_since(
        &mut self,
        before: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if ctx.temp_objects.len() <= before {
            return;
        }
        let temps: Vec<_> = ctx.temp_objects.drain(before..).collect();
        self.emit_clean_temp_list(temps, ctx, code);
    }

    fn emit_clean_temp_list(
        &mut self,
        temps: Vec<(String, u32, bool, Option<usize>)>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if temps.is_empty() {
            return;
        }
        let free_idx = self.func_indices.get("free").copied();
        for (sname, temp_slot, should_destroy, clean_idx) in temps.iter().rev() {
            let dtor_idx = if *should_destroy {
                self.lookup_struct_dtor(sname)
            } else {
                None
            };
            if let Some(idx) = clean_idx {
                Self::emit_if_cleanup_bit_set(*idx, ctx, code);
                self.emit_mark_cleanup_inactive(*idx, ctx, code);
            }
            Self::emit_destroy_and_free_slot(*temp_slot, dtor_idx, free_idx, ctx.fp_local, code);
            if clean_idx.is_some() {
                code.push(OP_END);
            }
        }
    }

    pub(in crate::codegen) fn emit_dtor_for_scope(
        &self,
        objs: &[(String, Type, u32, Option<usize>)],
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        for (_name, ty, offset, clean_idx) in objs.iter().rev() {
            if ty.is_reference()
                && let Some(inner) = ty.deref_type()
                && let Type::Struct(sname) = inner.strip_const()
                && let Some(dtor_idx) = self.lookup_struct_dtor(sname)
            {
                if let Some(idx) = clean_idx {
                    Self::emit_if_cleanup_bit_set(*idx, ctx, code);
                    self.emit_mark_cleanup_inactive(*idx, ctx, code);
                    self.emit_destroy_and_free_temp(*offset, dtor_idx, ctx, code);
                    code.push(OP_END);
                } else {
                    self.emit_destroy_and_free_temp(*offset, dtor_idx, ctx, code);
                }
            } else {
                if let Some(idx) = clean_idx {
                    self.emit_mark_cleanup_inactive(*idx, ctx, code);
                }
                if let Type::Struct(sname) = ty.strip_const()
                    && let Some(dtor_idx) = self.lookup_struct_dtor(sname)
                {
                    code.push(OP_LOCAL_GET);
                    write_u32(code, ctx.fp_local);
                    code.push(OP_I32_CONST);
                    write_i32(code, *offset as i32);
                    code.push(OP_I32_ADD); // this
                    code.push(OP_CALL);
                    write_u32(code, dtor_idx);
                }
            }
        }
    }

    pub(in crate::codegen) fn register_returned_struct_temp(
        &mut self,
        return_type: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if !return_type.is_reference()
            && let Type::Struct(sname) = return_type.strip_const()
        {
            let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(sname, ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, temp_slot);
            ctx.temp_objects
                .push((sname.clone(), temp_slot, true, clean_idx));
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
        }
        Ok(())
    }

    /// Frees and abandons the temporary buffer that holds a handed-off
    /// prvalue.
    ///
    /// Only the buffer whose address is in `source_slot` is released: an
    /// lvalue argument owns no temporary, and a comma or ternary operand can
    /// register a temporary that is not the result.
    pub(in crate::codegen) fn hand_off_prvalue_temp(
        &mut self,
        source_slot: u32,
        before: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let registered: Vec<_> = ctx.temp_objects[before..].to_vec();
        for (_, slot, _, clean_idx) in registered {
            code.push(OP_LOCAL_GET);
            write_u32(code, source_slot);
            Self::emit_slot_load(slot, ctx.fp_local, code);
            code.push(OP_I32_EQ);
            code.push(OP_IF);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, source_slot);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
            if let Some(idx) = clean_idx {
                self.emit_mark_cleanup_inactive(idx, ctx, code);
            }
            Self::emit_slot_zero(slot, ctx.fp_local, code);
            code.push(OP_END);
        }
    }

    /// Folds the cleanups registered while constructing one aggregate
    /// subobject into a single destructor cleanup for the completed object,
    /// so a later throwing initializer destroys it exactly once.
    pub(in crate::codegen) fn finish_aggregate_subobject(
        &self,
        ty: &Type,
        offset: u32,
        mark: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Type::Struct(sname) = ty.strip_const() else {
            return Ok(());
        };
        let Some(dtor_idx) = self.lookup_struct_dtor(sname) else {
            return Ok(());
        };
        let inner = ctx.aggregate_cleanups.split_off(mark);
        self.emit_deactivate_cleanups(inner, ctx, code);
        let idx = ctx.register_cleanup(dtor_idx, offset, false)?;
        self.emit_mark_cleanup_active(idx, ctx, code);
        ctx.aggregate_cleanups.push(idx);
        Ok(())
    }

    /// Marks every entry inactive: the owning scope cleanup takes over.
    pub(in crate::codegen) fn emit_deactivate_cleanups(
        &self,
        cleanups: Vec<usize>,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        for idx in cleanups {
            self.emit_mark_cleanup_inactive(idx, ctx, code);
        }
    }

    pub(in crate::codegen) fn emit_destroy_and_free_temp(
        &self,
        slot: u32,
        dtor_idx: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        Self::emit_destroy_and_free_slot(
            slot,
            Some(dtor_idx),
            self.func_indices.get("free").copied(),
            ctx.fp_local,
            code,
        );
    }

    pub(in crate::codegen) fn acquire_temp_slot_and_cleanup(
        &mut self,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(u32, Option<usize>), CompileError> {
        let Some(dtor_idx) = self.lookup_struct_dtor(sname) else {
            let slot = ctx.alloc_frame(4, 4)?;
            ctx.temp_cleanup_slots.push(slot);
            return Ok((slot, None));
        };
        let reused = ctx
            .cleanup_entries
            .iter()
            .find(|e| {
                e.is_temp
                    && e.dtor_idx == Some(dtor_idx)
                    && !ctx.temp_objects.iter().any(|t| t.3 == Some(e.index))
            })
            .map(|e| (e.offset, e.index));

        if let Some((slot, idx)) = reused {
            self.emit_mark_cleanup_active(idx, ctx, code);
            Ok((slot, Some(idx)))
        } else {
            let slot = ctx.alloc_frame(4, 4)?;
            ctx.temp_cleanup_slots.push(slot);
            let idx = ctx.register_temp_cleanup(dtor_idx, slot)?;
            self.emit_mark_cleanup_active(idx, ctx, code);
            Ok((slot, Some(idx)))
        }
    }

    /// Allocates a heap temporary for `sname`, runs `construct` on it while a
    /// free cleanup guards against a throw, then registers it for statement
    /// cleanup. `construct` receives the slot holding the temporary address.
    pub(in crate::codegen) fn compile_guarded_heap_temp(
        &mut self,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
        construct: impl FnOnce(
            &mut Self,
            &mut FunctionContext,
            &mut Vec<u8>,
            u32,
        ) -> Result<(), CompileError>,
    ) -> Result<(), CompileError> {
        let size = i32::try_from(
            self.sema
                .struct_sizes
                .get(sname)
                .copied()
                .ok_or_else(|| self.internal_error("missing struct layout"))?,
        )
        .map_err(|_| self.internal_error("object is too large"))?;
        let temp_ptr_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(temp_ptr_slot, ctx.fp_local, ctx.scratch1, code);

        // Until a temp entry owns it, a throw from construction must free
        // the buffer; subobject cleanups registered later unwind first.
        let free_clean_idx = ctx.register_indirect_free_cleanup(temp_ptr_slot)?;
        self.emit_mark_cleanup_active(free_clean_idx, ctx, code);

        construct(self, ctx, code, temp_ptr_slot)?;

        let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(sname, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, temp_slot);
        ctx.temp_objects
            .push((sname.to_string(), temp_slot, true, clean_idx));
        self.emit_mark_cleanup_inactive(free_clean_idx, ctx, code);

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        Ok(())
    }

    pub(in crate::codegen) fn emit_copy_struct(
        &self,
        sname: &str,
        target_offset: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let size = self
            .sema
            .struct_layouts
            .get(sname)
            .map(|l| l.size)
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        emit_struct_byte_copy(
            size,
            target_offset,
            ByteCopyAddr::Local(ctx.fp_local),
            ByteCopyAddr::Local(ctx.scratch1),
            code,
        );
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ByteCopyAddr {
    Local(u32),
    Slot { fp_local: u32, slot: u32 },
}

impl ByteCopyAddr {
    pub fn emit(&self, code: &mut Vec<u8>) {
        match *self {
            ByteCopyAddr::Local(loc) => {
                code.push(OP_LOCAL_GET);
                write_u32(code, loc);
            }
            ByteCopyAddr::Slot { fp_local, slot } => {
                Codegen::emit_slot_load(slot, fp_local, code);
            }
        }
    }
}

/// Copies `size` bytes from `src` to `dst` with `dst_offset`.
pub(crate) fn emit_struct_byte_copy(
    size: usize,
    dst_offset: u32,
    dst: ByteCopyAddr,
    src: ByteCopyAddr,
    code: &mut Vec<u8>,
) {
    if size == 0 {
        return;
    }
    dst.emit(code);
    if dst_offset != 0 {
        code.push(OP_I32_CONST);
        write_i32(code, dst_offset as i32);
        code.push(OP_I32_ADD);
    }
    src.emit(code);
    code.push(OP_I32_CONST);
    write_i32(code, size as i32);
    // WebAssembly bulk memory: memory.copy (0xFC 0x0A 0x00 0x00)
    code.push(0xFC);
    code.push(0x0A);
    code.push(0x00);
    code.push(0x00);
}
