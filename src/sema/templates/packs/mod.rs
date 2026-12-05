//! Parameter pack expansion and fold expressions.

pub(crate) mod expand;
#[cfg(test)]
mod fold_tests;
pub(crate) mod folds;
mod references;
#[cfg(test)]
mod tests;
