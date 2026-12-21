//! Class template registration and instantiation.

mod completion;
mod identity;
mod instantiate;

pub(in crate::sema) use identity::{ClassCompletion, SpecializationKey};
mod member_aliases;
mod methods;
mod nested;
pub(in crate::sema) mod nested_lookup;
mod registry;
mod transaction;
