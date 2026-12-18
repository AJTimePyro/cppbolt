//! Declaration registration and translation-unit analysis.

mod enums;
mod friends;
mod globals;
mod member_initializers;
pub(in crate::sema) mod program;
pub(in crate::sema) mod records;
mod register;

mod namespaces;
