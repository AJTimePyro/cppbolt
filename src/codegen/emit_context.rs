//! Small context structs that group the values the lowering helpers need.
//!
//! The helpers used to take long parameter lists that repeated the same
//! frame slots, flags and declaration pieces at every call site.  Grouping
//! them keeps the signatures short, keeps the related values together, and
//! makes the call sites readable.

use super::*;

/// The receiver and the member being called.
pub(super) struct MemberAccess<'e> {
    pub(super) object: &'e Expr,
    pub(super) member: &'e str,
    pub(super) is_arrow: bool,
}

/// A call to a named function.
pub(super) struct NamedCall<'e> {
    pub(super) callee: &'e Expr,
    pub(super) name: &'e str,
    pub(super) class_name: Option<&'e str>,
}

/// A method call and the frame slots it uses.
///
/// The same struct serves the virtual and the direct lowering: the virtual
/// path uses `slot_idx` and `fn_slot`, the direct path uses the resolved
/// method index instead.
pub(super) struct CallSite<'e> {
    pub(super) class_name: &'e str,
    pub(super) args: &'e [Expr],
    pub(super) slot_idx: usize,
    /// Offset of the vptr for this virtual slot from the receiver's class
    /// start (non-zero for a secondary polymorphic base).
    pub(super) vptr_offset: u32,
    pub(super) this_slot: u32,
    pub(super) fn_slot: u32,
    pub(super) ret_adjust_slot: u32,
}

/// A local array declaration being lowered.
pub(super) struct ArrayLocal<'e> {
    pub(super) elem_ty: &'e Type,
    pub(super) count: usize,
    pub(super) offset: u32,
    pub(super) name: &'e str,
    pub(super) init: &'e Option<Expr>,
    pub(super) stmt: &'e Stmt,
}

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

/// The types of a scalar compound assignment.
pub(super) struct ScalarAssign<'e> {
    pub(super) op: &'e BinaryOp,
    pub(super) ty: &'e Type,
    pub(super) value_ty: &'e Type,
}

/// The frame slots and width of one switch statement.
#[derive(Clone, Copy)]
pub(super) struct SwitchSlots {
    pub(super) target_slot: u32,
    pub(super) matched_slot: u32,
    pub(super) any_match_slot: u32,
    pub(super) switch_is_wide: bool,
}

/// The constructor of a temporary value.
pub(super) struct CtorCall<'e> {
    pub(super) type_name: &'e str,
    pub(super) ctor_idx: u32,
}

/// The element size and count slot of a heap array.
pub(super) struct ArraySlots {
    pub(super) elem_size: i32,
    pub(super) count_slot: u32,
    pub(super) base_slot: u32,
    pub(super) size_slot: u32,
    pub(super) idx_slot: u32,
    pub(super) place_kind: u8,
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

/// 0 = ordinary allocation, 1 = nothrow, 2 = non-allocating placement,
/// 3 = user allocating placement.
pub(super) const PLACE_NONE: u8 = 0;
pub(super) const PLACE_NOTHROW: u8 = 1;
pub(super) const PLACE_NONALLOCATING: u8 = 2;
pub(super) const PLACE_USER: u8 = 3;

#[derive(Clone, Copy)]
pub(super) struct ArrayDeallocInfo {
    pub(super) size_slot: u32,
    pub(super) base_slot: u32,
    pub(super) nothrow: bool,
    pub(super) is_global: bool,
}

/// Parameters for iterating array element constructors/vtables.
pub(super) struct ArrayLoop<'a> {
    pub(super) sname: String,
    pub(super) v_tables: Vec<(u32, u32)>,
    pub(super) slots: &'a ArraySlots,
    pub(super) start_idx: i32,
    pub(super) user_slot: u32,
}

/// One namespace-scope object that is initialized before `main` runs.
pub(super) struct GlobalInit<'e> {
    pub(super) ty: &'e Type,
    pub(super) init: &'e Option<Expr>,
    pub(super) offset: u32,
}

pub(super) struct PmfReceiver<'a> {
    pub(super) left: &'a Expr,
    pub(super) right: &'a Expr,
    pub(super) is_arrow: bool,
    pub(super) this_slot: u32,
}

pub(super) struct PmfInvokeSite<'a> {
    pub(super) this_slot: u32,
    pub(super) fn_slot: u32,
    pub(super) ret_adjust_slot: u32,
    pub(super) args: &'a [Expr],
    pub(super) param_types: &'a [Type],
    pub(super) ret_ty: &'a Type,
}

#[derive(Clone, Copy)]
pub(super) struct ArrayNewSetup {
    pub(super) elem_size: i32,
    pub(super) align: i32,
    pub(super) header: i32,
    pub(super) place_kind: u8,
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
