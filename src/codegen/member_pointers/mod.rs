//! Pointer-to-member values, conversions, and calls.

mod calls;
mod emit;
pub(in crate::codegen) mod operands;
mod receiver;

use crate::codegen::*;

pub(super) struct PmfInvokeSite<'a> {
    pub(super) this_slot: u32,
    pub(super) fn_slot: u32,
    pub(super) ret_adjust_slot: u32,
    pub(super) args: &'a [Expr],
    pub(super) param_types: &'a [Type],
    pub(super) ret_ty: &'a Type,
}
