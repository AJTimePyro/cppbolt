//! Lowering for C++ allocation and deallocation.

mod array_construction;
mod array_placement;
mod delete;
mod dispatch;
pub(in crate::codegen) mod new;
mod new_scalar;
mod new_array;

use crate::codegen::*;

/// The element size and count slot of a heap array.
pub(super) struct ArraySlots {
    pub(super) elem_size: i32,
    pub(super) count_slot: u32,
    pub(super) base_slot: u32,
    pub(super) size_slot: u32,
    pub(super) idx_slot: u32,
    pub(super) nonallocating: bool,
    pub(super) nothrow: bool,
    pub(super) is_global: bool,
    pub(super) header: i32,
    pub(super) failure_delete: ArrayFailureDelete,
}

pub(super) enum ArrayFailureDelete {
    None,
    Ordinary,
    Placement(ArrayPlacementDelete),
}

pub(super) struct ArrayPlacementDelete {
    pub(super) index: u32,
    pub(super) alignment: Option<i32>,
    pub(super) args: Vec<(u32, Type)>,
}

#[derive(Clone, Copy)]
pub(super) struct ArrayDeallocInfo {
    pub(super) size_slot: u32,
    pub(super) base_slot: u32,
    pub(super) nothrow: bool,
    pub(super) is_global: bool,
}

/// The constructor argument list and initialization form of a `new` expression.
pub(super) struct NewInitArgs<'a> {
    pub(super) args: &'a [Expr],
    pub(super) value_init: bool,
}

/// Parameters for iterating array element constructors/vtables.
pub(super) struct ArrayLoop<'a> {
    pub(super) sname: String,
    pub(super) v_tables: Vec<(u32, u32)>,
    pub(super) slots: &'a ArraySlots,
    pub(super) start_idx: i32,
    pub(super) user_slot: u32,
    pub(super) zero_first: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ArrayNewSetup {
    pub(super) elem_size: i32,
    pub(super) align: i32,
    pub(super) header: i32,
    pub(super) nothrow: bool,
    pub(super) nonallocating: bool,
    pub(super) is_global: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ArrayPlacement<'a> {
    pub(super) exprs: &'a [Expr],
    pub(super) types: &'a [Type],
    pub(super) array_size: Option<&'a Expr>,
}
