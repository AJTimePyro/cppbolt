//! Template argument resolution, substitution, and instantiation.

mod aliases;
pub(in crate::sema) mod classes;
pub(in crate::sema) mod deduction;
pub(in crate::sema) mod functions;
#[cfg(test)]
mod instantiation_tests;
pub(in crate::sema) mod names;
pub(in crate::sema) mod non_type;
pub(crate) mod packs;
pub(in crate::sema) mod resolve_types;
pub(in crate::sema) mod specialization;
pub(in crate::sema) mod substitution;
mod type_traits;
mod underlying_type;
pub(in crate::sema) mod variables;
