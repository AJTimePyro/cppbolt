use super::*;

impl<'a> Codegen<'a> {
    /// Lowers an explicit allocation call with a tag argument (nothrow or
    /// alignment) through the matching default implementation.
    pub(super) fn emit_tagged_alloc(
        &mut self,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let sz_ty = self.get_expr_type(&args[0], ctx);
        let tag_ty = self.get_expr_type(&args[1], ctx);
        let is_align = matches!(tag_ty.strip_const().strip_reference(),
                Type::Struct(n) | Type::Enum(n) if n.contains("align_val_t"));
        self.compile_expr(&args[0], ctx, code)?;
        self.emit_conversion(&sz_ty, &Type::UnsignedInt, code);
        self.compile_expr(&args[1], ctx, code)?;
        if is_align && self.func_indices.contains_key("__cppbolt_aligned_allocate") {
            code.push(OP_CALL);
            write_u32(code, self.func_indices["__cppbolt_aligned_allocate"]);
        } else if self
            .func_indices
            .contains_key("__cppbolt_default_allocate_nothrow")
        {
            code.push(OP_DROP);
            code.push(OP_CALL);
            write_u32(
                code,
                self.func_indices["__cppbolt_default_allocate_nothrow"],
            );
        } else {
            code.push(OP_DROP);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["malloc"]);
        }
        Ok(())
    }
    pub(super) fn find_dealloc_func(
        &self,
        ty: &Type,
        flags: (bool, bool),
        placement_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        let sig = self
            .sema
            .resolve_deallocation_sig(ty, flags.0, flags.1, placement_types)?;
        let idx = *self.func_indices.get(&sig.mangled_name)?;
        Some((idx, sig))
    }
}
