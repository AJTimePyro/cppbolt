//! Expression parsing and operator precedence.

#[cfg(test)]
mod fold_tests;
pub(in crate::parser) mod folds;
mod lambdas;
mod precedence;
mod prefix;
mod primary;
