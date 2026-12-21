//! Finds indirect calls that require a Wasm function table.

use crate::codegen::*;

impl Codegen<'_> {
    fn check_expr_has_indirect_call(&self, expr: &Expr) -> bool {
        let mut stack = vec![expr];
        while let Some(expr) = stack.pop() {
            match expr {
                Expr::Call { callee, args, .. } => {
                    if let Expr::Identifier(name) = &**callee {
                        if !self.sema.functions.contains_key(name)
                            && !crate::name::is_printf(name)
                            && name != "malloc"
                            && name != "free"
                        {
                            return true;
                        }
                    } else {
                        return true;
                    }
                    stack.extend(args.iter());
                }
                Expr::Binary { left, right, .. } => {
                    stack.push(left);
                    stack.push(right);
                }
                Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => stack.push(expr),
                Expr::MemberAccess { object, .. } => stack.push(object),
                Expr::ArraySubscript { array, index, .. } => {
                    stack.push(array);
                    stack.push(index);
                }
                Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                    stack.extend(elements.iter())
                }
                Expr::Assign { target, value, .. } => {
                    stack.push(target);
                    stack.push(value);
                }
                Expr::CompoundAssign { target, value, .. } => {
                    stack.push(target);
                    stack.push(value);
                }
                Expr::Ternary {
                    cond,
                    then_expr,
                    else_expr,
                } => {
                    stack.push(cond);
                    stack.push(then_expr);
                    stack.push(else_expr);
                }
                Expr::New {
                    args,
                    array_size,
                    placement,
                    ..
                } => {
                    stack.extend(args.iter());
                    if let Some(size) = array_size {
                        stack.push(size);
                    }
                    stack.extend(placement.iter());
                }
                Expr::Delete { expr, .. } => stack.push(expr),
                _ => {}
            }
        }
        false
    }

    pub(super) fn check_stmt_has_indirect_call(&self, stmt: &Stmt) -> bool {
        match &stmt.kind {
            StmtKind::Expr(e) => self.check_expr_has_indirect_call(e),
            StmtKind::VarDecl { init, .. } => init
                .as_ref()
                .map(|e| self.check_expr_has_indirect_call(e))
                .unwrap_or(false),
            StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
                stmts.iter().any(|s| self.check_stmt_has_indirect_call(s))
            }
            StmtKind::If {
                branches,
                else_stmt,
                ..
            } => {
                branches.iter().any(|(cond, then_stmt)| {
                    self.check_expr_has_indirect_call(cond)
                        || self.check_stmt_has_indirect_call(then_stmt)
                }) || else_stmt
                    .as_ref()
                    .map(|s| self.check_stmt_has_indirect_call(s))
                    .unwrap_or(false)
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
                self.check_expr_has_indirect_call(cond) || self.check_stmt_has_indirect_call(body)
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                init.as_ref()
                    .map(|s| self.check_stmt_has_indirect_call(s))
                    .unwrap_or(false)
                    || cond
                        .as_ref()
                        .map(|e| self.check_expr_has_indirect_call(e))
                        .unwrap_or(false)
                    || step
                        .as_ref()
                        .map(|e| self.check_expr_has_indirect_call(e))
                        .unwrap_or(false)
                    || self.check_stmt_has_indirect_call(body)
            }
            StmtKind::Switch { expr, body } => {
                self.check_expr_has_indirect_call(expr) || self.check_stmt_has_indirect_call(body)
            }
            StmtKind::Return(e, _) => e
                .as_ref()
                .map(|e| self.check_expr_has_indirect_call(e))
                .unwrap_or(false),
            _ => false,
        }
    }
}
