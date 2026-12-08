//! Template argument deduction and default arguments.

pub(crate) mod argument_match;
pub(in crate::sema) mod arguments;
mod class_arguments;
pub(in crate::sema) mod defaults;
mod member_pointers;
pub(in crate::sema) mod types;
mod function_types;
