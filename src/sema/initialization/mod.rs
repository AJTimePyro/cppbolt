//! Initialization, conversion, and assignment rules.

mod aggregates;
pub(in crate::sema) mod analyze;
pub(crate) mod assignment;
mod constructor_lookup;
pub(in crate::sema) mod constructors;
pub(in crate::sema) mod conversions;
mod default_init;
mod list;
#[cfg(test)]
mod tests;
