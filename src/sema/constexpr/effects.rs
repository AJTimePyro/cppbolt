//! Expression effects (assignment and mutation) in constexpr bodies.

use super::bindings::{Bindings, with_mut_locals};
use super::calls::Flow;
use super::eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use super::floating_point::eval_float;
use crate::ast::expr::Expr;

pub(in crate::sema) fn eval_effect(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) -> Flow {
    with_mut_locals(env, bindings, |env| match expr {
        Expr::Call { callee, args, .. } => {
            match super::eval::eval_builtin_intrinsic(callee, args, env) {
                Ok(Some(_)) => Ok(()),
                Ok(None) => super::calls::eval_constexpr_call_effect(callee, args, env),
                Err(err) => Err(err),
            }
        }
        _ if super::types::local_expression_type(expr, env).is_some_and(|ty| ty.is_floating()) => {
            eval_float(expr, env).map(|_| ())
        }
        _ => eval_integral_constexpr_with_env(expr, env).map(|_| ()),
    })
    .map_or(Flow::Unsupported, |()| Flow::Fallthrough)
}
