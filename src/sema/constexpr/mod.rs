//! Compile-time evaluation of C++ values and statements.

mod assignment;
mod bindings;
mod calls;
mod effects;
pub(crate) mod eval;
pub(in crate::sema) mod field_scope;
pub(in crate::sema) mod floating_point;
mod globals;
mod heap;
pub(in crate::sema) use globals::opt_unless_static_assert;
mod locals;
mod operators;
mod overloads;
mod statements;
pub(in crate::sema) mod types;
pub(in crate::sema) mod values;
