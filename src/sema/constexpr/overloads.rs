//! Overload selection for calls folded during constant evaluation.

use super::eval::{ConstexprEnv, INVALID, constant_type};
use super::heap::{ConstHeap, ConstValue, ObjectId, ObjectSlot, Place};
use super::values::ConstPointer;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;

/// Resolves a local object, reference, or pointer identifier to its class and
/// stable `Place` in `env.heap`.
fn local_object_place(object: &str, env: ConstexprEnv<'_>) -> Option<(String, Place)> {
    let heap_cell = env.heap?;
    let id = env.frame?.borrow().scopes.lookup(object)?;
    let heap = heap_cell.borrow();
    let slot = heap.get(id)?;
    let place = match &slot.value {
        ConstValue::Struct { class, .. } => {
            return Some((class.clone(), Place::root(id)));
        }
        ConstValue::Ref(target) => heap.unwrap_ref(target)?,
        ConstValue::Pointer(ConstPointer::Slot(target, 0)) => heap.unwrap_ref(target)?,
        _ => return None,
    };
    let (resolved_id, is_const) = heap.resolve(&place)?;
    let ConstValue::Struct { class, .. } = &heap.get(resolved_id)?.value else {
        return None;
    };
    Some((class.clone(), place.with_const_access(is_const)))
}

/// Allocates a read-only temporary object in `env.heap` populated from
/// namespace-scope static object maps.
fn alloc_static_object_slot(
    sema: &Sema,
    env: ConstexprEnv<'_>,
    object: &str,
    class: &str,
) -> Option<ObjectId> {
    let heap_cell = env.heap?;
    let mut ints = env
        .object_fields(object)
        .cloned()
        .or_else(|| sema.static_object_values.get(object).cloned())
        .unwrap_or_default();
    let mut floats = env
        .lookup_in_namespace(object, |key| sema.static_object_float_values.get(key))
        .cloned()
        .or_else(|| sema.static_object_float_values.get(object).cloned())
        .unwrap_or_default();
    let prefix = format!("{object}.");
    if let Some(constants) = env.constants {
        for (k, v) in constants {
            if let Some(rest) = k.strip_prefix(&prefix) {
                ints.entry(rest.to_string()).or_insert(*v);
            }
        }
    }
    if let Some(env_floats) = env.floats {
        for (k, v) in env_floats {
            if let Some(rest) = k.strip_prefix(&prefix) {
                floats.entry(rest.to_string()).or_insert(*v);
            }
        }
    }
    for (k, v) in &sema.static_const_values {
        if let Some(rest) = k.strip_prefix(&prefix) {
            ints.entry(rest.to_string()).or_insert(*v);
        }
    }
    for (k, v) in &sema.static_float_values {
        if let Some(rest) = k.strip_prefix(&prefix) {
            floats.entry(rest.to_string()).or_insert(*v);
        }
    }
    let ctx = FlatCtx {
        sema,
        ints: &ints,
        floats: &floats,
    };
    let mut heap = heap_cell.borrow_mut();
    alloc_flat_object_into_heap(&ctx, &mut heap, class, "", true)
}

struct FlatCtx<'a> {
    sema: &'a Sema,
    ints: &'a HashMap<String, i128>,
    floats: &'a HashMap<String, f64>,
}

fn alloc_flat_field_slot(
    ctx: &FlatCtx<'_>,
    heap: &mut ConstHeap,
    ty: &Type,
    key: &str,
    is_mutable_member: bool,
    is_const_access: bool,
) -> Option<ObjectId> {
    let make_const = is_const_access || ty.is_const();
    let slot_ty = |is_array: bool| {
        if !make_const {
            ty.clone()
        } else if is_array {
            Type::Const(Box::new(ty.clone()))
        } else {
            Type::Const(Box::new(ty.strip_const().clone()))
        }
    };
    match ty.strip_const() {
        Type::Struct(class) => alloc_flat_object_into_heap(ctx, heap, class, key, make_const),
        Type::Array(elem_ty, bound) => {
            let count = if *bound == crate::ast::types::UNBOUNDED_ARRAY {
                let prefix = format!("{key}[");
                ctx.ints
                    .keys()
                    .chain(ctx.floats.keys())
                    .filter_map(|k| {
                        k.strip_prefix(&prefix)?
                            .strip_suffix(']')?
                            .parse::<usize>()
                            .ok()
                    })
                    .max()
                    .map_or(0, |m| m + 1)
            } else {
                *bound
            };
            let mut elements = Vec::with_capacity(count);
            for idx in 0..count {
                let elem_key = format!("{key}[{idx}]");
                elements.push(alloc_flat_field_slot(
                    ctx,
                    heap,
                    elem_ty,
                    &elem_key,
                    is_mutable_member,
                    make_const,
                )?);
            }
            heap.alloc(
                slot_ty(true),
                is_mutable_member,
                ConstValue::Array {
                    elem_ty: (**elem_ty).clone(),
                    elements,
                },
            )
        }
        _ if ty.is_floating() => heap.alloc(
            slot_ty(false),
            is_mutable_member,
            ConstValue::Float(ctx.floats.get(key).copied().unwrap_or(0.0)),
        ),
        _ if ty.is_pointer() => heap.alloc(
            slot_ty(false),
            is_mutable_member,
            ConstValue::Pointer(ConstPointer::Null),
        ),
        _ => heap.alloc(
            slot_ty(false),
            is_mutable_member,
            ConstValue::Int(ctx.ints.get(key).copied().unwrap_or(0)),
        ),
    }
}

fn alloc_flat_object_into_heap(
    ctx: &FlatCtx<'_>,
    heap: &mut ConstHeap,
    class: &str,
    prefix: &str,
    is_const_access: bool,
) -> Option<ObjectId> {
    let layout = ctx.sema.struct_layouts.get(class)?.clone();
    let mut fields = HashMap::default();
    for field in &layout.fields {
        let key = if prefix.is_empty() {
            field.name.clone()
        } else {
            format!("{prefix}.{}", field.name)
        };
        let fid = alloc_flat_field_slot(
            ctx,
            heap,
            &field.ty,
            &key,
            field.is_mutable,
            is_const_access,
        )?;
        fields.insert(field.name.clone(), fid);
    }
    let obj_ty = Type::Struct(class.to_string());
    let obj_ty = if is_const_access {
        Type::Const(Box::new(obj_ty))
    } else {
        obj_ty
    };
    heap.alloc(
        obj_ty,
        false,
        ConstValue::Struct {
            class: class.to_string(),
            fields,
        },
    )
}

/// Inserts a nested flat field (`"a.b"` or `"a[0]"`) into an existing struct
/// slot on `heap`, creating intermediate `Struct`/`Array` slots on demand.
#[allow(dead_code)]
pub(in crate::sema) fn insert_flat_field(
    heap: &mut ConstHeap,
    root_id: ObjectId,
    class: &str,
    key: &str,
    value: ConstValue,
    ty: Type,
    is_const: bool,
) -> Option<()> {
    let mut current_id = root_id;
    let mut rest = key;
    loop {
        if let Some((field, tail)) = rest.split_once('.') {
            let next_id = ensure_struct_field(heap, current_id, field, class, is_const)?;
            current_id = next_id;
            rest = tail;
            continue;
        }
        if let Some((field, idx_rest)) = rest.split_once('[')
            && let Some(idx_str) = idx_rest.strip_suffix(']')
            && let Ok(idx) = idx_str.parse::<usize>()
        {
            let arr_id = ensure_array_field(heap, current_id, field, idx + 1, is_const)?;
            let elem_id = heap.alloc(ty, false, value)?;
            if let Some(ObjectSlot {
                value: ConstValue::Array { elements, .. },
                ..
            }) = heap.get_mut(arr_id)
                && idx < elements.len()
            {
                elements[idx] = elem_id;
            }
            return Some(());
        }
        let fid = heap.alloc(ty, false, value)?;
        if let Some(ObjectSlot {
            value: ConstValue::Struct { fields, .. },
            ..
        }) = heap.get_mut(current_id)
        {
            fields.insert(rest.to_string(), fid);
        }
        return Some(());
    }
}

fn ensure_struct_field(
    heap: &mut ConstHeap,
    owner: ObjectId,
    field: &str,
    class: &str,
    is_const: bool,
) -> Option<ObjectId> {
    if let Some(ObjectSlot {
        value: ConstValue::Struct { fields, .. },
        ..
    }) = heap.get(owner)
        && let Some(&existing) = fields.get(field)
    {
        return Some(existing);
    }
    let ty = if is_const {
        Type::Const(Box::new(Type::Struct(class.to_string())))
    } else {
        Type::Struct(class.to_string())
    };
    let fid = heap.alloc(
        ty,
        false,
        ConstValue::Struct {
            class: class.to_string(),
            fields: HashMap::default(),
        },
    )?;
    if let Some(ObjectSlot {
        value: ConstValue::Struct { fields, .. },
        ..
    }) = heap.get_mut(owner)
    {
        fields.insert(field.to_string(), fid);
    }
    Some(fid)
}

fn ensure_array_field(
    heap: &mut ConstHeap,
    owner: ObjectId,
    field: &str,
    min_len: usize,
    is_const: bool,
) -> Option<ObjectId> {
    let existing = if let Some(ObjectSlot {
        value: ConstValue::Struct { fields, .. },
        ..
    }) = heap.get(owner)
    {
        fields.get(field).copied()
    } else {
        None
    };
    let arr_id = if let Some(id) = existing {
        id
    } else {
        let ty = if is_const {
            Type::Const(Box::new(Type::Array(Box::new(Type::Int), min_len)))
        } else {
            Type::Array(Box::new(Type::Int), min_len)
        };
        let id = heap.alloc(
            ty,
            false,
            ConstValue::Array {
                elem_ty: Type::Int,
                elements: Vec::new(),
            },
        )?;
        if let Some(ObjectSlot {
            value: ConstValue::Struct { fields, .. },
            ..
        }) = heap.get_mut(owner)
        {
            fields.insert(field.to_string(), id);
        }
        id
    };
    while let Some(ObjectSlot {
        value: ConstValue::Array { elements, .. },
        ..
    }) = heap.get(arr_id)
        && elements.len() < min_len
    {
        let pad = heap.alloc(Type::Int, false, ConstValue::Uninitialized)?;
        if let Some(ObjectSlot {
            value: ConstValue::Array { elements, .. },
            ..
        }) = heap.get_mut(arr_id)
        {
            elements.push(pad);
        }
    }
    Some(arr_id)
}

pub(in crate::sema) fn resolve_callee(
    callee: &Expr,
    sema: &Sema,
    env: ConstexprEnv<'_>,
) -> Result<(String, Option<Place>), CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let Expr::MemberAccess {
        object: object_expr,
        member,
        is_arrow,
        ..
    } = callee
    else {
        return match callee {
            Expr::Identifier(name) => Ok((name.clone(), None)),
            _ => Err(CompileError::new(
                "unsupported callee in constant expression",
                pos.line,
                pos.col,
            )),
        };
    };
    let (class, place) =
        resolve_member_callee_object(object_expr, *is_arrow, sema, env).ok_or_else(invalid)?;
    Ok((format!("{class}::{member}"), Some(place)))
}

fn resolve_member_callee_object(
    object_expr: &Expr,
    is_arrow: bool,
    sema: &Sema,
    env: ConstexprEnv<'_>,
) -> Option<(String, Place)> {
    match object_expr {
        Expr::Identifier(object) => {
            if let Some(found) = local_object_place(object, env) {
                return Some(found);
            }
            if is_arrow {
                return None;
            }
            let class = sema
                .global_vars
                .get(object)
                .or_else(|| sema.lookup_var(object))
                .and_then(|var| match var.ty.strip_const() {
                    Type::Struct(class) => Some(class.clone()),
                    _ => None,
                })?;
            let obj_id = alloc_static_object_slot(sema, env, object, &class)?;
            Some((class, Place::root(obj_id).with_const_access(true)))
        }
        Expr::Call {
            callee: constructor,
            args,
            ..
        } => {
            let Expr::Identifier(class) = &**constructor else {
                return None;
            };
            let decl = sema
                .constexpr_functions
                .get(&format!("{class}::{class}"))
                .and_then(|list| list.first())
                .cloned();
            let obj_id = match &decl {
                Some(decl) => super::calls::eval_constructor_slot(
                    decl,
                    args,
                    class,
                    Type::Struct(class.clone()),
                    env,
                ),
                None => super::statements::alloc_object_slot(
                    class,
                    Some(object_expr),
                    true,
                    Type::Struct(class.clone()),
                    false,
                    env,
                    &mut super::bindings::LocalFrame::default(),
                ),
            }?;
            Some((class.clone(), Place::root(obj_id)))
        }
        _ => {
            let (place, offset) = super::values::resolve_place(object_expr, env)?;
            let heap = env.heap?.borrow();
            let (id, is_const) = heap.resolve_slot(&place, offset)?;
            let ConstValue::Struct { class, .. } = &heap.get(id)?.value else {
                return None;
            };
            Some((class.clone(), Place::root(id).with_const_access(is_const)))
        }
    }
}

pub(in crate::sema) fn select_overload<'a>(
    candidates: &[&'a crate::ast::decl::FunctionDecl],
    arg_types: &[Type],
    args: &[Expr],
    sema: &Sema,
) -> Option<&'a crate::ast::decl::FunctionDecl> {
    let mut chosen = None;
    for &func in candidates {
        if !func.qualifiers.is_constexpr {
            continue;
        }
        let mut types = arg_types.to_vec();
        for param in func.params.iter().skip(types.len()) {
            let Some(default) = &param.default_val else {
                break;
            };
            types.push(constant_type(default, Some(sema)).unwrap_or(Type::Int));
        }
        if types.len() != func.params.len() {
            continue;
        }
        let params: Vec<_> = func.params.iter().map(|param| param.ty.clone()).collect();
        let Ok(score) = sema.score_arguments(&params, &types, Some(args)) else {
            continue;
        };
        if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
            chosen = Some((score, func));
        }
    }
    chosen.map(|(_, func)| func)
}
