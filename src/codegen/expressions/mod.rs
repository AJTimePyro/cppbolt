//! Value, address, and operator emission.

mod assignment;
mod binary;
mod conditions;
mod emit;
mod identifier;
mod lvalue;
mod memory;
mod overloaded_binary;
mod types;
mod unary;
mod value_category;

use crate::codegen::*;

/// The operand types of a binary operator.
pub(super) struct BinaryTypes<'e> {
    pub(super) op: &'e BinaryOp,
    pub(super) left_ty: &'e Type,
    pub(super) right_ty: &'e Type,
    /// Full left subtree, used to rank the operator's reference parameters
    /// even when the emitted left operand is a stack value.
    pub(super) left_expr: &'e Expr,
    /// The left value is an lvalue reference result (stack holds address).
    pub(super) left_is_lref: bool,
}
