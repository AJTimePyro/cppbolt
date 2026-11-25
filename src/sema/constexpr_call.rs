//! Constant evaluation of calls to constexpr functions.

use super::constexpr_eval::{
    ConstexprEnv, constant_type, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::constexpr_overload::{resolve_callee, select_overload};
use super::constexpr_value::tick;
use crate::ast::expr::{Expr, UnaryOp};
use crate::ast::stmt::{Stmt, StmtKind};
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(super) const INVALID: &str = "expression is not an integer constant expression";

/// Control flow out of a statement list. `Unsupported` keeps the whole call
/// unevaluated instead of guessing a value for a construct we cannot model.
enum Flow {
    Value(i128),
    Break,
    Continue,
    Fallthrough,
    Unsupported,
}

pub(super) fn eval_constexpr_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let Some(sema) = env.sema else {
        return Err(invalid());
    };
    let (name, object_fields) = resolve_callee(callee, sema)?;
    let plain = crate::name::QualifiedName::new(&name).plain().to_string();
    let Some(candidates) = sema
        .constexpr_functions
        .get(&name)
        .or_else(|| sema.constexpr_functions.get(&plain))
    else {
        return Err(invalid());
    };
    let mut nested = env;
    nested.call_depth += 1;
    let arg_types: Vec<crate::ast::types::Type> = args
        .iter()
        .map(|arg| constant_type(arg, Some(sema)).unwrap_or(crate::ast::types::Type::Int))
        .collect();
    let Some(func) = select_overload(candidates, &arg_types, sema) else {
        return Err(invalid());
    };
    let mut full_args = args.to_vec();
    for param in func.params.iter().skip(args.len()) {
        let Some(default) = &param.default_val else {
            return Err(invalid());
        };
        full_args.push(default.clone());
    }
    let mut locals = object_fields.unwrap_or_default();
    for (param, arg) in func.params.iter().zip(&full_args) {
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
    let Some(body) = &func.body else {
        return Err(invalid());
    };
    match eval_stmts(std::slice::from_ref(body), nested, &mut locals) {
        Flow::Value(value) => Ok(convert_integral_constant(
            value,
            &func.return_type,
            env.struct_sizes.unwrap_or(&HashMap::new()),
        )),
        _ => Err(invalid()),
    }
}

/// Evaluates a constexpr constructor call into field values for a constexpr
/// object initializer such as `constexpr P p(5);`.
pub(super) fn eval_constructor_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Option<HashMap<String, i128>> {
    let mut bindings = HashMap::new();
    for (param, arg) in decl.params.iter().zip(args) {
        bindings.insert(
            param.name.clone(),
            eval_integral_constexpr_with_env(arg, env).ok()?,
        );
    }
    for (field, initializers) in &decl.ctor_initializers {
        if let Some(init) = initializers.first()
            && let Ok(value) = eval_with_locals(init, env, &bindings)
        {
            bindings.insert(field.clone(), value);
        }
    }
    if let Some(body) = &decl.body {
        match eval_stmts(std::slice::from_ref(body), env, &mut bindings) {
            Flow::Value(_) | Flow::Fallthrough => {}
            _ => return None,
        }
    }
    Some(bindings)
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

fn eval_stmts(stmts: &[Stmt], env: ConstexprEnv<'_>, bindings: &mut HashMap<String, i128>) -> Flow {
    for node in stmts {
        match eval_statement(node, env, bindings) {
            Flow::Fallthrough => {}
            flow => return flow,
        }
    }
    Flow::Fallthrough
}

fn eval_control_statement(
    stmt: &Stmt,
    env: ConstexprEnv<'_>,
    bindings: &mut HashMap<String, i128>,
) -> Flow {
    match &stmt.kind {
        StmtKind::If {
            branches,
            else_stmt,
        } => {
            for (cond, body) in branches {
                if eval_with_locals(cond, env, bindings).is_ok_and(|value| value != 0) {
                    return eval_statement(body, env, bindings);
                }
            }
            else_stmt.as_ref().map_or(Flow::Fallthrough, |body| {
                eval_statement(body, env, bindings)
            })
        }
        StmtKind::While { cond, body } => eval_loop(
            LoopParts {
                cond: Some(cond),
                step: None,
                do_first: false,
            },
            body,
            env,
            bindings,
        ),
        StmtKind::DoWhile { body, cond } => eval_loop(
            LoopParts {
                cond: Some(cond),
                step: None,
                do_first: true,
            },
            body,
            env,
            bindings,
        ),
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(init) = init
                && !matches!(eval_statement(init, env, bindings), Flow::Fallthrough)
            {
                return Flow::Unsupported;
            }
            eval_loop(
                LoopParts {
                    cond: cond.as_ref(),
                    step: step.as_ref(),
                    do_first: false,
                },
                body,
                env,
                bindings,
            )
        }
        StmtKind::RangeFor { decl, range, body } => {
            eval_range_for(decl, range, body, env, bindings)
        }
        StmtKind::Switch { expr, body } => eval_switch(expr, body, env, bindings),
        _ => Flow::Unsupported,
    }
}

fn eval_statement(
    stmt: &Stmt,
    env: ConstexprEnv<'_>,
    bindings: &mut HashMap<String, i128>,
) -> Flow {
    match &stmt.kind {
        StmtKind::Compound(stmts) => {
            let mut child = bindings.clone();
            let flow = eval_stmts(stmts, env, &mut child);
            for (name, value) in child {
                if bindings.contains_key(&name) {
                    bindings.insert(name, value);
                }
            }
            flow
        }
        StmtKind::VarDecl { name, ty, init, .. } => {
            if let Some(init) = init {
                if let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                    init
                    && matches!(ty.strip_const(), crate::ast::types::Type::Array(..))
                {
                    for (index, element) in elements.iter().enumerate() {
                        if let Ok(value) = eval_with_locals(element, env, bindings) {
                            bindings.insert(format!("{}[{}]", name, index), value);
                        }
                    }
                } else if let Ok(value) = eval_with_locals(init, env, bindings) {
                    bindings.insert(name.clone(), value);
                }
            }
            Flow::Fallthrough
        }
        StmtKind::VarDeclGroup(group) => {
            for decl in group {
                eval_statement(decl, env, bindings);
            }
            Flow::Fallthrough
        }
        StmtKind::Return(Some(expr)) => match eval_with_locals(expr, env, bindings) {
            Ok(value) => Flow::Value(value),
            Err(_) => Flow::Unsupported,
        },
        StmtKind::Break => Flow::Break,
        StmtKind::Continue => Flow::Continue,
        StmtKind::Expr(expr) => eval_effect(expr, env, bindings),
        StmtKind::StaticAssert { .. } | StmtKind::Empty => Flow::Fallthrough,
        _ => eval_control_statement(stmt, env, bindings),
    }
}

struct LoopParts<'a> {
    cond: Option<&'a Expr>,
    step: Option<&'a Expr>,
    do_first: bool,
}

fn eval_loop(
    parts: LoopParts<'_>,
    body: &Stmt,
    env: ConstexprEnv<'_>,
    bindings: &mut HashMap<String, i128>,
) -> Flow {
    let mut first = true;
    loop {
        if tick(env).is_err() {
            return Flow::Unsupported;
        }
        if !(parts.do_first && first)
            && let Some(cond) = parts.cond
            && eval_with_locals(cond, env, bindings).unwrap_or(0) == 0
        {
            return Flow::Fallthrough;
        }
        first = false;
        match eval_statement(body, env, bindings) {
            Flow::Value(value) => return Flow::Value(value),
            Flow::Break => return Flow::Fallthrough,
            Flow::Unsupported => return Flow::Unsupported,
            Flow::Continue | Flow::Fallthrough => {}
        }
        if let Some(step) = parts.step
            && !matches!(eval_effect(step, env, bindings), Flow::Fallthrough)
        {
            return Flow::Unsupported;
        }
    }
}

fn eval_range_for(
    decl: &Stmt,
    range: &Expr,
    body: &Stmt,
    env: ConstexprEnv<'_>,
    bindings: &mut HashMap<String, i128>,
) -> Flow {
    let StmtKind::VarDecl { name, .. } = &decl.kind else {
        return Flow::Unsupported;
    };
    let mut elements = Vec::new();
    match range {
        Expr::InitializerList { elements: list, .. }
        | Expr::TypedInitList { elements: list, .. } => {
            for element in list {
                let Ok(value) = eval_with_locals(element, env, bindings) else {
                    return Flow::Unsupported;
                };
                elements.push(value);
            }
        }
        Expr::Identifier(array) => {
            let prefix = format!("{}[", array);
            let local: HashMap<String, i128> = bindings
                .iter()
                .filter_map(|(key, value)| {
                    let suffix = key.strip_prefix(prefix.as_str())?;
                    Some((format!("[{}", suffix), *value))
                })
                .collect();
            let values = if !local.is_empty() {
                local
            } else {
                env.sema
                    .and_then(|sema| sema.static_object_values.get(array))
                    .cloned()
                    .unwrap_or_default()
            };
            let mut indexed: Vec<_> = values
                .iter()
                .filter_map(|(key, value)| {
                    let index = key
                        .strip_prefix('[')?
                        .strip_suffix(']')?
                        .parse::<usize>()
                        .ok()?;
                    Some((index, *value))
                })
                .collect();
            indexed.sort_by_key(|(index, _)| *index);
            elements.extend(indexed.into_iter().map(|(_, value)| value));
        }
        _ => return Flow::Unsupported,
    }
    for value in elements {
        if tick(env).is_err() {
            return Flow::Unsupported;
        }
        bindings.insert(name.clone(), value);
        match eval_statement(body, env, bindings) {
            Flow::Break => return Flow::Fallthrough,
            Flow::Value(value) => return Flow::Value(value),
            Flow::Unsupported => return Flow::Unsupported,
            Flow::Continue | Flow::Fallthrough => {}
        }
    }
    Flow::Fallthrough
}

fn eval_switch(
    expr: &Expr,
    body: &Stmt,
    env: ConstexprEnv<'_>,
    bindings: &mut HashMap<String, i128>,
) -> Flow {
    let Ok(value) = eval_with_locals(expr, env, bindings) else {
        return Flow::Unsupported;
    };
    let StmtKind::Compound(stmts) = &body.kind else {
        return Flow::Unsupported;
    };
    let start = stmts
        .iter()
        .position(|stmt| match &stmt.kind {
            StmtKind::Case(case_expr, _) => {
                eval_with_locals(case_expr, env, bindings).is_ok_and(|label| label == value)
            }
            _ => false,
        })
        .or_else(|| {
            stmts
                .iter()
                .position(|stmt| matches!(&stmt.kind, StmtKind::Default))
        });
    let Some(start) = start else {
        return Flow::Fallthrough;
    };
    for node in &stmts[start..] {
        if matches!(&node.kind, StmtKind::Case(..) | StmtKind::Default) {
            continue;
        }
        match eval_statement(node, env, bindings) {
            Flow::Break => return Flow::Fallthrough,
            Flow::Fallthrough => {}
            flow => return flow,
        }
    }
    Flow::Fallthrough
}

fn eval_effect(expr: &Expr, env: ConstexprEnv<'_>, bindings: &mut HashMap<String, i128>) -> Flow {
    if let Expr::Assign { target, value, .. } = expr
        && let Expr::Identifier(name) = &**target
    {
        return match eval_with_locals(value, env, bindings) {
            Ok(result) => {
                bindings.insert(name.clone(), result);
                Flow::Fallthrough
            }
            Err(_) => Flow::Unsupported,
        };
    }
    if let Expr::CompoundAssign {
        op, target, value, ..
    } = expr
        && let Expr::Identifier(name) = &**target
    {
        let (Some(current), Ok(target_value)) = (
            bindings.get(name).copied(),
            eval_with_locals(value, env, bindings),
        ) else {
            return Flow::Unsupported;
        };
        return match super::constexpr_eval::eval_binary_values(
            *op,
            current,
            target_value,
            value.pos(),
        ) {
            Ok(result) => {
                bindings.insert(name.clone(), result);
                Flow::Fallthrough
            }
            Err(_) => Flow::Unsupported,
        };
    }
    if let Expr::Unary { op, expr, .. } = expr
        && matches!(
            op,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
        )
        && let Expr::Identifier(name) = &**expr
    {
        let Some(value) = bindings.get(name).copied() else {
            return Flow::Unsupported;
        };
        let next = match op {
            UnaryOp::PreInc | UnaryOp::PostInc => value.wrapping_add(1),
            _ => value.wrapping_sub(1),
        };
        bindings.insert(name.clone(), next);
        return Flow::Fallthrough;
    }
    match eval_integral_constexpr_with_env(expr, env) {
        Ok(_) => Flow::Fallthrough,
        Err(_) => Flow::Unsupported,
    }
}
