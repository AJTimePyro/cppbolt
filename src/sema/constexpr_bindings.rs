//! Local values held while evaluating a constexpr function body.

use super::constexpr_value::ConstPointer;
use crate::ast::stmt::{Stmt, StmtKind};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub(crate) struct Bindings {
    pub(crate) ints: HashMap<String, i128>,
    pub(crate) pointers: HashMap<String, ConstPointer>,
    pub(crate) refs: HashMap<String, ConstPointer>,
    pub(crate) floats: HashMap<String, f64>,
    pub(crate) objects: HashMap<String, String>,
}

impl Bindings {
    pub(super) fn restore_declarations(&mut self, stmt: &Stmt, saved: &Self) {
        match &stmt.kind {
            StmtKind::VarDecl { name, .. } => {
                restore_symbol(&mut self.ints, &saved.ints, name);
                restore_symbol(&mut self.pointers, &saved.pointers, name);
                restore_symbol(&mut self.refs, &saved.refs, name);
                restore_symbol(&mut self.floats, &saved.floats, name);
                restore_symbol(&mut self.objects, &saved.objects, name);
            }
            StmtKind::VarDeclGroup(decls) => {
                for decl in decls {
                    self.restore_declarations(decl, saved);
                }
            }
            _ => {}
        }
    }
}

fn restore_symbol<T: Clone>(
    values: &mut HashMap<String, T>,
    saved: &HashMap<String, T>,
    name: &str,
) {
    let belongs_to_symbol = |key: &str| {
        key.strip_prefix(name)
            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(['.', '[']))
    };
    values.retain(|key, _| !belongs_to_symbol(key));
    values.extend(
        saved
            .iter()
            .filter(|(key, _)| belongs_to_symbol(key))
            .map(|(key, value)| (key.clone(), value.clone())),
    );
}
