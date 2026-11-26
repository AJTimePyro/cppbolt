//! Local values held while evaluating a constexpr function body.

use super::constexpr_value::ConstPointer;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub(crate) struct Bindings {
    pub(crate) ints: HashMap<String, i128>,
    pub(crate) pointers: HashMap<String, ConstPointer>,
    pub(crate) refs: HashMap<String, ConstPointer>,
    pub(crate) floats: HashMap<String, f64>,
    pub(crate) objects: HashMap<String, String>,
}
