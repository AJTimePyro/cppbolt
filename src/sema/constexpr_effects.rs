//! Expression effects (assignment and mutation) in constexpr bodies.

use super::constexpr_bindings::Bindings;
use super::constexpr_call::{Flow, eval_with_locals, pointer_with_locals};
use super::constexpr_eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use super::constexpr_value::ConstPointer;
use crate::ast::expr::{Expr, UnaryOp};

pub(super) fn eval_effect(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    if let Some(handled) = eval_pointer_effect(expr, env, bindings) {
        return handled;
    }
    let handled = eval_effect_deref(expr, env, bindings);
    if handled != Flow::Unsupported {
        return handled;
    }
    match eval_integral_constexpr_with_env(expr, env) {
        Ok(_) => Flow::Fallthrough,
        Err(_) => Flow::Unsupported,
    }
}

fn eval_pointer_effect(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) -> Option<Flow> {
    if let Expr::Assign { target, value, .. } = expr
        && let Expr::Unary {
            op: UnaryOp::Deref,
            expr: inner,
            ..
        } = &**target
        && let Some(ConstPointer::Object(name, offset)) = pointer_with_locals(inner, env, bindings)
        && let Ok(result) = eval_with_locals(value, env, bindings)
    {
        let key = if offset == 0 {
            name.clone()
        } else {
            format!("{}[{}]", name, offset)
        };
        bindings.ints.insert(key, result);
        return Some(Flow::Fallthrough);
    }
    if let Expr::Unary { op, expr, .. } = expr
        && matches!(
            op,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
        )
        && let Expr::Unary {
            op: UnaryOp::Deref,
            expr: inner,
            ..
        } = &**expr
        && let Some(ConstPointer::Object(name, offset)) = pointer_with_locals(inner, env, bindings)
    {
        let key = if offset == 0 {
            name.clone()
        } else {
            format!("{}[{}]", name, offset)
        };
        let Some(value) = bindings.ints.get(&key).copied() else {
            return Some(Flow::Unsupported);
        };
        let next = match op {
            UnaryOp::PreInc | UnaryOp::PostInc => value.wrapping_add(1),
            _ => value.wrapping_sub(1),
        };
        bindings.ints.insert(key, next);
        return Some(Flow::Fallthrough);
    }
    None
}

fn eval_effect_deref(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    if let Expr::Assign { target, value, .. } = expr
        && let Expr::Identifier(name) = &**target
    {
        return match eval_with_locals(value, env, bindings) {
            Ok(result) => {
                bindings.ints.insert(name.clone(), result);
                Flow::Fallthrough
            }
            Err(_) => Flow::Unsupported,
        };
    }
    if let Expr::CompoundAssign {
        op, target, value, ..
    } = expr
        && let Expr::Identifier(name) = &**target
    {
        let (Some(current), Ok(target_value)) = (
            bindings.ints.get(name).copied(),
            eval_with_locals(value, env, bindings),
        ) else {
            return Flow::Unsupported;
        };
        return match super::constexpr_eval::eval_binary_values(
            *op,
            current,
            target_value,
            value.pos(),
        ) {
            Ok(result) => {
                bindings.ints.insert(name.clone(), result);
                Flow::Fallthrough
            }
            Err(_) => Flow::Unsupported,
        };
    }
    if let Expr::Unary { op, expr, .. } = expr
        && matches!(
            op,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
        )
        && let Expr::Identifier(name) = &**expr
    {
        let Some(value) = bindings.ints.get(name).copied() else {
            return Flow::Unsupported;
        };
        let next = match op {
            UnaryOp::PreInc | UnaryOp::PostInc => value.wrapping_add(1),
            _ => value.wrapping_sub(1),
        };
        bindings.ints.insert(name.clone(), next);
        return Flow::Fallthrough;
    }
    Flow::Unsupported
}
