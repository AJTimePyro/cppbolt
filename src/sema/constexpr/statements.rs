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
    let layout = env.sema?.struct_layouts.get(class).cloned()?;
    if let Some(expr) = init
        && !matches!(
            expr,
            Expr::InitializerList { .. } | Expr::TypedInitList { .. }
        )
        && !matches!(expr, Expr::Call { callee, .. } if matches!(&**callee, Expr::Identifier(n) if n == class))
        && with_frame(env, frame, |local_env| {
            super::types::local_expression_type(expr, local_env)
        })
        .is_some_and(|expr_ty| {
            matches!(
                expr_ty.strip_const().strip_reference(),
                Type::Struct(s) if crate::name::QualifiedName::new(s).matches(crate::name::QualifiedName::new(class))
            )
        })
    {
        if !layout.has_user_declared_constructors
            && let Some((place, 0)) = with_frame(env, frame, |local_env| {
                super::values::resolve_place(expr, local_env)
            })
        {
            let mut heap = env.heap?.borrow_mut();
            let (src_id, _) = heap.resolve(&place)?;
            let cloned = heap.clone_object(src_id, super::values::MAX_CONSTEXPR_STEPS as usize)?;
            if is_mutable_member && let Some(slot) = heap.get_mut(cloned) {
                slot.is_mutable_member = true;
            }
            return Some(cloned);
        }
        if let Expr::Call { callee, args, .. } = expr
            && let Some(obj_id) = with_frame(env, frame, |local_env| {
                super::calls::eval_constexpr_object_call(callee, args, local_env)
            })
        {
            if is_mutable_member && let Some(slot) = env.heap?.borrow_mut().get_mut(obj_id) {
                slot.is_mutable_member = true;
            }
            return Some(obj_id);
        }
    }
    let elements = init.map_or(&[][..], |expr| list_elements(expr, class));
    if layout.has_user_declared_constructors {
        if let Some(obj_id) =
            try_alloc_with_ctor((class, &ty, is_mutable_member), elements, env, frame)
        {
            return Some(obj_id);
        }
        let defaulted_zero_arg = elements.is_empty()
            && env.sema.is_some_and(|sema| {
                sema.functions
                    .get(&format!("{class}::{class}"))
                    .is_some_and(|sigs| {
                        sigs.iter()
                            .any(|sig| sig.param_types.len() == 1 && sig.qualifiers.is_defaulted)
                    })
            });
        if !defaulted_zero_arg {
            return None;
        }
    }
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

fn try_alloc_with_ctor(
    target: (&str, &Type, bool),
    args: &[Expr],
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ObjectId> {
    let (class, ty, is_mutable_member) = target;
    let sema = env.sema?;
    let list = sema.constexpr_functions.get(&format!("{class}::{class}"))?;
    let candidates: Vec<_> = list.iter().collect();
    let finish =
        |decl: &crate::ast::decl::FunctionDecl, call_args: &[Expr], frame: &mut LocalFrame| {
            let obj_id = with_frame(env, frame, |local_env| {
                eval_constructor_slot(decl, call_args, class, ty.clone(), local_env)
            })?;
            if is_mutable_member && let Some(slot) = env.heap?.borrow_mut().get_mut(obj_id) {
                slot.is_mutable_member = true;
            }
            Some(obj_id)
        };
    let arg_types: Option<Vec<_>> = with_frame(env, frame, |local_env| {
        args.iter()
            .map(|arg| super::types::local_expression_type(arg, local_env))
            .collect()
    });
    let found_decl = match arg_types {
        Some(tys) => super::overloads::select_overload(&candidates, &tys, args, sema).cloned(),
        None => {
            let mut exact = list.iter().filter(|decl| decl.params.len() == args.len());
            let first = exact.next()?;
            exact.next().is_none().then(|| first.clone())
        }
    };
    if let Some(decl) = found_decl {
        return finish(&decl, args, frame);
    }
    // Retry constructor selection with user-defined conversions wrapped.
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
        let Some(wrapped_types) = with_frame(env, frame, |local_env| {
            wrapped
                .iter()
                .map(|arg| super::types::local_expression_type(arg, local_env))
                .collect::<Option<Vec<_>>>()
        }) else {
            continue;
        };
        if super::overloads::select_overload(&candidates, &wrapped_types, &wrapped, sema)
            .is_some_and(|decl| std::ptr::eq(decl, *cand))
        {
            return finish(cand, &wrapped, frame);
        }
    }
    None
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
        return alloc_ref_slot(ty, is_mutable_member, init_expr?, env, frame);
    }
    let initialized = init_expr.is_some() || value_initialized;
    if let Type::Struct(class) = ty.strip_const() {
        return alloc_object_slot(
            class,
            init_expr,
            initialized,
            ty.clone(),
            is_mutable_member,
            env,
            frame,
        );
    }
    if matches!(ty.strip_const(), Type::Array(..)) {
        let elements = match init_expr {
            Some(Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }) => {
                elements.as_slice()
            }
            Some(_) => return None,
            None => &[],
        };
        return alloc_array_slot(
            ty.clone(),
            is_mutable_member,
            elements,
            initialized,
            env,
            frame,
        );
    }
    let value = eval_scalar_slot_value(ty, init_expr, value_initialized, env, frame)?;
    env.heap?
        .borrow_mut()
        .alloc(ty.clone(), is_mutable_member, value)
}

fn eval_scalar_slot_value(
    ty: &Type,
    init_expr: Option<&Expr>,
    value_initialized: bool,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<ConstValue> {
    let Some(expr) = init_expr else {
        if !value_initialized {
            return Some(ConstValue::Uninitialized);
        }
        return Some(if matches!(ty.strip_const(), Type::Pointer(_)) {
            ConstValue::Pointer(ConstPointer::Null)
        } else if ty.is_floating() {
            ConstValue::Float(0.0)
        } else {
            ConstValue::Int(0)
        });
    };
    if matches!(ty.strip_const(), Type::Pointer(_)) {
        let ptr = with_frame(env, frame, |local_env| {
            ConstPointer::from_expr(expr, &local_env)
        })?;
        return Some(ConstValue::Pointer(ptr));
    }
    if ty.is_floating() {
        let v = with_frame(env, frame, |local_env| eval_float(expr, local_env)).ok()?;
        return Some(ConstValue::Float(v));
    }
    let v = match with_frame(env, frame, |local_env| {
        eval_integral_constexpr_with_env(expr, local_env).ok()
    }) {
        Some(v) => v,
        None => {
            // Try a user-defined conversion (`int x = l;` with `L::operator int`).
            let wrapped = with_frame(env, frame, |local_env| {
                super::calls::wrap_user_conversion(expr, ty, local_env)
            })?;
            with_frame(env, frame, |local_env| {
                eval_integral_constexpr_with_env(&wrapped, local_env)
            })
            .ok()?
        }
    };
    Some(ConstValue::Int(convert_integral_constant(
        v,
        ty,
        env.struct_sizes.unwrap_or(&HashMap::default()),
    )))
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
    let Some(elements) = collect_range_for_elements(range, env, frame) else {
        return Flow::Unsupported;
    };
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

fn collect_range_for_elements(
    range: &Expr,
    env: ConstexprEnv<'_>,
    frame: &mut LocalFrame,
) -> Option<Vec<i128>> {
    match range {
        Expr::InitializerList { elements: list, .. }
        | Expr::TypedInitList { elements: list, .. } => list
            .iter()
            .map(|element| {
                with_frame(env, frame, |local_env| {
                    eval_integral_constexpr_with_env(element, local_env)
                })
                .ok()
            })
            .collect(),
        Expr::Identifier(array) => {
            if let Some(id) = frame.scopes.lookup(array)
                && let Some(heap_cell) = env.heap
            {
                let heap = heap_cell.borrow();
                let Some(ConstValue::Array { elements, .. }) = heap.get(id).map(|slot| &slot.value)
                else {
                    return Some(Vec::new());
                };
                return elements
                    .iter()
                    .map(|eid| match heap.get(*eid).map(|s| &s.value) {
                        Some(ConstValue::Int(value)) => Some(*value),
                        _ => None,
                    })
                    .collect();
            }
            let mut indexed: Vec<_> = env
                .sema
                .and_then(|sema| sema.static_object_values.get(array))
                .into_iter()
                .flat_map(|values| values.iter())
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
            Some(indexed.into_iter().map(|(_, value)| value).collect())
        }
        _ => None,
    }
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
