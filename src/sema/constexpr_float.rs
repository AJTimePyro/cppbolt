//! Floating-point evaluation for constant expressions that use `float` or
//! `double`. C++17 permits floating literals and arithmetic in a constant
//! expression; only non-type template arguments exclude floating types.

use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

const INVALID: &str = "expression is not a floating constant expression";

fn error(pos: ExprPos) -> CompileError {
    CompileError::new(INVALID, pos.line, pos.col)
}

/// Evaluates an expression to a floating value using C++17 double arithmetic.
pub(super) fn eval_float(expr: &Expr, env: ConstexprEnv<'_>) -> Result<f64, CompileError> {
    match expr {
        Expr::FloatLiteral(value, _) => Ok(*value),
        Expr::IntLiteral(value, _) => Ok(*value as f64),
        Expr::BoolLiteral(value) => Ok(if *value { 1.0 } else { 0.0 }),
        Expr::CharLiteral(value) => Ok(f64::from(u32::from(*value))),
        Expr::Identifier(name) => env
            .locals
            .and_then(|locals| locals.floats.get(name))
            .or_else(|| env.floats.and_then(|values| values.get(name)))
            .copied()
            .ok_or_else(|| error(expr.pos())),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Plus => eval_float(expr, env),
            UnaryOp::Neg => eval_float(expr, env).map(|value| -value),
            UnaryOp::Not => eval_float(expr, env).map(|value| f64::from(value == 0.0)),
            _ => Err(error(expr.pos())),
        },
        Expr::Binary {
            op, left, right, ..
        } => eval_float_binary(*op, left, right, env),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            if eval_float(cond, env)? != 0.0 {
                eval_float(then_expr, env)
            } else {
                eval_float(else_expr, env)
            }
        }
        Expr::Cast {
            target_type, expr, ..
        } => {
            let value = eval_float(expr, env)?;
            if matches!(target_type.strip_const(), Type::Float) {
                Ok(value as f32 as f64)
            } else {
                Ok(value)
            }
        }
        _ => Err(error(expr.pos())),
    }
}

fn eval_float_binary(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
        let l = eval_float(left, env)?;
        let decided = match op {
            BinaryOp::LogicalAnd => l == 0.0,
            _ => l != 0.0,
        };
        if decided {
            return Ok(f64::from(op == BinaryOp::LogicalOr));
        }
        return eval_float(right, env).map(|value| f64::from(value != 0.0));
    }
    let l = eval_float(left, env)?;
    let r = eval_float(right, env)?;
    let result = match op {
        BinaryOp::Add => l + r,
        BinaryOp::Sub => l - r,
        BinaryOp::Mul => l * r,
        BinaryOp::Div if r == 0.0 => return Err(error(left.pos())),
        BinaryOp::Div => l / r,
        BinaryOp::Eq => f64::from(l == r),
        BinaryOp::Ne => f64::from(l != r),
        BinaryOp::Lt => f64::from(l < r),
        BinaryOp::Le => f64::from(l <= r),
        BinaryOp::Gt => f64::from(l > r),
        BinaryOp::Ge => f64::from(l >= r),
        BinaryOp::Comma => r,
        _ => return Err(error(left.pos())),
    };
    Ok(result)
}

/// Builds an environment containing the program's floating constants and
/// evaluates a condition as a C++17 bool.
pub fn eval_float_condition(
    expr: &Expr,
    sema: &super::Sema,
    floats: &HashMap<String, f64>,
) -> Result<bool, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes: Some(&sema.struct_sizes),
        struct_aligns: Some(&sema.struct_aligns),
        floats: Some(floats),
        sema: Some(sema),
        steps: Some(&steps),
        ..Default::default()
    };
    Ok(eval_float(expr, env)? != 0.0)
}
