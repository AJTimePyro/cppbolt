//! Statement analysis and desugaring.

mod analyze;
mod if_stmt;
mod range_for;
mod returns;
mod structured_bindings;
pub(in crate::sema) mod variables;
