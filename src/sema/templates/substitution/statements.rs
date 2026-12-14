//! Statement-level template AST substitution.

use super::expressions::substitute_expr;
use super::types::substitute_type_with_sema;
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::ast::types::Type;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::{
    TemplateArg, build_slice_mapping, find_unexpanded_packs, rename_pack_identifiers,
    validate_pack_lengths,
};

fn substitute_expr_stmt(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<Option<StmtKind>, CompileError> {
    if let Expr::PackExpansion { pattern, pos } = expr {
        let known: HashSet<String> = mapping
            .iter()
            .filter(|(_, v)| v.is_pack())
            .map(|(k, _)| k.clone())
            .collect();
        let packs: HashSet<String> = find_unexpanded_packs(pattern, &known).into_iter().collect();
        if packs.is_empty() {
            return Err(CompileError::new(
                "pack expansion does not contain any unexpanded parameter packs",
                pos.line,
                pos.col,
            ));
        }
        let len = validate_pack_lengths(&packs, mapping, *pos)?;
        let mut stmts = Vec::new();
        for i in 0..len {
            let subst_map = build_slice_mapping(mapping, &packs, i);
            let mut copy = (**pattern).clone();
            rename_pack_identifiers(&mut copy, &packs, mapping, i);
            substitute_expr(&mut copy, &subst_map, injected_class)?;
            stmts.push(Stmt::new(StmtKind::Expr(copy), pos.line, pos.col));
        }
        Ok(Some(StmtKind::Compound(stmts)))
    } else {
        substitute_expr(expr, mapping, injected_class)?;
        Ok(None)
    }
}

pub fn substitute_stmt(
    stmt: &mut Stmt,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    substitute_stmt_with_sema(stmt, mapping, injected_class, None)
}

pub fn substitute_stmt_with_sema(
    stmt: &mut Stmt,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<(), CompileError> {
    match &mut stmt.kind {
        StmtKind::Expr(expr) => {
            if let Some(new_kind) = substitute_expr_stmt(expr, mapping, injected_class)? {
                stmt.kind = new_kind;
            }
        }
        StmtKind::Case(expr, _) => {
            substitute_expr(expr, mapping, injected_class)?;
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                substitute_stmt_with_sema(s, mapping, injected_class, sema.as_deref_mut())?;
            }
        }
        StmtKind::If {
            branches,
            else_stmt,
            is_constexpr,
        } => {
            substitute_if_stmt(
                branches,
                else_stmt,
                *is_constexpr,
                SubstArgs {
                    mapping,
                    injected_class,
                },
                sema,
            )?;
        }
        StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::RangeFor { .. }
        | StmtKind::For { .. } => {
            substitute_loop_stmt(&mut stmt.kind, mapping, injected_class, sema)?;
        }
        StmtKind::StructuredBinding { ty, init, .. } => {
            *ty = substitute_type_with_sema(ty, mapping, injected_class, sema.as_deref_mut())?;
            substitute_expr(init, mapping, injected_class)?;
        }
        StmtKind::Switch { expr, body } => {
            substitute_expr(expr, mapping, injected_class)?;
            substitute_stmt_with_sema(body, mapping, injected_class, sema.as_deref_mut())?;
        }
        StmtKind::Return(Some(expr), _) => substitute_expr(expr, mapping, injected_class)?,
        StmtKind::VarDecl { ty, init, .. } => {
            *ty = substitute_type_with_sema(ty, mapping, injected_class, sema.as_deref_mut())?;
            if let Some(init_e) = init {
                substitute_expr(init_e, mapping, injected_class)?;
            }
        }
        StmtKind::TypeAlias { ty, .. } => {
            *ty = substitute_type_with_sema(ty, mapping, injected_class, sema)?;
        }
        StmtKind::Throw(Some(expr)) => substitute_expr(expr, mapping, injected_class)?,
        StmtKind::Throw(None) => {}
        StmtKind::Try { .. } => {
            substitute_try_stmt(&mut stmt.kind, mapping, injected_class, sema)?;
        }
        StmtKind::StaticAssert { condition, .. } => {
            substitute_expr(condition, mapping, injected_class)?;
        }
        StmtKind::Return(None, _)
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Default
        | StmtKind::Empty
        | StmtKind::UsingNamespace(_)
        | StmtKind::UsingDecl(_)
        | StmtKind::NamespaceAlias { .. } => {}
    }
    Ok(())
}

/// Substitutes an `if` chain. For `if constexpr`, once the condition is a
/// constant after substitution the discarded substatements are not
/// instantiated ([stmt.if]/2).
/// The substitution context of a statement, grouped to keep the parameter
/// count of the statement helpers small.
#[derive(Clone, Copy)]
struct SubstArgs<'a> {
    mapping: &'a HashMap<String, TemplateArg>,
    injected_class: Option<(&'a str, &'a Type)>,
}

fn substitute_if_stmt(
    branches: &mut Vec<(Expr, Box<Stmt>)>,
    else_stmt: &mut Option<Box<Stmt>>,
    is_constexpr: bool,
    args: SubstArgs<'_>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<(), CompileError> {
    let (mapping, injected_class) = (args.mapping, args.injected_class);
    while is_constexpr && !branches.is_empty() {
        let Some(s) = sema.as_deref_mut() else {
            break;
        };
        let mut probe = branches[0].0.clone();
        substitute_expr(&mut probe, mapping, injected_class)?;
        let Ok(value) = s.fold_nontype_expression(&probe) else {
            break;
        };
        if value != 0 {
            substitute_expr(&mut branches[0].0, mapping, injected_class)?;
            substitute_stmt_with_sema(&mut branches[0].1, mapping, injected_class, Some(s))?;
            branches.truncate(1);
            *else_stmt = None;
            return Ok(());
        }
        branches.remove(0);
    }
    for (cond, then_stmt) in branches.iter_mut() {
        substitute_expr(cond, mapping, injected_class)?;
        substitute_stmt_with_sema(then_stmt, mapping, injected_class, sema.as_deref_mut())?;
    }
    if let Some(else_s) = else_stmt {
        substitute_stmt_with_sema(else_s, mapping, injected_class, sema)?;
    }
    Ok(())
}

fn substitute_try_stmt(
    kind: &mut StmtKind,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<(), CompileError> {
    let StmtKind::Try { try_body, catches } = kind else {
        return Ok(());
    };
    substitute_stmt_with_sema(try_body, mapping, injected_class, sema.as_deref_mut())?;
    for clause in catches {
        if let Some((ty, _)) = &mut clause.param {
            *ty = substitute_type_with_sema(ty, mapping, injected_class, sema.as_deref_mut())?;
        }
        substitute_stmt_with_sema(
            &mut clause.body,
            mapping,
            injected_class,
            sema.as_deref_mut(),
        )?;
    }
    Ok(())
}

fn substitute_loop_stmt(
    kind: &mut StmtKind,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<(), CompileError> {
    match kind {
        StmtKind::While { cond, body } => {
            substitute_expr(cond, mapping, injected_class)?;
            substitute_stmt_with_sema(body, mapping, injected_class, sema.as_deref_mut())?;
        }
        StmtKind::DoWhile { body, cond } => {
            substitute_stmt_with_sema(body, mapping, injected_class, sema.as_deref_mut())?;
            substitute_expr(cond, mapping, injected_class)?;
        }
        StmtKind::RangeFor { decl, range, body } => {
            substitute_stmt_with_sema(decl, mapping, injected_class, sema.as_deref_mut())?;
            substitute_expr(range, mapping, injected_class)?;
            substitute_stmt_with_sema(body, mapping, injected_class, sema.as_deref_mut())?;
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(init_s) = init {
                substitute_stmt_with_sema(init_s, mapping, injected_class, sema.as_deref_mut())?;
            }
            if let Some(cond_e) = cond {
                substitute_expr(cond_e, mapping, injected_class)?;
            }
            if let Some(step_e) = step {
                substitute_expr(step_e, mapping, injected_class)?;
            }
            substitute_stmt_with_sema(body, mapping, injected_class, sema)?;
        }
        _ => {}
    }
    Ok(())
}
