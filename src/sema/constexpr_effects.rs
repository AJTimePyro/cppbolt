//! Expression effects (assignment and mutation) in constexpr bodies.

use super::constexpr_bindings::{Bindings, eval_with_locals};
use super::constexpr_call::Flow;
use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::Expr;

/// Evaluates an expression statement. Assignments and increments are handled
/// by the shared evaluator with a mutable frame; calls on local objects write
/// their object mutations back separately.
pub(super) fn eval_effect(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    if let Expr::Call { callee, args, .. } = expr {
        let frame = std::cell::RefCell::new(std::mem::take(bindings));
        let local_env = ConstexprEnv {
            locals: Some(&frame),
            ..env
        };
        let result = super::constexpr_call::eval_constexpr_call_effect(callee, args, local_env);
        *bindings = frame.into_inner();
        return if result.is_ok() {
            Flow::Fallthrough
        } else {
            Flow::Unsupported
        };
    }
    match eval_with_locals(expr, env, bindings) {
        Ok(_) => Flow::Fallthrough,
        Err(_) => Flow::Unsupported,
    }
}
