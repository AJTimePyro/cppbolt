//! Overload scoring shared by function, method, and constructor lookup.

use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Scores how well a parameter list matches the argument types.
    ///
    /// Lower is better: exact match (0), const/reference adjustment (1-2),
    /// arithmetic conversion (10), standard conversion (20), and user-defined
    /// conversion (1000). Arguments past the fixed parameters of a variadic
    /// signature cost 100 each, mirroring sema. Returns `None` when the
    /// arguments cannot bind.
    pub(crate) fn score_overload_params(
        &self,
        params: &[Type],
        arg_types: &[Type],
        args: Option<&[Expr]>,
        is_variadic: bool,
    ) -> Option<usize> {
        if arg_types.len() < params.len() || (!is_variadic && arg_types.len() != params.len()) {
            return None;
        }
        let mut score = 0;
        for (i, (p, a)) in params.iter().zip(arg_types).enumerate() {
            score += self.score_one_param(p, a, args.and_then(|s| s.get(i)))?;
        }
        if is_variadic {
            score += 100 * arg_types.len().saturating_sub(params.len());
        }
        Some(score)
    }

    fn score_one_param(&self, p: &Type, a: &Type, arg_expr: Option<&Expr>) -> Option<usize> {
        let p_decay = p.decay_array();
        let a_decay = a.decay_array();
        if crate::sema::type_matches(p_decay.strip_const(), a_decay.strip_const()) {
            // An exact type match still has to respect value category: an
            // lvalue must not bind T&&, an xvalue must not bind mutable T&.
            let category_ok = if p_decay.is_rvalue_reference() {
                !self.arg_is_lvalue(a, arg_expr)
            } else if matches!(p_decay.strip_const(), Type::Reference(inner) if !inner.is_const()) {
                self.arg_is_lvalue(a, arg_expr)
            } else {
                true
            };
            if category_ok {
                return Some(usize::from(p_decay != a_decay));
            }
        }
        if matches!(p_decay.strip_const(), Type::Pointer(inner) if matches!(inner.strip_const(), Type::Function { .. }))
            && matches!(a_decay.strip_const(), Type::Pointer(inner) if matches!(inner.strip_const(), Type::Function { return_type, param_types, .. } if **return_type == Type::Int && param_types.is_empty()))
        {
            return Some(1);
        }
        if let Some(rank) = self.sema.pointer_conversion_rank(&p_decay, &a_decay) {
            return Some(match rank {
                crate::sema::PointerConversionRank::Qualification => 1,
                crate::sema::PointerConversionRank::Conversion => 2,
            });
        }
        if p_decay.is_pointer() && (a.is_integer() || *a == Type::Nullptr) {
            return Some(20);
        }
        if p.is_reference()
            && let Some(inner) = p.deref_type()
        {
            return self.score_reference_param(p, inner, a, arg_expr);
        }
        if (p.is_integer() && a.is_integer()) || (p.is_floating() && a.is_floating()) {
            return Some(10);
        }
        if self.sema.can_copy_init_assign(p, a, arg_expr) {
            let is_user_conv = matches!(p.strip_const().strip_reference(), Type::Struct(_))
                && !matches!(a.strip_const().strip_reference(), Type::Struct(_));
            return Some(if is_user_conv { 1000 } else { 20 });
        }
        None
    }

    /// Whether the argument is an lvalue for binding purposes. A raw
    /// rvalue-reference argument type encodes an xvalue unless the argument
    /// names a variable (an rvalue-reference variable is itself an lvalue);
    /// the expression check runs under an empty context, which cannot
    /// resolve template-parameter variables.
    fn arg_is_lvalue(&self, a: &Type, arg_expr: Option<&Expr>) -> bool {
        if a.is_rvalue_reference() {
            matches!(arg_expr, Some(Expr::Identifier(_)))
        } else if a.is_lvalue_reference() {
            true
        } else if let Some(expr) = arg_expr {
            self.is_expr_lvalue(expr, &FunctionContext::default())
        } else {
            true
        }
    }

    fn score_reference_param(
        &self,
        p: &Type,
        inner: &Type,
        a: &Type,
        arg_expr: Option<&Expr>,
    ) -> Option<usize> {
        let is_lval = self.arg_is_lvalue(a, arg_expr);
        let matches_type = self
            .sema
            .reference_types_compatible(inner.strip_const(), a.strip_reference().strip_const());
        if p.is_rvalue_reference() {
            if is_lval || (a.strip_reference().is_const() && !inner.is_const()) || !matches_type {
                return None;
            }
            return Some(1);
        }
        if !inner.is_const() {
            if !is_lval || a.strip_reference().is_const() || !matches_type {
                return None;
            }
            return Some(1);
        }
        if matches_type {
            let penalty = if is_lval {
                usize::from(!a.strip_reference().is_const())
            } else {
                1
            };
            return Some(1 + penalty);
        }
        if self
            .sema
            .can_copy_init_assign(inner.strip_const(), a, arg_expr)
        {
            // Binding a class reference to a non-class argument needs a
            // user-defined conversion; rank it below a direct by-value
            // constructor so the nearer overload wins.
            let is_user_conv = matches!(inner.strip_const(), Type::Struct(_))
                && !matches!(a.strip_const().strip_reference(), Type::Struct(_));
            return Some(if is_user_conv { 2000 } else { 3 });
        }
        None
    }
}
