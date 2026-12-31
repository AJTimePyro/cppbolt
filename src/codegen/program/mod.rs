//! Module planning, reachability, and emission.

mod emit;
mod exit;
mod indirect_calls;
pub(in crate::codegen) mod plan;
mod prepare;
pub(in crate::codegen) mod reachability;
mod runtime;
mod static_locals;
pub(in crate::codegen) mod strings;
