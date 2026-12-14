//! Substitution of template arguments into the AST.

pub(in crate::sema) mod alignment;
pub(in crate::sema) mod array_bounds;
pub(in crate::sema) mod expressions;
mod function_defaults;
pub(in crate::sema) mod functions;
mod injected;
mod lambdas;
mod member_packs;
pub(in crate::sema) mod non_type;
mod statements;
#[cfg(test)]
mod tests;
mod types;

pub(in crate::sema) use expressions::substitute_expr;
pub(in crate::sema) use functions::{SubstContext, substitute_function};
pub(in crate::sema) use types::{
    substitute_explicit_params, substitute_static_asserts, substitute_struct, substitute_type,
    substitute_type_full, substitute_type_with_sema,
};
