//! Constant evaluation of calls to constexpr functions with simple bodies.

use super::constexpr_eval::{
    ConstexprEnv, convert_integral_constant, eval_integral_constexpr_with_env,
};
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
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
    for func in candidates {
        if !func.qualifiers.is_constexpr || func.params.len() != args.len() {
            continue;
        }
        let mut locals = HashMap::new();
        let mut bound = true;
        for (param, arg) in func.params.iter().zip(args) {
            match eval_integral_constexpr_with_env(arg, nested) {
                Ok(value) => {
                    locals.insert(param.name.clone(), value);
                }
                Err(_) => {
                    bound = false;
                    break;
                }
            }
        }
        if !bound {
            continue;
        }
        let mut ret_env = nested;
        ret_env.constants = Some(&locals);
        if let Some(body) = &func.body
            && let Some(ret) = sole_return_expr(body)
            && let Ok(value) = eval_integral_constexpr_with_env(ret, ret_env)
        {
            return Ok(convert_integral_constant(
                value,
                &func.return_type,
                env.struct_sizes.unwrap_or(&HashMap::new()),
            ));
        }
    }
    Err(invalid())
}

/// Only a body that is a single `return expr;` is folded. A branching body
/// would need full control-flow evaluation; picking its first return would
/// silently give the wrong constant, so those calls stay unevaluated.
fn sole_return_expr(stmt: &Stmt) -> Option<&Expr> {
    let StmtKind::Compound(stmts) = &stmt.kind else {
        return None;
    };
    let [only] = stmts.as_slice() else {
        return None;
    };
    match &only.kind {
        StmtKind::Return(Some(expr)) => Some(expr),
        _ => None,
    }
}
