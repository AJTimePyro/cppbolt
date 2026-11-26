//! Statement evaluation in constexpr function bodies.

use super::constexpr_bindings::Bindings;
use super::constexpr_call::{
    Flow, eval_constructor_fields, eval_with_locals, pointer_with_locals, with_locals,
};
use super::constexpr_effects::eval_effect;
use super::constexpr_eval::ConstexprEnv;
use super::constexpr_value::{ConstPointer, tick};
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use std::collections::HashMap;

pub(super) fn eval_stmts(stmts: &[Stmt], env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    for node in stmts {
        match eval_statement(node, env, bindings) {
            Flow::Fallthrough => {}
            flow => return flow,
        }
    }
    Flow::Fallthrough
}

fn eval_control_statement(stmt: &Stmt, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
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

fn bind_local_object(
    name: &str,
    ty: &crate::ast::types::Type,
    init: &Option<Expr>,
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) {
    if let crate::ast::types::Type::Struct(class) = ty.strip_const()
        && let Some(Expr::Call { callee, args, .. }) = init
        && let Expr::Identifier(ctor) = &**callee
        && ctor == class
        && let Some(decl) = env
            .sema
            .and_then(|sema| {
                sema.constexpr_functions
                    .get(&format!("{}::{}", class, class))
                    .and_then(|list| list.first())
            })
            .cloned()
        && let Some(fields) = with_locals(env, bindings, |local_env| {
            eval_constructor_fields(&decl, args, local_env)
        })
    {
        let mut values = fields.ints;
        if let Some(sema) = env.sema {
            sema.expand_nested_constructor_fields(class, &decl, &mut values, env);
            sema.expand_array_fields(class, &decl, &mut values);
        }
        for (field, value) in values {
            bindings.ints.insert(format!("{}.{}", name, field), value);
        }
        bindings.objects.insert(name.to_string(), class.to_string());
    }
}

fn eval_statement(stmt: &Stmt, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    match &stmt.kind {
        StmtKind::Compound(stmts) => {
            let mut child = bindings.clone();
            let flow = eval_stmts(stmts, env, &mut child);
            for (name, value) in child.ints {
                if bindings.ints.contains_key(&name) {
                    bindings.ints.insert(name, value);
                }
            }
            for (name, value) in child.pointers {
                if bindings.pointers.contains_key(&name) {
                    bindings.pointers.insert(name, value);
                }
            }
            for (name, value) in child.objects {
                if bindings.objects.contains_key(&name) {
                    bindings.objects.insert(name, value);
                }
            }
            flow
        }
        StmtKind::VarDecl { name, ty, init, .. } => {
            bind_local_object(name, ty, init, env, bindings);
            if let Some(init) = init {
                if let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                    init
                    && matches!(ty.strip_const(), crate::ast::types::Type::Array(..))
                {
                    bindings
                        .pointers
                        .insert(name.clone(), ConstPointer::Object(name.clone(), 0));
                    for (index, element) in elements.iter().enumerate() {
                        if let Ok(value) = eval_with_locals(element, env, bindings) {
                            bindings.ints.insert(format!("{}[{}]", name, index), value);
                        }
                    }
                } else if ty.is_pointer()
                    && let Some(pointer) = pointer_with_locals(init, env, bindings)
                {
                    bindings.pointers.insert(name.clone(), pointer);
                } else if let Ok(value) = eval_with_locals(init, env, bindings) {
                    bindings.ints.insert(name.clone(), value);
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
            Err(_) => {
                pointer_with_locals(expr, env, bindings).map_or(Flow::Unsupported, Flow::Pointer)
            }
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
    bindings: &mut Bindings,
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
            Flow::Pointer(ptr) => return Flow::Pointer(ptr),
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
    bindings: &mut Bindings,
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
                .ints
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
        bindings.ints.insert(name.clone(), value);
        match eval_statement(body, env, bindings) {
            Flow::Break => return Flow::Fallthrough,
            Flow::Value(value) => return Flow::Value(value),
            Flow::Pointer(ptr) => return Flow::Pointer(ptr),
            Flow::Unsupported => return Flow::Unsupported,
            Flow::Continue | Flow::Fallthrough => {}
        }
    }
    Flow::Fallthrough
}

fn eval_switch(expr: &Expr, body: &Stmt, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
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
