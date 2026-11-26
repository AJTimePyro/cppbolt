//! Integral operator evaluation and overflow checks.

use super::constexpr_eval::constant_type;
use super::constexpr_eval::{
    ConstexprEnv, convert_integral_constant, eval_integral_constexpr_with_env,
};
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(crate) fn eval_unary_op(
    op: UnaryOp,
    inner: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if op == UnaryOp::Deref {
        return super::constexpr_value::eval_deref(inner, env);
    }
    let val = eval_integral_constexpr_with_env(inner, env)?;
    let integer_result = |value| {
        Ok(wrap_unsigned(
            value,
            constant_type(inner, env.sema).map(|ty| ty.integer_promotion()),
        ))
    };
    match op {
        UnaryOp::Plus => integer_result(val),
        UnaryOp::Neg => integer_result(-val),
        UnaryOp::Not => Ok(if val == 0 { 1 } else { 0 }),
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
        let l = eval_integral_constexpr_with_env(left, env)?;
        let decided = match op {
            BinaryOp::LogicalAnd => l == 0,
            _ => l != 0,
        };
        if decided {
            return Ok(i128::from(op == BinaryOp::LogicalOr));
        }
        return Ok(i128::from(
            eval_integral_constexpr_with_env(right, env)? != 0,
        ));
    }
    let l = eval_integral_constexpr_with_env(left, env)?;
    let r = eval_integral_constexpr_with_env(right, env)?;
    if op == BinaryOp::Comma {
        return eval_binary_values(op, l, r, pos);
    }
    let (Some(lty), Some(rty)) = (
        constant_type(left, env.sema),
        constant_type(right, env.sema),
    ) else {
        return eval_binary_values(op, l, r, pos);
    };
    let shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
    let ty = if shift {
        lty.integer_promotion()
    } else {
        lty.usual_arithmetic_conversion(&rty)
    };
    if ty.is_signed() {
        return eval_binary_values(op, l, r, pos);
    }
    let convert = |value| convert_integral_constant(value, &ty, &HashMap::new());
    let r = if shift { r } else { convert(r) };
    eval_binary_values(op, convert(l), r, pos).map(convert)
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
