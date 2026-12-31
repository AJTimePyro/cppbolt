//! Constructor overload scoring helpers.

use crate::sema::classes::layout_types::element_struct_name;
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::templates::names::callees::parse_types_list_preserving_std;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::*;

pub(in crate::sema) fn score_copy_init_param(
    param: &Type,
    arg_ty: &Type,
    arg_expr: Option<&Expr>,
) -> Option<usize> {
    let clean_param = param.deref_type()?.strip_all_const();
    let clean_arg = arg_ty.strip_reference().strip_all_const();
    let is_copy_param = match (clean_param, clean_arg) {
        (Type::Struct(p), Type::Struct(a)) => {
            QualifiedName::new(p.as_str()).matches(QualifiedName::new(a.as_str()))
        }
        (p, a) => p == a,
    };
    if !is_copy_param {
        return None;
    }
    let is_lval = crate::sema::overloads::adl::expr_is_lvalue(arg_expr, arg_ty);
    if param.is_rvalue_reference() {
        if is_lval {
            return None;
        }
        Some(1)
    } else if let Some(inner) = param.deref_type() {
        if !inner.is_const() {
            if !is_lval {
                return None;
            }
            Some(1)
        } else {
            Some(if is_lval { 2 } else { 3 })
        }
    } else {
        None
    }
}

impl Sema {
    /// A base mem-initializer may use the unqualified class name even when
    /// the base is registered under its enclosing namespace.
    pub(crate) fn mem_initializer_base(written: &str, canonical: &str, base: &str) -> bool {
        if crate::name::QualifiedName::new(canonical).matches(crate::name::QualifiedName::new(base))
        {
            return true;
        }
        // A written base may omit trailing default template arguments
        // (`std::vector<int>` for `vector<int, allocator<int>>`).
        if let Some((cbase, cargs)) = split_template_call_name(canonical)
            && let Some((bbase, bargs)) = split_template_call_name(base)
            && QualifiedName::new(cbase).matches(QualifiedName::new(bbase))
        {
            let (cargs, bargs) = (
                QualifiedName::new(cargs).normalized().into_owned(),
                QualifiedName::new(bargs).normalized().into_owned(),
            );
            if bargs == cargs
                || bargs
                    .strip_prefix(&cargs)
                    .is_some_and(|rest| rest.starts_with(','))
            {
                return true;
            }
        }
        if written.contains("::") {
            return false;
        }
        let bytes = base.as_bytes();
        let mut depth = 0i32;
        let mut start = 0usize;
        for i in 0..bytes.len().saturating_sub(1) {
            match bytes[i] {
                b'<' => depth += 1,
                b'>' => depth -= 1,
                b':' if bytes[i + 1] == b':' && depth == 0 => start = i + 2,
                _ => {}
            }
        }
        &base[start..] == canonical
    }

    /// Validates that each mem-initializer names a base, field or the class.
    fn check_mem_initializers(
        sema: &Self,
        func: &FunctionDecl,
        cls: &str,
        layout: &StructLayout,
    ) -> Result<(), CompileError> {
        let short_cls = crate::name::QualifiedName::new(cls).class_short_name();
        for (init_name, _, _) in &func.ctor_initializers {
            let canonical = sema.canonical_class_name(init_name, Some(cls));
            let is_delegating = canonical == cls || canonical == short_cls;
            let is_base = layout
                .base_classes
                .iter()
                .any(|b| Self::mem_initializer_base(init_name, &canonical, b))
                || layout
                    .virtual_bases
                    .iter()
                    .any(|b| Self::mem_initializer_base(init_name, &canonical, b));
            let is_field = layout.fields.iter().any(|f| f.name == *init_name);
            if !is_delegating && !is_base && !is_field {
                return Err(CompileError::new(
                    format!(
                        "mem-initializer '{}' does not name a base, member, or delegating constructor of '{}'",
                        init_name, cls
                    ),
                    func.line,
                    func.col,
                ));
            }
        }
        Ok(())
    }

    fn base_init_args<'a>(
        sema: &Self,
        map: &'a HashMap<String, Vec<Type>>,
        base: &str,
        cls: &str,
    ) -> &'a [Type] {
        map.iter()
            .find(|(k, _)| {
                Self::mem_initializer_base(k, &sema.canonical_class_name(k, Some(cls)), base)
            })
            .map_or(&[][..], |(_, v)| v.as_slice())
    }

    pub(in crate::sema) fn try_instantiate_member_template_constructor(
        &mut self,
        class_name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        self.try_instantiate_member_template(
            crate::sema::templates::functions::member_instantiation::MemberTemplateCall {
                class_name,
                method_name: None,
                explicit_args: &[],
                static_only: false,
                receiver: (false, true),
                arg_types,
                args,
                pos,
                report_rejection: false,
                allow_explicit: true,
            },
        )
    }

    pub(in crate::sema) fn select_constructor_sig(
        &mut self,
        class_name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let found = self.find_constructor_scored(class_name, arg_types, Some(args), true);
        let chosen = match found {
            Some((sig, score)) => {
                let non_tmpl_is_conv = sig.param_types.len() == 2
                    && arg_types.len() == 1
                    && matches!(sig.param_types[1].strip_reference().strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name)))
                    && !matches!(arg_types[0].strip_reference().strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name)) || self.base_subobject_offset(s, class_name).is_some());
                let rvalue_to_const_ref =
                    args.iter()
                        .zip(sig.param_types.iter().skip(1))
                        .any(|(a, p)| {
                            !a.is_lvalue()
                                && matches!(p, Type::Reference(inner) if inner.is_const())
                        });
                if (score != 0 || non_tmpl_is_conv || rvalue_to_const_ref)
                    && self.has_member_templates_for(class_name)
                    && let Some(tmpl_sig) = self.try_instantiate_member_template_constructor(
                        class_name, arg_types, args, pos,
                    )?
                {
                    let is_copy_init = self.is_same_class_arg(class_name, arg_types);
                    let tmpl_score = self
                        .score_constructor_candidate(&tmpl_sig, arg_types, Some(args), is_copy_init)
                        .unwrap_or(usize::MAX);
                    if tmpl_score < score || non_tmpl_is_conv {
                        Some(tmpl_sig)
                    } else {
                        Some(sig)
                    }
                } else {
                    Some(sig)
                }
            }
            None => {
                self.try_instantiate_member_template_constructor(class_name, arg_types, args, pos)?
            }
        };
        Ok(chosen)
    }

    /// Mem-init arguments are analyzed outside any call context, so a
    /// user-defined conversion the selected constructor needs (e.g.
    /// `B(L())` with `L::operator int`) is never wrapped by ordinary call
    /// analysis. Without the wrap node codegen reachability never
    /// registers the conversion operator and the source object is passed
    /// where the parameter value belongs. Wrap it here, as call analysis
    /// would.
    fn wrap_mem_init_conversions(
        &mut self,
        sig: &FunctionSig,
        tys: &[Type],
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        for (index, (arg, ty)) in args.iter_mut().zip(tys.iter()).enumerate() {
            let Some(param) = sig.param_types.get(index + 1) else {
                continue;
            };
            let Type::Struct(sname) = ty.strip_reference().strip_const() else {
                continue;
            };
            let target = param.strip_reference().strip_const();
            if matches!(target, Type::Struct(_)) {
                continue;
            }
            if let Some(conv) =
                self.find_conversion_to(sname, target, ty.strip_reference().is_const())
            {
                self.wrap_conversion_call(arg, &conv, pos)?;
            }
        }
        Ok(())
    }

    /// Rewrites brace mem-init args for an initializer_list constructor
    /// into one TypedInitList whose elements are converted to the element
    /// type, mirroring the local list-init path. Without the conversion
    /// (e.g. `vector<string>{"hi","yo"}` as a member) the list constructor
    /// is instantiated over the raw element types and fails downstream.
    fn rewrite_ilist_mem_init_args(
        &mut self,
        sig: &FunctionSig,
        tys: &[Type],
        args: &mut Vec<Expr>,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let Some(list_ty) = sig.param_types.get(1) else {
            return Ok(());
        };
        let list_ty = list_ty.strip_reference().strip_const().clone();
        let Some(elem_ty) = self.extract_initializer_list_element_type(&list_ty) else {
            return Ok(());
        };
        let mut elems = std::mem::take(args);
        let mut arg_tys: Vec<Type> = tys.to_vec();
        while arg_tys.len() < elems.len() {
            let elem = &mut elems[arg_tys.len()];
            arg_tys.push(self.analyze_expr(elem)?);
        }
        let param_tys = vec![elem_ty; elems.len()];
        self.convert_call_args(&mut elems, &param_tys, &arg_tys, pos)?;
        *args = vec![Expr::TypedInitList {
            ty: list_ty,
            elements: elems,
            pos,
        }];
        Ok(())
    }

    pub(in crate::sema) fn instantiate_constructor_dependencies(
        &mut self,
        cls: &str,
        func: &mut FunctionDecl,
    ) -> Result<(), CompileError> {
        let short_cls = crate::name::QualifiedName::new(cls)
            .class_short_name()
            .to_string();
        let has_delegating = func.ctor_initializers.iter().any(|(name, _, _)| {
            let canonical = self.canonical_class_name(name, Some(cls));
            canonical == cls || canonical == short_cls
        });
        if has_delegating && func.ctor_initializers.len() > 1 {
            return Err(CompileError::new(
                "mem-initializer for delegating constructor cannot be combined with other member or base initializers",
                func.line,
                func.col,
            ));
        }
        let mut arg_types_map: HashMap<String, Vec<Type>> = HashMap::default();
        // Instantiated decls already carry the implicit `this` parameter;
        // declared (uninstantiated) ones do not. Normalize to arg-only params
        // for comparisons and to full params for mangling.
        let mut own_full_params = func.params.clone();
        let has_this_param = matches!(
            own_full_params.first().map(|p| p.ty.strip_const()),
            Some(Type::Pointer(inner))
                if matches!(inner.strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(cls)))
        );
        if !has_this_param {
            own_full_params = Self::method_parameters(cls, func);
        }
        // `find_constructor_scored_excluding` compares against full parameter
        // lists (with `this`); delegating-call arg types never include it.
        let own_params: Vec<Type> = func.params.iter().map(|p| p.ty.clone()).collect();
        let own_arg_types: Vec<Type> = own_full_params
            .iter()
            .skip(1)
            .map(|p| p.ty.clone())
            .collect();
        let own_mangled = self.mangle_method(
            &format!("{cls}::{short_cls}"),
            &own_full_params,
            func.ref_qualifier,
            func.qualifiers.is_variadic,
        );
        let self_delegation = |line: usize, col: usize| {
            CompileError::new(
                format!("delegating constructor in '{cls}' cannot delegate to itself"),
                line,
                col,
            )
        };
        for (init_name, args, is_brace) in &mut func.ctor_initializers {
            let is_brace = *is_brace;
            let mut tys = Vec::new();
            for arg in args.iter_mut() {
                tys.push(self.analyze_expr(arg)?);
            }
            let canonical = self.canonical_class_name(init_name, Some(cls));
            if canonical == cls || canonical == short_cls {
                let pos = ExprPos::new(func.line, func.col);
                if let Some((sig, _)) = self.find_constructor_scored_excluding(
                    cls,
                    &tys,
                    Some(args),
                    true,
                    Some(&own_params),
                ) {
                    self.instantiate_pending_method(&sig.mangled_name)?;
                    self.wrap_mem_init_conversions(&sig, &tys, args, pos)?;
                    // A brace delegating init list-initializes when an
                    // initializer_list ctor is viable; instantiate it
                    // alongside so codegen can prefer it, as for fields.
                    if is_brace
                        && let Some(ilist_sig) =
                            self.viable_initializer_list_ctor(cls, &tys, args, pos)?
                        && ilist_sig.mangled_name != sig.mangled_name
                        && ilist_sig.mangled_name != own_mangled
                    {
                        self.instantiate_pending_method(&ilist_sig.mangled_name)?;
                    }
                } else if is_brace
                    && let Some(sig) = self.viable_initializer_list_ctor(cls, &tys, args, pos)?
                {
                    if sig.mangled_name == own_mangled {
                        return Err(self_delegation(func.line, func.col));
                    }
                    self.instantiate_pending_method(&sig.mangled_name)?;
                } else if self.has_member_templates_for(cls) {
                    // A delegating init that resolves back to this ctor recurses
                    // forever; reject it here, where the target is known.
                    let candidate =
                        self.try_instantiate_member_template_constructor(cls, &tys, args, pos)?;
                    match candidate {
                        Some(sig) if sig.mangled_name == own_mangled => {
                            return Err(self_delegation(func.line, func.col));
                        }
                        Some(sig) => {
                            self.instantiate_pending_method(&sig.mangled_name)?;
                            self.wrap_mem_init_conversions(&sig, &tys, args, pos)?;
                        }
                        None if tys == own_arg_types => {
                            return Err(self_delegation(func.line, func.col));
                        }
                        None => {}
                    }
                } else if tys == own_arg_types {
                    return Err(self_delegation(func.line, func.col));
                }
            }
            arg_types_map.insert(init_name.clone(), tys);
        }
        let Some(layout) = self.struct_layouts.get(cls).cloned() else {
            return Ok(());
        };
        Self::check_mem_initializers(self, func, cls, &layout)?;
        if has_delegating {
            return Ok(());
        }
        let pos = ExprPos::new(func.line, func.col);
        for base in &layout.base_classes {
            let tys = Self::base_init_args(self, &arg_types_map, base, cls);
            let (args, is_brace, present) = func
                .ctor_initializers
                .iter()
                .find(|(k, _, _)| {
                    Self::mem_initializer_base(k, &self.canonical_class_name(k, Some(cls)), base)
                })
                .map_or((&[][..], false, false), |(_, a, brace)| {
                    (a.as_slice(), *brace, true)
                });
            // Brace-init prefers an initializer_list constructor, as for
            // fields: check it before ordinary selection, then rewrite
            // the flattened args into one converted TypedInitList.
            if present
                && is_brace
                && let Some(sig) = self.viable_initializer_list_ctor(base, tys, args, pos)?
            {
                self.instantiate_pending_method(&sig.mangled_name)?;
                if let Some((_, margs, _)) = func.ctor_initializers.iter_mut().find(|(k, _, _)| {
                    Self::mem_initializer_base(k, &self.canonical_class_name(k, Some(cls)), base)
                }) {
                    let sig = sig.clone();
                    self.rewrite_ilist_mem_init_args(&sig, tys, margs, pos)?;
                }
                continue;
            }
            if let Some(sig) = self.select_constructor_sig(base, tys, args, pos)? {
                self.instantiate_pending_method(&sig.mangled_name)?;
                if let Some((_, margs, _)) = func.ctor_initializers.iter_mut().find(|(k, _, _)| {
                    Self::mem_initializer_base(k, &self.canonical_class_name(k, Some(cls)), base)
                }) {
                    self.wrap_mem_init_conversions(&sig, tys, margs, pos)?;
                }
                continue;
            }
            // A written base mem-initializer that selects no constructor
            // (and, for braces, no initializer_list constructor) would
            // silently skip base construction. Aggregates (no
            // user-declared constructors) keep the codegen fallback, and
            // template-specialization classes skip the guard like the
            // field guard below.
            // A synthesized copy/move ctor initializes each base from the
            // same-or-derived source object; that shape is exempt even
            // when scoring cannot yet see the implicit copy constructor.
            let copy_init = self.is_copy_initialization(base, tys)
                || (tys.len() == 1
                    && matches!(tys[0].strip_reference().strip_const(), Type::Struct(s)
                        if QualifiedName::new(s).matches(QualifiedName::new(base))
                            || self.is_subclass(s, base)));
            if present
                && !cls.contains('<')
                && self
                    .struct_layouts
                    .get(base)
                    .is_some_and(|layout| layout.has_user_declared_constructors)
                && !copy_init
            {
                return Err(CompileError::new(
                    format!("no matching constructor for initialization of base '{base}'"),
                    func.line,
                    func.col,
                ));
            }
        }
        for fld in &layout.fields {
            if let Some(sname) = element_struct_name(&fld.ty) {
                let tys = arg_types_map
                    .get(&fld.name)
                    .map_or(&[][..], |v| v.as_slice());
                let (args, is_brace) = func
                    .ctor_initializers
                    .iter()
                    .find(|(k, _, _)| *k == fld.name)
                    .map_or((&[][..], false), |(_, a, brace)| (a.as_slice(), *brace));
                // Only a brace mem-init may select an initializer_list
                // constructor, and brace-init prefers it over other ctors.
                // Check it before ordinary selection: probing the field
                // type's other constructor templates with the raw element
                // types (e.g. vector's range ctor with const char* elements)
                // instantiates bodies that fail downstream.
                let mut ilist_viable = false;
                let mut ilist_sig = None;
                if is_brace
                    && let Some(sig) = self.viable_initializer_list_ctor(sname, tys, args, pos)?
                {
                    self.instantiate_pending_method(&sig.mangled_name)?;
                    ilist_viable = true;
                    ilist_sig = Some(sig);
                }
                let selected = if ilist_viable {
                    None
                } else {
                    let selected = self.select_constructor_sig(sname, tys, args, pos)?;
                    if let Some(sig) = &selected {
                        self.instantiate_pending_method(&sig.mangled_name)?;
                    }
                    selected
                };
                // shortcut: only a field whose type also appears among the
                // enclosing specialization's template arguments (tuple
                // head/tail recursion) pairs with arguments from a
                // different specialization during instantiation, so only
                // that shape skips the guard; other specialization fields
                // (B<T> in D<T>) pair exactly by then and stay guarded.
                // Remove once instantiation carries its own layout.
                let dependent_template_field = cls.contains('<') && sname.contains('<') && {
                    let cls_args = split_template_call_name(cls).map_or("", |(_, a)| a);
                    let cls_args = crate::name::QualifiedName::new(cls_args)
                        .normalized()
                        .into_owned();
                    let sname_norm = crate::name::QualifiedName::new(sname)
                        .normalized()
                        .into_owned();
                    !cls_args.is_empty() && cls_args.contains(&sname_norm)
                };
                // A selected deleted constructor (mem-init or implicit
                // default-init) must not silently construct nothing.
                // NSDMI'd fields without a mem-initializer never call it.
                let has_mem_init = func
                    .ctor_initializers
                    .iter()
                    .any(|(k, _, _)| *k == fld.name);
                // An elided same-class prvalue constructs the member
                // directly; the deleted move/copy ctor on paper is unused.
                let elided_prvalue = args.len() == 1
                    && tys.len() == 1
                    && matches!(tys[0].strip_reference().strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname)))
                    && !args[0].is_lvalue();
                if let Some(sig) = &selected
                    && func.line != 0
                    && !dependent_template_field
                    && !fld.ty.is_array()
                    && !ilist_viable
                    && !elided_prvalue
                    && (sig.qualifiers.is_deleted
                        || self.deleted_functions.contains(&sig.mangled_name))
                    && !(fld.default_init.is_some() && !has_mem_init)
                {
                    return Err(CompileError::new(
                        format!("Call to deleted constructor of '{sname}'"),
                        func.line,
                        func.col,
                    ));
                }
                // Array fields initialize elementwise, never through one constructor.
                if selected.is_none()
                    && !ilist_viable
                    && !dependent_template_field
                    && !fld.ty.is_array()
                    && !args.is_empty()
                    && self
                        .struct_layouts
                        .get(sname)
                        .is_some_and(|layout| layout.has_user_declared_constructors)
                    && !tys.iter().any(|t| {
                        matches!(t.strip_reference().strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname)))
                    })
                {
                    return Err(CompileError::new(
                        format!(
                            "cannot initialize field '{}' of type '{}'",
                            fld.name,
                            fld.ty.to_c_type()
                        ),
                        func.line,
                        func.col,
                    ));
                }
                // A paren mem-init of a class with no user-declared
                // constructors matches no constructor (only the brace
                // form aggregate-initializes it); do not fall through
                // to the codegen aggregate fallback. A whole-object
                // argument selects the implicit copy constructor above.
                if selected.is_none()
                    && !is_brace
                    && func.line != 0
                    && !dependent_template_field
                    && !fld.ty.is_array()
                    && !args.is_empty()
                    && self
                        .struct_layouts
                        .get(sname)
                        .is_some_and(|layout| !layout.has_user_declared_constructors)
                    && !tys.iter().any(|t| {
                        matches!(t.strip_reference().strip_const(), Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname)))
                    })
                {
                    return Err(CompileError::new(
                        format!("no matching constructor for initialization of '{sname}'"),
                        func.line,
                        func.col,
                    ));
                }
                if let Some(sig) = &ilist_sig {
                    if let Some((_, margs, _)) = func
                        .ctor_initializers
                        .iter_mut()
                        .find(|(k, _, _)| *k == fld.name)
                    {
                        let sig = sig.clone();
                        self.rewrite_ilist_mem_init_args(&sig, tys, margs, pos)?;
                    }
                } else if let Some(sig) = &selected
                    && let Some((_, margs, _)) = func
                        .ctor_initializers
                        .iter_mut()
                        .find(|(k, _, _)| *k == fld.name)
                {
                    let sig = sig.clone();
                    self.wrap_mem_init_conversions(&sig, tys, margs, pos)?;
                }
            }
        }
        Ok(())
    }

    /// The class a name refers to, if the name names one.
    pub(in crate::sema) fn class_named(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Option<String> {
        if self.struct_layouts.contains_key(name) {
            return Some(name.to_string());
        }
        // Layouts are registered under canonical names that may have dropped
        // an inner `std::`; retry with every component normalized.
        let normalized = QualifiedName::new(name).normalized();
        if normalized != name && self.struct_layouts.contains_key(normalized.as_ref()) {
            return Some(normalized.into_owned());
        }
        if let Some(cls) = &self.current_class {
            let cls_short = cls.rsplit("::").next().unwrap_or(cls);
            let cls_plain =
                crate::sema::templates::deduction::arguments::split_template_call_name(cls_short)
                    .map_or(cls_short, |(base, _)| base);
            if name == cls_plain && self.struct_layouts.contains_key(cls) {
                return Some(cls.clone());
            }
            let scoped = format!("{}::{}", cls, name);
            if self.struct_layouts.contains_key(&scoped) {
                return Some(scoped);
            }
        }
        if let Some((base, args_str)) = split_template_call_name(name) {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            if let Ok(mut args) = parse_types_list_preserving_std(args_str, &known)
                && self
                    .resolve_template_arg_types_with_mode(
                        base,
                        &mut args,
                        true,
                        ResolveMode::FormClass,
                        (line, col),
                    )
                    .is_ok()
                && let Ok(inst_name) = self.instantiate_class_template(base, &args, line, col)
            {
                return Some(inst_name);
            }
        }
        let alias = QualifiedName::new(name).alternate();
        if self.struct_layouts.contains_key(alias.as_ref()) {
            Some(alias.into_owned())
        } else {
            None
        }
    }
}

impl Sema {
    pub(in crate::sema) fn has_template_converting_ctor(&self, name: &str, arg_ty: &Type) -> bool {
        if self.in_converting_ctor_probe.get() || !self.has_member_templates_for(name) {
            return false;
        }
        // Speculative analyses run on disposable clones whose registrations
        // may be rolled back; neither read nor fill the cache from them.
        let cacheable = !self.speculating;
        let key = (name.to_string(), format!("{:?}", arg_ty));
        if cacheable && let Some(hit) = self.converting_ctor_cache.borrow().get(&key) {
            return *hit;
        }
        let mut probe = self.clone();
        // The probe's own registrations must not clear the shared cache.
        probe.converting_ctor_cache = std::rc::Rc::new(std::cell::RefCell::new(
            crate::collections::HashMap::default(),
        ));
        probe.in_converting_ctor_probe.set(true);
        let dummy = [Expr::BoolLiteral(false)];
        let result = probe
            .try_instantiate_member_template_constructor(
                name,
                std::slice::from_ref(arg_ty),
                &dummy,
                ExprPos::new(0, 0),
            )
            .ok()
            .flatten()
            .is_some_and(|sig| !sig.is_explicit && !self.operation_unavailable(name, &sig));
        if cacheable {
            self.converting_ctor_cache.borrow_mut().insert(key, result);
        }
        result
    }
}
