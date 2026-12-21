//! Template argument deduction and default arguments.

pub(crate) mod argument_match;
pub(in crate::sema) mod arguments;
mod class_arguments;
mod ctad_member_aliases;
mod ctad_ranking;
pub(in crate::sema) mod defaults;
mod function_types;
mod member_pointers;
mod template_instance;
pub(in crate::sema) mod types;
