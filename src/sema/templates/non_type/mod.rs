//! Evaluation and conversion of non-type template arguments.

mod dependencies;
mod evaluate;
pub(in crate::sema) use evaluate::expr_contains_call;
pub(in crate::sema) mod narrowing;
