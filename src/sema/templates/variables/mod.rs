//! Variable template registration and instantiation.

mod explicit;
pub(in crate::sema) mod instantiate;
mod lookup;
pub(in crate::sema) mod members;
mod static_fields;
