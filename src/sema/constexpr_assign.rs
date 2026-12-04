//! Assignment and increment evaluation shared by value contexts and statements.

use super::constexpr_eval::{
    ConstexprEnv, INVALID, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::constexpr_ops::eval_typed_binary;
use super::constexpr_types::local_expression_type;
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
    let target_ty = local_expression_type(target, env);
    let ty = target_ty.as_ref().map(|target| {
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
            target.integer_promotion()
        } else {
            local_expression_type(value, env).map_or_else(
                || target.integer_promotion(),
                |rhs| target.usual_arithmetic_conversion(&rhs),
            )
        }
    });
    let result = eval_typed_binary(op, current, operand, ty.as_ref(), pos)?;
    let result = target_ty.as_ref().map_or(result, |ty| {
        convert_integral_constant(result, ty, &HashMap::new())
    });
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
        let next = offset.checked_add(delta).ok_or_else(invalid)?;
        env.write_pointer(
            name,
            super::constexpr_value::ConstPointer::Object(object, next),
        )?;
        return Ok(if matches!(op, UnaryOp::PostInc | UnaryOp::PostDec) {
            offset as i128
        } else {
            next as i128
        });
    }
    let key = super::constexpr_value::assignment_target_key(inner, env).ok_or_else(invalid)?;
    let current = env.local_int(&key).ok_or_else(invalid)?;
    let ty = local_expression_type(inner, env);
    let promoted = ty.as_ref().map(Type::integer_promotion);
    let next = eval_typed_binary(
        if inc { BinaryOp::Add } else { BinaryOp::Sub },
        current,
        1,
        promoted.as_ref(),
        pos,
    )?;
    let next = ty.as_ref().map_or(next, |ty| {
        convert_integral_constant(next, ty, &HashMap::new())
    });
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
    let value = if local_expression_type(inner, env).is_some_and(|ty| ty.is_floating()) {
        let value = super::constexpr_float::eval_float(inner, env)?;
        float_to_integer(value, target_type, inner.pos())?
    } else {
        eval_integral_constexpr_with_env(inner, env)?
    };
    Ok(convert_integral_constant(
        value,
        target_type,
        env.struct_sizes.unwrap_or(&HashMap::new()),
    ))
}

pub(super) fn float_to_integer(
    value: f64,
    target: &Type,
    pos: crate::ast::expr::ExprPos,
) -> Result<i128, CompileError> {
    if target.strip_const() == &Type::Bool {
        return Ok(i128::from(value != 0.0));
    }
    let value = value.trunc();
    let bits = target.size_of(&HashMap::new()) as i32 * 8;
    let limit = 2.0_f64.powi(bits - i32::from(target.is_signed()));
    let min = if target.is_signed() { -limit } else { 0.0 };
    if !value.is_finite() || value < min || value >= limit {
        return Err(CompileError::new(
            "floating value out of range in constant expression",
            pos.line,
            pos.col,
        ));
    }
    Ok(value as i128)
}
