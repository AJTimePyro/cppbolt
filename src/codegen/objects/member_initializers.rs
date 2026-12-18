//! Member initializer lowering.

use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_struct_field_init(
        &mut self,
        sname: &str,
        fld_offset: usize,
        init_args: Option<&[Expr]>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some([only]) = init_args
            && self.try_compile_elided_member_init(sname, fld_offset, only, ctx, code)?
        {
            return Ok(());
        }
        let arg_types: Vec<Type> = init_args
            .map(|args| args.iter().map(|a| self.get_expr_type(a, ctx)).collect())
            .unwrap_or_default();
        let ctor = self
            .find_constructor_sig_with_args(sname, &arg_types, init_args)
            .filter(|(_, sig)| !sig.qualifiers.is_deleted);
        if let Some((ctor_idx, sig)) = ctor {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            code.push(OP_I32_CONST);
            write_i32(code, fld_offset as i32);
            code.push(OP_I32_ADD);
            let empty = [];
            let args = init_args.unwrap_or(&empty);
            self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), args, ctx, code)?;
        } else if let Some([only]) = init_args
            && matches!(
            arg_types[0].clean_type(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
            )
            && !self.is_struct_lvalue(only, ctx)
            && !self.is_expr_xvalue(only, ctx)
            && !matches!(
                only,
                Expr::Call { callee, .. }
                    if matches!(&**callee, Expr::Identifier(n)
                        if QualifiedName::new(n).matches(QualifiedName::new(sname)))
            )
        {
            return self.relocate_member_prvalue(sname, fld_offset, only, ctx, code);
        } else if let Some(args) = init_args
            && args.len() == 1
            && matches!(
            arg_types[0].clean_type(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
            )
        {
            let size = self
                .sema
                .struct_layouts
                .get(sname)
                .map(|l| l.size)
                .ok_or_else(|| self.internal_error("missing struct layout"))?;
            self.compile_lvalue_addr(&args[0], ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            super::cleanup::emit_struct_byte_copy(
                size,
                fld_offset as u32,
                super::cleanup::ByteCopyAddr::Local(0), // this
                super::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                code,
            );
        } else if let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
            && let Some(args) = init_args
        {
            self.emit_field_initializers(&layout, args, fld_offset as u32, ctx, code)?;
        }
        Ok(())
    }

    /// Relocates a returned same-class prvalue into the member. The heap
    /// buffer that holds it is freed and its cleanup abandoned, so the object
    /// is destroyed only once, through the member.
    fn relocate_member_prvalue(
        &mut self,
        sname: &str,
        fld_offset: usize,
        arg: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let size = self
            .sema
            .struct_layouts
            .get(sname)
            .map(|l| l.size)
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        let temp_count_before = ctx.temp_objects.len();
        self.compile_expr(arg, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        super::cleanup::emit_struct_byte_copy(
            size,
            fld_offset as u32,
            super::cleanup::ByteCopyAddr::Local(0), // this
            super::cleanup::ByteCopyAddr::Local(ctx.scratch1),
            code,
        );
        // Only a buffer this expression registered is ours to release: an
        // lvalue argument owns no temporary, and freeing its address corrupts
        // the heap. A comma or ternary operand can register a temporary that
        // is not the result, so compare the address before freeing.
        let registered: Vec<_> = ctx.temp_objects[temp_count_before..].to_vec();
        for (_, slot, _, clean_idx) in registered {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            Self::emit_slot_load(slot, ctx.fp_local, code);
            code.push(OP_I32_EQ);
            code.push(OP_IF);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
            if let Some(idx) = clean_idx {
                self.emit_mark_cleanup_inactive(idx, ctx, code);
            }
            Self::emit_slot_zero(slot, ctx.fp_local, code);
            code.push(OP_END);
        }
        Ok(())
    }

    /// Initializes a class member in place from a same-class prvalue.
    ///
    /// C++17 guarantees elision here, so no copy or move constructor is
    /// selected; the prvalue is constructed directly at the member address.
    /// Returns false when the argument is not a same-class prvalue.
    fn try_compile_elided_member_init(
        &mut self,
        sname: &str,
        fld_offset: usize,
        arg: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let arg_ty = self.get_expr_type(arg, ctx);
        let is_same = matches!(
            arg_ty.clean_type(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
        );
        if !is_same || self.is_struct_lvalue(arg, ctx) {
            return Ok(false);
        }
        let elements = match arg {
            Expr::Call { callee, args, .. }
                if matches!(
                    &**callee,
                    Expr::Identifier(n)
                        if QualifiedName::new(n).matches(QualifiedName::new(sname))
                ) =>
            {
                args
            }
            Expr::TypedInitList { elements, .. } => elements,
            _ => return Ok(false),
        };
        let slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, 0); // this
        code.push(OP_I32_CONST);
        write_i32(code, fld_offset as i32);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(slot, ctx.fp_local, ctx.scratch1, code);
        self.compile_struct_value_ctor(sname, slot, elements, ctx, code)?;
        Ok(true)
    }

    pub(in crate::codegen) fn compile_array_member_init(
        &mut self,
        (fld_offset, elem_ty, count, list): (usize, &Type, usize, &[Expr]),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let elem_size = u32::try_from(elem_ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("member is too large"))?;
        for i in 0..count {
            let elem_offset = (fld_offset as u32)
                .checked_add(
                    (i as u32)
                        .checked_mul(elem_size)
                        .ok_or_else(|| self.internal_error("member is too large"))?,
                )
                .ok_or_else(|| self.internal_error("member is too large"))?;
            if let Type::Struct(sname) = elem_ty.strip_const() {
                let item_args = list.get(i).map(|item| match item {
                    Expr::InitializerList { elements, .. }
                    | Expr::TypedInitList { elements, .. } => elements.as_slice(),
                    _ => std::slice::from_ref(item),
                });
                self.compile_struct_field_init(sname, elem_offset as usize, item_args, ctx, code)?;
            } else {
                code.push(OP_LOCAL_GET);
                write_u32(code, 0); // this
                if let Some(item) = list.get(i) {
                    let item_ty = self.get_expr_type(item, ctx);
                    self.compile_expr(item, ctx, code)?;
                    self.emit_conversion(&item_ty, elem_ty, code);
                } else {
                    self.emit_zero_value(elem_ty, code);
                }
                self.emit_store(elem_ty, elem_offset, code);
            }
        }
        Ok(())
    }

    pub(in crate::codegen) fn compile_member_init_expr(
        &mut self,
        fld: &crate::sema::StructField,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Array(elem_ty, count) = fld.ty.strip_const()
            && args.len() > 1
        {
            self.compile_array_member_init((fld.offset, elem_ty, *count, args), ctx, code)?;
            return Ok(());
        }
        if fld.ty.is_reference() {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            self.compile_lvalue_addr(&args[0], ctx, code)?;
            self.emit_store(&fld.ty, fld.offset as u32, code);
        } else if let Type::Array(elem_ty, count) = fld.ty.strip_const() {
            let init_list = match &args[0] {
                Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                    Some(elements.as_slice())
                }
                _ => None,
            };
            if let Some(list) = init_list {
                self.compile_array_member_init((fld.offset, elem_ty, *count, list), ctx, code)?;
            } else {
                self.compile_expr(&args[0], ctx, code)?;
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                let size = fld.ty.size_of(&self.sema.struct_sizes);
                super::cleanup::emit_struct_byte_copy(
                    size,
                    fld.offset as u32,
                    super::cleanup::ByteCopyAddr::Local(0),
                    super::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                    code,
                );
            }
        } else {
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            let expr = super::constructors::unpack_single_element_init(&args[0]);
            let item_ty = self.get_expr_type(expr, ctx);
            self.compile_expr(expr, ctx, code)?;
            self.emit_conversion(&item_ty, &fld.ty, code);
            self.emit_store(&fld.ty, fld.offset as u32, code);
        }
        Ok(())
    }
}
