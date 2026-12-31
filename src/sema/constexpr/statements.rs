//! Statement evaluation in constexpr function bodies.

use super::bindings::{LocalFrame, with_frame};
use super::calls::{Flow, eval_constructor_slot};
use super::effects::eval_effect;
use super::eval::{ConstexprEnv, convert_integral_constant, eval_integral_constexpr_with_env};
use super::floating_point::eval_float;
use super::heap::{ConstValue, ObjectId, Place};
use super::values::{ConstPointer, resolve_place, tick};
use crate::ast::expr::Expr;
use crate::ast::stmt::{Stmt, StmtKind};
use crate::ast::types::Type;
use crate::collections::HashMap;

pub(in crate::sema) fn eval_stmts(
    stmts: &[Stmt],
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Flow {
    for node in stmts {
        match eval_statement(node, env, frame) {
            Flow::Fallthrough => {}
            flow => return flow,
        }
    }
    Flow::Fallthrough
}

fn eval_condition(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Result<bool, crate::diagnostics::CompileError> {
    with_frame(env, frame, |env| {
        super::operators::eval_condition(expr, env)
    })
}

fn eval_control_statement(stmt: &Stmt, env: ConstexprEnv<'_>, frame: &mut LocalFrame) -> Flow {
    match &stmt.kind {
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (cond, body) in branches {
                match eval_condition(cond, env, frame) {
                    Ok(false) => {}
                    Ok(true) => return eval_statement(body, env, frame),
                    Err(_) => return Flow::Unsupported,
                }
            }
            else_stmt
                .as_ref()
                .map_or(Flow::Fallthrough, |body| eval_statement(body, env, frame))
        }
        StmtKind::While { cond, body } => eval_loop(
            LoopParts {
                cond: Some(cond),
                step: None,
                do_first: false,
            },
            body,
            env,
            frame,
        ),
        StmtKind::DoWhile { body, cond } => eval_loop(
            LoopParts {
                cond: Some(cond),
                step: None,
                do_first: true,
            },
            body,
            env,
            frame,
        ),
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            frame.scopes.push_scope();
            let flow = if init
                .as_ref()
                .is_some_and(|init| !matches!(eval_statement(init, env, frame), Flow::Fallthrough))
            {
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
                    frame,
                )
            };
            frame.scopes.pop_scope();
            flow
        }
        StmtKind::RangeFor { decl, range, body } => eval_range_for(decl, range, body, env, frame),
        StmtKind::Switch { expr, body } => eval_switch(expr, body, env, frame),
        _ => Flow::Unsupported,
    }
}

fn list_elements<'a>(expr: &'a Expr, class: &str) -> &'a [Expr] {
    match expr {
        Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => elements,
        Expr::Call { callee, args, .. } if matches!(&**callee, Expr::Identifier(n) if n == class) => {
            args
        }
        _ => std::slice::from_ref(expr),
    }
}

/// Allocates a single class object slot in `env.heap` from a list-init,
/// constructor call, or default/value initialization.
pub(in crate::sema) fn alloc_object_slot(
    class: &str,
    init: Option<&Expr>,
    value_initialized: bool,
    ty: Type,
    is_mutable_member: bool,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ObjectId> {
    if tick(env).is_err() {
        return None;
    }
    let layout = env
        .sema
        .and_then(|sema| sema.struct_layouts.get(class).cloned())?;
    if layout.has_user_declared_constructors {
        let empty: &[Expr] = &[];
        let args = match init {
            Some(expr) => list_elements(expr, class),
            None => empty,
        };
        let defaulted_zero_arg = args.is_empty()
            && env.sema.is_some_and(|sema| {
                sema.functions
                    .get(&format!("{class}::{class}"))
                    .is_some_and(|sigs| {
                        sigs.iter()
                            .any(|sig| sig.param_types.len() == 1 && sig.qualifiers.is_defaulted)
                    })
            });
        let found_decl = env.sema.and_then(|sema| {
            let list = sema.constexpr_functions.get(&format!("{class}::{class}"))?;
            let candidates: Vec<_> = list.iter().collect();
            let arg_types: Option<Vec<_>> = with_frame(env, frame, |local_env| {
                args.iter()
                    .map(|arg| super::types::local_expression_type(arg, local_env))
                    .collect()
            });
            if let Some(arg_types) = arg_types {
                super::overloads::select_overload(&candidates, &arg_types, args, sema).cloned()
            } else {
                let mut exact = list.iter().filter(|decl| decl.params.len() == args.len());
                let first = exact.next()?;
                if exact.next().is_some() {
                    return None;
                }
                Some(first.clone())
            }
        });
        if let Some(decl) = found_decl {
            let obj_id = with_frame(env, frame, |local_env| {
                eval_constructor_slot(&decl, args, class, ty.clone(), local_env)
            })?;
            if is_mutable_member && let Some(slot) = env.heap?.borrow_mut().get_mut(obj_id) {
                slot.is_mutable_member = true;
            }
            return Some(obj_id);
        }
        // Raw argument types may need a user-defined conversion to reach a
        // constructor (e.g. `B(L())`); retry selection with wrapped args.
        if let Some(sema) = env.sema
            && let Some(list) = sema.constexpr_functions.get(&format!("{class}::{class}"))
        {
            let candidates: Vec<_> = list.iter().collect();
            for cand in &candidates {
                let wrapped: Vec<Expr> = with_frame(env, frame, |local_env| {
                    args.iter()
                        .zip(cand.params.iter())
                        .map(|(arg, param)| {
                            super::calls::wrap_user_conversion(arg, &param.ty, local_env)
                                .unwrap_or_else(|| arg.clone())
                        })
                        .collect()
                });
                if wrapped.len() != args.len() {
                    continue;
                }
                let wrapped_types: Option<Vec<_>> = with_frame(env, frame, |local_env| {
                    wrapped
                        .iter()
                        .map(|arg| super::types::local_expression_type(arg, local_env))
                        .collect()
                });
                let Some(wrapped_types) = wrapped_types else {
                    continue;
                };
                if super::overloads::select_overload(&candidates, &wrapped_types, &wrapped, sema)
                    .is_some_and(|decl| std::ptr::eq(decl, *cand))
                {
                    let decl = (*cand).clone();
                    let obj_id = with_frame(env, frame, |local_env| {
                        eval_constructor_slot(&decl, &wrapped, class, ty.clone(), local_env)
                    })?;
                    if is_mutable_member && let Some(slot) = env.heap?.borrow_mut().get_mut(obj_id)
                    {
                        slot.is_mutable_member = true;
                    }
                    return Some(obj_id);
                }
            }
        }
        if !defaulted_zero_arg {
            return None;
        }
    }
    let empty: &[Expr] = &[];
    let elements = match init {
        Some(expr) => list_elements(expr, class),
        None => empty,
    };
    let mut fields = HashMap::default();
    for (index, field) in layout.fields.iter().enumerate() {
        let fid = alloc_field_slot(
            &field.ty,
            field.is_mutable,
            elements.get(index),
            field.default_init.as_ref(),
            value_initialized,
            env,
            frame,
        )?;
        fields.insert(field.name.clone(), fid);
    }
    env.heap?.borrow_mut().alloc(
        ty,
        is_mutable_member,
        ConstValue::Struct {
            class: class.to_string(),
            fields,
        },
    )
}

/// Allocates an array slot in `env.heap`, respecting `MAX_CONSTEXPR_STEPS`.
pub(in crate::sema) fn alloc_array_slot(
    array_ty: Type,
    is_mutable_member: bool,
    elements: &[Expr],
    value_initialized: bool,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ObjectId> {
    let Type::Array(elem_ty, bound) = array_ty.strip_const() else {
        return None;
    };
    let count = if *bound == crate::ast::types::UNBOUNDED_ARRAY {
        elements.len()
    } else {
        *bound
    };
    if count > super::values::MAX_CONSTEXPR_STEPS as usize || elements.len() > count {
        return None;
    }
    let elem_ty = (**elem_ty).clone();
    let mut ids = Vec::with_capacity(count);
    for index in 0..count {
        if tick(env).is_err() {
            return None;
        }
        let eid = alloc_field_slot(
            &elem_ty,
            false,
            elements.get(index),
            None,
            value_initialized,
            env,
            frame,
        )?;
        ids.push(eid);
    }
    env.heap?.borrow_mut().alloc(
        array_ty,
        is_mutable_member,
        ConstValue::Array {
            elem_ty,
            elements: ids,
        },
    )
}

/// Allocates one field, element, or local variable slot in `env.heap`.
pub(in crate::sema) fn alloc_field_slot(
    ty: &Type,
    is_mutable_member: bool,
    element: Option<&Expr>,
    default: Option<&Expr>,
    value_initialized: bool,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ObjectId> {
    if tick(env).is_err() {
        return None;
    }
    let init_expr = element.or(default);
    if ty.is_reference() {
        let expr = init_expr?;
        return alloc_ref_slot(ty, is_mutable_member, expr, env, frame);
    }
    match ty.strip_const() {
        Type::Struct(class) => alloc_object_slot(
            class,
            init_expr,
            init_expr.is_some() || value_initialized,
            ty.clone(),
            is_mutable_member,
            env,
            frame,
        ),
        Type::Array(..) => {
            let empty: &[Expr] = &[];
            let elements = match init_expr {
                Some(
                    Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. },
                ) => elements.as_slice(),
                Some(_) => return None,
                None => empty,
            };
            alloc_array_slot(
                ty.clone(),
                is_mutable_member,
                elements,
                init_expr.is_some() || value_initialized,
                env,
                frame,
            )
        }
        Type::Pointer(_) => {
            let value = match init_expr {
                Some(expr) => {
                    let ptr = with_frame(env, frame, |local_env| {
                        ConstPointer::from_expr(expr, &local_env)
                    })?;
                    ConstValue::Pointer(ptr)
                }
                None if value_initialized => ConstValue::Pointer(ConstPointer::Null),
                None => ConstValue::Uninitialized,
            };
            env.heap?
                .borrow_mut()
                .alloc(ty.clone(), is_mutable_member, value)
        }
        _ if ty.is_floating() => {
            let value = match init_expr {
                Some(expr) => {
                    let v = with_frame(env, frame, |local_env| eval_float(expr, local_env)).ok()?;
                    ConstValue::Float(v)
                }
                None if value_initialized => ConstValue::Float(0.0),
                None => ConstValue::Uninitialized,
            };
            env.heap?
                .borrow_mut()
                .alloc(ty.clone(), is_mutable_member, value)
        }
        _ => {
            let value = match init_expr {
                Some(expr) => {
                    let converted = with_frame(env, frame, |local_env| {
                        eval_integral_constexpr_with_env(expr, local_env).ok()
                    });
                    let v = match converted {
                        Some(v) => v,
                        None => {
                            // A struct-typed initializer may reach this
                            // integral slot through a user conversion
                            // (`int x = l;` with `L::operator int`).
                            let wrapped = with_frame(env, frame, |local_env| {
                                super::calls::wrap_user_conversion(expr, ty, local_env)
                            })?;
                            with_frame(env, frame, |local_env| {
                                eval_integral_constexpr_with_env(&wrapped, local_env)
                            })
                            .ok()?
                        }
                    };
                    let v = convert_integral_constant(
                        v,
                        ty,
                        env.struct_sizes.unwrap_or(&HashMap::default()),
                    );
                    ConstValue::Int(v)
                }
                None if value_initialized => ConstValue::Int(0),
                None => ConstValue::Uninitialized,
            };
            env.heap?
                .borrow_mut()
                .alloc(ty.clone(), is_mutable_member, value)
        }
    }
}

/// Allocates a reference slot bound to `expr` (or to a materialized temporary
/// for `const T&` bound to a prvalue).
pub(in crate::sema) fn alloc_ref_slot(
    ty: &Type,
    is_mutable_member: bool,
    expr: &Expr,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ObjectId> {
    let inner_ty = ty.strip_reference();
    let ref_is_const =
        inner_ty.is_const() || matches!(inner_ty, Type::Array(elem, _) if elem.is_const());
    if let Some((place, offset)) =
        with_frame(env, frame, |local_env| resolve_place(expr, local_env))
    {
        let target_place = {
            let heap = env.heap?.borrow();
            let (id, target_const) = heap.resolve_slot(&place, offset)?;
            let unwrapped = heap.unwrap_ref(&place)?;
            if offset == 0 {
                unwrapped.with_const_access(ref_is_const || target_const)
            } else {
                Place::root(id).with_const_access(ref_is_const || target_const)
            }
        };
        return env.heap?.borrow_mut().alloc(
            ty.clone(),
            is_mutable_member,
            ConstValue::Ref(target_place),
        );
    }
    if !ref_is_const {
        return None;
    }
    let temp_id =
        alloc_field_slot(inner_ty, false, Some(expr), None, true, env, frame).or_else(|| {
            if matches!(inner_ty, Type::Array(_, _)) {
                alloc_field_slot(inner_ty, false, None, None, false, env, frame)
            } else {
                None
            }
        })?;
    env.heap?.borrow_mut().alloc(
        ty.clone(),
        is_mutable_member,
        ConstValue::Ref(Place::root(temp_id).with_const_access(true)),
    )
}

fn eval_statement(stmt: &Stmt, env: ConstexprEnv<'_>, frame: &mut LocalFrame) -> Flow {
    match &stmt.kind {
        StmtKind::Compound(stmts) => {
            frame.scopes.push_scope();
            let flow = eval_stmts(stmts, env, frame);
            frame.scopes.pop_scope();
            flow
        }
        StmtKind::VarDecl { name, ty, init, .. } => {
            let value_initialized = init.is_some();
            let Some(id) = alloc_field_slot(
                ty,
                false,
                init.as_ref(),
                None,
                value_initialized,
                env,
                frame,
            ) else {
                return Flow::Unsupported;
            };
            frame.scopes.bind(name.clone(), id);
            Flow::Fallthrough
        }
        StmtKind::VarDeclGroup(group) => eval_stmts(group, env, frame),
        StmtKind::Return(Some(expr), _) if frame.return_float => {
            with_frame(env, frame, |local_env| eval_float(expr, local_env))
                .map_or(Flow::Unsupported, Flow::Float)
        }
        StmtKind::Return(Some(expr), _) => {
            if let Ok(value) = with_frame(env, frame, |local_env| {
                eval_integral_constexpr_with_env(expr, local_env)
            }) {
                Flow::Value(value)
            } else if let Some(ptr) = with_frame(env, frame, |local_env| {
                ConstPointer::from_expr(expr, &local_env)
            }) {
                Flow::Pointer(ptr)
            } else if let Some(Type::Struct(class)) = with_frame(env, frame, |local_env| {
                super::types::local_expression_type(expr, local_env)
            })
            .map(|ty| ty.strip_const().strip_reference().clone())
                && let Some(id) = alloc_object_slot(
                    &class,
                    Some(expr),
                    true,
                    Type::Struct(class.clone()),
                    false,
                    env,
                    frame,
                )
            {
                Flow::Object(id)
            } else {
                Flow::Unsupported
            }
        }
        StmtKind::Return(None, _) => Flow::ReturnVoid,
        StmtKind::Break => Flow::Break,
        StmtKind::Continue => Flow::Continue,
        StmtKind::Expr(expr) => eval_effect(expr, env, frame),
        StmtKind::StaticAssert { .. } | StmtKind::Empty | StmtKind::TypeAlias { .. } => {
            Flow::Fallthrough
        }
        _ => eval_control_statement(stmt, env, frame),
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
    frame: &mut LocalFrame,
) -> Flow {
    let mut first = true;
    loop {
        if tick(env).is_err() {
            return Flow::Unsupported;
        }
        if !(parts.do_first && first)
            && let Some(cond) = parts.cond
        {
            match eval_condition(cond, env, frame) {
                Ok(false) => return Flow::Fallthrough,
                Ok(true) => {}
                Err(_) => return Flow::Unsupported,
            }
        }
        first = false;
        match eval_statement(body, env, frame) {
            Flow::Break => return Flow::Fallthrough,
            Flow::Continue | Flow::Fallthrough => {}
            flow => return flow,
        }
        if let Some(step) = parts.step
            && !matches!(eval_effect(step, env, frame), Flow::Fallthrough)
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
    frame: &mut LocalFrame,
) -> Flow {
    let StmtKind::VarDecl { name, ty, .. } = &decl.kind else {
        return Flow::Unsupported;
    };
    let mut elements = Vec::new();
    match range {
        Expr::InitializerList { elements: list, .. }
        | Expr::TypedInitList { elements: list, .. } => {
            for element in list {
                let Ok(value) = with_frame(env, frame, |local_env| {
                    eval_integral_constexpr_with_env(element, local_env)
                }) else {
                    return Flow::Unsupported;
                };
                elements.push(value);
            }
        }
        Expr::Identifier(array) => {
            if let Some(id) = frame.scopes.lookup(array)
                && let Some(heap_cell) = env.heap
            {
                let heap = heap_cell.borrow();
                if let Some(ConstValue::Array {
                    elements: elem_ids, ..
                }) = heap.get(id).map(|slot| &slot.value)
                {
                    for eid in elem_ids {
                        let Some(ConstValue::Int(value)) = heap.get(*eid).map(|s| &s.value) else {
                            return Flow::Unsupported;
                        };
                        elements.push(*value);
                    }
                }
            } else {
                let values = env
                    .sema
                    .and_then(|sema| sema.static_object_values.get(array))
                    .cloned()
                    .unwrap_or_default();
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
        }
        _ => return Flow::Unsupported,
    }
    let Some(heap_cell) = env.heap else {
        return Flow::Unsupported;
    };
    frame.scopes.push_scope();
    let flow = (|| {
        for value in elements {
            if tick(env).is_err() {
                return Flow::Unsupported;
            }
            let Some(id) = heap_cell
                .borrow_mut()
                .alloc(ty.clone(), false, ConstValue::Int(value))
            else {
                return Flow::Unsupported;
            };
            frame.scopes.bind(name.clone(), id);
            match eval_statement(body, env, frame) {
                Flow::Break => return Flow::Fallthrough,
                Flow::Continue | Flow::Fallthrough => {}
                flow => return flow,
            }
        }
        Flow::Fallthrough
    })();
    frame.scopes.pop_scope();
    flow
}

fn eval_switch(expr: &Expr, body: &Stmt, env: ConstexprEnv<'_>, frame: &mut LocalFrame) -> Flow {
    let Ok(value) = with_frame(env, frame, |local_env| {
        eval_integral_constexpr_with_env(expr, local_env)
    }) else {
        return Flow::Unsupported;
    };
    let StmtKind::Compound(stmts) = &body.kind else {
        return Flow::Unsupported;
    };
    let start = stmts
        .iter()
        .position(|stmt| match &stmt.kind {
            StmtKind::Case(case_expr, _) => with_frame(env, frame, |local_env| {
                eval_integral_constexpr_with_env(case_expr, local_env)
            })
            .is_ok_and(|label| label == value),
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
    frame.scopes.push_scope();
    let flow = (|| {
        for node in &stmts[start..] {
            if matches!(&node.kind, StmtKind::Case(..) | StmtKind::Default) {
                continue;
            }
            match eval_statement(node, env, frame) {
                Flow::Break => return Flow::Fallthrough,
                Flow::Fallthrough => {}
                flow => return flow,
            }
        }
        Flow::Fallthrough
    })();
    frame.scopes.pop_scope();
    flow
}
