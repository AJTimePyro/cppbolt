use crate::sema::overloads::ranking::same_parameters;
use crate::sema::*;

impl Sema {
    pub(crate) fn resolve_qualified_member_target<'a>(
        &self,
        struct_name: &str,
        member: &'a str,
    ) -> (String, &'a str) {
        if let Some((qual, meth)) = member.rsplit_once("::") {
            // A member alias of the enclosing class (`this->__base::foo`) is
            // registered under the instantiated owner (`D<int>::__base`), so
            // try that spelling before canonicalizing the bare alias name.
            let qualified_alias = format!("{struct_name}::{qual}");
            let alias_target = self
                .lookup_type_alias(&qualified_alias)
                .or_else(|| self.lookup_type_alias(qual));
            let resolved_qual = alias_target.and_then(|ty| match ty {
                Type::Struct(s) => Some(s),
                Type::TemplateInstance { .. } => Some(ty.to_c_type()),
                _ => None,
            });
            let canonical = self
                .canonical_class_name(resolved_qual.as_deref().unwrap_or(qual), Some(struct_name));
            // Any subobject count reaches the class: static members and
            // types ignore the subobject set ([class.member.lookup]/9), and a
            // non-static use checks uniqueness later (/5).
            if canonical == struct_name
                || self.base_subobject_path_count(struct_name, &canonical) > 0
            {
                return (canonical, meth);
            }
        }
        (struct_name.to_string(), member)
    }

    pub(in crate::sema) fn resolve_member_sig(
        &mut self,
        (struct_name, member): (&str, &str),
        (is_const, is_lval): (bool, bool),
        args: &mut [Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let (target_class, target_member) =
            self.resolve_qualified_member_target(struct_name, member);
        let mut non_tmpl = None;
        let all_overloads =
            self.find_method_overloads_in_class(&target_class, target_member, false);
        if !all_overloads.is_empty() {
            Self::check_ref_qualifier_compatibility(&all_overloads, is_lval, pos)?;
            for cand in &all_overloads {
                let (params, _) = Self::member_call_params(cand);
                self.ensure_copy_init_constructors(params, args, arg_types, pos)?;
            }
            non_tmpl = self.select_member_overload_scored(
                (&target_class, target_member),
                (is_const, is_lval),
                arg_types,
                Some(args),
                pos,
            )?;
            if let Some((sig, 0)) = &non_tmpl
                && !sig.qualifiers.is_variadic
            {
                return Ok(Some(sig.clone()));
            }
        }
        let tmpl = self.try_instantiate_member_template(
            crate::sema::templates::functions::member_instantiation::MemberTemplateCall {
                class_name: &target_class,
                method_name: Some(target_member),
                explicit_args: &[],
                static_only: false,
                receiver: (is_const, is_lval),
                arg_types,
                args,
                pos,
                report_rejection: non_tmpl.is_none(),
                allow_explicit: true,
            },
        )?;
        match (non_tmpl, tmpl) {
            (Some((nt_sig, nt_score)), Some(t_sig)) => {
                let t_score = self
                    .score_member_sig(&t_sig, is_const, is_lval, arg_types, Some(args))
                    .and_then(Result::ok)
                    .unwrap_or(usize::MAX);
                Ok(Some(if t_score < nt_score { t_sig } else { nt_sig }))
            }
            (Some((nt_sig, _)), None) => Ok(Some(nt_sig)),
            (None, t) => Ok(t),
        }
    }

    pub(in crate::sema) fn check_ref_qualifier_compatibility(
        all_overloads: &[FunctionSig],
        receiver_is_lvalue: bool,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let has_matching = all_overloads.iter().any(|sig| match sig.ref_qualifier {
            RefQualifier::None => true,
            RefQualifier::LValue => receiver_is_lvalue || crate::sema::sig_receiver_is_const(sig),
            RefQualifier::RValue => !receiver_is_lvalue,
        });
        if !has_matching {
            let msg = if receiver_is_lvalue {
                "cannot call rvalue ref-qualified method on an lvalue"
            } else {
                "cannot call lvalue ref-qualified method on an rvalue"
            };
            return Err(CompileError::new(msg, pos.line, pos.col));
        }
        Ok(())
    }

    pub(in crate::sema) fn select_member_overload(
        &self,
        target: (&str, &str),
        receiver: (bool, bool),
        arg_types: &[Type],
        args: Option<&[Expr]>,
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        Ok(self
            .select_member_overload_scored(target, receiver, arg_types, args, pos)?
            .map(|(sig, _)| sig))
    }

    /// Best-scoring overload ignoring ties (for binary-operator codegen
    /// re-resolution, which needs the winning body instantiated).
    pub(in crate::sema) fn best_member_overload_tolerant(
        &self,
        target: (&str, &str),
        receiver: (bool, bool),
        arg_types: &[Type],
        args: Option<&[Expr]>,
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let (class_name, member) = target;
        let (receiver_const, receiver_is_lvalue) = receiver;
        let overloads = self.find_method_overloads_checked(class_name, member, receiver_const)?;
        let mut best_score = usize::MAX;
        let mut best: Option<&FunctionSig> = None;
        for sig in &overloads {
            if let Some(Ok(score)) =
                self.score_member_sig(sig, receiver_const, receiver_is_lvalue, arg_types, args)
                && score < best_score
            {
                best_score = score;
                best = Some(sig);
            }
        }
        let _ = pos;
        Ok(best.cloned())
    }

    pub(in crate::sema) fn select_member_overload_scored(
        &self,
        target: (&str, &str),
        receiver: (bool, bool),
        arg_types: &[Type],
        args: Option<&[Expr]>,
        pos: ExprPos,
    ) -> Result<Option<(FunctionSig, usize)>, CompileError> {
        let (class_name, member) = target;
        let (receiver_const, receiver_is_lvalue) = receiver;
        let overloads = self.find_method_overloads_checked(class_name, member, receiver_const)?;
        let mut best_score = usize::MAX;
        let mut best: Option<&FunctionSig> = None;
        let mut ambiguous = false;
        for sig in &overloads {
            if let Some(Ok(score)) =
                self.score_member_sig(sig, receiver_const, receiver_is_lvalue, arg_types, args)
            {
                if score < best_score {
                    best_score = score;
                    best = Some(sig);
                    ambiguous = false;
                } else if score == best_score
                    && let Some(best) = best
                    && (!same_parameters(best, sig)
                        || best.qualifiers.is_variadic != sig.qualifiers.is_variadic)
                {
                    ambiguous = true;
                }
            }
        }
        if ambiguous {
            return Err(self.ambiguous_call(member, arg_types, pos));
        }
        if let Some(sig) = best {
            // [expr.ref]/5 and [class.access.base]: the member must be accessible
            // and its class reachable through an accessible base path.
            let owner = sig.declaring_class.as_deref().unwrap_or(class_name);
            let access_name = member.split('<').next().unwrap_or(member);
            self.check_member_access(owner, access_name, pos)?;
            self.check_using_access(class_name, access_name, pos)?;
            if !self.member_introduced_by_using(class_name, access_name)
                && !self.base_path_is_accessible(class_name, owner)
            {
                return Err(CompileError::new(
                    format!("'{}' is an inaccessible base of '{}'", owner, class_name),
                    pos.line,
                    pos.col,
                ));
            }
            // [expr.ref]/5: a non-static member function is used through a
            // single subobject of the class that declares it.
            if !sig.is_static
                && owner != class_name
                && self.base_subobject_path_count(class_name, owner) > 1
            {
                return Err(CompileError::new(
                    format!("'{}' is not a unique base of '{}'", owner, class_name),
                    pos.line,
                    pos.col,
                ));
            }
        }
        Ok(best.cloned().map(|s| (s, best_score)))
    }

    /// Checks that the arguments of a method call match an overload.
    ///
    /// A non-static method's first parameter is the implicit `this`; a
    /// static method has no receiver parameter.
    pub(in crate::sema) fn check_member_arguments(
        &self,
        target: (&str, &str),
        receiver: (bool, bool),
        arg_types: &[Type],
        args: Option<&[Expr]>,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let (class_name, member) = self.resolve_qualified_member_target(target.0, target.1);
        let (receiver_const, receiver_is_lvalue) = receiver;
        let overloads = self.find_method_overloads_checked(&class_name, member, receiver_const)?;
        if overloads.is_empty() {
            if receiver_const {
                let all_overloads = self.find_method_overloads_in_class(&class_name, member, false);
                if !all_overloads.is_empty() {
                    return Err(CompileError::new(
                        format!("method '{member}' exists but cannot be called on a const object"),
                        pos.line,
                        pos.col,
                    ));
                }
            }
            return Ok(());
        }
        let mut conversion_failure: Option<ConversionFailure> = None;
        for sig in &overloads {
            if let Some(Err(failure)) =
                self.score_member_sig(sig, receiver_const, receiver_is_lvalue, arg_types, args)
            {
                conversion_failure.get_or_insert(failure);
            }
        }
        if let Some(failure) = conversion_failure {
            return Err(self.no_matching_conversion(member, &failure, pos));
        }
        let expected = overloads
            .first()
            .map(|s| {
                s.param_types
                    .len()
                    .saturating_sub(usize::from(!s.is_static))
            })
            .unwrap_or(0);
        Err(CompileError::new(
            format!(
                "No matching function call for '{}': expected {} arguments, found {}",
                member,
                expected,
                arg_types.len()
            ),
            pos.line,
            pos.col,
        ))
    }

    fn score_member_sig(
        &self,
        sig: &FunctionSig,
        receiver_const: bool,
        receiver_is_lvalue: bool,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<Result<usize, ConversionFailure>> {
        if receiver_const
            && !sig.is_static
            && !crate::sema::sig_receiver_is_const(sig)
        {
            return None;
        }
        if receiver_is_lvalue && sig.ref_qualifier == RefQualifier::RValue {
            return None;
        }
        if !receiver_is_lvalue
            && sig.ref_qualifier == RefQualifier::LValue
            && !crate::sema::sig_receiver_is_const(sig)
        {
            return None;
        }
        let skip = usize::from(!sig.is_static);
        let params = sig.param_types.get(skip..).unwrap_or(&[]);
        let defaults = sig.default_args.get(skip..).unwrap_or(&[]);
        let min_args = defaults.iter().take_while(|d| d.is_none()).count();
        if arg_types.len() < min_args
            || (!sig.qualifiers.is_variadic && arg_types.len() > params.len())
        {
            return None;
        }
        Some(
            self.score_arguments_with_variadic(params, sig.qualifiers.is_variadic, arg_types, args)
                .map(|score| {
                    let const_bonus =
                        usize::from(!receiver_const && crate::sema::sig_receiver_is_const(sig));
                    let ref_bonus = match (receiver_is_lvalue, sig.ref_qualifier) {
                        (true, RefQualifier::None) | (false, RefQualifier::None) => 1,
                        _ => 0,
                    };
                    score + const_bonus + ref_bonus
                }),
        )
    }
}
