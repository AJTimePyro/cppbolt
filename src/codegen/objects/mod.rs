//! Object construction, initialization, and cleanup.

pub(in crate::codegen) mod cleanup;
mod constructors;
mod global_initializers;
mod initializer_list;
mod lifecycle;
mod member_initializers;
mod static_reference;
pub(in crate::codegen) mod values;

use crate::codegen::*;

/// One namespace-scope object that is initialized before `main` runs.
pub(super) struct GlobalInit<'e> {
    pub(super) ty: &'e Type,
    pub(super) init: &'e Option<Expr>,
    pub(super) offset: u32,
}
