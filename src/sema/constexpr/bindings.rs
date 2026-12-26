//! Local frames and scope lookup helpers for constexpr evaluation.

use super::eval::ConstexprEnv;
use crate::collections::HashMap;

/// Object-ID local frame held while evaluating a constexpr function body.
#[derive(Clone, Debug, Default)]
pub(crate) struct LocalFrame {
    pub scopes: super::heap::ScopeStack,
    pub this: Option<super::heap::Place>,
    pub return_float: bool,
}

/// Flattened integer and floating-point field values produced by constructor
/// evaluation for `globals.rs` and `field_scope.rs`.
#[derive(Clone, Debug, Default)]
pub(in crate::sema) struct FlatFields {
    pub(crate) ints: HashMap<String, i128>,
    pub(crate) floats: HashMap<String, f64>,
}

pub(in crate::sema) fn with_frame<T>(
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
    action: impl FnOnce(ConstexprEnv<'_>) -> T,
) -> T {
    let cell = std::cell::RefCell::new(std::mem::take(frame));
    let mut frame_env = env;
    frame_env.frame = Some(&cell);
    let result = action(frame_env);
    *frame = cell.into_inner();
    result
}

impl ConstexprEnv<'_> {
    pub(in crate::sema) fn lookup_in_namespace<T>(
        &self,
        name: &str,
        mut lookup: impl FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        if let Some(global) = name.strip_prefix("::") {
            return lookup(global);
        }
        let mut scope = self.namespace;
        while let Some(namespace) = scope {
            if let Some(found) = lookup(&format!("{namespace}::{name}")) {
                return Some(found);
            }
            scope = namespace.rsplit_once("::").map(|(outer, _)| outer);
        }
        lookup(name)
    }
}
