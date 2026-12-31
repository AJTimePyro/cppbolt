//! Call lowering, target lookup, and the Wasm calling convention.

pub(in crate::codegen) mod abi;
mod arguments;
mod emit;
mod indirect;
pub(in crate::codegen) mod lookup;
mod member;
mod method_lookup;
mod overload_scoring;
mod printf;

use crate::codegen::*;

/// The receiver and the member being called.
pub(super) struct MemberAccess<'e> {
    pub(super) object: &'e Expr,
    pub(super) member: &'e str,
    pub(super) is_arrow: bool,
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
    /// When the vptr lives inside a virtual base subobject: its owner
    /// class and the vptr's offset within that subobject. The subobject
    /// address itself is then dynamic (through the vbptr).
    pub(super) vptr_virtual_owner: Option<(String, u32)>,
    /// Declaring class whose dropped table may hold this slot (registry
    /// lookup key component); `None` when no registry applies.
    pub(super) registry_decl_id: Option<i64>,
    pub(super) this_slot: u32,
    pub(super) fn_slot: u32,
    pub(super) ret_adjust_slot: u32,
}
