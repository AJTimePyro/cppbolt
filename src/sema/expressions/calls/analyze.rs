use super::resolution::CallSite;
use crate::sema::initialization::constructors::ConstructorCall;
use crate::sema::overloads::arity::check_indirect_call_arity;
use crate::sema::overloads::ranking::CandidateSelection;
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::*;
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
    fn try_ctad_call(
        &mut self,
        callee: &mut Expr,
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let placeholder = match &*callee {
            Expr::Identifier(raw) => Some(raw.clone()),
            _ => None,
        };
        let deduced = match placeholder.as_deref() {
            Some(raw) => self.deduce_class_template_from_call(raw, args, pos)?,
            None => None,
        };
        if let Some(inst) = deduced {
            *callee = Expr::Identifier(inst);
        }
        Ok(())
    }
    fn simple_call_chain_depth(expr: &Expr) -> usize {
        let mut depth = 0usize;
        let mut cur = expr;
        loop {
            let Expr::Call { callee, args, .. } = cur else {
                return 0;
            };
            if args.len() != 1 || !matches!(&**callee, Expr::Identifier(_)) {
                return 0;
            }
            depth += 1;
            cur = &args[0];
            if !matches!(cur, Expr::Call { .. }) {
                break;
            }
        }
        depth
    }

    #[allow(clippy::type_complexity)]
    fn flatten_simple_call_chain(
        expr: &mut Expr,
    ) -> Option<(Vec<(Box<Expr>, ExprPos, bool)>, Expr)> {
        let mut chain = Vec::new();
        let mut cur = std::mem::replace(expr, Expr::IntLiteral(0, Type::Int));
        loop {
            let Expr::Call {
                callee,
                args,
                pos,
                dependent,
            } = &mut cur
            else {
                *expr = cur;
                return None;
            };
            let callee = std::mem::replace(callee, Box::new(Expr::IntLiteral(0, Type::Int)));
            let mut args = std::mem::take(args);
            let pos = *pos;
            let dependent = *dependent;
            let inner = args.pop()?;
            chain.push((callee, pos, dependent));
            if matches!(inner, Expr::Call { .. }) {
                cur = inner;
            } else {
                return Some((chain, inner));
            }
        }
    }

    fn try_analyze_nested_simple_call_chain(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Option<Type>, CompileError> {
        if Self::simple_call_chain_depth(expr) < 200 {
            return Ok(None);
        }
        let Some((chain, mut cur)) = Self::flatten_simple_call_chain(expr) else {
            return Ok(None);
        };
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
            ret_ty = self.analyze_call_normal(&mut call, Some(vec![arg_ty.clone()]))?;
            arg_ty = ret_ty.clone();
            result_expr = call;
        }
        *expr = result_expr;
        Ok(Some(ret_ty))
    }

    pub(in crate::sema) fn analyze_call(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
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
            dependent: _,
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
        self.try_ctad_call(callee, args, *pos)?;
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

        if matches!(&**callee, Expr::Identifier(_)) {
            return self.analyze_ident_callee_call(expr, &arg_types);
        }

        let callee_ty = self.analyze_expr(callee)?;
        check_indirect_call_arity(&callee_ty, args.len(), *pos)?;
        if let Some(ret) = self.try_functor_call(callee, &callee_ty, args, &arg_types, *pos)? {
            return Ok(ret);
        }
        Ok(function_return_type(&callee_ty).unwrap_or(Type::Int))
    }

    fn analyze_ident_callee_call(
        &mut self,
        expr: &mut Expr,
        arg_types: &[Type],
    ) -> Result<Type, CompileError> {
        let Expr::Call {
            callee,
            args,
            pos,
            dependent,
        } = expr
        else {
            unreachable!()
        };
        let Expr::Identifier(raw_name) = &mut **callee else {
            unreachable!()
        };
        let name = raw_name.strip_prefix("::").unwrap_or(raw_name).to_string();
        self.check_ambiguous_name(&name)?;
        let explicitly_global = raw_name.starts_with("::");
        let var_ty = self.lookup_var(raw_name).map(|v| v.ty.clone());
        if let Some(ty) = var_ty {
            if let Some(return_type) = function_return_type(&ty) {
                check_indirect_call_arity(&ty, args.len(), *pos)?;
                return Ok(return_type);
            }
            if let Some(ret) = self.try_functor_call(callee, &ty, args, arg_types, *pos)? {
                return Ok(ret);
            }
            super::resolution::reject_non_function_callee(&name, &ty, *pos)?;
        } else if !explicitly_global
            && !self.current_func_lacks_this
            && let Some(cls) = self.current_class.clone()
            && let Some(fld) = self.find_field_in_class(&cls, &name)
        {
            let fld_ty = fld.ty.clone();
            **callee = Expr::MemberAccess {
                object: Box::new(Expr::This),
                member: name.clone(),
                is_arrow: true,
                pos: *pos,
            };
            if let Some(ret) = self.try_functor_call(callee, &fld_ty, args, arg_types, *pos)? {
                return Ok(ret);
            }
        }
        let dependent = *dependent || self.expression_is_dependent(*pos);
        if !explicitly_global && !name.contains("::") {
            self.complete_adl_pointees(arg_types, *pos)?;
        }
        let scoped = (!explicitly_global)
            .then(|| self.default_argument_callee(&name))
            .flatten();
        self.resolve_named_call(CallSite {
            name: scoped.as_deref().unwrap_or(&name),
            args,
            arg_types,
            callee,
            pos: *pos,
            dependent,
        })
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
        let explicitly_global = raw_name.starts_with("::");
        self.resolve_callee_alias_or_nested(raw_name, pos)?;
        super::resolution::canonicalize_qualified_callee(self, raw_name);
        let name = raw_name.strip_prefix("::").unwrap_or(raw_name).to_string();
        if let Some(res) = self.try_resolve_builtin_or_trait(&name, args, arg_types, pos)? {
            return Ok(Some(res));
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
        let class_query = name
            .strip_prefix("const ")
            .map_or(name.as_str(), str::trim_start);
        if let Some(sname) = self.class_named(class_query, pos.line, pos.col) {
            *raw_name = sname.clone();
            let elided = match self.analyze_constructor_call(&sname, args, arg_types, pos)? {
                ConstructorCall::Elided(inner) => Some(inner),
                ConstructorCall::Selected => None,
            };
            return Ok(Some((Type::Struct(sname), elided)));
        }
        // Implicit-this call to a qualified member template of class or base.
        if !explicitly_global
            && !self.current_func_lacks_this
            && let Some(cls) = self.current_class.clone()
            && let Some((owner, member)) = Self::split_static_member_name(&name)
            && crate::sema::templates::deduction::arguments::split_template_call_name(member)
                .is_some()
        {
            let canonical = self.canonical_class_name(owner, Some(&cls));
            if (canonical == cls || self.base_subobject_path_count(&cls, &canonical) > 0)
                && self.struct_layouts.contains_key(&canonical)
            {
                *callee = Expr::MemberAccess {
                    object: Box::new(Expr::This),
                    member: format!("{canonical}::{member}"),
                    is_arrow: true,
                    pos,
                };
                if let Some(ty) = self.analyze_member_callee(callee, args, arg_types)? {
                    return Ok(Some((ty, None)));
                }
                *callee = Expr::Identifier(name.clone());
            }
        }
        if !explicitly_global {
            self.redirect_to_method(callee, &name, pos);
        }
        Ok(None)
    }

    fn resolve_callee_alias_or_nested(
        &mut self,
        raw_name: &mut String,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let resolved = self.resolve_alias_in_qualified_name(raw_name);
        if resolved != *raw_name {
            *raw_name = resolved;
            return Ok(());
        }
        if let Some((base, args_str)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(raw_name)
            && self.lookup_alias_template(base).is_some()
        {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            if let Ok(ty_args) =
                crate::sema::templates::deduction::arguments::parse_types_list(args_str, &known)
                && let Some(expanded) =
                    self.expand_alias_template(base, &ty_args, pos.line, pos.col)?
            {
                *raw_name = expanded.to_c_type();
                return Ok(());
            }
        }
        if raw_name.contains(">::")
            && let Some((_, Some(Type::Struct(target)))) =
                self.resolve_nested_type_name(raw_name, pos.line, pos.col)?
        {
            *raw_name = target;
        }
        Ok(())
    }

    fn try_resolve_builtin_or_trait(
        &mut self,
        name: &str,
        args: &mut [Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<(Type, Option<Expr>)>, CompileError> {
        if let Some(res) = self.try_builtin_addressof(name, args, arg_types, pos)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_builtin_ctzg(name, args, arg_types, pos)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_builtin_mul_overflow(name, args, arg_types, pos)? {
            return Ok(Some(res));
        }
        if let Some((ty, literal)) = Self::try_builtin_float_constant(name) {
            return Ok(Some((ty, Some(literal))));
        }
        if Sema::is_trait_query(name) {
            let mut probe = self.clone();
            probe.complete_trait_query_types(name, (pos.line, pos.col))?;
            if let Some(value) = probe.type_trait_builtin_value(name) {
                return Ok(Some((Type::Bool, Some(Expr::BoolLiteral(value)))));
            }
        }
        if let Some(value) = self.type_trait_builtin_value(name) {
            return Ok(Some((Type::Bool, Some(Expr::BoolLiteral(value)))));
        }
        Ok(self.type_trait_builtin_int_value(name).map(|value| {
            (
                Type::Int,
                Some(Expr::IntLiteral(i128::from(value), Type::Int)),
            )
        }))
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
        let obj_ty = self.analyze_expr_keeping_reference(object.as_mut())?;
        if let Some(ret) =
            self.try_pseudo_destructor_call(&obj_ty, *is_arrow, member, args.len(), *pos)?
        {
            return Ok(Some(ret));
        }
        let (mut struct_name, receiver_const) =
            self.member_struct_name(&obj_ty, *is_arrow, *pos)?;
        // Member lookup needs the class definition, even when the object type
        // was only formed as a lazy template argument.
        let mut owner = Type::Struct(struct_name.clone());
        self.complete_object_type(&mut owner, pos.line, pos.col)?;
        if let Type::Struct(completed) = owner {
            struct_name = completed;
        }
        if member.starts_with('~') {
            return self
                .resolve_struct_destructor(&struct_name, member, *pos)
                .map(Some);
        }
        let receiver_is_lvalue =
            *is_arrow || crate::sema::overloads::adl::expr_is_lvalue(Some(object), &obj_ty);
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
            // A member template's return type may have been deduced while its
            // body was analyzed, so prefer the registered signature.
            let mut ret = self
                .registered_return_type(&sig.mangled_name)
                .unwrap_or_else(|| sig.return_type.clone());
            // A method declaration only forms its return specialization; a call
            // produces a by-value object, so complete it here.
            if matches!(ret.strip_const(), Type::Struct(_)) {
                self.complete_object_type(&mut ret, pos.line, pos.col)?;
            }
            return Ok(Some(ret));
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

    pub(in crate::sema) fn convert_call_args(
        &mut self,
        args: &mut [Expr],
        param_types: &[Type],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        for ((arg, param_ty), arg_ty) in args.iter_mut().zip(param_types).zip(arg_types) {
            if let Expr::InitializerList { elements, pos: p } = arg {
                let p = *p;
                self.resolve_list_init(param_ty, elements, InitContext::CopyListInitArg, p)?;
                if self.is_initializer_list_type(param_ty) {
                    let elements = std::mem::take(elements);
                    *arg = Expr::TypedInitList {
                        ty: param_ty.clone(),
                        elements,
                        pos: p,
                    };
                }
            } else {
                let param_clean = param_ty.strip_reference().strip_const();
                let src_ty = self.complete_maybe_ref_struct(arg_ty, pos.line, pos.col)?;
                let converted_via_op = if let Type::Struct(sname) =
                    src_ty.strip_reference().strip_const()
                    && !matches!(param_clean, Type::Struct(p) if p == sname)
                    && let Some(sig) = self.find_conversion_to(
                        sname,
                        param_clean,
                        src_ty.strip_reference().is_const(),
                    ) {
                    self.wrap_conversion_call(arg, &sig, pos)?;
                    true
                } else {
                    false
                };
                if !converted_via_op && matches!(param_clean, Type::Struct(_)) {
                    let eff_param_ty =
                        self.complete_maybe_ref_struct(param_ty, pos.line, pos.col)?;
                    if let Some(sig) =
                        self.resolve_copy_init_constructor(&eff_param_ty, &src_ty, Some(arg), pos)?
                    {
                        self.check_constructor_access(&eff_param_ty, &sig, pos)?;
                        self.implicit_ctor_calls.insert(sig.mangled_name.clone());
                        self.instantiate_pending_method(&sig.mangled_name)?;
                    }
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
