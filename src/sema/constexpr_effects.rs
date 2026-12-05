//! Expression effects (assignment and mutation) in constexpr bodies.

use super::constexpr_bindings::{Bindings, with_mut_locals};
use super::constexpr_call::Flow;
use super::constexpr_eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use super::constexpr_float::eval_float;
use crate::ast::expr::Expr;

pub(super) fn eval_effect(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    with_mut_locals(env, bindings, |env| match expr {
        Expr::Call { callee, args, .. } => {
            super::constexpr_call::eval_constexpr_call_effect(callee, args, env)
        }
        _ if super::constexpr_types::local_expression_type(expr, env)
            .is_some_and(|ty| ty.is_floating()) =>
        {
            eval_float(expr, env).map(|_| ())
        }
        _ => eval_integral_constexpr_with_env(expr, env).map(|_| ()),
    })
    .map_or(Flow::Unsupported, |()| Flow::Fallthrough)
}
