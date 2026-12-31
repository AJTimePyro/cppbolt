//! Lowering of aggregate initializers for local variables.

use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_aggregate_local(
        &mut self,
        ty: &Type,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Expr::InitializerList { elements: list, .. }
        | Expr::TypedInitList { elements: list, .. } = init
        {
            if list.is_empty() && !matches!(ty.strip_const(), Type::Struct(_) | Type::Array(_, _)) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                self.emit_zero_value(ty, code);
                self.emit_store(ty, offset, code);
                return Ok(());
            }
            // A reference member keeps the braced form: it carries the
            // referent type, so unwrapping it would lose the class.
            let reference_braced = ty.is_reference()
                && matches!(init, Expr::TypedInitList { ty: inner, .. }
                    if matches!(inner.strip_const(), Type::Struct(_)));
            if list.len() == 1
                && !reference_braced
                && !matches!(ty.strip_const(), Type::Struct(_) | Type::Array(_, _))
            {
                return self.compile_aggregate_local(ty, &list[0], offset, ctx, code);
            }
        }

        if let Type::Struct(sname) = ty.strip_const() {
            if self.sema.is_initializer_list_type(ty)
                && matches!(
                    init,
                    Expr::InitializerList { .. } | Expr::TypedInitList { .. }
                )
            {
                let elements: &[Expr] = match init {
                    Expr::InitializerList { elements, .. }
                    | Expr::TypedInitList { elements, .. } => elements,
                    _ => &[],
                };
                return self.compile_initializer_list_local(ty, elements, offset, ctx, code);
            }
            return self.compile_aggregate_struct(sname, init, offset, ctx, code);
        }

        if let (
            Type::Array(_, _),
            Expr::InitializerList { elements: list, .. }
            | Expr::TypedInitList { elements: list, .. },
        ) = (ty.strip_const(), init)
        {
            let mark = ctx.aggregate_cleanups.len();
            self.compile_aggregate_array(ty, list, offset, ctx, code)?;
            let done = ctx.aggregate_cleanups.split_off(mark);
            self.emit_deactivate_cleanups(done, ctx, code);
            return Ok(());
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        self.compile_field_init_value(ty, init, ctx, code)?;
        self.emit_store(ty, offset, code);
        Ok(())
    }

    pub(in crate::codegen) fn compile_aggregate_struct(
        &mut self,
        sname: &str,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Exact match only here (unlike the QualifiedName matches below):
        // compile_aggregate_struct_call looks constructors up by sname, so
        // a loosely-matched qualified callee silently skips construction
        // when the short name misses the registry (broke deque::insert).
        if let Expr::Call { callee, args, .. } = init
            && matches!(&**callee, Expr::Identifier(name) if name == sname)
        {
            return self.compile_aggregate_struct_call(sname, args, offset, ctx, code);
        }
        if let Expr::InitializerList { elements: list, .. }
        | Expr::TypedInitList { elements: list, .. } = init
        {
            return self.compile_aggregate_struct_list(sname, list, offset, ctx, code);
        }
        self.compile_aggregate_struct_value(sname, init, offset, ctx, code)
    }

    pub(in crate::codegen) fn compile_aggregate_struct_call(
        &mut self,
        sname: &str,
        args: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let arg_types: Vec<Type> = args
            .iter()
            .map(|arg| self.get_expr_type(arg, ctx))
            .collect();
        // A single argument of the same class is copy initialization: the
        // copy constructor runs for an lvalue, and a prvalue initializes the
        // object directly.
        if let [only] = args
            && matches!(arg_types[0].strip_const(), Type::Struct(other) if QualifiedName::new(other).matches(QualifiedName::new(sname)))
        {
            return self.compile_aggregate_struct_value(sname, only, offset, ctx, code);
        }
        let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(sname, &arg_types, Some(args))
        else {
            return Ok(());
        };
        self.emit_local_address(offset, ctx, code);
        self.emit_ctor_call((ctor_idx, &sig), args, ctx, code)?;
        Ok(())
    }

    pub(in crate::codegen) fn compile_aggregate_struct_list(
        &mut self,
        sname: &str,
        list: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if self.try_compile_aggregate_ctor(sname, list, offset, ctx, code)? {
            return Ok(());
        }
        if let Some(layout) = self.sema.struct_layouts.get(sname).cloned() {
            let mut field_idx = 0;
            let mut cursor = InitCursor { list, idx: 0 };
            let scope_mark = ctx.aggregate_cleanups.len();
            for (base_name, base_off) in &layout.base_offsets {
                if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned() {
                    let base_field_count = base_layout.fields.len();
                    // Sema only admits braced base initializers today.
                    if matches!(
                        cursor.peek(),
                        Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
                    ) && let Some(base_item) = cursor.next()
                    {
                        let base_ty = Type::Struct(base_name.clone());
                        let base_local_offset = offset
                            .checked_add(*base_off as u32)
                            .ok_or_else(|| self.internal_error("object is too large"))?;
                        let mark = ctx.aggregate_cleanups.len();
                        self.compile_aggregate_local(
                            &base_ty,
                            base_item,
                            base_local_offset,
                            ctx,
                            code,
                        )?;
                        self.finish_aggregate_subobject(
                            &base_ty,
                            base_local_offset,
                            mark,
                            ctx,
                            code,
                        )?;
                        field_idx += base_field_count;
                    }
                }
            }
            while field_idx < layout.fields.len() {
                let fld = &layout.fields[field_idx];
                let field_offset = offset
                    .checked_add(fld.offset as u32)
                    .ok_or_else(|| self.internal_error("object is too large"))?;
                if !cursor.is_empty() {
                    self.compile_aggregate_field_elided(
                        &fld.ty,
                        &mut cursor,
                        field_offset,
                        ctx,
                        code,
                    )?;
                } else {
                    self.compile_aggregate_default_field(fld, field_offset, ctx, code)?;
                }
                field_idx += 1;
            }
            let done = ctx.aggregate_cleanups.split_off(scope_mark);
            self.emit_deactivate_cleanups(done, ctx, code);
        }
        Ok(())
    }

    fn try_compile_aggregate_ctor(
        &mut self,
        sname: &str,
        list: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        if !list.is_empty()
            && let Some((ctor_idx, sig, call_args)) = self.resolve_ilist_ctor_args(sname, list, ctx)
        {
            self.emit_local_address(offset, ctx, code);
            self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), &call_args, ctx, code)?;
            return Ok(true);
        }
        // Aggregates with no user-declared constructors must not route a
        // brace-enclosed member list through a synthesized copy/move ctor.
        if self.sema.is_cxx17_aggregate(sname)
            && matches!(
                list.first(),
                Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
            )
        {
            return Ok(false);
        }
        let arg_types: Vec<Type> = list
            .iter()
            .map(|arg| self.get_expr_type(arg, ctx))
            .collect();
        let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(sname, &arg_types, Some(list))
        else {
            return Ok(false);
        };
        self.emit_local_address(offset, ctx, code);
        self.compile_call_arguments_from(
            list,
            (&sig.param_types, sig.qualifiers.is_variadic),
            1,
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, ctor_idx);
        Ok(true)
    }

    /// Initializes one aggregate field that had no initializer clause: from
    /// its default member initializer, or zeroed.
    fn compile_aggregate_default_field(
        &mut self,
        fld: &crate::sema::StructField,
        field_offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Some(default_init) = &fld.default_init else {
            return self.emit_zero_local(&fld.ty, field_offset, ctx, code);
        };
        let mark = ctx.aggregate_cleanups.len();
        self.compile_aggregate_local(&fld.ty, default_init, field_offset, ctx, code)?;
        self.finish_aggregate_subobject(&fld.ty, field_offset, mark, ctx, code)
    }

    pub(in crate::codegen) fn compile_aggregate_field_elided(
        &mut self,
        target_ty: &Type,
        cursor: &mut InitCursor<'_>,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if cursor.is_empty() {
            return self.emit_zero_local(target_ty, offset, ctx, code);
        }
        let mark = ctx.aggregate_cleanups.len();
        let next = cursor.peek();
        let has_braces = matches!(
            next,
            Some(Expr::InitializerList { .. } | Expr::TypedInitList { .. })
        );
        if let Type::Array(elem_ty, len) = target_ty.strip_const()
            && (!has_braces
                || next.is_some_and(|item| self.sema.is_subaggregate_element_init(elem_ty, item)))
        {
            let elem_size = elem_ty.size_of(&self.sema.struct_sizes) as u32;
            for i in 0..*len {
                let elem_offset = offset
                    .checked_add((i as u32) * elem_size)
                    .ok_or_else(|| self.internal_error("object is too large"))?;
                self.compile_aggregate_field_elided(elem_ty, cursor, elem_offset, ctx, code)?;
            }
            return Ok(());
        }
        if has_braces && let Some(item) = cursor.next() {
            if let (
                Type::Array(_, _),
                Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. },
            ) = (target_ty.strip_const(), item)
            {
                self.compile_aggregate_array(target_ty, elements, offset, ctx, code)?;
                return Ok(());
            }
            self.compile_aggregate_local(target_ty, item, offset, ctx, code)?;
            return self.finish_aggregate_subobject(target_ty, offset, mark, ctx, code);
        }
        if let Type::Struct(sname) = target_ty.strip_const()
            && self.sema.is_cxx17_aggregate(sname)
            && let Some(layout) = self.sema.struct_layouts.get(sname).cloned()
        {
            for fld in &layout.fields {
                let fld_offset = offset
                    .checked_add(fld.offset as u32)
                    .ok_or_else(|| self.internal_error("object is too large"))?;
                self.compile_aggregate_field_elided(&fld.ty, cursor, fld_offset, ctx, code)?;
            }
            return self.finish_aggregate_subobject(target_ty, offset, mark, ctx, code);
        }
        if let Some(item) = cursor.next() {
            self.compile_aggregate_local(target_ty, item, offset, ctx, code)?;
        } else {
            self.emit_zero_local(target_ty, offset, ctx, code)?;
        }
        self.finish_aggregate_subobject(target_ty, offset, mark, ctx, code)
    }

    pub(in crate::codegen) fn emit_default_ctor_call(
        &mut self,
        sname: &str,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let Some((ctor_idx, sig)) = self.find_constructor_sig(sname, &[]) else {
            return Ok(false);
        };
        self.emit_local_address(offset, ctx, code);
        self.emit_ctor_call((ctor_idx, &sig), &[], ctx, code)?;
        Ok(true)
    }

    pub(in crate::codegen) fn compile_aggregate_struct_value(
        &mut self,
        sname: &str,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let init_ty = self.get_expr_type(init, ctx);
        if matches!(
        init_ty.strip_const().strip_reference(),
        Type::Struct(other) if QualifiedName::new(other).matches(QualifiedName::new(sname))
        ) {
            let is_rvalue = self.is_expr_xvalue(init, ctx);
            let is_const = init_ty.strip_reference().is_const();
            if is_rvalue {
                if let Some(ctor_idx) = self.find_move_constructor(sname, true) {
                    return self.emit_init_ctor_call(ctor_idx, init, offset, ctx, code);
                }
                if let Some(ctor_idx) = self.find_copy_constructor(sname, is_const) {
                    return self.emit_init_ctor_call(ctor_idx, init, offset, ctx, code);
                }
                return self.emit_init_struct_copy(sname, init, offset, ctx, code);
            }
            if self.is_struct_lvalue(init, ctx) {
                if let Some(ctor_idx) = self.find_copy_constructor(sname, is_const) {
                    return self.emit_init_ctor_call(ctor_idx, init, offset, ctx, code);
                }
                return self.emit_init_struct_copy(sname, init, offset, ctx, code);
            }
            return self.emit_init_prvalue_copy(sname, init, offset, ctx, code);
        }

        let arg_types = vec![init_ty.clone()];
        if let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(sname, &arg_types, Some(std::slice::from_ref(init)))
        {
            self.emit_local_address(offset, ctx, code);
            self.emit_ctor_call((ctor_idx, &sig), std::slice::from_ref(init), ctx, code)?;
            return Ok(());
        }
        Err(CompileError::new(
            format!(
                "Cannot initialize struct '{}' with value of type {:?}",
                sname, init_ty
            ),
            self.current_line,
            self.current_col,
        ))
    }

    fn emit_init_ctor_call(
        &mut self,
        ctor_idx: u32,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.emit_local_address(offset, ctx, code);
        self.compile_lvalue_addr(init, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, ctor_idx);
        Ok(())
    }

    fn emit_init_struct_copy(
        &mut self,
        sname: &str,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        self.compile_lvalue_addr(init, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        self.emit_copy_struct(sname, offset, ctx, code)
    }

    fn emit_init_prvalue_copy(
        &mut self,
        sname: &str,
        init: &Expr,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let temp_count_before = ctx.temp_objects.len();
        self.compile_expr(init, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        self.emit_copy_struct(sname, offset, ctx, code)?;
        // The bytes were relocated into the local: the source object is
        // abandoned, so its cleanup must not destroy it again on unwind.
        self.hand_off_prvalue_temp(ctx.scratch1, temp_count_before, ctx, code);
        Ok(())
    }

    pub(in crate::codegen) fn compile_aggregate_array(
        &mut self,
        array_ty: &Type,
        list: &[Expr],
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Type::Array(elem_ty, total_count) = array_ty.strip_const() else {
            return Ok(());
        };
        let elem_size = u32::try_from(elem_ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("array is too large"))?;
        let mut cursor = InitCursor { list, idx: 0 };
        for i in 0..*total_count {
            let item_offset = offset
                .checked_add(
                    (i as u32)
                        .checked_mul(elem_size)
                        .ok_or_else(|| self.internal_error("array is too large"))?,
                )
                .ok_or_else(|| self.internal_error("array is too large"))?;
            self.compile_aggregate_field_elided(elem_ty, &mut cursor, item_offset, ctx, code)?;
        }
        Ok(())
    }
}

pub(in crate::codegen) struct InitCursor<'a> {
    pub(in crate::codegen) list: &'a [Expr],
    pub(in crate::codegen) idx: usize,
}

impl<'a> InitCursor<'a> {
    pub(in crate::codegen) fn is_empty(&self) -> bool {
        self.idx >= self.list.len()
    }

    pub(in crate::codegen) fn peek(&self) -> Option<&'a Expr> {
        self.list.get(self.idx)
    }

    pub(in crate::codegen) fn next(&mut self) -> Option<&'a Expr> {
        let item = self.list.get(self.idx)?;
        self.idx += 1;
        Some(item)
    }
}
