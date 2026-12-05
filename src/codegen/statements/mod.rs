//! Statement, control-flow, and local variable emission.

mod emit;
pub(in crate::codegen) mod local_initializers;
mod loops;
pub(in crate::codegen) mod returns;
mod switch;
mod variables;
