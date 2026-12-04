use super::emit_context::ArrayDeallocInfo;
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
        if args.len() == 3 {
            self.compile_expr(&args[0], ctx, code)?;
            self.emit_conversion(&sz_ty, &Type::UnsignedInt, code);
            self.compile_expr(&args[1], ctx, code)?;
            self.compile_expr(&args[2], ctx, code)?;
            code.push(OP_DROP);
            if self
                .func_indices
                .contains_key("__cppbolt_default_allocate_aligned_nothrow")
            {
                code.push(OP_CALL);
                write_u32(
                    code,
                    self.func_indices["__cppbolt_default_allocate_aligned_nothrow"],
                );
            } else {
                code.push(OP_DROP);
                code.push(OP_CALL);
                write_u32(code, self.func_indices["malloc"]);
            }
            return Ok(());
        }
        let tag_ty = self.get_expr_type(&args[1], ctx);
        let is_align = matches!(tag_ty.strip_const().strip_reference(),
                Type::Struct(n) | Type::Enum(n) if n.contains("align_val_t"));
        self.compile_expr(&args[0], ctx, code)?;
        self.emit_conversion(&sz_ty, &Type::UnsignedInt, code);
        self.compile_expr(&args[1], ctx, code)?;
        if is_align
            && self
                .func_indices
                .contains_key("__cppbolt_default_allocate_aligned")
        {
            code.push(OP_CALL);
            write_u32(
                code,
                self.func_indices["__cppbolt_default_allocate_aligned"],
            );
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
    /// Lowers an explicit deallocation call, preserving tag arguments and
    /// recovering the original allocation identity for aligned storage.
    pub(super) fn emit_tagged_dealloc(
        &mut self,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Default array deallocation delegates to scalar delete.
        if name == "operator delete[]" && args.len() == 1 {
            let ptr_ty = Type::Pointer(Box::new(Type::Void));
            if let Some((idx, _)) = self.find_user_allocation("operator delete", &[ptr_ty]) {
                self.compile_expr(&args[0], ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, idx);
                return Ok(());
            }
            return self.compile_implicit_alloc_call("operator delete", args, ctx, code);
        }
        let tags: Vec<Type> = args[1..]
            .iter()
            .map(|a| self.get_expr_type(a, ctx))
            .collect();
        let aligned = tags.iter().any(|t| {
            matches!(t.strip_const().strip_reference(),
                    Type::Struct(n) | Type::Enum(n) if n.contains("align_val_t"))
        });
        let arg_types: Vec<Type> = std::iter::once(Type::Pointer(Box::new(Type::Void)))
            .chain(tags.iter().cloned())
            .collect();
        if let Some((idx, sig)) = self.find_user_allocation(name, &arg_types) {
            self.compile_call_arguments_and_deactivate_byval(args, &sig.param_types, 0, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, idx);
            return Ok(());
        }
        self.compile_expr(&args[0], ctx, code)?;
        for (a, t) in args[1..].iter().zip(&tags) {
            self.compile_expr(a, ctx, code)?;
            if !matches!(t, Type::Void) {
                code.push(OP_DROP);
            }
        }
        let target = {
            if aligned {
                self.func_indices
                    .get("__cppbolt_aligned_deallocate")
                    .copied()
            } else {
                self.func_indices.get("free").copied()
            }
        };
        code.push(OP_CALL);
        write_u32(code, target.unwrap_or(self.func_indices["free"]));
        Ok(())
    }

    pub(super) fn emit_scalar_allocation(
        &mut self,
        ty: &Type,
        align: i32,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ordinary = self.find_alloc_func(ty, (false, is_global), &[], &[]);
        let (idx, pass_align) = if align <= 8 {
            (
                ordinary.map_or(self.func_indices["malloc"], |(idx, _)| idx),
                false,
            )
        } else if let Some((idx, sig)) = ordinary
            .filter(|(_, sig)| sig.declaring_class.is_some())
            .or_else(|| {
                let align_ty = Type::Enum("align_val_t".to_string());
                self.find_user_aligned_alloc("operator new", &[Type::UnsignedInt, align_ty])
            })
        {
            (idx, sig.param_types.len() == 2)
        } else if let Some(&idx) = self.func_indices.get("__cppbolt_aligned_allocate") {
            (idx, true)
        } else {
            return self.emit_inline_aligned_alloc(align, false, ctx, code);
        };
        if pass_align {
            code.push(OP_I32_CONST);
            write_i32(code, align);
        }
        code.push(OP_CALL);
        write_u32(code, idx);
        Ok(())
    }

    pub(super) fn find_alloc_func(
        &self,
        ty: &Type,
        flags: (bool, bool),
        placement: &[Expr],
        placement_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        let sig = self
            .sema
            .resolve_new_allocation_sig(ty, flags, placement, placement_types, ExprPos::default())
            .ok()??;
        let idx = *self.func_indices.get(&sig.mangled_name)?;
        Some((idx, sig))
    }

    /// Size of the compiler-generated array header: the count cookie plus any
    /// padding needed to align the first element.
    pub(super) fn array_header(align: usize) -> i32 {
        align.max(4) as i32
    }

    /// Deallocates an array from its allocation result and total size slots.
    /// User aligned replacements are selected ahead of the default helpers so
    /// the compiler never assumes they carry its private metadata.
    pub(super) fn emit_array_deallocate_from_slot(
        &self,
        inner: &Type,
        info: ArrayDeallocInfo,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let ArrayDeallocInfo {
            size_slot,
            base_slot,
            nothrow,
            is_global,
        } = info;
        if inner.align_of(&self.sema.struct_aligns) > 8 {
            self.emit_aligned_array_deallocate(inner, info, ctx, code);
            return;
        }
        let nothrow_ty = Type::Struct("std::nothrow_t".to_string());
        let nt = if nothrow {
            self.find_user_allocation(
                "operator delete[]",
                &[Type::Pointer(Box::new(Type::Void)), nothrow_ty],
            )
        } else {
            None
        };
        if let Some((idx, _)) = nt {
            Self::emit_slot_load(base_slot, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_CALL);
            write_u32(code, idx);
            return;
        }
        Self::emit_slot_load(base_slot, ctx.fp_local, code);
        if let Some((del_idx, del_sig)) = self.find_dealloc_func(inner, (true, is_global), &[]) {
            if del_sig.param_types.len() == 2 {
                Self::emit_slot_load(size_slot, ctx.fp_local, code);
            }
            code.push(OP_CALL);
            write_u32(code, del_idx);
        } else {
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
        }
    }

    fn emit_aligned_array_deallocate(
        &self,
        inner: &Type,
        input: ArrayDeallocInfo,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let ArrayDeallocInfo {
            size_slot,
            base_slot,
            nothrow,
            is_global,
        } = input;
        let align = inner.align_of(&self.sema.struct_aligns);
        let nothrow_ty = Type::Struct("std::nothrow_t".to_string());
        let nt = if nothrow {
            self.find_user_allocation(
                "operator delete[]",
                &[
                    Type::Pointer(Box::new(Type::Void)),
                    Type::Enum("align_val_t".to_string()),
                    nothrow_ty,
                ],
            )
        } else {
            None
        };
        let class = if is_global {
            None
        } else {
            self.find_class_aligned_array_delete(inner, false)
                .or_else(|| self.find_class_aligned_array_delete(inner, true))
                .or_else(|| {
                    self.find_dealloc_func(inner, (true, false), &[])
                        .filter(|(_, sig)| sig.declaring_class.is_some())
                })
        };
        if let Some((idx, sig)) = nt
            .or(class)
            .or_else(|| self.find_user_aligned_array_delete(true))
            .or_else(|| self.find_user_aligned_array_delete(false))
        {
            Self::emit_slot_load(base_slot, ctx.fp_local, code);
            for param in &sig.param_types[1..] {
                let spelling = param.to_c_type();
                if spelling.contains("align_val_t") {
                    code.push(OP_I32_CONST);
                    write_i32(code, align as i32);
                } else if spelling.contains("nothrow_t") {
                    code.push(OP_I32_CONST);
                    write_i32(code, 0);
                } else {
                    Self::emit_slot_load(size_slot, ctx.fp_local, code);
                }
            }
            code.push(OP_CALL);
            write_u32(code, idx);
        } else if let Some(&idx) = self.func_indices.get("__cppbolt_aligned_deallocate") {
            Self::emit_slot_load(base_slot, ctx.fp_local, code);
            code.push(OP_CALL);
            write_u32(code, idx);
        } else {
            Self::emit_slot_load(base_slot, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, 4);
            code.push(OP_I32_SUB);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, 0);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
        }
    }

    /// Aligns a raw allocation at the call boundary when <new> is absent. The
    /// raw pointer is stored just before the aligned result for deallocation.
    pub(super) fn emit_inline_aligned_alloc(
        &mut self,
        align: i32,
        nothrow: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, align + 3);
        code.push(OP_I32_ADD);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        if nothrow {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_IF);
            code.push(TYPE_I32);
        } else {
            self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_CONST);
        write_i32(code, 4);
        code.push(OP_I32_ADD);
        code.push(OP_I32_CONST);
        write_i32(code, align - 1);
        code.push(OP_I32_ADD);
        code.push(OP_I32_CONST);
        write_i32(code, -align);
        code.push(OP_I32_AND);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, 4);
        code.push(OP_I32_SUB);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        if nothrow {
            code.push(OP_ELSE);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_END);
        }
        Ok(())
    }

    pub(super) fn emit_selected_placement_alloc(
        &mut self,
        ty: &Type,
        placement: &[Expr],
        (alloc_idx, alloc_sig): (u32, &FunctionSig),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("object is too large"))?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        let mut param_index = 1;
        if alloc_sig.param_types.get(1).is_some_and(|p| {
            matches!(p.strip_const().strip_reference(), Type::Struct(n) | Type::Enum(n)
                    if n.contains("align_val_t"))
        }) {
            code.push(OP_I32_CONST);
            write_i32(code, ty.align_of(&self.sema.struct_aligns) as i32);
            param_index = 2;
        }
        self.compile_call_arguments_and_deactivate_byval(
            placement,
            &alloc_sig.param_types,
            param_index,
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, alloc_idx);
        Ok(param_index == 2)
    }

    pub(super) fn emit_placement_alloc_fallback(
        &mut self,
        ty: &Type,
        arg: &Expr,
        tag_ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        if !tag_ty.to_c_type().contains("nothrow_t") {
            self.compile_expr(arg, ctx, code)?;
            return Ok(false);
        }
        let size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("object is too large"))?;
        let align = ty.align_of(&self.sema.struct_aligns) as i32;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        if align > 8
            && let Some((idx, sig)) = self.find_user_allocation(
                "operator new",
                &[
                    Type::UnsignedInt,
                    Type::Enum("align_val_t".to_string()),
                    tag_ty.clone(),
                ],
            )
        {
            code.push(OP_I32_CONST);
            write_i32(code, align);
            self.compile_call_arg(arg, sig.param_types.get(2), ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, idx);
            return Ok(true);
        }
        self.compile_expr(arg, ctx, code)?;
        code.push(OP_DROP);
        let idx = if align > 8 {
            if let Some(&idx) = self
                .func_indices
                .get("__cppbolt_default_allocate_aligned_nothrow")
            {
                code.push(OP_I32_CONST);
                write_i32(code, align);
                idx
            } else {
                self.emit_inline_aligned_alloc(align, true, ctx, code)?;
                return Ok(true);
            }
        } else {
            self.func_indices
                .get("__cppbolt_default_allocate_nothrow")
                .copied()
                .unwrap_or(self.func_indices["malloc"])
        };
        code.push(OP_CALL);
        write_u32(code, idx);
        Ok(align > 8)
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
