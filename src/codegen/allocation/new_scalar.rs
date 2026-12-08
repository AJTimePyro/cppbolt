//! Scalar object allocation helpers.

use super::NewInitArgs;
use super::new::NewConstructSite;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_scalar_new(
        &mut self,
        ty: &Type,
        init: NewInitArgs<'_>,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let NewInitArgs { args, value_init } = init;
        let size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("object is too large"))?;
        if size <= 0 {
            return Err(self.internal_error("object has no size"));
        }
        let obj_slot = ctx.alloc_frame(4, 4)?;
        let align = ty.align_of(&self.sema.struct_aligns) as i32;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        self.emit_scalar_allocation(ty, align, is_global, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // heap obj ptr
        self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        Self::emit_slot_store(obj_slot, ctx.fp_local, ctx.scratch1, code);
        self.emit_construct_with_delete_guard(
            NewConstructSite {
                ty,
                args,
                obj_slot,
                dealloc: None,
                placement: &[],
                is_global,
                value_init,
            },
            ctx,
            code,
        )?;
        Self::emit_slot_load(obj_slot, ctx.fp_local, code);
        Ok(())
    }
    /// A throwing allocation function reports failure by raising
    /// `std::bad_alloc`. The null result from the underlying allocator is
    /// turned into that exception through the standard library's throw helper.
    pub(in crate::codegen) fn emit_new_null_check(
        &mut self,
        code: &mut Vec<u8>,
        pointer_local: u32,
        ctx: &mut FunctionContext,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, pointer_local);
        code.push(OP_I32_EQZ);
        code.push(OP_IF);
        code.push(0x40);
        self.emit_allocation_exception("std::bad_alloc", ctx, code)?;
        code.push(OP_END);
        Ok(())
    }
}
