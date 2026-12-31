//! Member initializer lowering.

use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_struct_field_init(
        &mut self,
        sname: &str,
        fld_offset: usize,
        init_args: Option<&[Expr]>,
        is_brace: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // A doubly wrapped list (outer field type, inner
        // initializer_list) is list-init, not ctor arguments; the
        // generic ctor search mis-selects the copy constructor for it.
        if let Some([only]) = init_args
            && matches!(
                only,
                Expr::TypedInitList { elements, .. }
                    if matches!(
                        elements.as_slice(),
                        [Expr::TypedInitList { ty: inner, .. }]
                            if self
                                .sema
                                .extract_initializer_list_element_type(inner)
                                .is_some()
                    )
            )
            && self.try_compile_ilist_field_init(
                sname,
                fld_offset,
                Self::deepest_init_elements(only),
                ctx,
                code,
            )?
        {
            return Ok(());
        }
        if let Some([only]) = init_args
            && self.try_compile_elided_member_init(sname, fld_offset, only, ctx, code)?
        {
            return Ok(());
        }
        let arg_types: Vec<Type> = init_args
            .map(|args| args.iter().map(|a| self.get_expr_type(a, ctx)).collect())
            .unwrap_or_default();
        // get_expr_type falls back to Int for alias-spelled ctor calls;
        // recover the constructed class for viability checks.
        let eff_types: Vec<Type> = init_args
            .map(|args| {
                args.iter()
                    .zip(arg_types.iter())
                    .map(|(a, ty)| match self.call_class_type(a) {
                        Some(class_ty) if matches!(ty, Type::Int) => class_ty,
                        _ => ty.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let ilist_viable = match (init_args, self.sema.initializer_list_param_type(sname)) {
            (Some(args), Some(list_ty)) if !args.is_empty() => self
                .sema
                .extract_initializer_list_element_type(&list_ty)
                .is_some_and(|elem| {
                    eff_types
                        .iter()
                        .zip(args.iter())
                        .all(|(ty, a)| self.sema.can_copy_init_assign(&elem, ty, Some(a)))
                }),
            _ => false,
        };
        // List-initialization prefers an initializer_list constructor
        // whenever every element converts to its element type; a paren
        // mem-init never selects one.
        if is_brace
            && ilist_viable
            && let Some(args) = init_args
            && self.try_compile_ilist_field_init(sname, fld_offset, args, ctx, code)?
        {
            return Ok(());
        }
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
            let flat = init_args.unwrap_or(&empty);
            // Brace mem-init args arrive flattened; an initializer_list
            // constructor needs them wrapped back into a TypedInitList.
            // A single already-typed list argument (`v(il)`) passes
            // through unwrapped instead of becoming one element.
            let wrapped;
            let args = match sig.param_types.get(1) {
                Some(param)
                    if self
                        .sema
                        .extract_initializer_list_element_type(param)
                        .is_some()
                        && !self.is_already_typed_list(flat, param, ctx) =>
                {
                    let elems = match flat {
                        [only] if matches!(only, Expr::TypedInitList { .. }) => {
                            Self::deepest_init_elements(only)
                        }
                        _ => flat,
                    };
                    wrapped = vec![Expr::TypedInitList {
                        ty: param.strip_reference().strip_const().clone(),
                        elements: elems.to_vec(),
                        pos: flat.first().map_or_else(|| ExprPos::new(0, 0), Expr::pos),
                    }];
                    &wrapped[..]
                }
                _ => flat,
            };
            self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), args, ctx, code)?;
        } else if is_brace
            && let Some(args) = init_args
            && !args.is_empty()
            && self.try_compile_ilist_field_init(sname, fld_offset, args, ctx, code)?
        {
            return Ok(());
        } else if let Some([only]) = init_args
            && matches!(
            arg_types[0].clean_type(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
            )
            && !self.is_struct_lvalue(only, ctx)
            && !self.is_expr_xvalue(only, ctx)
            && !self.is_ctor_call_for(only, sname)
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

    /// Elements of the innermost TypedInitList/InitializerList, descending
    /// single-element wrappers (NSDMI and nested aggregates arrive wrapped).
    fn deepest_init_elements(expr: &Expr) -> &[Expr] {
        match expr {
            Expr::TypedInitList { elements, .. } | Expr::InitializerList { elements, .. }
                if matches!(
                    elements.as_slice(),
                    [Expr::TypedInitList { .. } | Expr::InitializerList { .. }]
                ) =>
            {
                Self::deepest_init_elements(&elements[0])
            }
            Expr::TypedInitList { elements, .. } | Expr::InitializerList { elements, .. } => {
                elements.as_slice()
            }
            _ => &[],
        }
    }

    /// Selects `sname`'s `initializer_list` constructor when every element of
    /// `args` converts to its element type, returning wrapped call arguments
    /// (passing a sole already-typed list through unwrapped).
    pub(in crate::codegen) fn resolve_ilist_ctor_args(
        &self,
        sname: &str,
        args: &[Expr],
        ctx: &FunctionContext,
    ) -> Option<(u32, FunctionSig, Vec<Expr>)> {
        let list_ty = self.sema.initializer_list_param_type(sname)?;
        let elem_ty = self.sema.extract_initializer_list_element_type(&list_ty)?;
        let elems = match args {
            [only]
                if matches!(
                    only,
                    Expr::TypedInitList { .. } | Expr::InitializerList { .. }
                ) =>
            {
                Self::deepest_init_elements(only)
            }
            _ => args,
        };
        let is_already_typed = self.is_already_typed_list(args, &list_ty, ctx);
        if !is_already_typed && !elems.is_empty() {
            let all_convert = elems.iter().all(|a| {
                let raw_ty = self.get_expr_type(a, ctx);
                let eff_ty = match self.call_class_type(a) {
                    Some(class_ty) if matches!(raw_ty, Type::Int) => class_ty,
                    _ => raw_ty,
                };
                self.sema.can_copy_init_assign(&elem_ty, &eff_ty, Some(a))
            });
            if !all_convert {
                return None;
            }
        }
        let (ctor_idx, sig) =
            self.find_constructor_sig_with_args(sname, std::slice::from_ref(&list_ty), None)?;
        if sig.qualifiers.is_deleted {
            return None;
        }
        let call_args = if is_already_typed {
            args.to_vec()
        } else {
            vec![Expr::TypedInitList {
                ty: list_ty,
                elements: elems.to_vec(),
                pos: args.first().map_or_else(|| ExprPos::new(0, 0), Expr::pos),
            }]
        };
        Some((ctor_idx, sig, call_args))
    }

    /// Initializes the member through an initializer_list constructor:
    /// sema rewrites brace mem-init args into a converted TypedInitList;
    /// unrewritten args (single element) arrive flattened, so wrap them
    /// back into the TypedInitList the list-init path (locals) lowers.
    pub(in crate::codegen) fn try_compile_ilist_field_init(
        &mut self,
        sname: &str,
        fld_offset: usize,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let Some((ctor_idx, sig, call_args)) = self.resolve_ilist_ctor_args(sname, args, ctx)
        else {
            return Ok(false);
        };
        code.push(OP_LOCAL_GET);
        write_u32(code, 0); // this
        code.push(OP_I32_CONST);
        write_i32(code, fld_offset as i32);
        code.push(OP_I32_ADD);
        self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), &call_args, ctx, code)?;
        Ok(true)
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
        self.hand_off_prvalue_temp(ctx.scratch1, temp_count_before, ctx, code);
        Ok(())
    }

    /// The class type constructed by a functional-cast call, when the
    /// callee spelling resolves (through aliases) to a known class.
    fn call_class_type(&self, expr: &Expr) -> Option<Type> {
        let Expr::Call { callee, .. } = expr else {
            return None;
        };
        let Expr::Identifier(n) = &**callee else {
            return None;
        };
        let canonical = self.sema.canonical_class_name(n, None);
        if self.sema.struct_layouts.contains_key(&canonical) {
            return Some(Type::Struct(canonical));
        }
        self.sema
            .struct_layouts
            .keys()
            .find(|k| self.name_matches_class(&canonical, k))
            .map(|k| Type::Struct(k.clone()))
    }

    /// Whether `expr` is a functional-cast call naming `sname`'s constructor.
    pub(in crate::codegen) fn is_ctor_call_for(&self, expr: &Expr, sname: &str) -> bool {
        let Expr::Call { callee, .. } = expr else {
            return false;
        };
        let Expr::Identifier(n) = &**callee else {
            return false;
        };
        self.name_matches_class(n, sname)
    }

    /// Whether a source spelling names class `sname`, resolving type
    /// aliases (`std::string`, a typedef) to the canonical class name.
    fn name_matches_class(&self, written: &str, sname: &str) -> bool {
        let canonical = self.sema.canonical_class_name(written, None);
        if QualifiedName::new(&canonical).matches(QualifiedName::new(sname)) {
            return true;
        }
        // Aliases may name a partial specialization (`std::string` ->
        // `basic_string<char>`); accept when the base matches and the
        // alias's arguments lead the field type's arguments.
        fn split(name: &str) -> (&str, &str) {
            match name.find('<') {
                Some(i) if name.ends_with('>') => (&name[..i], &name[i + 1..name.len() - 1]),
                _ => (name, ""),
            }
        }
        let (cbase, cargs) = split(&canonical);
        let (sbase, sargs) = split(sname);
        QualifiedName::new(cbase).matches(QualifiedName::new(sbase))
            && (sargs == cargs
                || sargs
                    .strip_prefix(cargs)
                    .is_some_and(|rest| rest.starts_with(',') || cargs.is_empty()))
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
        // get_expr_type cannot type a functional-cast call through the
        // alias spelling, so a ctor call for this class counts as same.
        // NSDMI arrives as a TypedInitList whose type may still be an
        // uninstantiated TemplateInstance spelling.
        let ctor_call = self.is_ctor_call_for(arg, sname);
        let typed_same = matches!(
            arg,
            Expr::TypedInitList { ty, .. }
                if self.name_matches_class(&ty.to_c_type(), sname)
        );
        let arg_ty = self.get_expr_type(arg, ctx);
        let is_same = ctor_call
            || typed_same
            || matches!(
                arg_ty.clean_type(),
                Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
            );
        if !is_same || self.is_struct_lvalue(arg, ctx) {
            return Ok(false);
        }
        let elements = match arg {
            Expr::Call { args, .. } if ctor_call => args,
            Expr::TypedInitList { elements, .. } => match elements.first() {
                Some(first) if self.is_ctor_call_for(first, sname) => match first {
                    Expr::Call { args, .. } => args.as_slice(),
                    _ => elements.as_slice(),
                },
                _ => elements.as_slice(),
            },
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
                self.compile_struct_field_init(
                    sname,
                    elem_offset as usize,
                    item_args,
                    true,
                    ctx,
                    code,
                )?;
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
        if args.is_empty() {
            // An empty mem-initializer value-initializes the member [class.base.init]/9.
            if let Type::Array(elem_ty, count) = fld.ty.strip_const() {
                return self.compile_array_member_init(
                    (fld.offset, elem_ty, *count, &[]),
                    ctx,
                    code,
                );
            }
            code.push(OP_LOCAL_GET);
            write_u32(code, 0); // this
            self.emit_zero_value(&fld.ty, code);
            self.emit_store(&fld.ty, fld.offset as u32, code);
            return Ok(());
        }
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
            self.compile_converted_value(expr, &fld.ty, ctx, code)?;
            self.emit_store(&fld.ty, fld.offset as u32, code);
        }
        Ok(())
    }
}
