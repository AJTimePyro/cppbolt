//! Function and member template registration and resolution.

pub(in crate::sema) mod dependence;
pub(in crate::sema) mod member_instantiation;
pub(crate) mod ordering;
pub(in crate::sema) mod redeclaration;
pub(in crate::sema) mod registry;
mod rejections;
mod resolve;
