//! Non-integral compile-time values used by constant evaluation.

use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::{BinaryOp, Expr, ExprPos};
use crate::diagnostics::CompileError;

const INVALID: &str = "expression is not an integer constant expression";
use std::collections::HashMap;

/// Identity of a pointer or member-pointer constant. Objects and members stay
/// distinct by name, which is enough for the comparisons C++17 permits in a
/// constant expression without modelling numeric addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstPointer {
    Null,
    Object(String),
    Member(String, String),
}

/// Whether an expression is a null pointer constant usable in a comparison
/// inside a constant expression.
pub(super) fn is_null_literal(expr: &Expr) -> bool {
    match expr {
        Expr::IntLiteral(0, _) | Expr::BoolLiteral(false) => true,
        Expr::Cast { expr, .. } => is_null_literal(expr),
        _ => false,
    }
}

impl ConstPointer {
    /// Reads a pointer-valued operand from an expression. Integral operands
    /// are left to the integer evaluator.
    pub(super) fn from_expr(
        expr: &Expr,
        pointers: Option<&HashMap<String, ConstPointer>>,
    ) -> Option<Self> {
        match expr {
            Expr::Identifier(name) => pointers?.get(name).cloned(),
            Expr::Unary {
                op: crate::ast::expr::UnaryOp::AddrOf,
                expr: inner,
                ..
            } => match &**inner {
                Expr::Identifier(name) => {
                    if let Some((class, member)) = name.rsplit_once("::") {
                        Some(Self::Member(class.to_string(), member.to_string()))
                    } else {
                        Some(Self::Object(name.clone()))
                    }
                }
                _ => None,
            },
            Expr::Cast { expr, .. } => Self::from_expr(expr, pointers),
            _ => None,
        }
    }
}

pub(super) fn eval_pointer_binary(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    if matches!(op, BinaryOp::DotStar | BinaryOp::ArrowStar) {
        let Expr::Identifier(object) = left else {
            return Err(CompileError::new(
                "member-pointer access requires a constexpr object",
                pos.line,
                pos.col,
            ));
        };
        let Some(ConstPointer::Member(_, field)) = ConstPointer::from_expr(right, env.pointers)
        else {
            return Err(CompileError::new(
                "member-pointer operand is not a constant",
                pos.line,
                pos.col,
            ));
        };
        let value = env
            .sema
            .and_then(|sema| sema.static_object_values.get(object.as_str()))
            .and_then(|fields| fields.get(&field))
            .copied()
            .ok_or_else(|| {
                CompileError::new(
                    "member-pointer access is not a constant expression",
                    pos.line,
                    pos.col,
                )
            })?;
        return Ok(Some(value));
    }
    if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
        let left_ptr = ConstPointer::from_expr(left, env.pointers);
        let right_ptr = ConstPointer::from_expr(right, env.pointers);
        if left_ptr.is_some() || right_ptr.is_some() {
            let to_pointer = |value: Option<ConstPointer>, other: &Expr| {
                value.or_else(|| is_null_literal(other).then_some(ConstPointer::Null))
            };
            let (Some(l), Some(r)) = (to_pointer(left_ptr, left), to_pointer(right_ptr, right))
            else {
                return Err(CompileError::new(
                    "pointer comparison with a non-constant operand in constant expression",
                    pos.line,
                    pos.col,
                ));
            };
            let equal = l == r;
            return Ok(Some(i128::from(if op == BinaryOp::Eq {
                equal
            } else {
                !equal
            })));
        }
    }
    Ok(None)
}

pub(crate) const MAX_CONSTEXPR_STEPS: u64 = 1_048_576;
pub(crate) const MAX_CONSTEXPR_CALL_DEPTH: u16 = 512;

pub(super) fn tick(env: ConstexprEnv<'_>) -> Result<(), CompileError> {
    let Some(steps) = env.steps else {
        return Ok(());
    };
    let used = steps.get() + 1;
    if used > MAX_CONSTEXPR_STEPS {
        return Err(CompileError::new(
            "constant expression evaluation limit exceeded",
            0,
            0,
        ));
    }
    steps.set(used);
    Ok(())
}

pub(super) fn consume_step(expr: &Expr, env: ConstexprEnv<'_>) -> Result<(), CompileError> {
    tick(env).map_err(|error| {
        let pos = expr.pos();
        CompileError::new(error.message, pos.line, pos.col)
    })
}

/// Reads the object denoted by a pointer constant. Only objects whose value
/// was recorded during constexpr-global registration can be read.
pub(super) fn eval_deref(inner: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    let Some(ConstPointer::Object(name)) = ConstPointer::from_expr(inner, env.pointers) else {
        let pos = inner.pos();
        return Err(CompileError::new(INVALID, pos.line, pos.col));
    };
    env.constants
        .and_then(|constants| constants.get(&name))
        .or_else(|| {
            env.sema
                .and_then(|sema| sema.static_const_values.get(&name))
        })
        .copied()
        .ok_or_else(|| {
            let pos = inner.pos();
            CompileError::new(INVALID, pos.line, pos.col)
        })
}

pub(super) fn eval_member_constexpr(
    object: &Expr,
    member: &str,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if matches!(object, Expr::This) {
        return env
            .constants
            .and_then(|constants| constants.get(member))
            .copied()
            .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col));
    }
    if let Expr::Identifier(name) = object
        && let Some(value) = env
            .sema
            .and_then(|sema| sema.static_object_values.get(name))
            .and_then(|fields| fields.get(member))
    {
        return Ok(*value);
    }
    env.sema
        .and_then(|sema| sema.resolve_static_member_constexpr(object, member, pos))
        .ok_or_else(|| {
            CompileError::new(
                "expression is not an integer constant expression",
                pos.line,
                pos.col,
            )
        })
}
