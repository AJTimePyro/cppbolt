//! Expression type checking and call resolution.

mod allocation;
mod analyze;
mod assignment;
mod binary;
mod calls;
mod cast;
mod cast_validation;
mod const_cast;
mod decltype;
pub(in crate::sema) mod expected_type;
mod friend_access;
mod lambda_captures;
mod lambda_this;
mod lambdas;
mod member_access;
mod member_pointer;
#[cfg(test)]
mod member_pointer_tests;
mod return_type;
mod subscript;
mod unary;
