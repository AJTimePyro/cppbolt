//! Discovers static locals and reserves their Wasm storage.

use crate::codegen::*;

fn collect_static_vars(stmt: &Stmt, function: &str, out: &mut Vec<(String, Type, Option<Expr>)>) {
    match &stmt.kind {
        StmtKind::VarDecl {
            name,
            ty,
            init,
            is_static,
            ..
        } => {
            if *is_static {
                let gname = crate::name::static_local_name(function, stmt.line, stmt.col, name);
                out.push((gname, ty.clone(), init.clone()));
            }
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                collect_static_vars(s, function, out);
            }
        }
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (_, then_stmt) in branches {
                collect_static_vars(then_stmt, function, out);
            }
            if let Some(eb) = else_stmt {
                collect_static_vars(eb, function, out);
            }
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Switch { body, .. } => {
            collect_static_vars(body, function, out);
        }
        StmtKind::Try { try_body, catches } => {
            collect_static_vars(try_body, function, out);
            for c in catches {
                collect_static_vars(&c.body, function, out);
            }
        }
        _ => {}
    }
}

impl Codegen<'_> {
    pub(super) fn lay_out_function_statics(&mut self, body: &Stmt, func_name: &str) {
        let mut statics = Vec::new();
        collect_static_vars(body, func_name, &mut statics);
        for (gname, gty, _) in statics {
            if !self.global_offsets.contains_key(&gname) {
                self.layout_global(&gname, &gty);
                let guard_off = self.layout_global(&format!("{gname}$guard"), &Type::Int);
                self.static_local_guards.insert(gname, guard_off);
            }
        }
    }
}
