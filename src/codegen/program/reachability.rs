//! AST walks used by dead-code elimination, static-local discovery, and
//! address-taken function collection.

use crate::codegen::*;

pub(in crate::codegen) fn expr_has_allocation_or_unwind(expr: &Expr, check_unwind: bool) -> bool {
    let mut stack = vec![expr];
    while let Some(expr) = stack.pop() {
        match expr {
            Expr::New { .. } | Expr::Delete { .. } => return true,
            Expr::Binary { left, right, .. } => stack.extend([left.as_ref(), right.as_ref()]),
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => stack.push(expr),
            Expr::Call { .. } | Expr::Throw(..) if check_unwind => return true,
            Expr::Call { callee, args, .. } => {
                stack.push(callee);
                stack.extend(args.iter());
            }
            Expr::MemberAccess { object, .. } => stack.push(object),
            Expr::ArraySubscript { array, index, .. } => {
                stack.extend([array.as_ref(), index.as_ref()]);
            }
            Expr::TypedInitList { ty, .. }
                if check_unwind
                    && matches!(ty.strip_const(), Type::Struct(_) | Type::Array(..)) =>
            {
                return true;
            }
            Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                stack.extend(elements.iter())
            }
            Expr::PackExpansion { pattern, .. } => stack.push(pattern),
            Expr::SizeofExpr(expr) if !check_unwind => stack.push(expr),
            Expr::Assign { target, value, .. } | Expr::CompoundAssign { target, value, .. } => {
                stack.extend([target.as_ref(), value.as_ref()]);
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                stack.extend([cond.as_ref(), then_expr.as_ref(), else_expr.as_ref()]);
            }
            _ => {}
        }
    }
    false
}

pub(in crate::codegen) fn check_stmt_has_new_delete(stmt: &Stmt) -> bool {
    crate::codegen::exceptions::sites::walk_exception_sites(
        stmt,
        |expr| expr_has_allocation_or_unwind(expr, false),
        |_| false,
        false,
    )
}

/// Conservatively records names that may escape as function pointers.
///
/// A bare identifier callee is a named call or a function-pointer variable; it
/// does not by itself take a function's address, so only nested callee
/// expressions are visited.
pub(in crate::codegen) fn collect_address_taken_expr(
    expr: &Expr,
    address_taken: &mut HashSet<String>,
) {
    let mut stack = vec![expr];
    while let Some(expr) = stack.pop() {
        match expr {
            Expr::Call { callee, args, .. } => {
                if !matches!(&**callee, Expr::Identifier(_)) {
                    stack.push(callee);
                }
                stack.extend(args.iter());
            }
            Expr::Identifier(name) => {
                let mangled = decode_member_pointer_name(name)
                    .map(|(_, m)| m)
                    .unwrap_or(name);
                address_taken.insert(mangled.to_string());
                address_taken.insert(QualifiedName::new(mangled).alternate().into_owned());
            }
            Expr::Unary {
                op: UnaryOp::AddrOf,
                expr,
                ..
            } => {
                if let Expr::Identifier(name) = &**expr {
                    let mangled = decode_member_pointer_name(name)
                        .map(|(_, m)| m)
                        .unwrap_or(name);
                    address_taken.insert(mangled.to_string());
                } else {
                    stack.push(expr);
                }
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => stack.push(expr),
            Expr::Binary { left, right, .. } => {
                stack.push(left);
                stack.push(right);
            }
            Expr::Assign { target, value, .. } | Expr::CompoundAssign { target, value, .. } => {
                stack.push(target);
                stack.push(value);
            }
            Expr::ArraySubscript { array, index, .. } => {
                stack.push(array);
                stack.push(index);
            }
            Expr::MemberAccess { object, .. } => stack.push(object),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                stack.extend([cond.as_ref(), then_expr.as_ref(), else_expr.as_ref()]);
            }
            Expr::New { args, .. } => stack.extend(args.iter()),
            Expr::Delete { expr, .. } => stack.push(expr),
            Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                stack.extend(elements.iter())
            }
            Expr::PackExpansion { pattern, .. } => stack.push(pattern),
            Expr::SizeofExpr(expr) => stack.push(expr),
            _ => {}
        }
    }
}

pub(in crate::codegen) fn collect_address_taken_stmt(
    stmt: &Stmt,
    address_taken: &mut HashSet<String>,
) {
    match &stmt.kind {
        StmtKind::Expr(e) => collect_address_taken_expr(e, address_taken),
        StmtKind::VarDecl { init: Some(e), .. } => {
            collect_address_taken_expr(e, address_taken);
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                collect_address_taken_stmt(s, address_taken);
            }
        }
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (cond, then_stmt) in branches {
                collect_address_taken_expr(cond, address_taken);
                collect_address_taken_stmt(then_stmt, address_taken);
            }
            if let Some(eb) = else_stmt {
                collect_address_taken_stmt(eb, address_taken);
            }
        }
        StmtKind::While { cond, body } => {
            collect_address_taken_expr(cond, address_taken);
            collect_address_taken_stmt(body, address_taken);
        }
        StmtKind::DoWhile { body, cond } => {
            collect_address_taken_stmt(body, address_taken);
            collect_address_taken_expr(cond, address_taken);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(s) = init {
                collect_address_taken_stmt(s, address_taken);
            }
            if let Some(e) = cond {
                collect_address_taken_expr(e, address_taken);
            }
            if let Some(e) = step {
                collect_address_taken_expr(e, address_taken);
            }
            collect_address_taken_stmt(body, address_taken);
        }
        StmtKind::Return(Some(e), _) => collect_address_taken_expr(e, address_taken),
        StmtKind::Throw(Some(e)) => collect_address_taken_expr(e, address_taken),
        StmtKind::Try { try_body, catches } => {
            collect_address_taken_stmt(try_body, address_taken);
            for c in catches {
                collect_address_taken_stmt(&c.body, address_taken);
            }
        }
        StmtKind::Switch { expr, body } => {
            collect_address_taken_expr(expr, address_taken);
            collect_address_taken_stmt(body, address_taken);
        }
        _ => {}
    }
}

pub(in crate::codegen) fn collect_expr_calls(expr: &Expr, calls: &mut HashSet<String>) {
    let mut stack = vec![expr];
    while let Some(expr) = stack.pop() {
        collect_call_node(expr, calls, &mut stack);
    }
}

fn collect_call_node<'a>(expr: &'a Expr, calls: &mut HashSet<String>, stack: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Call { callee, args, .. } => collect_call_expr(callee, args, calls, stack),
        Expr::Identifier(name) => {
            calls.insert(name.clone());
            if name.contains("operator new") || name.contains("operator delete") {
                calls.insert("__cppbolt_default_allocate".to_string());
            }
        }
        Expr::Unary { op, expr, .. } => {
            stack.push(expr);
            collect_unary_operator(*op, calls);
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            stack.push(left);
            stack.push(right);
            collect_binary_operator(*op, calls);
        }
        Expr::Assign { target, value, .. } => {
            stack.push(target);
            stack.push(value);
            calls.insert("operator=".to_string());
        }
        Expr::CompoundAssign {
            op, target, value, ..
        } => {
            stack.push(target);
            stack.push(value);
            calls.insert(compound_assign_operator_name(op));
        }
        Expr::ArraySubscript { array, index, .. } => {
            calls.insert("operator[]".to_string());
            stack.push(array);
            stack.push(index);
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            calls.insert(member.clone());
            if *is_arrow {
                calls.insert("operator->".to_string());
            }
            stack.push(object);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            calls.insert("operator bool".to_string());
            stack.push(cond);
            stack.push(then_expr);
            stack.push(else_expr);
        }
        Expr::Cast { expr, .. } => stack.push(expr),
        Expr::New { .. } | Expr::Delete { .. } => {
            crate::codegen::allocation::new::collect_alloc_call(expr, stack, calls);
        }
        Expr::TypedInitList { ty, elements, .. } => {
            if let Type::Struct(sname) = ty.strip_const() {
                insert_lifecycle_calls(sname, calls);
            }
            stack.extend(elements.iter());
        }
        Expr::InitializerList { elements, .. } => {
            stack.extend(elements.iter());
        }
        Expr::PackExpansion { pattern, .. } => stack.push(pattern),
        Expr::SizeofExpr(expr) => stack.push(expr),
        _ => {}
    }
}

/// Records the operator functions a unary operator may name.
fn collect_unary_operator(op: UnaryOp, calls: &mut HashSet<String>) {
    let name = match op {
        UnaryOp::Not => {
            calls.insert("operator!".to_string());
            calls.insert("operator bool".to_string());
            return;
        }
        UnaryOp::Neg => "operator-",
        UnaryOp::BitNot => "operator~",
        UnaryOp::Plus => "operator+",
        UnaryOp::AddrOf => "operator&",
        UnaryOp::Deref => "operator*",
        UnaryOp::PreInc | UnaryOp::PostInc => "operator++",
        UnaryOp::PreDec | UnaryOp::PostDec => "operator--",
    };
    calls.insert(name.to_string());
}

/// Records the operator functions a binary operator may name.
fn collect_binary_operator(op: BinaryOp, calls: &mut HashSet<String>) {
    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
        calls.insert("operator bool".to_string());
    }
    if let Some(op_name) = op.op_name() {
        calls.insert(op_name.to_string());
        calls.insert(format!("std::{}", op_name));
    }
}

/// The mangled name of the operator called by a compound assignment.
pub(in crate::codegen) fn compound_assign_operator_name(op: &BinaryOp) -> String {
    format!("operator{}=", op.symbol())
}

pub(in crate::codegen) fn insert_lifecycle_calls(sname: &str, calls: &mut HashSet<String>) {
    let short = QualifiedName::new(sname).class_short_name();
    for n in [sname, short] {
        for prefix in ["", "~"] {
            calls.insert(format!("{sname}_{prefix}{n}"));
            calls.insert(format!("{sname}::{prefix}{n}"));
        }
    }
    for op in [
        "operator new",
        "operator new[]",
        "operator delete",
        "operator delete[]",
    ] {
        calls.insert(format!("{sname}_{op}"));
        calls.insert(format!("{sname}::{op}"));
    }
}

pub(in crate::codegen) fn collect_type_lifecycle(ty: &Type, calls: &mut HashSet<String>) {
    match ty.strip_const() {
        Type::Struct(sname) => {
            insert_lifecycle_calls(sname, calls);
            calls.insert(format!("{sname}_operator="));
            calls.insert(format!("{sname}::operator="));
        }
        Type::Array(element, _) => collect_type_lifecycle(element, calls),
        _ => {}
    }
}

pub(in crate::codegen) fn collect_stmt_calls(stmt: &Stmt, calls: &mut HashSet<String>) {
    match &stmt.kind {
        StmtKind::Expr(e) => collect_expr_calls(e, calls),
        StmtKind::VarDecl { ty, init, .. } => {
            collect_type_lifecycle(ty, calls);
            if let Some(e) = init {
                collect_expr_calls(e, calls);
            }
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                collect_stmt_calls(s, calls);
            }
        }
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            calls.insert("operator bool".to_string());
            for (cond, then_stmt) in branches {
                collect_expr_calls(cond, calls);
                collect_stmt_calls(then_stmt, calls);
            }
            if let Some(eb) = else_stmt {
                collect_stmt_calls(eb, calls);
            }
        }
        StmtKind::While { cond, body } => {
            calls.insert("operator bool".to_string());
            collect_expr_calls(cond, calls);
            collect_stmt_calls(body, calls);
        }
        StmtKind::DoWhile { body, cond } => {
            calls.insert("operator bool".to_string());
            collect_stmt_calls(body, calls);
            collect_expr_calls(cond, calls);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(s) = init {
                collect_stmt_calls(s, calls);
            }
            if let Some(e) = cond {
                calls.insert("operator bool".to_string());
                collect_expr_calls(e, calls);
            }
            if let Some(e) = step {
                collect_expr_calls(e, calls);
            }
            collect_stmt_calls(body, calls);
        }
        StmtKind::Return(Some(e), _) => collect_expr_calls(e, calls),
        StmtKind::Throw(Some(e)) => collect_expr_calls(e, calls),
        StmtKind::Try { try_body, catches } => {
            collect_stmt_calls(try_body, calls);
            for c in catches {
                if let Some((ty, _)) = &c.param {
                    collect_type_lifecycle(ty, calls);
                }
                collect_stmt_calls(&c.body, calls);
            }
        }
        StmtKind::Switch { expr, body } => {
            collect_expr_calls(expr, calls);
            collect_stmt_calls(body, calls);
        }
        _ => {}
    }
}

pub(super) fn matches_call_alias(alias: &str, target: &str) -> bool {
    let target = QualifiedName::new(target);
    if QualifiedName::new(alias).matches(target) {
        return true;
    }
    let operator = target.plain();
    // Dependent operators can reach a qualified or mangled overload by its short name.
    operator.starts_with("operator")
        && alias.match_indices(operator).any(|(offset, _)| {
            let prefix = &alias[..offset];
            let suffix = &alias[offset + operator.len()..];
            (prefix.is_empty() || prefix.ends_with("::") || prefix.ends_with('_'))
                && (suffix.is_empty()
                    || suffix.starts_with('_')
                    || (suffix.starts_with('<')
                        && !suffix.starts_with("<<")
                        && suffix.ends_with('>')))
        })
}

pub(in crate::codegen) struct FuncCandidate<'p> {
    pub(in crate::codegen) is_root: bool,
    pub(in crate::codegen) is_address_taken: bool,
    pub(in crate::codegen) aliases: Vec<String>,
    /// Unique mangled name, used to resolve this candidate's table entry
    /// without colliding with shared short/qualified aliases of overloads.
    pub(in crate::codegen) mangled: String,
    pub(in crate::codegen) decl: FuncDeclRef<'p>,
    /// Base-object variant of a ctor/dtor: skips virtual base
    /// initialization/destruction (the most-derived variant owns it).
    pub(in crate::codegen) baseobj_variant: bool,
    pub(in crate::codegen) calls: HashSet<String>,
}

pub(in crate::codegen) enum FuncDeclRef<'p> {
    Function(&'p FunctionDecl),
    Method(&'p str, &'p FunctionDecl),
}

/// Strips `std::` inside nested template arguments and mangled struct names
/// so reachability matches both `std::`-qualified and plain spellings.
pub(in crate::codegen) fn strip_nested_std(name: &str) -> String {
    name.replace("<std::", "<")
        .replace(", std::", ", ")
        .replace("(\"std::", "(\"")
}

/// Records the callee and arguments of a call expression.
fn collect_call_expr<'a>(
    callee: &'a Expr,
    args: &'a [Expr],
    calls: &mut HashSet<String>,
    stack: &mut Vec<&'a Expr>,
) {
    match callee {
        Expr::Identifier(name) => {
            calls.insert(name.clone());
            let alt = QualifiedName::new(name).alternate().into_owned();
            calls.insert(strip_nested_std(&alt));
            calls.insert(alt);
            calls.insert(strip_nested_std(name));
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            calls.insert(member.clone());
            if *is_arrow {
                calls.insert("operator->".to_string());
            }
            stack.push(object);
        }
        _ => stack.push(callee),
    }
    stack.extend(args.iter());
}
