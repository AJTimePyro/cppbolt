//! Type inference for constants folded into non-type template arguments.

use super::Sema;
use super::constexpr_eval::convert_integral_constant;
use super::pack_expansion::NULL_ARG_PREFIX;
use crate::ast::expr::{BinaryOp, Expr, UnaryOp};
use crate::ast::types::Type;
use std::collections::HashMap;

pub(crate) fn constant_type(expr: &Expr, sema: Option<&Sema>) -> Option<Type> {
    integral_expression_type(expr, &|name| {
        // Pointer-typed constants fold to zero; keeping their type is what
        // gives a null NTTP the same identity as an explicit `nullptr`.
        let stripped = sema?.lookup_var(name)?.ty.strip_const().clone();
        let usable = stripped.is_integer()
            || stripped.is_pointer()
            || matches!(stripped, Type::Nullptr | Type::MemberPointer { .. });
        usable.then_some(stripped)
    })
}

fn integral_expression_type(expr: &Expr, lookup: &impl Fn(&str) -> Option<Type>) -> Option<Type> {
    match expr {
        Expr::IntLiteral(_, ty)
        | Expr::Cast {
            target_type: ty, ..
        } if ty.is_integer()
            || ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. }) =>
        {
            Some(ty.strip_const().clone())
        }
        Expr::Identifier(name) => lookup(name),
        Expr::BoolLiteral(_) | Expr::Noexcept(..) => Some(Type::Bool),
        Expr::CharLiteral(_) => Some(Type::Char),
        Expr::SizeofType(_)
        | Expr::SizeofExpr(_)
        | Expr::SizeofPack { .. }
        | Expr::AlignofType(_) => Some(Type::UnsignedInt),
        Expr::IsEmptyType(_) => Some(Type::Bool),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Not => Some(Type::Bool),
            UnaryOp::Plus | UnaryOp::Neg | UnaryOp::BitNot => {
                Some(integral_expression_type(expr, lookup)?.integer_promotion())
            }
            _ => None,
        },
        Expr::Binary {
            op: BinaryOp::Comma,
            right,
            ..
        } => integral_expression_type(right, lookup),
        Expr::Binary {
            op, left, right, ..
        } => Some(super::expr_ops::builtin_binary_result_type(
            op,
            &integral_expression_type(left, lookup)?,
            &integral_expression_type(right, lookup)?,
        )),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let left = integral_expression_type(then_expr, lookup)?;
            let right = integral_expression_type(else_expr, lookup)?;
            Some(if left == right {
                left
            } else {
                left.conditional_result_type(&right)
            })
        }
        _ => None,
    }
}

pub(crate) fn typed_nontype_arg(expr: &Expr, value: i128, sema: Option<&Sema>) -> Type {
    match constant_type(expr, sema) {
        Some(ty)
            if value == 0
                && (ty.is_pointer()
                    || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. })) =>
        {
            Type::DependentNonType(NULL_ARG_PREFIX.to_string())
        }
        Some(ty) => integral_template_argument(value, &ty),
        None => Type::NonType(value),
    }
}

pub(crate) fn integral_template_argument(value: i128, ty: &Type) -> Type {
    let ty = ty.strip_const();
    if !ty.is_integer() || *ty == Type::Int {
        return Type::NonType(value);
    }
    let value = convert_integral_constant(value, ty, &HashMap::new());
    Type::TypedNonType(value, Box::new(ty.clone()))
}
