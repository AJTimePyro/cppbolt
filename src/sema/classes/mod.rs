//! Class layout, member lookup, and implicit special members.

pub(crate) mod deleted_members;
mod dump;
mod implicit_copy_move;
pub(crate) mod implicit_lifecycle;
pub(crate) mod inherited_ctors;
mod layout;
pub(in crate::sema) mod layout_types;
pub(in crate::sema) mod member_lookup;
pub(in crate::sema) mod member_set;
pub(in crate::sema) mod receiver;
mod validate_overrides;
pub(in crate::sema) mod virtual_signature;
mod vtables;
