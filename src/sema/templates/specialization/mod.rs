//! Partial specialization matching and ordering.

pub(in crate::sema) mod arguments;
mod confirm;
pub(in crate::sema) mod deduce;
pub(in crate::sema) mod ordering;
pub(in crate::sema) mod select;
