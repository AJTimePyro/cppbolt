//! Helpers for evaluating dependent C++17 exception specifications.

use crate::ast::decl::FunctionDecl;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::sema::{FunctionSig, Sema};
use std::collections::HashMap;

impl Sema {
    /// Keeps a function's exception-specification expression for lazy
    /// evaluation at `noexcept` operands.
    pub(in crate::sema) fn record_noexcept_expr(&mut self, mangled: &str, decl: &FunctionDecl) {
        if let Some(expr) = decl
            .substituted_noexcept_expr
            .clone()
            .or_else(|| decl.noexcept_expr.clone())
        {
            self.noexcept_exprs.insert(mangled.to_string(), expr);
        }
    }

    /// Resolves a static-constant name using the instantiated definitions
    /// available at the noexcept query. `owner` is the enclosing class of the
    /// function whose specification is being evaluated.
    pub(in crate::sema) fn lookup_named_constant(
        &self,
        name: &str,
        owner: Option<&str>,
    ) -> Option<i128> {
        if let Some(value) = self.static_const_values.get(name) {
            return Some(*value);
        }
        if let Some(owner) = owner
            && let Some(value) = self.static_const_values.get(&format!("{owner}::{name}"))
        {
            return Some(*value);
        }
        let (base, member) = name.rsplit_once("::")?;
        for prefix in [base.to_string(), format!("std::{base}")] {
            if let Some(alias) = self.lookup_type_alias(&prefix) {
                let spelled = alias.to_c_type();
                // Constant keys spell `integral_constant<bool, false>` as
                // `integral_constant<bool, 0>`.
                let normalized = spelled
                    .replace("static_cast<bool>(false)", "0")
                    .replace("static_cast<bool>(true)", "1")
                    .replace("static_cast<bool>(0)", "0")
                    .replace("static_cast<bool>(1)", "1")
                    .replace("false", "0")
                    .replace("true", "1");
                for owner in [spelled, normalized] {
                    if let Some(value) = self.static_const_values.get(&format!("{owner}::{member}"))
                    {
                        return Some(*value);
                    }
                }
            }
        }
        let mut probe = self.clone();
        let resolved = probe.resolve_nested_type_name(base, 0, 0).ok()??.1?;
        let qualified = format!("{}::{}", resolved.to_c_type(), member);
        self.static_const_values
            .get(&qualified)
            .copied()
            .or_else(|| self.static_const_values.get(member).copied())
    }

    pub(in crate::sema) fn resolve_value_expr(&self, expr: &Expr, owner: Option<&str>) -> Expr {
        match expr {
            Expr::Identifier(name) => self
                .lookup_named_constant(name, owner)
                .map(|value| Expr::IntLiteral(value as i64, Type::Bool))
                .unwrap_or_else(|| expr.clone()),
            Expr::Binary {
                op,
                left,
                right,
                pos,
            } => Expr::Binary {
                op: *op,
                left: Box::new(self.resolve_value_expr(left, owner)),
                right: Box::new(self.resolve_value_expr(right, owner)),
                pos: *pos,
            },
            Expr::Unary {
                op,
                expr: inner,
                pos,
            } => Expr::Unary {
                op: *op,
                expr: Box::new(self.resolve_value_expr(inner, owner)),
                pos: *pos,
            },
            Expr::Cast {
                kind,
                target_type,
                expr: inner,
            } => Expr::Cast {
                kind: *kind,
                target_type: target_type.clone(),
                expr: Box::new(self.resolve_value_expr(inner, owner)),
            },
            _ => expr.clone(),
        }
    }

    /// Selects the assignment operator with the ordinary scoring machinery
    /// and uses its exception specification for `noexcept(a = b)`.
    pub(in crate::sema) fn assignment_is_potentially_throwing(
        &self,
        target: &Expr,
        value: &Expr,
        var_types: Option<&HashMap<String, Type>>,
    ) -> bool {
        let Some(sname) = self.resolve_object_struct_name(target, var_types) else {
            return false;
        };
        let overloads = self.find_method_overloads_in_class(&sname, "operator=", false);
        if overloads.is_empty() {
            return false;
        }
        let mut probe = self.clone();
        let mut rhs = value.clone();
        let Ok(rhs_ty) = probe.analyze_expr_keeping_reference(&mut rhs) else {
            return true;
        };
        let mut best = None;
        let mut best_score = usize::MAX;
        for sig in overloads {
            let params = if sig.param_types.is_empty() {
                &[][..]
            } else {
                &sig.param_types[1..]
            };
            if let Ok(score) = self.score_arguments(
                params,
                std::slice::from_ref(&rhs_ty),
                Some(std::slice::from_ref(&rhs)),
            ) && score < best_score
            {
                best_score = score;
                best = Some(sig);
            }
        }
        best.is_none_or(|sig| !self.sig_is_noexcept(&sig))
    }

    /// Evaluates a retained dependent exception specification with the
    /// semantic state available at the point of the `noexcept` query.
    pub(in crate::sema) fn sig_is_noexcept(&self, sig: &FunctionSig) -> bool {
        if let Some(expr) = self.noexcept_exprs.get(&sig.mangled_name) {
            let owner = sig
                .declaring_class
                .as_deref()
                .or_else(|| sig.name.rsplit_once("::").map(|(owner, _)| owner));
            let resolved = self.resolve_value_expr(expr, owner);
            if let Ok(value) = crate::sema::constexpr::eval::eval_constexpr_with_sema(
                &resolved,
                self,
                Some(&self.static_const_values),
            ) {
                return value != 0;
            }
        }
        sig.qualifiers.is_noexcept
    }
}
