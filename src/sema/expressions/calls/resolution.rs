//! Shared helpers for resolving named and member calls.

use crate::sema::overloads::ranking::CandidateSelection;
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::*;

/// The inputs to resolving a call written as a plain identifier.
pub(in crate::sema) struct CallSite<'a> {
    pub(in crate::sema) name: &'a str,
    pub(in crate::sema) args: &'a mut Vec<Expr>,
    pub(in crate::sema) arg_types: &'a [Type],
    pub(in crate::sema) callee: &'a mut Expr,
    pub(in crate::sema) pos: ExprPos,
    pub(in crate::sema) dependent: bool,
}

impl Sema {
    pub(in crate::sema) fn report_no_matching_call(
        &self,
        name: &str,
        arg_types: &[Type],
        args_len: usize,
        sel_cand: (Option<&Vec<FunctionSig>>, Option<CandidateSelection>),
        pos: ExprPos,
    ) -> CompileError {
        let (Some(candidates), Some(selection)) = sel_cand else {
            return CompileError::unresolved_name(
                format!("Undefined function '{name}'"),
                pos.line,
                pos.col,
            );
        };
        if selection.ambiguous {
            return self.ambiguous_call(name, arg_types, pos);
        }
        if let Some(failure) = selection.conversion_failure {
            return self.no_matching_conversion(name, &failure, pos);
        }
        let cand = &candidates[0];
        CompileError::new(
            format!(
                "No matching function call for '{name}': expected {} arguments, found {}",
                cand.param_types.len(),
                args_len
            ),
            pos.line,
            pos.col,
        )
    }

    pub(in crate::sema) fn apply_call_candidate(
        &mut self,
        cand: &FunctionSig,
        mut full_args: Vec<Expr>,
        args: &mut Vec<Expr>,
        arg_types: &[Type],
        target: (&mut Expr, ExprPos),
    ) -> Result<Type, CompileError> {
        let (callee, pos) = target;
        let given = arg_types.len();
        if let Some(defaults) = full_args.get_mut(given..) {
            self.analyze_default_arguments(cand, defaults)?;
        }
        self.convert_call_args(&mut full_args, &cand.param_types, arg_types, pos)?;
        let mangled = cand.mangled_name.clone();
        let mut ret_type = cand.return_type.clone();
        if matches!(ret_type.strip_const(), Type::Struct(_)) {
            self.complete_object_type(&mut ret_type, pos.line, pos.col)?;
        }
        self.instantiate_pending_method(&mangled)?;
        *callee = Expr::Identifier(mangled);
        *args = full_args;
        Ok(ret_type)
    }

    /// Error for a member call whose name has no matching declaration.
    pub(in crate::sema) fn member_call_error(
        &self,
        struct_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Option<CompileError> {
        if !self
            .find_method_overloads_in_class(struct_name, member, false)
            .is_empty()
        {
            return None;
        }
        let has_member_template = self
            .member_templates
            .get(struct_name)
            .or_else(|| {
                self.member_templates
                    .get(QualifiedName::new(struct_name).plain())
            })
            .is_some_and(|templates| {
                templates
                    .iter()
                    .any(|t| QualifiedName::new(&t.name).plain() == member)
            });
        let msg = if has_member_template {
            format!("no matching member function for call to '{member}'")
        } else {
            format!("No member named '{member}' in struct '{struct_name}'")
        };
        Some(CompileError::new(msg, pos.line, pos.col))
    }

    /// Applies the better of a plain overload selection and a template
    /// candidate, returning `None` when no selected candidate can apply.
    pub(in crate::sema) fn apply_best_candidate(
        &mut self,
        site: &mut CallSite<'_>,
        selection: &Option<CandidateSelection<'_>>,
        tmpl_res: &Result<Option<FunctionSig>, CompileError>,
        tmpl_score: Option<usize>,
        shadowed: bool,
    ) -> Option<Result<Type, CompileError>> {
        let sel = selection.as_ref()?;
        if sel.ambiguous {
            return None;
        }
        let (cand, full_args) = sel.best.as_ref()?;
        let pos = site.pos;
        if let Some(t_score) = tmpl_score
            && (t_score < sel.best_score || (t_score == sel.best_score && shadowed))
            && let Ok(Some(sig)) = tmpl_res
        {
            let full = self.full_arguments(sig, site.args.as_slice());
            return Some(self.apply_call_candidate(
                sig,
                full,
                &mut *site.args,
                site.arg_types,
                (&mut *site.callee, pos),
            ));
        }
        Some(self.apply_call_candidate(
            cand,
            full_args.clone(),
            &mut *site.args,
            site.arg_types,
            (&mut *site.callee, pos),
        ))
    }
}

/// A non-function declaration found by ordinary lookup suppresses ADL, so
/// a call that is not a function pointer or functor cannot bind at all.
pub(in crate::sema) fn reject_non_function_callee(
    name: &str,
    ty: &Type,
    pos: ExprPos,
) -> Result<(), CompileError> {
    if !crate::sema::templates::classes::nested_lookup::type_is_dependent(ty) {
        return Err(CompileError::new(
            format!("Undefined function '{name}'"),
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

/// Resolves a qualified callee's class name against the enclosing class's
/// namespace, so a base member written unqualified reaches its registration.
pub(in crate::sema) fn canonicalize_qualified_callee(sema: &Sema, name: &mut String) {
    // A leading :: already selects the global scope. Canonicalizing it as a
    // class-qualified name would change the lookup scope.
    if name.starts_with("::") || name.contains(['<', '>']) {
        return;
    }
    if let Some((qual, member)) = name.rsplit_once("::")
        && let Some(cls) = sema.current_class.clone()
    {
        let canonical = sema.canonical_class_name(qual, Some(&cls));
        if canonical != qual {
            *name = format!("{canonical}::{member}");
        }
    }
}

impl Sema {
    pub(in crate::sema) fn resolve_call_template_or_report(
        &mut self,
        mut site: CallSite<'_>,
        candidates: Option<&Vec<FunctionSig>>,
        selection: Option<crate::sema::overloads::ranking::CandidateSelection>,
        shadowed: bool,
    ) -> Result<Type, CompileError> {
        let tmpl_res =
            self.try_resolve_function_template_call(site.name, site.arg_types, site.args, site.pos);
        if let Err(error) = &tmpl_res
            && error.kind != crate::diagnostics::ErrorKind::Substitution
        {
            return Err(error.clone());
        }
        let tmpl_score = match &tmpl_res {
            Ok(Some(sig)) => self
                .score_call_candidate(sig, site.arg_types, Some(site.args.as_slice()))
                .ok(),
            _ => None,
        };
        if let Some(result) =
            self.apply_best_candidate(&mut site, &selection, &tmpl_res, tmpl_score, shadowed)
        {
            return result;
        }
        if let Ok(Some(sig)) = tmpl_res {
            let full_args = self.full_arguments(&sig, site.args.as_slice());
            return self.apply_call_candidate(
                &sig,
                full_args,
                &mut *site.args,
                site.arg_types,
                (&mut *site.callee, site.pos),
            );
        }
        if let Err(e) = tmpl_res
            && selection.as_ref().and_then(|s| s.best.as_ref()).is_none()
        {
            return Err(e);
        }
        Err(self.report_no_matching_call(
            site.name,
            site.arg_types,
            site.args.len(),
            (candidates, selection),
            site.pos,
        ))
    }

    /// Whether an expression at `pos` was dependent in the template definition
    /// whose body is currently being analyzed. Positions are preserved by
    /// substitution, so this also holds for rewritten and nested expressions.
    pub(in crate::sema) fn expression_is_dependent(&self, pos: ExprPos) -> bool {
        self.current_template_identity
            .as_ref()
            .is_some_and(|identity| {
                let key = crate::sema::templates::functions::registry::dependent_call_key(identity);
                self.dependent_calls
                    .get(key)
                    .is_some_and(|positions| positions.contains(&(pos.line, pos.col)))
            })
    }

    pub(in crate::sema) fn has_functor_template(&self, sname: &str) -> bool {
        self.member_templates
            .get(sname)
            .is_some_and(|templates| templates.iter().any(|m| m.name == "operator()"))
    }
    /// Rewrites a call to a method of the current class into a member access.
    /// Finds a class in the current class's inheritance chain that declares
    /// a member template with this name, with whether it is static.
    pub(in crate::sema) fn find_member_template_owner(
        &self,
        cls: &str,
        name: &str,
    ) -> Option<(String, bool)> {
        let mut queue = vec![cls.to_string()];
        let mut seen = crate::collections::HashSet::default();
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
    pub(in crate::sema) fn redirect_to_method(&self, callee: &mut Expr, name: &str, pos: ExprPos) {
        if self.using_target(name).is_some() {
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
            } else if self.current_func_lacks_this {
                return;
            } else {
                Expr::MemberAccess {
                    object: Box::new(Expr::This),
                    member: name.to_string(),
                    is_arrow: true,
                    pos,
                }
            };
        } else if name != cls_plain
            && let Some(sig) = self.find_method_in_class(cls, name)
        {
            if self.current_func_lacks_this {
                // A friend has no `this`; only a static method is callable.
                if sig.is_static {
                    *callee = Expr::Identifier(format!("{}::{}", cls, name));
                }
                return;
            }
            *callee = Expr::MemberAccess {
                object: Box::new(Expr::This),
                member: name.to_string(),
                is_arrow: true,
                pos,
            };
        } else if !self.current_func_lacks_this
            && let Some((target_class, method_name)) = name.rsplit_once("::")
            && let Some(target_class) = [target_class, QualifiedName::new(target_class).plain()]
                .into_iter()
                .find(|target| self.is_subclass(cls, target))
            && let Some(sig) = self.find_method_in_class(target_class, method_name)
            && !sig.is_static
        {
            let obj = if cls == target_class {
                Expr::This
            } else {
                // Carry the enclosing method's constness into the cast so
                // `B*(this)` from a const member function stays const.
                let base_ty = Type::Struct(target_class.to_string());
                let base_ty = if self.current_func_is_const {
                    Type::Const(Box::new(base_ty))
                } else {
                    base_ty
                };
                Expr::Cast {
                    kind: CastKind::Functional,
                    target_type: Type::Pointer(Box::new(base_ty)),
                    expr: Box::new(Expr::This),
                }
            };
            *callee = Expr::MemberAccess {
                object: Box::new(obj),
                // Keep the qualified spelling: reachability expansion and
                // codegen's qualified-target resolution both key off it.
                member: name.to_string(),
                is_arrow: true,
                pos,
            };
        } else {
            self.redirect_lambda_member(callee, name, base_name, pos);
        }
    }

    /// Rewrites a call inside a lambda to go through the captured object
    /// instead of the closure's own `this`.
    fn redirect_lambda_member(&self, callee: &mut Expr, name: &str, base_name: &str, pos: ExprPos) {
        let Some(context) = self.lambda_this.last().cloned() else {
            return;
        };
        let object = super::super::lambda_this::lambda_member_object(&context, pos);
        if let Some((owner, is_static)) = self.find_member_template_owner(&context.class, base_name)
        {
            *callee = if is_static {
                Expr::Identifier(format!("{}::{}", owner, name))
            } else {
                Expr::MemberAccess {
                    object: Box::new(object),
                    member: name.to_string(),
                    is_arrow: !context.is_copy,
                    pos,
                }
            };
        } else if self.find_method_in_class(&context.class, name).is_some() {
            *callee = Expr::MemberAccess {
                object: Box::new(object),
                member: name.to_string(),
                is_arrow: !context.is_copy,
                pos,
            };
        } else if let Some((target, method)) = name.rsplit_once("::")
            && (target == context.class
                || QualifiedName::new(target).plain() == QualifiedName::new(&context.class).plain())
            && self.find_method_in_class(target, method).is_some()
        {
            *callee = Expr::MemberAccess {
                object: Box::new(object),
                member: method.to_string(),
                is_arrow: !context.is_copy,
                pos,
            };
        }
    }

    /// Returns the explicit parameters and defaults of a member call.
    ///
    /// A non-static method's first parameter is the implicit `this`; a static
    /// method starts at index zero.
    pub(in crate::sema) fn member_call_params(sig: &FunctionSig) -> (&[Type], &[Option<Expr>]) {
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
    pub(in crate::sema) fn fill_member_defaults(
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
        self.analyze_default_arguments(sig, &mut args[given..])
    }

    pub(in crate::sema) fn analyze_default_arguments(
        &mut self,
        sig: &FunctionSig,
        defaults: &mut [Expr],
    ) -> Result<(), CompileError> {
        if defaults.is_empty() {
            return Ok(());
        }
        let caller_scopes = std::mem::take(&mut self.scopes);
        let caller_class = std::mem::replace(&mut self.current_class, sig.declaring_class.clone());
        let context = sig
            .declaring_class
            .as_ref()
            .map(|class| format!("{class}::"))
            .or_else(|| sig.name.rsplit_once("::").map(|(ns, _)| format!("{ns}::")));
        let caller_func = std::mem::replace(&mut self.current_func_name, context);
        let result = defaults
            .iter_mut()
            .try_for_each(|arg| self.analyze_expr(arg).map(|_| ()));
        self.current_func_name = caller_func;
        self.current_class = caller_class;
        self.scopes = caller_scopes;
        result
    }

    pub(in crate::sema) fn default_argument_callee(&self, name: &str) -> Option<String> {
        if name.contains("::") {
            return None;
        }
        let mut scope = self.current_func_name.as_deref()?.strip_suffix("::")?;
        let base = split_template_call_name(name).map_or(name, |(base, _)| base);
        loop {
            let qualified = format!("{scope}::{base}");
            if self.functions.contains_key(&qualified)
                || self.function_templates.contains_key(&qualified)
            {
                return Some(format!("{scope}::{name}"));
            }
            scope = scope.rsplit_once("::")?.0;
        }
    }
}
