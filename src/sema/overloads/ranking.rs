//! Overload resolution: the ranking of the candidates of a call and the
//! diagnostics of a call that no candidate matches.

use crate::sema::*;

/// Deep type equality tolerant of `std::` spelling differences on struct
/// names (a function-pointer parameter spelled with the injected class
/// name vs. the abbreviated typedef spelling of the same type).
pub(crate) fn type_matches(a: &Type, b: &Type) -> bool {
    match (a, b) {
        (Type::Struct(x), Type::Struct(y)) => QualifiedName::new(x).matches(QualifiedName::new(y)),
        (Type::Const(x), Type::Const(y))
        | (Type::Pointer(x), Type::Pointer(y))
        | (Type::Reference(x), Type::Reference(y))
        | (Type::RvalueReference(x), Type::RvalueReference(y)) => type_matches(x, y),
        (Type::Array(x, n), Type::Array(y, m)) => n == m && type_matches(x, y),
        (
            Type::Function {
                return_type: ra,
                param_types: pa,
                ..
            },
            Type::Function {
                return_type: rb,
                param_types: pb,
                ..
            },
        ) => {
            type_matches(ra, rb)
                && pa.len() == pb.len()
                && pa.iter().zip(pb).all(|(x, y)| type_matches(x, y))
        }
        (
            Type::TemplateInstance { name: na, args: aa },
            Type::TemplateInstance { name: nb, args: ab },
        ) => {
            QualifiedName::new(na).matches(QualifiedName::new(nb))
                && aa.len() == ab.len()
                && aa.iter().zip(ab).all(|(x, y)| type_matches(x, y))
        }
        _ => a == b,
    }
}

impl Sema {
    pub(in crate::sema) fn no_matching_constructor(
        &self,
        class_name: &str,
        pos: ExprPos,
    ) -> CompileError {
        let message = if self.in_initializer {
            format!("no matching constructor for initialization of '{class_name}'")
        } else {
            format!("no matching constructor for call to '{class_name}'")
        };
        CompileError::new(message, pos.line, pos.col)
    }

    /// The diagnostic for a call that no overload matches better than another.
    pub(in crate::sema) fn ambiguous_call(
        &self,
        name: &str,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> CompileError {
        let arguments: Vec<String> = arg_types.iter().map(|ty| ty.to_c_type()).collect();
        let joined = arguments.join(", ");
        CompileError::new(
            format!("call of overloaded '{name}({joined})' is ambiguous"),
            pos.line,
            pos.col,
        )
    }

    /// The diagnostic for an argument that does not convert to its parameter.
    pub(in crate::sema) fn no_matching_conversion(
        &self,
        name: &str,
        failure: &ConversionFailure,
        pos: ExprPos,
    ) -> CompileError {
        CompileError::new(
            format!(
                "no matching conversion for argument {} of '{}': cannot convert '{}' to '{}'",
                failure.index + 1,
                name,
                failure.from.to_c_type(),
                failure.to.to_c_type()
            ),
            pos.line,
            pos.col,
        )
    }

    /// Scores how well a candidate matches the argument types.
    ///
    /// Exact matches add no penalty, reference bindings cost 1, and other
    /// conversions cost 2.  The error names the first argument that does not
    /// convert to its parameter.
    #[allow(clippy::result_large_err)]
    pub(in crate::sema) fn score_call_candidate(
        &self,
        cand: &FunctionSig,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Result<usize, ConversionFailure> {
        self.score_arguments_with_variadic(
            &cand.param_types,
            cand.qualifiers.is_variadic,
            arg_types,
            args,
        )
    }

    #[allow(clippy::result_large_err)]
    pub(in crate::sema) fn score_arguments_with_variadic(
        &self,
        params: &[Type],
        is_variadic: bool,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Result<usize, ConversionFailure> {
        if !is_variadic {
            return self.score_arguments(params, arg_types, args);
        }
        let n = arg_types.len().min(params.len());
        self.score_arguments(&params[..n], &arg_types[..n], args)
            .map(|b| b + arg_types.len().saturating_sub(params.len()) * 100)
    }

    fn is_concrete_zero_arg_int_fn(&self, arg_expr: Option<&Expr>) -> bool {
        let Some(expr) = arg_expr else {
            return false;
        };
        let name = match expr {
            Expr::Identifier(name) => name.as_str(),
            Expr::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
                ..
            } => match inner.as_ref() {
                Expr::Identifier(name) => name.as_str(),
                _ => return false,
            },
            _ => return false,
        };
        let key = name.strip_prefix("::").unwrap_or(name);
        let is_zero_arg_int =
            |sig: &FunctionSig| sig.return_type == Type::Int && sig.param_types.is_empty();
        if let Some(sigs) = self.functions.get(key)
            && sigs.iter().any(is_zero_arg_int)
        {
            return true;
        }
        self.open_namespaces.iter().any(|ns| {
            self.functions
                .get(&format!("{ns}::{key}"))
                .is_some_and(|sigs| sigs.iter().any(is_zero_arg_int))
        })
    }

    /// Scores the arguments against the parameters of a signature.
    ///
    /// Exact matches add no penalty, reference bindings cost 1, and other
    /// conversions cost 2.  The error names the first argument that does not
    /// convert to its parameter.
    #[allow(clippy::result_large_err)]
    pub(crate) fn score_argument(
        &self,
        i: usize,
        p: &Type,
        arg_ty: &Type,
        arg_expr: Option<&Expr>,
    ) -> Result<usize, ConversionFailure> {
        let fail = || ConversionFailure {
            index: i,
            from: arg_ty.clone(),
            to: p.clone(),
        };
        let p_decay = p.decay_array();
        let a_decay = arg_ty.decay_array().decay_function();
        if arg_expr
            .is_some_and(|e| matches!(e, Expr::InitializerList { .. } | Expr::TypedInitList { .. }))
            && self.is_initializer_list_type(&p_decay)
        {
            return Ok(0);
        }
        if p.is_reference() {
            return self
                .score_reference_conversion(p, arg_ty, arg_expr)
                .map_err(|_| fail());
        }
        let (p_base, a_base) = (
            p_decay.strip_reference().strip_const(),
            a_decay.strip_reference().strip_const(),
        );
        let exact_match = match (p_base, a_base) {
            (Type::Struct(x), Type::Struct(y)) => {
                QualifiedName::new(x).matches(QualifiedName::new(y))
            }
            (Type::Function { .. }, Type::Function { .. }) => type_matches(p_base, a_base),
            (Type::Pointer(x), Type::Pointer(y)) => type_matches(x, y),
            _ => p_base == a_base,
        };
        if exact_match {
            let move_only_lvalue = matches!(p_base, Type::Struct(s) if self.is_move_only_struct(s))
                && (arg_expr.is_some_and(Expr::is_lvalue) || arg_ty.is_lvalue_reference());
            return if move_only_lvalue { Err(fail()) } else { Ok(0) };
        }
        // Dependent placeholder function type (`int()`) scores as a fn-ptr conversion;
        // do not let a concrete `int()` function match arbitrary fn-ptr parameters.
        if !self.is_concrete_zero_arg_int_fn(arg_expr)
            && matches!(p_decay.strip_const(), Type::Pointer(inner) if matches!(inner.strip_const(), Type::Function { .. }))
            && matches!(a_decay.strip_const(), Type::Pointer(inner) if matches!(inner.strip_const(), Type::Function { return_type, param_types, .. } if **return_type == Type::Int && param_types.is_empty()))
        {
            return Ok(1);
        }
        if let Some(rank) = self.pointer_conversion_rank(&p_decay, &a_decay) {
            return Ok(match rank {
                crate::sema::PointerConversionRank::Qualification => 1,
                crate::sema::PointerConversionRank::Conversion => 2,
            });
        }
        if self.is_promotion(arg_ty, p) {
            return Ok(3);
        }
        if p_decay.is_pointer() && arg_expr.is_some_and(Sema::is_null_pointer_constant) {
            return Ok(4);
        }
        if self.can_copy_init_assign(p, arg_ty, arg_expr) {
            return Ok(if self.is_user_conversion(p, arg_ty) {
                5
            } else {
                4
            });
        }
        if let Type::Struct(sname) = p.strip_const()
            && self.has_template_converting_ctor(sname, arg_ty)
        {
            return Ok(5);
        }
        Err(fail())
    }

    #[allow(clippy::result_large_err)]
    pub(in crate::sema) fn score_arguments(
        &self,
        params: &[Type],
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Result<usize, ConversionFailure> {
        let mut score = 0;
        for (i, arg_ty) in arg_types.iter().enumerate() {
            let Some(p) = params.get(i) else {
                return Err(ConversionFailure {
                    index: i,
                    from: arg_ty.clone(),
                    to: Type::Void,
                });
            };
            score += self.score_argument(i, p, arg_ty, args.and_then(|a| a.get(i)))?;
        }
        Ok(score)
    }

    pub(in crate::sema) fn score_reference_conversion(
        &self,
        p: &Type,
        arg_ty: &Type,
        arg_expr: Option<&Expr>,
    ) -> Result<usize, ()> {
        let is_lvalue = super::adl::expr_is_lvalue(arg_expr, arg_ty);
        if let Type::RvalueReference(inner) = p {
            let matches_type = self.reference_types_compatible(
                inner.strip_const(),
                arg_ty.strip_reference().strip_const(),
            );
            if is_lvalue
                || (arg_ty.strip_reference().is_const() && !inner.is_const())
                || !matches_type
            {
                return Err(());
            }
            Ok(1)
        } else if let Type::Reference(inner) = p {
            if let Some(ok) = self.can_bind_array_reference(inner, arg_ty, arg_expr) {
                let target_const = Self::is_const_array(inner);
                if !ok || (!target_const && !is_lvalue) {
                    return Err(());
                }
                if !target_const {
                    return Ok(1);
                }
                let penalty = if is_lvalue {
                    usize::from(!Self::is_const_array(arg_ty.strip_reference()))
                } else {
                    1
                };
                return Ok(1 + penalty);
            }
            let matches_type = self.reference_types_compatible(
                inner.strip_const(),
                arg_ty.strip_reference().strip_const(),
            );
            if !inner.is_const() {
                if !is_lvalue || arg_ty.strip_reference().is_const() || !matches_type {
                    return Err(());
                }
                Ok(1)
            } else if matches_type {
                let penalty = if is_lvalue {
                    usize::from(!arg_ty.strip_reference().is_const())
                } else {
                    1
                };
                Ok(1 + penalty)
            } else if self.can_copy_init_assign(inner.strip_const(), arg_ty, arg_expr) {
                Ok(3)
            } else if let Type::Struct(sname) = inner.strip_const()
                && self.has_template_converting_ctor(sname, arg_ty)
            {
                Ok(4)
            } else {
                Err(())
            }
        } else {
            Err(())
        }
    }

    pub(in crate::sema) fn find_call_candidates(
        &mut self,
        name: &str,
        arg_types: &[Type],
        dependent: bool,
    ) -> Option<Vec<FunctionSig>> {
        let canonical = Sema::canonical_callee_name(self, name).unwrap_or_else(|| name.to_string());
        let name = canonical.as_str();
        let visible_functions = self.active_visible_functions();
        let mut candidates = self.ordinary_lookup_candidates(name);
        // While re-analyzing a substituted template body, ordinary lookup is
        // limited to the overloads that existed at the template's definition.
        // ADL below is intentionally not filtered: it runs at instantiation.
        // A mangled callee is already a resolved binding from an earlier
        // analysis pass, so it must not be filtered by the definition-time set.
        // It still goes through ADL below, which finds nothing for a mangled
        // name but stays correct for builtin names such as `free`.
        let already_bound = self
            .functions
            .get(name)
            .is_some_and(|sigs| sigs.iter().any(|sig| sig.mangled_name == name));
        if !already_bound && let Some(visible) = &visible_functions {
            candidates = candidates.map(|sigs| {
                sigs.into_iter()
                    .filter(|sig| visible.contains(&sig.mangled_name))
                    .collect()
            });
            if candidates.as_ref().is_some_and(|sigs| sigs.is_empty()) {
                candidates = None;
            }
        }
        // ADL is for unqualified calls only, and its candidates are merged
        // with ordinary lookup rather than used as a fallback. Copy the filter
        // only when ADL needs it; the lookup phase above borrows it.
        if !name.contains("::") {
            let visible_functions = visible_functions.cloned();
            candidates = self.merge_adl_candidates(
                candidates,
                name,
                arg_types,
                dependent,
                visible_functions.as_ref(),
            );
        }
        if candidates.is_none()
            && let Some((class_name, method_name)) = name.rsplit_once("::")
        {
            let mut resolved_class = class_name.to_string();
            if class_name.contains('<')
                && let Ok(Some(inst)) =
                    self.ensure_class_instantiated(class_name, self.current_line, self.current_col)
            {
                resolved_class = inst;
            }
            let mut static_methods =
                self.find_static_methods_in_class(&resolved_class, method_name);
            if static_methods.is_empty() {
                // Classes in std are registered under their plain name.
                let plain = QualifiedName::new(&resolved_class).plain();
                if plain != resolved_class {
                    static_methods = self.find_static_methods_in_class(plain, method_name);
                }
            }
            if !static_methods.is_empty() {
                candidates = Some(static_methods);
            }
        }
        candidates
    }

    /// Merges ADL candidates with ordinary lookup, de-duplicating by mangled name.
    fn merge_adl_candidates(
        &mut self,
        candidates: Option<Vec<FunctionSig>>,
        name: &str,
        arg_types: &[Type],
        dependent: bool,
        visible_functions: Option<&crate::collections::HashSet<String>>,
    ) -> Option<Vec<FunctionSig>> {
        let adl_filter = if dependent {
            None
        } else {
            visible_functions.cloned()
        };
        let mut adl = self.adl_candidates(name, arg_types);
        if let Some(visible) = &adl_filter {
            let friends = self.hidden_friend_names(name, arg_types);
            adl.retain(|sig| {
                visible.contains(&sig.mangled_name) || friends.contains(&sig.mangled_name)
            });
        }
        if adl.is_empty() {
            return candidates;
        }
        let mut merged: Vec<FunctionSig> = Vec::new();
        for sig in candidates.into_iter().flatten().chain(adl) {
            if !merged
                .iter()
                .any(|existing| existing.mangled_name == sig.mangled_name)
            {
                merged.push(sig);
            }
        }
        Some(merged)
    }
}

/// Returns true when two overloads of a method take the same arguments.
///
/// The implicit `this` parameter is not part of the comparison, so a const
/// overload and a non-const overload are different functions.
pub(in crate::sema) fn same_parameters(first: &FunctionSig, second: &FunctionSig) -> bool {
    let first_params = if first.param_types.is_empty() {
        &[][..]
    } else {
        &first.param_types[1..]
    };
    let second_params = if second.param_types.is_empty() {
        &[][..]
    } else {
        &second.param_types[1..]
    };
    first_params == second_params
        && crate::sema::sig_receiver_is_const(first) == crate::sema::sig_receiver_is_const(second)
}

impl Sema {
    /// Returns true when the conversion from `from` to `to` is a promotion.
    ///
    /// A small integer promotes to `int`, an unscoped enum to its underlying
    /// type or that type's promotion, and a `float` promotes to `double`.
    /// Scoped enums (`enum class`) never promote.
    pub(in crate::sema) fn is_promotion(&self, from: &Type, to: &Type) -> bool {
        let from = from.strip_const();
        let to = to.strip_const();
        if let Type::Enum(e) = from
            && self.scoped_enums.contains(&e.name)
        {
            return false;
        }
        match from {
            Type::Bool
            | Type::Char
            | Type::SignedChar
            | Type::UnsignedChar
            | Type::Short
            | Type::UnsignedShort => matches!(to, Type::Int | Type::UnsignedInt),
            // [conv.prom]/4: an unscoped enum converts to its underlying type
            // and, when that promotes, to the promoted underlying type.
            Type::Enum(e) => to == e.underlying.strip_const() || to == e.promotion.strip_const(),
            Type::Float => matches!(to, Type::Double),
            _ => false,
        }
    }

    /// The outcome of the overload resolution of a call.
    pub(in crate::sema) fn select_candidate<'a>(
        &self,
        candidates: &'a [FunctionSig],
        args: &[Expr],
        arg_types: &[Type],
    ) -> CandidateSelection<'a> {
        let mut selection = CandidateSelection::default();
        for cand in candidates {
            let min_args = cand.default_args.iter().take_while(|d| d.is_none()).count();
            let max_args = cand.param_types.len();
            if args.len() < min_args || (!cand.qualifiers.is_variadic && args.len() > max_args) {
                continue;
            }
            let score = match self.score_call_candidate(cand, arg_types, Some(args)) {
                Ok(score) => score,
                Err(failure) => {
                    if selection.conversion_failure.is_none() {
                        selection.conversion_failure = Some(failure);
                    }
                    continue;
                }
            };
            if score < selection.best_score {
                selection.best_score = score;
                selection.best = Some((cand, self.full_arguments(cand, args)));
                selection.ambiguous = false;
            } else if score == selection.best_score
                && let Some((best, _)) = selection.best
                && (best.param_types != cand.param_types
                    || best.qualifiers.is_variadic != cand.qualifiers.is_variadic)
            {
                match self.compare_tied_pointer_candidates(best, cand, arg_types) {
                    std::cmp::Ordering::Less => {
                        selection.best = Some((cand, self.full_arguments(cand, args)));
                        selection.ambiguous = false;
                    }
                    std::cmp::Ordering::Greater => {}
                    std::cmp::Ordering::Equal => selection.ambiguous = true,
                }
            }
        }
        selection
    }

    /// The arguments of a call, with the default arguments filled in.
    pub(in crate::sema) fn full_arguments(&self, cand: &FunctionSig, args: &[Expr]) -> Vec<Expr> {
        let mut full = args.to_vec();
        for index in args.len()..cand.param_types.len() {
            if let Some(Some(default)) = cand.default_args.get(index) {
                full.push(default.clone());
            }
        }
        full
    }
}

/// The outcome of the overload resolution of a call.
pub(in crate::sema) struct CandidateSelection<'a> {
    pub(in crate::sema) best: Option<(&'a FunctionSig, Vec<Expr>)>,
    pub(in crate::sema) best_score: usize,
    pub(in crate::sema) conversion_failure: Option<ConversionFailure>,
    pub(in crate::sema) ambiguous: bool,
}

impl Default for CandidateSelection<'_> {
    fn default() -> Self {
        Self {
            best: None,
            best_score: usize::MAX,
            conversion_failure: None,
            ambiguous: false,
        }
    }
}
