//! Constant evaluation of calls to constexpr functions.

use super::bindings::{FlatFields, LocalFrame, with_frame};
use super::eval::{
    ConstexprEnv, INVALID, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::floating_point::eval_float;
use super::heap::{ConstHeap, ConstValue, ObjectId, Place, ScopeStack};
use super::overloads::{resolve_callee, select_overload};
use super::statements::{alloc_field_slot, alloc_object_slot, alloc_ref_slot, eval_stmts};
use super::types::local_expression_type;
use super::values::{ConstPointer, resolve_place};
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;
use std::cell::RefCell;

/// Control flow out of a statement list. `Unsupported` keeps the whole call
/// unevaluated instead of guessing a value for a construct we cannot model.
pub(in crate::sema) enum Flow {
    Value(i128),
    Float(f64),
    Pointer(ConstPointer),
    Object(super::heap::ObjectId),
    Break,
    Continue,
    Fallthrough,
    ReturnVoid,
    Unsupported,
}

struct CallFrame<'a> {
    func: &'a crate::ast::decl::FunctionDecl,
    locals: LocalFrame,
    env: ConstexprEnv<'a>,
}

/// Names an unqualified or `this->` member call on the current object.
fn this_member_call(callee: &Expr) -> Option<&str> {
    match callee {
        Expr::Identifier(name) => Some(name),
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
            Some(member)
        }
        _ => None,
    }
}

fn push_unique_candidates<'a>(
    out: &mut Vec<&'a crate::ast::decl::FunctionDecl>,
    list: &'a [crate::ast::decl::FunctionDecl],
) {
    for func in list {
        if !out.iter().any(|existing| std::ptr::eq(*existing, func)) {
            out.push(func);
        }
    }
}

fn collect_constexpr_candidates<'a>(
    sema: &'a Sema,
    name: &str,
    visited: &mut Vec<String>,
    out: &mut Vec<&'a crate::ast::decl::FunctionDecl>,
) {
    if visited.iter().any(|seen| seen == name) {
        return;
    }
    visited.push(name.to_string());
    if let Some(list) = sema.constexpr_functions.get(name) {
        push_unique_candidates(out, list);
        return;
    }
    if let Some(canonical) = Sema::canonical_callee_name(sema, name)
        && let Some(list) = sema.constexpr_functions.get(&canonical)
    {
        push_unique_candidates(out, list);
        return;
    }
    // Semantic analysis may rewrite a callee to its mangled name; the
    // constexpr registry keeps the source spelling.
    if let Some(sigs) = sema.functions.get(name) {
        for sig in sigs {
            if sig.name == name {
                continue;
            }
            if let Some((class, _)) = sig.mangled_name.rsplit_once("::")
                && let Some(list) = sema
                    .constexpr_functions
                    .get(&format!("{}::{}", class, sig.name))
            {
                push_unique_candidates(out, list);
                continue;
            }
            collect_constexpr_candidates(sema, &sig.name, visited, out);
        }
        if !out.is_empty() {
            return;
        }
    }
    let Some((class, member)) = name.rsplit_once("::") else {
        return;
    };
    let Some(bases) = sema
        .struct_layouts
        .get(class)
        .map(|layout| layout.base_classes.clone())
    else {
        return;
    };
    for base in bases {
        collect_constexpr_candidates(sema, &format!("{base}::{member}"), visited, out);
        if !out.is_empty() {
            return;
        }
    }
}

/// Finds a constexpr function, following base classes for inherited members.
pub(in crate::sema) fn constexpr_candidates<'a>(
    sema: &'a Sema,
    name: &str,
) -> Vec<&'a crate::ast::decl::FunctionDecl> {
    let mut visited = Vec::new();
    let mut out = Vec::new();
    collect_constexpr_candidates(sema, name, &mut visited, &mut out);
    out
}

/// Binds call arguments to parameters directly in `env.heap`.
fn bind_call_params(
    func: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
    nested: ConstexprEnv<'_>,
    locals: &mut LocalFrame,
) -> Result<(), CompileError> {
    let Some(heap_cell) = env.heap else {
        return Err(CompileError::new(INVALID, 0, 0));
    };
    for (param, arg) in func.params.iter().zip(args) {
        let pos = arg.pos();
        let invalid = || CompileError::new(INVALID, pos.line, pos.col);
        if param.ty.is_reference() {
            if let Expr::Identifier(arg_name) = arg {
                let in_frame = env
                    .frame
                    .is_some_and(|f| f.borrow().scopes.lookup(arg_name).is_some());
                if !in_frame {
                    let global_ptr = env.lookup_in_namespace(arg_name, |key| {
                        let sema = env.sema?;
                        let is_pointer = sema.static_pointer_values.contains_key(key)
                            || matches!(
                                sema.global_vars.get(key).map(|v| v.ty.strip_const()),
                                Some(Type::Pointer(_) | Type::MemberPointer { .. })
                            );
                        if !is_pointer
                            && (sema.static_const_values.contains_key(key)
                                || sema.static_float_values.contains_key(key)
                                || sema.static_object_values.contains_key(key)
                                || sema.global_vars.contains_key(key))
                        {
                            Some(ConstPointer::Object(key.to_string(), 0))
                        } else {
                            None
                        }
                    });
                    if let Some(ptr) = global_ptr {
                        let id = heap_cell
                            .borrow_mut()
                            .alloc(param.ty.clone(), false, ConstValue::Pointer(ptr))
                            .ok_or_else(invalid)?;
                        locals.scopes.bind(param.name.clone(), id);
                        continue;
                    }
                }
            }
            let mut caller_frame = env
                .frame
                .map(|cell| cell.borrow().clone())
                .unwrap_or_default();
            let id = alloc_ref_slot(&param.ty, false, arg, env, &mut caller_frame)
                .ok_or_else(invalid)?;
            locals.scopes.bind(param.name.clone(), id);
            continue;
        }
        if param.ty.is_pointer() {
            let mut ptr = ConstPointer::from_expr(arg, &env).ok_or_else(invalid)?;
            if let ConstPointer::Slot(place, off) = ptr {
                let pointee_const = param.ty.deref_type().is_some_and(|ty| ty.is_const());
                let const_access = place.const_access || pointee_const;
                ptr = ConstPointer::Slot(place.with_const_access(const_access), off);
            }
            let id = heap_cell
                .borrow_mut()
                .alloc(param.ty.clone(), false, ConstValue::Pointer(ptr))
                .ok_or_else(invalid)?;
            locals.scopes.bind(param.name.clone(), id);
            continue;
        }
        if let Type::Struct(class) = param.ty.strip_const() {
            let id = if let Some((place, offset)) = resolve_place(arg, env) {
                let src_id = heap_cell
                    .borrow()
                    .resolve_slot(&place, offset)
                    .map(|(id, _)| id);
                if let Some(src_id) = src_id {
                    heap_cell
                        .borrow_mut()
                        .clone_object(src_id, super::values::MAX_CONSTEXPR_STEPS as usize)
                        .ok_or_else(invalid)?
                } else {
                    let mut caller_frame = env
                        .frame
                        .map(|cell| cell.borrow().clone())
                        .unwrap_or_default();
                    alloc_object_slot(
                        class,
                        Some(arg),
                        true,
                        param.ty.clone(),
                        false,
                        env,
                        &mut caller_frame,
                    )
                    .ok_or_else(invalid)?
                }
            } else {
                let mut caller_frame = env
                    .frame
                    .map(|cell| cell.borrow().clone())
                    .unwrap_or_default();
                alloc_object_slot(
                    class,
                    Some(arg),
                    true,
                    param.ty.clone(),
                    false,
                    env,
                    &mut caller_frame,
                )
                .ok_or_else(invalid)?
            };
            locals.scopes.bind(param.name.clone(), id);
            continue;
        }
        if param.ty.strip_reference().is_floating() {
            let value = eval_float(arg, env)?;
            let id = heap_cell
                .borrow_mut()
                .alloc(param.ty.clone(), false, ConstValue::Float(value))
                .ok_or_else(invalid)?;
            locals.scopes.bind(param.name.clone(), id);
            continue;
        }
        let value = eval_integral_constexpr_with_env(arg, nested)?;
        let value = if param.ty.is_integer() {
            convert_integral_constant(
                value,
                &param.ty,
                env.struct_sizes.unwrap_or(&HashMap::default()),
            )
        } else {
            value
        };
        let id = heap_cell
            .borrow_mut()
            .alloc(param.ty.clone(), false, ConstValue::Int(value))
            .ok_or_else(invalid)?;
        locals.scopes.bind(param.name.clone(), id);
    }
    Ok(())
}

fn func_namespace<'a>(sema: &'a Sema, name: &str) -> Option<&'a str> {
    let (key, _) = sema.constexpr_functions.get_key_value(name)?;
    let (owner, _) = key.rsplit_once("::")?;
    if sema.struct_layouts.contains_key(owner) {
        owner.rsplit_once("::").map(|(scope, _)| scope)
    } else {
        Some(owner)
    }
}

fn resolve_this_call(callee: &Expr, sema: &Sema, env: ConstexprEnv<'_>) -> Option<(String, Place)> {
    let member = this_member_call(callee)?;
    let class = env.current_class?;
    let name = format!("{class}::{member}");
    if constexpr_candidates(sema, &name).is_empty() {
        return None;
    }
    let this_place = env.frame?.borrow().this.clone()?;
    Some((name, this_place))
}

/// Resolves a callee and binds its parameters.
fn prepare_call<'a>(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'a>,
    accepts_return: fn(&Type) -> bool,
) -> Result<CallFrame<'a>, CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    if env.call_depth >= super::values::MAX_CONSTEXPR_CALL_DEPTH {
        return Err(invalid());
    }
    let Some(sema) = env.sema else {
        return Err(invalid());
    };
    let this_target = resolve_this_call(callee, sema, env);
    let this_call = this_target.is_some();
    let (name, receiver) = match this_target {
        Some((name, place)) => (name, Some(place)),
        None => resolve_callee(callee, sema, env)?,
    };
    let name = env
        .lookup_in_namespace(&name, |key| {
            sema.constexpr_functions
                .get_key_value(key)
                .map(|(key, _)| key.clone())
        })
        .unwrap_or(name);
    let plain = crate::name::QualifiedName::new(&name).plain().to_string();
    let candidates = {
        let found = constexpr_candidates(sema, &name);
        if found.is_empty() {
            constexpr_candidates(sema, &plain)
        } else {
            found
        }
    };
    if candidates.is_empty() {
        return Err(invalid());
    }
    let mut nested = env;
    nested.call_depth += 1;
    nested.namespace = func_namespace(sema, &name);
    let arg_types: Vec<_> = args
        .iter()
        .map(|arg| local_expression_type(arg, env).unwrap_or(Type::Int))
        .collect();
    let Some(func) = select_overload(&candidates, &arg_types, args, sema) else {
        return Err(invalid());
    };
    if !accepts_return(func.return_type.strip_reference()) {
        return Err(invalid());
    }
    let mut full_args = args.to_vec();
    for param in func.params.iter().skip(args.len()) {
        let Some(default) = &param.default_val else {
            return Err(invalid());
        };
        full_args.push(default.clone());
    }
    let mut locals = LocalFrame {
        scopes: ScopeStack::default(),
        this: receiver,
        return_float: func.return_type.strip_reference().is_floating(),
    };
    locals.scopes.push_scope();
    bind_call_params(func, &full_args, env, nested, &mut locals)?;
    nested.current_class = if this_call {
        env.current_class
    } else {
        sema.constexpr_functions
            .get_key_value(&name)
            .and_then(|(key, _)| key.rsplit_once("::"))
            .map(|(class, _)| class)
    };
    Ok(CallFrame {
        func,
        locals,
        env: nested,
    })
}

fn eval_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
    accepts_return: fn(&Type) -> bool,
) -> Result<Flow, CompileError> {
    let owned_heap;
    let run_env = if env.heap.is_some() {
        env
    } else {
        owned_heap = RefCell::new(ConstHeap::default());
        ConstexprEnv {
            heap: Some(&owned_heap),
            ..env
        }
    };
    let mut frame = prepare_call(callee, args, run_env, accepts_return)?;
    let body = frame.func.body.as_ref().ok_or_else(|| call_error(callee))?;
    let flow = eval_stmts(std::slice::from_ref(body), frame.env, &mut frame.locals);
    let flow = match flow {
        Flow::Value(value) => Flow::Value(convert_integral_constant(
            value,
            &frame.func.return_type,
            frame.env.struct_sizes.unwrap_or(&HashMap::default()),
        )),
        Flow::Float(value) if frame.func.return_type.strip_const() == &Type::Float => {
            Flow::Float(f64::from(value as f32))
        }
        Flow::Fallthrough | Flow::ReturnVoid if frame.func.return_type == Type::Void => {
            Flow::ReturnVoid
        }
        Flow::Float(_) | Flow::Pointer(_) | Flow::Object(_) => flow,
        _ => return Err(call_error(callee)),
    };
    Ok(flow)
}

fn call_error(callee: &Expr) -> CompileError {
    CompileError::new(INVALID, callee.pos().line, callee.pos().col)
}

pub(in crate::sema) fn eval_constexpr_float_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    match eval_call(callee, args, env, |ty| ty.is_floating() || ty.is_integer())? {
        Flow::Float(value) => Ok(value),
        Flow::Value(value) => Ok(value as f64),
        _ => Err(call_error(callee)),
    }
}

pub(in crate::sema) fn eval_constexpr_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    match eval_call(callee, args, env, |ty| {
        !ty.is_floating() && !ConstPointer::supports_type(ty)
    })? {
        Flow::Value(value) => Ok(value),
        _ => Err(call_error(callee)),
    }
}

pub(in crate::sema) fn eval_constexpr_pointer_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<ConstPointer, CompileError> {
    match eval_call(callee, args, env, ConstPointer::supports_type)? {
        Flow::Pointer(pointer) => Ok(pointer),
        _ => Err(call_error(callee)),
    }
}

pub(in crate::sema) fn eval_constexpr_object_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Option<super::heap::ObjectId> {
    match eval_call(callee, args, env, |ty| {
        matches!(ty.strip_const().strip_reference(), Type::Struct(_))
    })
    .ok()?
    {
        Flow::Object(id) => Some(id),
        _ => None,
    }
}

pub(in crate::sema) fn eval_constexpr_call_effect(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    eval_call(callee, args, env, |_| true).map(|_| ())
}

/// Wraps `arg` in a user-defined conversion call when its struct type
/// converts to `target` and the types differ, mirroring
/// `wrap_conversion_call` but without `&mut Sema` (evaluation only borrows
/// it). The conversion operator must already be registered for evaluation;
/// sema instantiation registers it on the runtime path.
pub(in crate::sema) fn wrap_user_conversion(
    arg: &Expr,
    target_ty: &Type,
    env: ConstexprEnv<'_>,
) -> Option<Expr> {
    let sema = env.sema?;
    let src_ty = local_expression_type(arg, env)?;
    let target = target_ty.strip_reference().strip_const();
    let Type::Struct(sname) = src_ty.strip_reference().strip_const() else {
        return None;
    };
    if matches!(target, Type::Struct(t) if t == sname) {
        return None;
    }
    let sig = sema.find_conversion_to(sname, target, src_ty.strip_reference().is_const())?;
    let pos = arg.pos();
    Some(Expr::Call {
        callee: Box::new(Expr::MemberAccess {
            object: Box::new(arg.clone()),
            member: sig.name.clone(),
            is_arrow: false,
            pos,
        }),
        args: vec![],
        pos,
        dependent: false,
    })
}

/// Evaluates a constexpr constructor call into a newly allocated `ObjectId`
/// in `env.heap`.
pub(in crate::sema) fn eval_constructor_slot(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    class: &str,
    obj_ty: Type,
    env: ConstexprEnv<'_>,
) -> Option<ObjectId> {
    if env.call_depth >= super::values::MAX_CONSTEXPR_CALL_DEPTH {
        return None;
    }
    let heap_cell = env.heap?;
    let nested = ConstexprEnv {
        call_depth: env.call_depth + 1,
        current_class: Some(class),
        ..env
    };
    let mut ctor_frame = LocalFrame::default();
    ctor_frame.scopes.push_scope();
    let mut caller_frame = env
        .frame
        .map(|cell| cell.borrow().clone())
        .unwrap_or_default();
    // Mem-init/brace args reach evaluation without the conversion wrap
    // ordinary call analysis applies, so a user-defined conversion the
    // parameter needs (e.g. `B(L())` with `L::operator int`) must be
    // wrapped here. Already-wrapped args type as the parameter and skip.
    let mut wrapped_args: Vec<Expr> = Vec::with_capacity(args.len());
    for (param, arg) in decl.params.iter().zip(args) {
        wrapped_args.push(wrap_user_conversion(arg, &param.ty, env).unwrap_or_else(|| arg.clone()));
    }
    for (param, arg) in decl.params.iter().zip(wrapped_args.iter()) {
        let pid = alloc_field_slot(
            &param.ty,
            false,
            Some(arg),
            None,
            true,
            env,
            &mut caller_frame,
        )?;
        ctor_frame.scopes.bind(param.name.clone(), pid);
    }
    let layout = env
        .sema
        .and_then(|sema| sema.struct_layouts.get(class).cloned());
    let mut fields = HashMap::default();
    if let Some(layout) = &layout {
        // Initialize base subobjects when ctor_initializers names a base class.
        for base in &layout.base_classes {
            let Some((_, base_args, _)) = decl.ctor_initializers.iter().find(|(k, _, _)| k == base)
            else {
                continue;
            };
            let Some(base_ctor) = env.sema.and_then(|sema| {
                sema.constexpr_functions
                    .get(&format!("{base}::{base}"))
                    .and_then(|list| list.first())
                    .cloned()
            }) else {
                continue;
            };
            // Base args are wrapped by the recursive call's parameter
            // binding, like ordinary constructor arguments.
            if let Some(base_id) = with_frame(nested, &mut ctor_frame, |local_env| {
                eval_constructor_slot(
                    &base_ctor,
                    base_args,
                    base,
                    Type::Struct(base.clone()),
                    local_env,
                )
            }) {
                let base_fields = match heap_cell.borrow().get(base_id).map(|s| &s.value) {
                    Some(ConstValue::Struct { fields: bf, .. }) => bf.clone(),
                    _ => HashMap::default(),
                };
                for (fname, fid) in base_fields {
                    fields.entry(fname).or_insert(fid);
                }
            }
        }
        // Populate each field from ctor_initializers, then NSDMI, then uninit.
        for field in &layout.fields {
            if fields.contains_key(&field.name) {
                continue;
            }
            let init_list = decl
                .ctor_initializers
                .iter()
                .find(|(k, _, _)| *k == field.name)
                .map(|(_, inits, _)| inits.as_slice());
            let fid = match (init_list, field.ty.strip_const()) {
                (Some(inits), Type::Array(..)) => super::statements::alloc_array_slot(
                    field.ty.clone(),
                    field.is_mutable,
                    inits,
                    true,
                    nested,
                    &mut ctor_frame,
                )?,
                (Some(inits), Type::Struct(subclass)) => alloc_object_slot(
                    subclass,
                    inits.first(),
                    true,
                    field.ty.clone(),
                    field.is_mutable,
                    nested,
                    &mut ctor_frame,
                )?,
                (Some(inits), _) => alloc_field_slot(
                    &field.ty,
                    field.is_mutable,
                    inits.first(),
                    field.default_init.as_ref(),
                    false,
                    nested,
                    &mut ctor_frame,
                )?,
                (None, _) => alloc_field_slot(
                    &field.ty,
                    field.is_mutable,
                    None,
                    field.default_init.as_ref(),
                    false,
                    nested,
                    &mut ctor_frame,
                )?,
            };
            fields.insert(field.name.clone(), fid);
        }
    } else {
        for (field, initializers, _) in &decl.ctor_initializers {
            let Some(init) = initializers.first() else {
                continue;
            };
            let val = with_frame(nested, &mut ctor_frame, |local_env| {
                eval_integral_constexpr_with_env(init, local_env)
            })
            .ok()?;
            let fid = heap_cell
                .borrow_mut()
                .alloc(Type::Int, false, ConstValue::Int(val))?;
            fields.insert(field.clone(), fid);
        }
    }
    let obj_id = heap_cell.borrow_mut().alloc(
        obj_ty,
        false,
        ConstValue::Struct {
            class: class.to_string(),
            fields,
        },
    )?;
    if let Some(body) = &decl.body {
        ctor_frame.this = Some(Place::root(obj_id));
        match eval_stmts(std::slice::from_ref(body), nested, &mut ctor_frame) {
            Flow::ReturnVoid | Flow::Fallthrough => {}
            _ => return None,
        }
    }
    Some(obj_id)
}

/// Evaluates a constexpr constructor call into flattened integer and floating
/// field values for `globals.rs` and `field_scope.rs`.
pub(in crate::sema) fn eval_constructor_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Option<FlatFields> {
    let class = decl
        .name
        .rsplit_once("::")
        .map_or(decl.name.as_str(), |(c, _)| c);
    let owned_heap;
    let run_env = if env.heap.is_some() {
        env
    } else {
        owned_heap = RefCell::new(ConstHeap::default());
        ConstexprEnv {
            heap: Some(&owned_heap),
            ..env
        }
    };
    let obj_id =
        eval_constructor_slot(decl, args, class, Type::Struct(class.to_string()), run_env)?;
    let (ints, floats) = run_env.heap?.borrow().flatten_object(obj_id);
    Some(FlatFields { ints, floats })
}

impl Sema {
    /// Field values for a brace init of a class with constructors:
    /// select one (possibly through a user conversion, e.g. `B{L()}`
    /// with `B(int)`); evaluate its fields instead of zipping fields
    /// against the raw elements.
    pub(in crate::sema) fn brace_init_ctor_values(
        &self,
        class: &str,
        elements: &[Expr],
        ctor_env: super::eval::ConstexprEnv<'_>,
    ) -> Option<HashMap<String, i128>> {
        let candidates: Vec<crate::ast::decl::FunctionDecl> = self
            .constexpr_functions
            .get(&format!("{class}::{class}"))
            .map(|list| {
                list.iter()
                    .filter(|d| d.qualifiers.is_constexpr)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut ctor_values = None;
        if !candidates.is_empty() {
            let refs: Vec<_> = candidates.iter().collect();
            let arg_types = elements
                .iter()
                .map(|e| super::types::local_expression_type(e, ctor_env))
                .collect::<Option<Vec<_>>>();
            let picked = arg_types
                .as_ref()
                .and_then(|tys| super::overloads::select_overload(&refs, tys, elements, self));
            let decl = match picked {
                Some(decl) => Some((decl.clone(), elements.to_vec())),
                None => refs.iter().find_map(|cand| {
                    let wrapped: Vec<Expr> = elements
                        .iter()
                        .zip(cand.params.iter())
                        .map(|(e, p)| {
                            super::calls::wrap_user_conversion(e, &p.ty, ctor_env)
                                .unwrap_or_else(|| e.clone())
                        })
                        .collect();
                    let tys = wrapped
                        .iter()
                        .map(|e| super::types::local_expression_type(e, ctor_env))
                        .collect::<Option<Vec<_>>>()?;
                    super::overloads::select_overload(&refs, &tys, &wrapped, self)
                        .filter(|d| std::ptr::eq(*d, *cand))
                        .map(|d| (d.clone(), wrapped))
                }),
            };
            if let Some((decl, args)) = decl
                && let Some(fields) = super::calls::eval_constructor_fields(&decl, &args, ctor_env)
            {
                let mut ints = fields.ints;
                self.expand_nested_constructor_fields(class, &decl, &mut ints, ctor_env);
                ctor_values = Some(ints);
            }
        }
        ctor_values
    }

    /// Analyzes and evaluates a call-containing global initializer on a
    /// clone, adopting the clone only when evaluation succeeds so template
    /// instantiations from successful probes are preserved while failed
    /// probes stay isolated.
    pub(in crate::sema) fn probe_constexpr_init_call(
        &mut self,
        init: &Expr,
        env: super::eval::ConstexprEnv<'_>,
        steps: &std::cell::Cell<u64>,
    ) -> Result<Option<i128>, CompileError> {
        let saved_open = self.open_namespaces.clone();
        let saved_line = self.current_line;
        let saved_col = self.current_col;
        let mut probe = self.clone();
        if let Some(ns) = env.namespace {
            probe.open_namespace_prefixes(ns);
        }
        let mut analyzed_init = init.clone();
        let Some(_) =
            super::globals::opt_unless_static_assert(probe.analyze_expr(&mut analyzed_init))?
        else {
            return Ok(None);
        };
        steps.set(0);
        let probe_env = super::eval::ConstexprEnv {
            struct_sizes: Some(&probe.struct_sizes),
            constants: Some(&probe.static_const_values),
            pointers: Some(&probe.static_pointer_values),
            floats: Some(&probe.static_float_values),
            namespace: env.namespace,
            steps: Some(steps),
            sema: Some(&probe),
            ..Default::default()
        };
        let integral = super::globals::opt_unless_static_assert(
            super::eval::eval_integral_constexpr_with_env(&analyzed_init, probe_env),
        )?;
        if integral.is_some() {
            probe.open_namespaces = saved_open;
            probe.current_line = saved_line;
            probe.current_col = saved_col;
            *self = probe;
        }
        Ok(integral)
    }
}
