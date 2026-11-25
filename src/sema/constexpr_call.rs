//! Constant evaluation of calls to constexpr functions with simple bodies.

use super::constexpr_eval::{
    ConstexprEnv, constant_type, convert_integral_constant, eval_integral_constexpr_with_env,
};
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

const INVALID: &str = "expression is not an integer constant expression";

pub(super) fn eval_constexpr_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let Expr::Identifier(name) = callee else {
        return Err(CompileError::new(
            "unsupported callee in constant expression",
            pos.line,
            pos.col,
        ));
    };
    let Some(sema) = env.sema else {
        return Err(invalid());
    };
    let plain = crate::name::QualifiedName::new(name).plain().to_string();
    let Some(candidates) = sema
        .constexpr_functions
        .get(name)
        .or_else(|| sema.constexpr_functions.get(&plain))
    else {
        return Err(invalid());
    };
    let mut nested = env;
    nested.call_depth += 1;
    let arg_types: Vec<Type> = args
        .iter()
        .map(|arg| constant_type(arg, Some(sema)).unwrap_or(Type::Int))
        .collect();
    let mut chosen = None;
    for func in candidates {
        if !func.qualifiers.is_constexpr || func.params.len() != args.len() {
            continue;
        }
        let param_types: Vec<Type> = func.params.iter().map(|param| param.ty.clone()).collect();
        let Ok(score) = sema.score_arguments(&param_types, &arg_types, None) else {
            continue;
        };
        if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
            chosen = Some((score, func));
        }
    }
    let Some((_, func)) = chosen else {
        return Err(invalid());
    };
    let mut locals = HashMap::new();
    for (param, arg) in func.params.iter().zip(args) {
        let value = eval_integral_constexpr_with_env(arg, nested)?;
        let value = if param.ty.is_integer() {
            convert_integral_constant(
                value,
                &param.ty,
                env.struct_sizes.unwrap_or(&HashMap::new()),
            )
        } else {
            value
        };
        locals.insert(param.name.clone(), value);
    }
    if let Some(body) = &func.body
        && let Some(value) = eval_body(body, nested, &locals)
    {
        return Ok(convert_integral_constant(
            value,
            &func.return_type,
            env.struct_sizes.unwrap_or(&HashMap::new()),
        ));
    }
    Err(invalid())
}

fn eval_with_locals(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    locals: &HashMap<String, i128>,
) -> Result<i128, CompileError> {
    let mut scoped = env;
    let mut constants = env.constants.cloned().unwrap_or_default();
    for (name, value) in locals {
        constants.insert(name.clone(), *value);
    }
    scoped.constants = Some(&constants);
    eval_integral_constexpr_with_env(expr, scoped)
}

/// Walks statements in order, binding local `int` variables and evaluating
/// `if` conditions so a `return` from the taken branch wins. Unsupported
/// statements leave the call unevaluated instead of guessing a value.
fn eval_body(stmt: &Stmt, env: ConstexprEnv<'_>, locals: &HashMap<String, i128>) -> Option<i128> {
    match &stmt.kind {
        StmtKind::Compound(stmts) => eval_stmts(stmts, env, locals),
        StmtKind::Return(Some(expr)) => eval_with_locals(expr, env, locals).ok(),
        StmtKind::If { .. } => eval_stmts(std::slice::from_ref(stmt), env, locals),
        _ => None,
    }
}

fn eval_stmts(
    stmts: &[Stmt],
    env: ConstexprEnv<'_>,
    locals: &HashMap<String, i128>,
) -> Option<i128> {
    let mut bindings = locals.clone();
    for node in stmts {
        match &node.kind {
            StmtKind::VarDecl {
                name,
                init: Some(init),
                ..
            } => {
                if let Ok(value) = eval_with_locals(init, env, &bindings) {
                    bindings.insert(name.clone(), value);
                }
            }
            StmtKind::VarDeclGroup(group) => {
                for decl in group {
                    if let StmtKind::VarDecl {
                        name,
                        init: Some(init),
                        ..
                    } = &decl.kind
                        && let Ok(value) = eval_with_locals(init, env, &bindings)
                    {
                        bindings.insert(name.clone(), value);
                    }
                }
            }
            StmtKind::Return(Some(expr)) => {
                return eval_with_locals(expr, env, &bindings).ok();
            }
            StmtKind::If {
                branches,
                else_stmt,
            } => {
                for (cond, body) in branches {
                    if let Ok(value) = eval_with_locals(cond, env, &bindings)
                        && value != 0
                    {
                        return eval_body(body, env, &bindings);
                    }
                }
                if let Some(body) = else_stmt {
                    return eval_body(body, env, &bindings);
                }
            }
            StmtKind::StaticAssert { .. } | StmtKind::Empty => {}
            _ => return None,
        }
    }
    None
}
