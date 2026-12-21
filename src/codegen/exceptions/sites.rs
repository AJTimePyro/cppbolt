//! Finds exception sites during program planning and unwind analysis.

use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::ast::types::Type;

fn expr_contains_throw(expr: &Expr) -> bool {
    let mut stack = vec![expr];
    while let Some(e) = stack.pop() {
        if matches!(e, Expr::Throw(..)) {
            return true;
        }
        match e {
            Expr::Unary { expr: inner, .. }
            | Expr::Cast { expr: inner, .. }
            | Expr::PackExpansion { pattern: inner, .. }
            | Expr::Delete { expr: inner, .. } => stack.push(inner),
            Expr::Binary { left, right, .. }
            | Expr::Assign {
                target: left,
                value: right,
                ..
            }
            | Expr::CompoundAssign {
                target: left,
                value: right,
                ..
            }
            | Expr::ArraySubscript {
                array: left,
                index: right,
                ..
            } => {
                stack.push(left);
                stack.push(right);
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
            Expr::Call { callee, args, .. } => {
                stack.push(callee);
                stack.extend(args.iter());
            }
            Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                stack.extend(elements.iter());
            }
            _ => {}
        }
    }
    false
}

pub(in crate::codegen) fn check_stmt_has_try_throw(stmt: &Stmt) -> bool {
    walk_exception_sites(stmt, expr_contains_throw, |_| false, true)
}

/// A braced return of a struct constructs the result in place, which may run a
/// throwing constructor even though the AST holds no call.
fn braced_return_can_construct(expr: &Expr, count_try_throw: bool) -> bool {
    count_try_throw && matches!(expr, Expr::InitializerList { .. })
}

pub(in crate::codegen) fn walk_exception_sites(
    stmt: &Stmt,
    visit_expr: fn(&Expr) -> bool,
    visit_decl_type: fn(&Type) -> bool,
    count_try_throw: bool,
) -> bool {
    let mut stack = vec![stmt];
    while let Some(s) = stack.pop() {
        match &s.kind {
            StmtKind::Throw(..) | StmtKind::Try { .. } if count_try_throw => return true,
            StmtKind::Try { try_body, catches } => {
                stack.extend(catches.iter().map(|catch| &*catch.body));
                stack.push(try_body);
            }
            StmtKind::Expr(e) => {
                if visit_expr(e) {
                    return true;
                }
            }
            StmtKind::VarDecl { ty, init, .. } => {
                if visit_decl_type(ty) {
                    return true;
                }
                if init.as_ref().map(visit_expr).unwrap_or(false) {
                    return true;
                }
            }
            StmtKind::VarDeclGroup(stmts) | StmtKind::Compound(stmts) => {
                stack.extend(stmts.iter());
            }
            StmtKind::If {
                branches,
                else_stmt,
                ..
            } => {
                for (cond, then_s) in branches {
                    if visit_expr(cond) {
                        return true;
                    }
                    stack.push(then_s);
                }
                if let Some(e) = else_stmt {
                    stack.push(e);
                }
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
                if visit_expr(cond) {
                    return true;
                }
                stack.push(body);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(init_s) = init {
                    stack.push(init_s);
                }
                if cond.as_ref().map(visit_expr).unwrap_or(false)
                    || step.as_ref().map(visit_expr).unwrap_or(false)
                {
                    return true;
                }
                stack.push(body);
            }
            StmtKind::Switch { expr, body } => {
                if visit_expr(expr) {
                    return true;
                }
                stack.push(body);
            }
            StmtKind::Return(e, _) | StmtKind::Throw(e) if e.as_ref().is_some_and(visit_expr) => {
                return true;
            }
            StmtKind::Return(Some(e), _) if braced_return_can_construct(e, count_try_throw) => {
                return true;
            }
            _ => {}
        }
    }
    false
}
