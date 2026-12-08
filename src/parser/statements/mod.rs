//! Statement and exception-handler parsing.

use crate::parser::*;

mod exceptions;
mod parse;
mod selection;
mod variables;

/// Marks every declarator of one declaration as `static`.
fn mark_static(kind: &mut StmtKind) {
    match kind {
        StmtKind::VarDecl { is_static, .. } => *is_static = true,
        StmtKind::VarDeclGroup(stmts) => {
            for stmt in stmts {
                mark_static(&mut stmt.kind);
            }
        }
        _ => {}
    }
}
