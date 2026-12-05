//! Integral operator evaluation and overflow checks.

use super::constexpr_eval::{
    ConstexprEnv, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::constexpr_types::local_expression_type;
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(super) fn eval_condition(expr: &Expr, env: ConstexprEnv<'_>) -> Result<bool, CompileError> {
    if super::constexpr_types::local_expression_type(expr, env).is_some_and(|ty| ty.is_floating()) {
        super::constexpr_float::eval_float(expr, env).map(|value| value != 0.0)
    } else {
        eval_integral_constexpr_with_env(expr, env).map(|value| value != 0)
    }
}

pub(crate) fn eval_unary_op(
    op: UnaryOp,
    inner: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if op == UnaryOp::Deref {
        return super::constexpr_value::eval_deref(inner, env);
    }
    if op == UnaryOp::Not {
        return eval_condition(inner, env).map(|value| i128::from(!value));
    }
    let val = eval_integral_constexpr_with_env(inner, env)?;
    let ty = local_expression_type(inner, env).map(|ty| ty.integer_promotion());
    let integer_result = |value| Ok(wrap_unsigned(value, ty.clone()));
    match op {
        UnaryOp::Plus => integer_result(val),
        UnaryOp::Neg => eval_typed_binary(BinaryOp::Sub, 0, val, ty.as_ref(), pos),
        UnaryOp::BitNot => integer_result(!val),
        _ => Err(CompileError::new(
            "unsupported unary operator in constant expression",
            pos.line,
            pos.col,
        )),
    }
}

pub(crate) fn eval_binary_op(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let Some(value) = super::constexpr_value::eval_pointer_binary(op, left, right, pos, env)? {
        return Ok(value);
    }
    // [expr.log.and]/[expr.log.or]: the right operand is not evaluated when
    // the left operand already decides the result. Comma evaluates both.
    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
        let left = eval_condition(left, env)?;
        if left == (op == BinaryOp::LogicalOr) {
            return Ok(i128::from(left));
        }
        return eval_condition(right, env).map(i128::from);
    }
    if matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    ) && [left, right]
        .iter()
        .any(|expr| local_expression_type(expr, env).is_some_and(|ty| ty.is_floating()))
    {
        return super::constexpr_float::eval_float_binary(op, left, right, env)
            .map(|value| value as i128);
    }
    let l = eval_integral_constexpr_with_env(left, env)?;
    let r = eval_integral_constexpr_with_env(right, env)?;
    if op == BinaryOp::Comma {
        return eval_binary_values(op, l, r, pos);
    }
    let (Some(lty), Some(rty)) = (
        local_expression_type(left, env),
        local_expression_type(right, env),
    ) else {
        return eval_binary_values(op, l, r, pos);
    };
    let shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
    let ty = if shift {
        lty.integer_promotion()
    } else {
        lty.usual_arithmetic_conversion(&rty)
    };
    eval_typed_binary(op, l, r, Some(&ty), pos)
}

pub(super) fn eval_typed_binary(
    op: BinaryOp,
    left: i128,
    right: i128,
    ty: Option<&Type>,
    pos: ExprPos,
) -> Result<i128, CompileError> {
    let Some(ty) = ty.filter(|ty| ty.is_integer()) else {
        return eval_binary_values(op, left, right, pos);
    };
    let overflow =
        || CompileError::new("integer overflow in constant expression", pos.line, pos.col);
    let convert = |value| convert_integral_constant(value, ty, &HashMap::new());
    let l = convert(left);
    let bits = ty.size_of(&HashMap::new()) * 8;
    let r = if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
        if !(0..bits as i128).contains(&right) {
            return Err(CompileError::new(
                "shift count out of range in constant expression",
                pos.line,
                pos.col,
            ));
        }
        right
    } else {
        convert(right)
    };
    if ty.is_signed()
        && bits > 0
        && matches!(op, BinaryOp::Div | BinaryOp::Rem)
        && l == -(1_i128 << (bits - 1))
        && r == -1
    {
        return Err(overflow());
    }
    let value = eval_binary_values(op, l, r, pos)?;
    if ty.is_signed()
        && matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul)
        && convert(value) != value
    {
        return Err(overflow());
    }
    Ok(convert(value))
}

fn wrap_unsigned(value: i128, ty: Option<Type>) -> i128 {
    ty.filter(|ty| !ty.is_signed()).map_or(value, |ty| {
        convert_integral_constant(value, &ty, &HashMap::new())
    })
}

fn check_div_rem(l: i128, r: i128, pos: ExprPos) -> Result<(), CompileError> {
    if r == 0 {
        return Err(CompileError::new(
            "division by zero in constant expression",
            pos.line,
            pos.col,
        ));
    }
    if l == i128::MIN && r == -1 {
        return Err(CompileError::new(
            "integer overflow in constant expression division",
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

fn check_shift_count(r: i128, pos: ExprPos) -> Result<u32, CompileError> {
    if !(0..128).contains(&r) {
        return Err(CompileError::new(
            "shift count out of range in constant expression",
            pos.line,
            pos.col,
        ));
    }
    Ok(r as u32)
}

pub(crate) fn eval_binary_values(
    op: BinaryOp,
    l: i128,
    r: i128,
    pos: ExprPos,
) -> Result<i128, CompileError> {
    match op {
        BinaryOp::Add => Ok(l.wrapping_add(r)),
        BinaryOp::Sub => Ok(l.wrapping_sub(r)),
        BinaryOp::Mul => Ok(l.wrapping_mul(r)),
        BinaryOp::Div => {
            check_div_rem(l, r, pos)?;
            Ok(l / r)
        }
        BinaryOp::Rem => {
            check_div_rem(l, r, pos)?;
            Ok(l % r)
        }
        BinaryOp::BitAnd => Ok(l & r),
        BinaryOp::BitOr => Ok(l | r),
        BinaryOp::BitXor => Ok(l ^ r),
        BinaryOp::Shl => Ok(l.wrapping_shl(check_shift_count(r, pos)?)),
        BinaryOp::Shr => Ok(l.wrapping_shr(check_shift_count(r, pos)?)),
        BinaryOp::LogicalAnd => Ok(if l != 0 && r != 0 { 1 } else { 0 }),
        BinaryOp::LogicalOr => Ok(if l != 0 || r != 0 { 1 } else { 0 }),
        BinaryOp::Eq => Ok(if l == r { 1 } else { 0 }),
        BinaryOp::Ne => Ok(if l != r { 1 } else { 0 }),
        BinaryOp::Lt => Ok(if l < r { 1 } else { 0 }),
        BinaryOp::Le => Ok(if l <= r { 1 } else { 0 }),
        BinaryOp::Gt => Ok(if l > r { 1 } else { 0 }),
        BinaryOp::Ge => Ok(if l >= r { 1 } else { 0 }),
        BinaryOp::Comma => Ok(r),
        BinaryOp::DotStar | BinaryOp::ArrowStar => Err(CompileError::new(
            "pointer-to-member operations are not supported in constant expressions",
            pos.line,
            pos.col,
        )),
    }
}
