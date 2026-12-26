//! Statement evaluation in constexpr function bodies.

use super::bindings::{Bindings, eval_with_locals, pointer_with_locals, with_locals};
use super::calls::{Flow, eval_constructor_fields};
use super::effects::eval_effect;
use super::eval::ConstexprEnv;
use super::values::{ConstPointer, tick};
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::collections::HashMap;

pub(in crate::sema) fn eval_stmts(
    stmts: &[Stmt],
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) -> Flow {
    for node in stmts {
        match eval_statement(node, env, bindings) {
            Flow::Fallthrough => {}
            flow => return flow,
        }
    }
    Flow::Fallthrough
}

fn eval_condition(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) -> Result<bool, crate::diagnostics::CompileError> {
    super::bindings::with_mut_locals(env, bindings, |env| {
        super::operators::eval_condition(expr, env)
    })
}

fn eval_control_statement(stmt: &Stmt, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    match &stmt.kind {
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (cond, body) in branches {
                match eval_condition(cond, env, bindings) {
                    Ok(false) => {}
                    Ok(true) => return eval_statement(body, env, bindings),
                    Err(_) => return Flow::Unsupported,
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
            let saved = init.as_ref().map(|_| bindings.clone());
            let flow = if init.as_ref().is_some_and(|init| {
                !matches!(eval_statement(init, env, bindings), Flow::Fallthrough)
            }) {
                Flow::Unsupported
            } else {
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
            };
            if let (Some(init), Some(saved)) = (init, saved) {
                bindings.restore_declarations(init, &saved);
            }
            flow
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
    let crate::ast::types::Type::Struct(class) = ty.strip_const() else {
        return;
    };
    if let Some(Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }) =
        init
        && let Some(fields) = env
            .sema
            .and_then(|sema| sema.struct_layouts.get(class))
            .map(|layout| layout.fields.clone())
    {
        for (index, field) in fields.iter().enumerate() {
            let value = match elements.get(index) {
                Some(element) => {
                    let Ok(value) = eval_with_locals(element, env, bindings) else {
                        return;
                    };
                    value
                }
                None => 0,
            };
            bindings
                .ints
                .insert(format!("{}.{}", name, field.name), value);
        }
        bindings.objects.insert(name.to_string(), class.to_string());
        return;
    }
    if let Some(Expr::Call { callee, args, .. }) = init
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

fn bind_local_array(
    name: &str,
    bound: usize,
    elements: &[Expr],
    env: ConstexprEnv<'_>,
    bindings: &mut Bindings,
) -> bool {
    let count = if bound == crate::ast::types::UNBOUNDED_ARRAY {
        elements.len()
    } else {
        bound
    };
    if count > super::values::MAX_CONSTEXPR_STEPS as usize || elements.len() > count {
        return false;
    }
    bindings
        .pointers
        .insert(name.to_string(), ConstPointer::Object(name.to_string(), 0));
    for index in 0..count {
        if tick(env).is_err() {
            return false;
        }
        let value = match elements.get(index) {
            Some(element) => {
                let Ok(value) = eval_with_locals(element, env, bindings) else {
                    return false;
                };
                value
            }
            None => 0,
        };
        bindings.ints.insert(format!("{name}[{index}]"), value);
    }
    true
}

fn eval_statement(stmt: &Stmt, env: ConstexprEnv<'_>, bindings: &mut Bindings) -> Flow {
    match &stmt.kind {
        StmtKind::Compound(stmts) => {
            let saved = bindings.clone();
            let flow = eval_stmts(stmts, env, bindings);
            for stmt in stmts {
                bindings.restore_declarations(stmt, &saved);
            }
            flow
        }
        StmtKind::VarDecl { name, ty, init, .. } => {
            bindings.int_aliases.remove(name);
            bindings.types.insert(name.clone(), ty.clone());
            bind_local_object(name, ty, init, env, bindings);
            if let Some(init) = init {
                if bindings.objects.contains_key(name)
                    && matches!(ty.strip_const(), crate::ast::types::Type::Struct(_))
                {
                    return Flow::Fallthrough;
                }
                if let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                    init
                    && let crate::ast::types::Type::Array(_, bound) = ty.strip_const()
                {
                    if !bind_local_array(name, *bound, elements, env, bindings) {
                        return Flow::Unsupported;
                    }
                } else if ty.is_pointer()
                    && let Some(pointer) = pointer_with_locals(init, env, bindings)
                {
                    bindings.pointers.insert(name.clone(), pointer);
                } else if ty.is_floating() {
                    let Ok(value) = super::floating_point::eval_float_local(init, env, bindings)
                    else {
                        return Flow::Unsupported;
                    };
                    bindings.floats.insert(name.clone(), value);
                } else {
                    let Ok(value) = eval_with_locals(init, env, bindings) else {
                        return Flow::Unsupported;
                    };
                    bindings.ints.insert(name.clone(), value);
                }
            }
            Flow::Fallthrough
        }
        StmtKind::VarDeclGroup(group) => eval_stmts(group, env, bindings),
        StmtKind::Return(Some(expr), _) if bindings.return_float => {
            super::floating_point::eval_float_local(expr, env, bindings)
                .map_or(Flow::Unsupported, Flow::Float)
        }
        StmtKind::Return(Some(expr), _) => match eval_with_locals(expr, env, bindings) {
            Ok(value) => Flow::Value(value),
            Err(_) => {
                pointer_with_locals(expr, env, bindings).map_or(Flow::Unsupported, Flow::Pointer)
            }
        },
        StmtKind::Return(None, _) => Flow::ReturnVoid,
        StmtKind::Break => Flow::Break,
        StmtKind::Continue => Flow::Continue,
        StmtKind::Expr(expr) => eval_effect(expr, env, bindings),
        StmtKind::StaticAssert { .. } | StmtKind::Empty | StmtKind::TypeAlias { .. } => {
            Flow::Fallthrough
        }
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
        {
            match eval_condition(cond, env, bindings) {
                Ok(false) => return Flow::Fallthrough,
                Ok(true) => {}
                Err(_) => return Flow::Unsupported,
            }
        }
        first = false;
        match eval_statement(body, env, bindings) {
            Flow::Break => return Flow::Fallthrough,
            Flow::Continue | Flow::Fallthrough => {}
            flow => return flow,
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
    let saved = bindings.clone();
    let flow = (|| {
        for value in elements {
            if tick(env).is_err() {
                return Flow::Unsupported;
            }
            bindings.ints.insert(name.clone(), value);
            match eval_statement(body, env, bindings) {
                Flow::Break => return Flow::Fallthrough,
                Flow::Continue | Flow::Fallthrough => {}
                flow => return flow,
            }
        }
        Flow::Fallthrough
    })();
    bindings.restore_declarations(decl, &saved);
    flow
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
    let saved = bindings.clone();
    let flow = (|| {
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
    })();
    for stmt in &stmts[start..] {
        bindings.restore_declarations(stmt, &saved);
    }
    flow
}
