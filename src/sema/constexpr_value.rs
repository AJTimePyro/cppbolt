//! Non-integral compile-time values used by constant evaluation.

use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::{BinaryOp, Expr, ExprPos};
use crate::diagnostics::CompileError;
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
