//! Support types for pointer-to-member lowering.

use crate::codegen::*;

pub(crate) struct MemberPointerCall<'a> {
    pub left: &'a Expr,
    pub right: &'a Expr,
    pub is_arrow: bool,
    pub args: &'a [Expr],
}

pub(crate) struct MemberPointerCmp<'a> {
    pub op: &'a BinaryOp,
    pub lty: &'a Type,
    pub rty: &'a Type,
    pub left: Option<&'a Expr>,
    pub right: &'a Expr,
}

pub(in crate::codegen) struct PmfSlots {
    pub(in crate::codegen) this: u32,
    pub(in crate::codegen) fn_slot: u32,
    pub(in crate::codegen) ret_adjust: u32,
}
