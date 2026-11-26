//! Assignment and increment evaluation shared by value contexts and statements.

use super::constexpr_eval::{
    ConstexprEnv, INVALID, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::constexpr_ops::eval_binary_values;
use crate::ast::expr::{BinaryOp, Expr, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(crate) fn eval_assign(
    expr: &Expr,
    target: &Expr,
    value: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, expr.pos().line, expr.pos().col);
    if let Expr::Identifier(name) = target
        && env.local_pointer(name).is_some()
        && let Some(pointer) = super::constexpr_value::ConstPointer::from_expr(value, &env)
    {
        env.write_pointer(name, pointer)?;
        return Ok(0);
    }
    let result = eval_integral_constexpr_with_env(value, env)?;
    let key = super::constexpr_value::assignment_target_key(target, env).ok_or_else(invalid)?;
    env.write_int(&key, result)?;
    Ok(result)
}

pub(crate) fn eval_compound_assign(
    op: BinaryOp,
    target: &Expr,
    value: &Expr,
    pos: crate::ast::expr::ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let key = super::constexpr_value::assignment_target_key(target, env).ok_or_else(invalid)?;
    let current = env.local_int(&key).ok_or_else(invalid)?;
    let operand = eval_integral_constexpr_with_env(value, env)?;
    let result = eval_binary_values(op, current, operand, pos)?;
    env.write_int(&key, result)?;
    Ok(result)
}

pub(crate) fn eval_increment(
    op: UnaryOp,
    inner: &Expr,
    pos: crate::ast::expr::ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let inc = matches!(op, UnaryOp::PreInc | UnaryOp::PostInc);
    if let Expr::Identifier(name) = inner
        && let Some(super::constexpr_value::ConstPointer::Object(object, offset)) =
            env.local_pointer(name)
    {
        let delta = if inc { 1 } else { -1 };
        env.write_pointer(
            name,
            super::constexpr_value::ConstPointer::Object(object, offset + delta),
        )?;
        return Ok(if matches!(op, UnaryOp::PostInc | UnaryOp::PostDec) {
            offset as i128
        } else {
            (offset + delta) as i128
        });
    }
    let key = super::constexpr_value::assignment_target_key(inner, env).ok_or_else(invalid)?;
    let current = env.local_int(&key).ok_or_else(invalid)?;
    let next = if inc {
        current.wrapping_add(1)
    } else {
        current.wrapping_sub(1)
    };
    env.write_int(&key, next)?;
    Ok(if matches!(op, UnaryOp::PostInc | UnaryOp::PostDec) {
        current
    } else {
        next
    })
}

pub(crate) fn eval_ternary(
    cond: &Expr,
    then_expr: &Expr,
    else_expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let value = eval_integral_constexpr_with_env(cond, env)?;
    if value != 0 {
        eval_integral_constexpr_with_env(then_expr, env)
    } else {
        eval_integral_constexpr_with_env(else_expr, env)
    }
}

pub(crate) fn eval_integral_cast(
    target_type: &Type,
    inner: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let value = eval_integral_constexpr_with_env(inner, env).or_else(|_| {
        super::constexpr_float::eval_float(inner, env).map(|value| value as i64 as i128)
    })?;
    Ok(convert_integral_constant(
        value,
        target_type,
        env.struct_sizes.unwrap_or(&HashMap::new()),
    ))
}
