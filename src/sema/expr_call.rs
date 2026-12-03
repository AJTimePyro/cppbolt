use super::call_arity::check_indirect_call_arity;
use super::constructor::ConstructorCall;
use super::expr_call_helpers::CallSite;
use super::overload::CandidateSelection;
use super::template_deduce::split_template_call_name;
use super::*;
/// The return type of a function pointer or of a function type.
fn function_return_type(ty: &Type) -> Option<Type> {
    match ty.strip_reference().strip_const() {
        Type::Pointer(inner) => function_return_type(inner),
        Type::Function { return_type, .. } => Some((**return_type).clone()),
        Type::BoundMemberFunction { member_type, .. } => function_return_type(member_type),
        _ => None,
    }
}
impl Sema {
    fn try_ctad_call(&mut self, callee: &mut Expr, args: &mut [Expr], pos: ExprPos) {
        let placeholder = match &*callee {
            Expr::Identifier(raw) => Some(raw.clone()),
            _ => None,
        };
        let deduced = placeholder
            .as_ref()
            .and_then(|raw| self.deduce_class_template_from_call(raw, args, pos));
        if let Some(inst) = deduced {
            *callee = Expr::Identifier(inst);
        }
    }
    fn try_analyze_nested_simple_call_chain(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Option<Type>, CompileError> {
        // Iterative analysis for deep `f(g(h(...)))` single-arg identifier call chains.
        let mut depth = 0usize;
        {
            let mut cur = &*expr;
            loop {
                let Expr::Call { callee, args, .. } = cur else {
                    return Ok(None);
                };
                if args.len() != 1 {
                    return Ok(None);
                }
                let Expr::Identifier(_) = &**callee else {
                    return Ok(None);
                };
                depth += 1;
                cur = &args[0];
                if !matches!(cur, Expr::Call { .. }) {
                    break;
                }
            }
        }
        if depth < 200 {
            return Ok(None);
        }

        // Flatten chain: outermost -> innermost. Take ownership to avoid recursion.
        let mut chain: Vec<(Box<Expr>, ExprPos, bool)> = Vec::with_capacity(depth);
        let mut cur = std::mem::replace(expr, Expr::IntLiteral(0, Type::Int));
        loop {
            if !matches!(cur, Expr::Call { .. }) {
                *expr = cur;
                return Ok(None);
            }
            let (callee, mut args, pos, dependent) = match &mut cur {
                Expr::Call {
                    callee,
                    args,
                    pos,
                    dependent,
                } => (
                    std::mem::replace(callee, Box::new(Expr::IntLiteral(0, Type::Int))),
                    std::mem::take(args),
                    *pos,
                    *dependent,
                ),
                _ => unreachable!(),
            };
            let inner = args.pop().unwrap();
            chain.push((callee, pos, dependent));
            if matches!(inner, Expr::Call { .. }) {
                cur = inner;
            } else {
                cur = inner;
                break;
            }
        }
        // cur is innermost arg (not a Call)
        let mut arg_ty = self.analyze_expr_keeping_reference(&mut cur)?;
        let mut result_expr = cur;
        let mut ret_ty = arg_ty.clone();
        for (callee, pos, dependent) in chain.into_iter().rev() {
            let mut call = Expr::Call {
                callee,
                args: vec![result_expr],
                pos,
                dependent,
            };
            let ty = self.analyze_call_normal(&mut call, Some(vec![arg_ty.clone()]))?;
            ret_ty = ty;
            arg_ty = ret_ty.clone();
            result_expr = call;
        }
        *expr = result_expr;
        Ok(Some(ret_ty))
    }

    pub(super) fn analyze_call(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        if let Some(ty) = self.try_analyze_nested_simple_call_chain(expr)? {
            return Ok(ty);
        }
        self.analyze_call_normal(expr, None)
    }

    fn analyze_call_normal(
        &mut self,
        expr: &mut Expr,
        precomputed_arg_types: Option<Vec<Type>>,
    ) -> Result<Type, CompileError> {
        let Expr::Call {
            callee,
            args,
            pos,
            dependent,
        } = expr
        else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };
        let arg_types = if let Some(tys) = precomputed_arg_types {
            tys
        } else {
            let mut arg_types = Vec::new();
            for a in args.iter_mut() {
                arg_types.push(self.analyze_expr_keeping_reference(a)?);
            }
            arg_types
        };
        self.try_ctad_call(callee, args, *pos);
        if let Some((ty, replacement)) =
            self.try_resolve_identifier_call(callee, args, &arg_types, *pos)?
        {
            if let Some(rep) = replacement {
                *expr = rep;
            }
            return Ok(ty);
        }

        if let Some(return_type) = self.analyze_member_callee(callee, args, &arg_types)? {
            return Ok(return_type);
        }

        if let Expr::Identifier(raw_name) = &mut **callee {
            let name = raw_name.strip_prefix("::").unwrap_or(raw_name).to_string();
            self.check_ambiguous_name(&name)?;
            let var_ty = self.lookup_var(&name).map(|v| v.ty.clone());
            if let Some(ty) = var_ty {
                if let Some(return_type) = function_return_type(&ty) {
                    check_indirect_call_arity(&ty, args.len(), *pos)?;
                    return Ok(return_type);
                }
                if let Some(ret) = self.try_functor_call(callee, &ty, args, &arg_types, *pos)? {
                    return Ok(ret);
                }
                super::expr_call_helpers::reject_non_function_callee(&name, &ty, *pos)?;
            } else if let Some(cls) = self.current_class.clone()
                && let Some(fld) = self.find_field_in_class(&cls, &name)
            {
                let fld_ty = fld.ty.clone();
                **callee = Expr::MemberAccess {
                    object: Box::new(Expr::This),
                    member: name.clone(),
                    is_arrow: true,
                    pos: *pos,
                };
                if let Some(ret) = self.try_functor_call(callee, &fld_ty, args, &arg_types, *pos)? {
                    return Ok(ret);
                }
            }
            let dependent = *dependent || self.expression_is_dependent(*pos);
            return self.resolve_named_call(CallSite {
                name: &name,
                args,
                arg_types: &arg_types,
                callee,
                pos: *pos,
                dependent,
            });
        }

        let callee_ty = self.analyze_expr(callee)?;
        check_indirect_call_arity(&callee_ty, args.len(), *pos)?;
        if let Some(ret) = self.try_functor_call(callee, &callee_ty, args, &arg_types, *pos)? {
            return Ok(ret);
        }
        Ok(function_return_type(&callee_ty).unwrap_or(Type::Int))
    }
    fn try_resolve_identifier_call(
        &mut self,
        callee: &mut Expr,
        args: &mut Vec<Expr>,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        let Expr::Identifier(raw_name) = &mut *callee else {
            return Ok(None);
        };
        let resolved = self.resolve_alias_in_qualified_name(raw_name);
        if resolved != *raw_name {
            *raw_name = resolved;
        }
        super::expr_call_helpers::canonicalize_qualified_callee(self, raw_name);
        let name = raw_name.strip_prefix("::").unwrap_or(raw_name).to_string();
        if let Some(res) = self.try_builtin_addressof(&name, args, arg_types, pos)? {
            return Ok(Some(res));
        }
        if let Some(builtin) = self.try_type_trait_builtin(&name, pos)? {
            return Ok(Some((Type::Bool, Some(builtin))));
        }
        if let Some(res) = self.try_implicit_alloc_call(raw_name, arg_types, pos)? {
            return Ok(Some(res));
        }
        if crate::name::is_printf(&name) {
            return Ok(Some((Type::Int, None)));
        }
        if let Some((ty, replacement)) = self.try_scalar_call(&name, args, pos)? {
            return Ok(Some((ty, Some(replacement))));
        }
        if let Some(sname) = self.class_named(&name, pos.line, pos.col) {
            *raw_name = sname.clone();
            let elided = match self.analyze_constructor_call(&sname, args, arg_types, pos)? {
                ConstructorCall::Elided(inner) => Some(inner),
                ConstructorCall::Selected => None,
            };
            return Ok(Some((Type::Struct(sname), elided)));
        }
        if !raw_name.starts_with("::") {
            self.redirect_to_method(callee, &name, pos);
        }
        Ok(None)
    }
    fn try_functor_call(
        &mut self,
        callee: &mut Expr,
        ty: &Type,
        args: &mut Vec<Expr>,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<Type>, CompileError> {
        let Type::Struct(sname) = ty.strip_const().strip_reference() else {
            return Ok(None);
        };
        let plain = QualifiedName::new(sname).plain();
        let has_member_template =
            self.has_functor_template(sname) || self.has_functor_template(plain);
        if self.find_method_in_class(sname, "operator()").is_some() || has_member_template {
            *callee = Expr::MemberAccess {
                object: Box::new(callee.clone()),
                member: "operator()".to_string(),
                is_arrow: false,
                pos,
            };
            return self.analyze_member_callee(callee, args, arg_types);
        }
        Ok(None)
    }
    fn has_functor_template(&self, sname: &str) -> bool {
        self.member_templates
            .get(sname)
            .is_some_and(|templates| templates.iter().any(|m| m.name == "operator()"))
    }
    /// Rewrites a call to a method of the current class into a member access.
    /// Finds a class in the current class's inheritance chain that declares
    /// a member template with this name, with whether it is static.
    fn find_member_template_owner(&self, cls: &str, name: &str) -> Option<(String, bool)> {
        let mut queue = vec![cls.to_string()];
        let mut seen = std::collections::HashSet::new();
        while let Some(owner) = queue.pop() {
            if !seen.insert(owner.clone()) {
                continue;
            }
            let plain = QualifiedName::new(&owner).plain();
            let templates = self
                .member_templates
                .get(&owner)
                .or_else(|| self.member_templates.get(plain));
            if let Some(found) = templates.and_then(|list| {
                list.iter()
                    .find(|m| m.name == name && !m.template_params.is_empty())
            }) {
                return Some((owner, found.is_static));
            }
            if let Some(layout) = self.struct_layouts.get(&owner) {
                queue.extend(layout.base_classes.iter().cloned());
            } else if let Some((class, _)) = self.class_templates.get(plain) {
                queue.extend(class.base_classes.iter().cloned());
            }
        }
        None
    }
    fn redirect_to_method(&self, callee: &mut Expr, name: &str, pos: ExprPos) {
        if self.using_decls.contains_key(name) {
            return;
        }
        let Some(cls) = &self.current_class else {
            return;
        };
        let base_name = split_template_call_name(name).map_or(name, |(base, _)| base);
        let cls_short = cls.rsplit("::").next().unwrap_or(cls);
        let cls_plain = split_template_call_name(cls_short).map_or(cls_short, |(base, _)| base);
        if let Some((owner, is_static)) = self.find_member_template_owner(cls, base_name) {
            // A static member has no `this` to use as a receiver; rewrite it
            // to a qualified name so named-call lookup can find the template.
            *callee = if is_static {
                Expr::Identifier(format!("{}::{}", owner, name))
            } else {
                Expr::MemberAccess {
                    object: Box::new(Expr::This),
                    member: name.to_string(),
                    is_arrow: true,
                    pos,
                }
            };
        } else if name != cls_plain && self.find_method_in_class(cls, name).is_some() {
            *callee = Expr::MemberAccess {
                object: Box::new(Expr::This),
                member: name.to_string(),
                is_arrow: true,
                pos,
            };
        } else if let Some((target_class, method_name)) = name.rsplit_once("::")
            && self.is_subclass(cls, target_class)
            && let Some(sig) = self.find_method_in_class(target_class, method_name)
            && !sig.is_static
        {
            let obj = if cls == target_class {
                Expr::This
            } else {
                Expr::Cast {
                    kind: CastKind::Functional,
                    target_type: Type::Pointer(Box::new(Type::Struct(target_class.to_string()))),
                    expr: Box::new(Expr::This),
                }
            };
            *callee = Expr::MemberAccess {
                object: Box::new(obj),
                member: method_name.to_string(),
                is_arrow: true,
                pos,
            };
        }
    }
    /// Returns the explicit parameters and defaults of a member call.
    ///
    /// A non-static method's first parameter is the implicit `this`; a static
    /// method starts at index zero.
    fn member_call_params(sig: &FunctionSig) -> (&[Type], &[Option<Expr>]) {
        if sig.is_static {
            (&sig.param_types[..], &sig.default_args[..])
        } else {
            (
                sig.param_types.get(1..).unwrap_or(&[]),
                sig.default_args.get(1..).unwrap_or(&[]),
            )
        }
    }
    /// Fills in the default arguments of a member call.
    fn fill_member_defaults(
        &mut self,
        sig: &FunctionSig,
        args: &mut Vec<Expr>,
    ) -> Result<(), CompileError> {
        let (params, defaults) = Self::member_call_params(sig);
        if args.len() > params.len() || defaults.len() < params.len() {
            return Ok(());
        }
        let given = args.len();
        for index in given..params.len() {
            if let Some(Some(default)) = defaults.get(index) {
                args.push(default.clone());
            }
        }
        let prev_class = sig
            .declaring_class
            .as_ref()
            .map(|c| self.current_class.replace(c.clone()));
        let result = (|| {
            for arg in args[given..].iter_mut() {
                self.analyze_expr(arg)?;
            }
            Ok(())
        })();
        match prev_class {
            Some(prev) => {
                self.current_class = prev;
            }
            None => {
                if sig.declaring_class.is_some() {
                    self.current_class = None;
                }
            }
        }
        result
    }
    fn analyze_member_callee(
        &mut self,
        callee: &mut Expr,
        args: &mut Vec<Expr>,
        arg_types: &[Type],
    ) -> Result<Option<Type>, CompileError> {
        let Expr::MemberAccess {
            object,
            member,
            is_arrow,
            pos,
        } = &mut *callee
        else {
            return Ok(None);
        };
        let obj_ty = self.analyze_expr(object.as_mut())?;
        if let Some(ret) =
            self.try_pseudo_destructor_call(&obj_ty, *is_arrow, member, args.len(), *pos)?
        {
            return Ok(Some(ret));
        }
        let (struct_name, receiver_const) = self.member_struct_name(&obj_ty, *is_arrow, *pos)?;
        if member.starts_with('~') {
            return self
                .resolve_struct_destructor(&struct_name, member, *pos)
                .map(Some);
        }
        let receiver_is_lvalue = if *is_arrow {
            true
        } else {
            obj_ty.is_reference() || object.is_lvalue()
        };
        let sig = self.resolve_member_sig(
            (&struct_name, member),
            (receiver_const, receiver_is_lvalue),
            args,
            arg_types,
            *pos,
        )?;
        if let Some(sig) = sig {
            // A member template specialization is registered under its own
            // name (`f<int>`). Bind the call to that name so two specializations
            // with identical parameter types never share a body.
            if sig.name.contains('<') {
                *member = sig.name.clone();
            }
            self.fill_member_defaults(&sig, args)?;
            let (params, _) = Self::member_call_params(&sig);
            self.convert_call_args(args, params, arg_types, *pos)?;
            self.instantiate_pending_method(&sig.mangled_name)?;
            return Ok(Some(sig.return_type.clone()));
        }
        let (cls, mem) = self.resolve_qualified_member_target(&struct_name, member.as_str());
        if let Some(err) = self.member_call_error(&cls, mem, *pos) {
            return Err(err);
        }
        self.check_member_arguments(
            (&struct_name, member),
            (receiver_const, receiver_is_lvalue),
            arg_types,
            Some(args),
            *pos,
        )?;
        Ok(None)
    }

    pub(super) fn convert_call_args(
        &mut self,
        args: &mut [Expr],
        param_types: &[Type],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        for ((arg, param_ty), arg_ty) in args.iter_mut().zip(param_types).zip(arg_types) {
            if let Expr::InitializerList { elements, pos: p } = arg {
                let elements = elements.clone();
                let p = *p;
                self.resolve_list_init(
                    param_ty,
                    &mut elements.clone(),
                    InitContext::CopyListInitArg,
                    p,
                )?;
                if self.is_initializer_list_type(param_ty) {
                    *arg = Expr::TypedInitList {
                        ty: param_ty.clone(),
                        elements,
                        pos: p,
                    };
                }
            } else {
                let param_clean = param_ty.strip_reference().strip_const();
                let converted_via_op = if let Type::Struct(sname) =
                    arg_ty.strip_reference().strip_const()
                    && !matches!(param_clean, Type::Struct(p) if p == sname)
                    && let Some(sig) = self.find_conversion_to(
                        sname,
                        param_clean,
                        arg_ty.strip_reference().is_const(),
                    ) {
                    Self::wrap_conversion_call(arg, &sig.name, pos);
                    true
                } else {
                    false
                };
                if !converted_via_op
                    && matches!(param_clean, Type::Struct(_))
                    && let Some(sig) =
                        self.resolve_copy_init_constructor(param_ty, arg_ty, Some(arg), pos)?
                {
                    self.check_constructor_access(param_ty, &sig, pos)?;
                    self.implicit_ctor_calls.insert(sig.mangled_name.clone());
                    self.instantiate_pending_method(&sig.mangled_name)?;
                }
            }
        }
        Ok(())
    }

    /// Whether the best non-template candidate is an instantiated function
    /// template specialization shadowing a template of the same base name.
    fn cached_specialization_shadows(
        &self,
        name: &str,
        selection: &Option<CandidateSelection>,
    ) -> bool {
        let base = split_template_call_name(name).map_or(name, |(base, _)| base);
        (!self.ordinary_function_templates(base).is_empty()
            || self.function_templates.contains_key(base))
            && selection
                .as_ref()
                .and_then(|s| s.best.as_ref())
                .is_some_and(|(cand, _)| self.instantiated_functions.contains(&cand.mangled_name))
    }
    fn prepare_call(
        &mut self,
        site: &CallSite<'_>,
    ) -> Result<Option<Vec<FunctionSig>>, CompileError> {
        let pos = (site.dependent, site.pos);
        self.prepare_named_call_candidates(site.name, site.args, site.arg_types, pos)
    }

    fn resolve_named_call(&mut self, site: CallSite<'_>) -> Result<Type, CompileError> {
        let candidates = self.prepare_call(&site)?;
        let selection = candidates
            .as_ref()
            .map(|c| self.select_candidate(c, site.args.as_slice(), site.arg_types));

        // An instantiated specialization is registered under the template's
        // base name for operator lookup, so a plain named call must re-run
        // deduction instead of binding to an earlier specialization that
        // happens to share the substituted parameter types.
        let shadowed = self.cached_specialization_shadows(site.name, &selection);

        if !shadowed
            && let Some(sel) = &selection
            && !sel.ambiguous
            && let Some((cand, full_args)) = &sel.best
            && cand.param_types == site.arg_types
        {
            return self.apply_call_candidate(
                cand,
                full_args.clone(),
                &mut *site.args,
                site.arg_types,
                (&mut *site.callee, site.pos),
            );
        }

        self.resolve_call_template_or_report(site, candidates.as_ref(), selection, shadowed)
    }
}
