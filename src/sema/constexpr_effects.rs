//! Expression effects (assignment and mutation) in constexpr bodies.

use super::constexpr_bindings::Bindings;
use super::constexpr_call::{Flow, eval_with_locals};
use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::Expr;

/// Evaluates an expression statement. Assignments and increments are handled
/// by the shared evaluator with a mutable frame; calls on local objects write
/// their object mutations back separately.
pub(super) fn eval_effect(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    if let Expr::Call { callee, args, .. } = expr {
        let result = super::constexpr_call::with_locals(env, bindings, |local_env| {
            super::constexpr_call::eval_constexpr_call_effect(callee, args, local_env)
        });
        return match result {
            Ok((_, mutated)) => {
                for (name, value) in mutated.ints {
                    bindings.ints.insert(name, value);
                }
                Flow::Fallthrough
            }
            Err(_) => Flow::Unsupported,
        };
    }
    match eval_with_locals(expr, env, bindings) {
        Ok(_) => Flow::Fallthrough,
        Err(_) => Flow::Unsupported,
    }
}
