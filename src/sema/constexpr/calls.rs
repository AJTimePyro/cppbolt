//! Constant evaluation of calls to constexpr functions.

use super::bindings::{Bindings, eval_with_locals};
use super::eval::{
    ConstexprEnv, INVALID, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::floating_point::eval_float;
use super::overloads::{resolve_callee, select_overload};
use super::statements::eval_stmts;
use super::types::local_expression_type;
use super::values::ConstPointer;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;

/// Control flow out of a statement list. `Unsupported` keeps the whole call
/// unevaluated instead of guessing a value for a construct we cannot model.
pub(in crate::sema) enum Flow {
    Value(i128),
    Float(f64),
    Pointer(ConstPointer),
    Break,
    Continue,
    Fallthrough,
    ReturnVoid,
    Unsupported,
}

struct CallFrame<'a> {
    func: &'a crate::ast::decl::FunctionDecl,
    locals: Bindings,
    env: ConstexprEnv<'a>,
    object_fields: Vec<String>,
    ref_params: Vec<(String, String)>,
    this_call: bool,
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

fn copy_object_bindings(caller: &Bindings, src: &str, dst: &str, locals: &mut Bindings) {
    let prefix = format!("{src}.");
    for (key, value) in &caller.ints {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            locals.ints.insert(format!("{dst}.{suffix}"), *value);
        }
    }
    for (key, value) in &caller.floats {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            locals.floats.insert(format!("{dst}.{suffix}"), *value);
        }
    }
    for (key, value) in &caller.objects {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            locals
                .objects
                .insert(format!("{dst}.{suffix}"), value.clone());
        }
    }
    for (key, value) in &caller.pointers {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            locals
                .pointers
                .insert(format!("{dst}.{suffix}"), value.clone());
        }
    }
    for (key, value) in &caller.refs {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            locals.refs.insert(format!("{dst}.{suffix}"), value.clone());
        }
    }
    for (key, value) in &caller.int_aliases {
        if let Some(suffix) = key.strip_prefix(&prefix) {
            if let Some(inner) = value.strip_prefix(&prefix) {
                locals
                    .int_aliases
                    .insert(format!("{dst}.{suffix}"), format!("{dst}.{inner}"));
            } else {
                // Isolate external reference targets under a non-identifier key
                // so a callee local with the same name cannot clobber caller state.
                let ext_key = format!("&ext:{value}");
                if let Some(caller_val) = caller.ints.get(value) {
                    locals.ints.entry(ext_key.clone()).or_insert(*caller_val);
                }
                locals
                    .int_aliases
                    .insert(format!("{dst}.{suffix}"), ext_key);
            }
        }
    }
}

fn struct_has_mutable_or_ref(
    class: &str,
    sema: &Sema,
    visited: &mut crate::collections::HashSet<String>,
) -> bool {
    if !visited.insert(class.to_string()) {
        return false;
    }
    let Some(layout) = sema.struct_layouts.get(class) else {
        return false;
    };
    layout.fields.iter().any(|field| {
        if field.is_mutable || field.ty.is_reference() {
            return true;
        }
        let mut inner = field.ty.strip_const();
        while let crate::ast::types::Type::Array(elem, _) = inner {
            inner = elem.strip_const();
        }
        if let crate::ast::types::Type::Struct(nested) = inner {
            struct_has_mutable_or_ref(nested, sema, visited)
        } else {
            false
        }
    })
}

fn bind_struct_param(
    param: &crate::ast::decl::Param,
    arg: &Expr,
    env: ConstexprEnv<'_>,
    locals: &mut Bindings,
) -> bool {
    let crate::ast::types::Type::Struct(class) = param.ty.strip_reference().strip_const() else {
        return false;
    };
    let Expr::Identifier(name) = arg else {
        // A braced/constructor argument binds its fields directly.
        return super::statements::bind_object_fields(
            &param.name,
            class,
            Some(arg),
            true,
            env,
            locals,
        );
    };
    let Some(caller) = env.locals else {
        return false;
    };
    let caller = caller.borrow();
    if !caller.objects.contains_key(name) {
        return false;
    }
    copy_object_bindings(&caller, name, &param.name, locals);
    locals.objects.insert(param.name.clone(), class.clone());
    true
}

/// Binds call arguments to parameters. A class parameter copies the argument's
/// fields; a reference parameter is also returned for write-back.
fn bind_call_params(
    func: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
    nested: ConstexprEnv<'_>,
    locals: &mut Bindings,
) -> Result<Vec<(String, String)>, CompileError> {
    let mut ref_params = Vec::new();
    for (param, arg) in func.params.iter().zip(args) {
        locals.types.insert(param.name.clone(), param.ty.clone());
        if let crate::ast::types::Type::Struct(class) = param.ty.strip_reference().strip_const()
            && param.ty.is_reference()
            && let Expr::Identifier(name) = arg
            && env.local_object(name).is_some()
            && let Some(caller) = env.locals
        {
            // Share `&{name}` with struct pointer params so `S*` and `S&`
            // aliasing the same caller object observe each other's writes.
            let storage = format!("&{name}");
            if !locals.objects.contains_key(&storage) {
                copy_object_bindings(&caller.borrow(), name, &storage, locals);
                locals.objects.insert(storage.clone(), class.clone());
            }
            locals
                .refs
                .insert(param.name.clone(), ConstPointer::Object(storage.clone(), 0));
            let pointee_const = param.ty.strip_reference().is_const();
            let has_writable_member = pointee_const
                && env.sema.is_some_and(|sema| {
                    let mut visited = crate::collections::HashSet::default();
                    struct_has_mutable_or_ref(class, sema, &mut visited)
                });
            if (!pointee_const || has_writable_member)
                && !ref_params.iter().any(|(s, _)| s == &storage)
            {
                ref_params.push((storage, name.clone()));
            }
            continue;
        }
        if bind_struct_param(param, arg, env, locals) {
            continue;
        }
        if param.ty.strip_reference().is_floating() {
            let value = eval_float(arg, env)?;
            locals.floats.insert(param.name.clone(), value);
            continue;
        }
        if param.ty.is_reference()
            && let Some(ptr) = ConstPointer::from_expr(
                &Expr::Unary {
                    op: crate::ast::UnaryOp::AddrOf,
                    expr: Box::new(arg.clone()),
                    pos: arg.pos(),
                },
                &env,
            )
        {
            if let Some(key) = super::values::pointer_target_key(&ptr, env)
                && let Some(value) = env.local_int(&key)
            {
                let storage = format!("&{key}");
                locals.ints.entry(storage.clone()).or_insert(value);
                locals.int_aliases.insert(param.name.clone(), storage);
                if !param.ty.strip_reference().is_const() {
                    ref_params.push((param.name.clone(), key));
                }
            } else if let Ok(value) = eval_integral_constexpr_with_env(arg, nested) {
                locals.ints.insert(param.name.clone(), value);
            }
            locals.refs.insert(param.name.clone(), ptr);
            continue;
        } else if param.ty.is_pointer()
            && let Some(ptr) = ConstPointer::from_expr(arg, &env)
        {
            // A pointer to a caller object copies its fields in under a
            // non-identifier storage key so a callee local sharing the
            // caller's name cannot shadow or corrupt *param.
            if let ConstPointer::Object(target, 0) = &ptr
                && let Some(crate::ast::types::Type::Struct(class)) =
                    param.ty.deref_type().map(|ty| ty.strip_const())
                && env.local_object(target).is_some()
                && let Some(caller) = env.locals
            {
                let storage = format!("&{target}");
                if !locals.objects.contains_key(&storage) {
                    copy_object_bindings(&caller.borrow(), target, &storage, locals);
                    locals.objects.insert(storage.clone(), class.to_string());
                }
                locals
                    .pointers
                    .insert(param.name.clone(), ConstPointer::Object(storage.clone(), 0));
                let pointee_const = param.ty.deref_type().is_some_and(|ty| ty.is_const());
                let has_writable_member = pointee_const
                    && env.sema.is_some_and(|sema| {
                        let mut visited = crate::collections::HashSet::default();
                        struct_has_mutable_or_ref(class, sema, &mut visited)
                    });
                if (!pointee_const || has_writable_member)
                    && !ref_params.iter().any(|(s, _)| s == &storage)
                {
                    ref_params.push((storage, target.clone()));
                }
            } else {
                locals.pointers.insert(param.name.clone(), ptr);
            }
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
        locals.ints.insert(param.name.clone(), value);
    }
    Ok(ref_params)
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

fn resolve_this_call(
    callee: &Expr,
    sema: &Sema,
    env: ConstexprEnv<'_>,
) -> Option<(String, Bindings)> {
    let member = this_member_call(callee)?;
    let class = env.current_class?;
    let name = format!("{class}::{member}");
    if constexpr_candidates(sema, &name).is_empty() {
        return None;
    }
    Some((name, env.local_fields("this.")))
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
    let (name, object_fields) = match this_target {
        Some((name, fields)) => (name, Some(fields)),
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
    let (mut locals, object_fields) = member_call_bindings(object_fields.unwrap_or_default());
    locals.return_float = func.return_type.strip_reference().is_floating();
    let ref_params = bind_call_params(func, &full_args, env, nested, &mut locals)?;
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
        object_fields,
        ref_params,
        this_call,
    })
}

fn member_call_bindings(fields: Bindings) -> (Bindings, Vec<String>) {
    let names = fields
        .ints
        .keys()
        .chain(fields.floats.keys())
        .cloned()
        .collect();
    let with_this = |key| format!("this.{key}");
    let locals = Bindings {
        ints: fields
            .ints
            .into_iter()
            .map(|(key, value)| (with_this(key), value))
            .collect(),
        floats: fields
            .floats
            .into_iter()
            .map(|(key, value)| (with_this(key), value))
            .collect(),
        ..Default::default()
    };
    (locals, names)
}

fn eval_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
    accepts_return: fn(&Type) -> bool,
) -> Result<Flow, CompileError> {
    let mut frame = prepare_call(callee, args, env, accepts_return)?;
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
        Flow::Float(_) | Flow::Pointer(_) => flow,
        _ => return Err(call_error(callee)),
    };
    write_call_effects(callee_local_object(callee, env).as_deref(), &frame, env)?;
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

pub(in crate::sema) fn eval_constexpr_call_effect(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    eval_call(callee, args, env, |_| true).map(|_| ())
}

fn write_call_effects(
    object: Option<&str>,
    frame: &CallFrame<'_>,
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    let locals = &frame.locals;
    let mut mutated = Bindings::default();
    for field in &frame.object_fields {
        let source = format!("this.{field}");
        let key = match (frame.this_call, &object) {
            (true, _) => format!("this.{field}"),
            (false, Some(object)) => format!("{}.{}", object, field),
            (false, None) => continue,
        };
        if let Some(value) = locals.ints.get(&source) {
            mutated.ints.insert(key.clone(), *value);
        }
        if let Some(value) = locals.floats.get(&source) {
            mutated.floats.insert(key, *value);
        }
    }
    for (param, target) in &frame.ref_params {
        if let Some(value) = locals.int_value(param) {
            mutated.ints.insert(target.clone(), value);
        }
        let prefix = format!("{param}.");
        for (field, value) in &locals.ints {
            if let Some(suffix) = field.strip_prefix(&prefix) {
                mutated
                    .ints
                    .insert(format!("{}.{}", target, suffix), *value);
            }
        }
        for (field, value) in &locals.floats {
            if let Some(suffix) = field.strip_prefix(&prefix) {
                mutated
                    .floats
                    .insert(format!("{}.{}", target, suffix), *value);
            }
        }
    }
    // Propagate mutations made through reference members that alias a caller
    // variable from their isolated `&ext:` slot, including by-value struct
    // parameters carrying reference members.
    for target_key in locals.int_aliases.values() {
        if let Some(external_target) = target_key.strip_prefix("&ext:")
            && let Some(value) = locals.ints.get(target_key)
        {
            mutated.ints.insert(external_target.to_string(), *value);
        }
    }
    if env.locals.is_some() {
        for (key, value) in mutated.ints {
            env.write_int(&key, value)?;
        }
        if let Some(caller) = env.locals {
            caller.borrow_mut().floats.extend(mutated.floats);
        }
    }
    Ok(())
}

/// Names the local object a member call mutates, if any. Only objects with a
/// recorded constexpr identity can be modified during constant evaluation.
fn callee_local_object(callee: &Expr, env: ConstexprEnv<'_>) -> Option<String> {
    if let Expr::MemberAccess { object, .. } = callee
        && let Expr::Identifier(name) = &**object
    {
        if env.local_object(name).is_some() {
            return Some(name.clone());
        }
        if let Some(super::values::ConstPointer::Object(target, 0)) =
            env.local_pointer(name).or_else(|| env.local_ref(name))
            && env.local_object(&target).is_some()
        {
            return Some(target);
        }
    }
    None
}

/// Evaluates a constexpr constructor call into field values for a constexpr
/// object initializer such as `constexpr P p(5);`.
pub(in crate::sema) fn eval_constructor_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Option<Bindings> {
    if env.call_depth >= super::values::MAX_CONSTEXPR_CALL_DEPTH {
        return None;
    }
    let nested = ConstexprEnv {
        call_depth: env.call_depth + 1,
        ..env
    };
    let mut bindings = Bindings::default();
    for (param, arg) in decl.params.iter().zip(args) {
        bindings.types.insert(param.name.clone(), param.ty.clone());
        if param.ty.is_floating() {
            bindings.floats.insert(
                param.name.clone(),
                super::floating_point::eval_float(arg, env).ok()?,
            );
        } else {
            bindings.ints.insert(
                param.name.clone(),
                eval_integral_constexpr_with_env(arg, env).ok()?,
            );
        }
    }
    for (field, initializers) in &decl.ctor_initializers {
        let Some(init) = initializers.first() else {
            continue;
        };
        let Ok(value) = eval_with_locals(init, nested, &mut bindings) else {
            continue;
        };
        bindings.ints.insert(format!("this.{field}"), value);
    }
    let class = decl
        .name
        .rsplit_once("::")
        .map_or(decl.name.as_str(), |(c, _)| c);
    if let Some(fields) = env
        .sema
        .and_then(|sema| sema.struct_layouts.get(class))
        .map(|layout| layout.fields.clone())
    {
        for field in fields {
            let key = format!("this.{}", field.name);
            if bindings.ints.contains_key(&key) || bindings.floats.contains_key(&key) {
                continue;
            }
            let Some(default_init) = &field.default_init else {
                continue;
            };
            if field.ty.is_floating() {
                if let Ok(value) =
                    super::floating_point::eval_float_local(default_init, nested, &mut bindings)
                {
                    bindings.floats.insert(key, value);
                }
            } else if let Ok(value) = eval_with_locals(default_init, nested, &mut bindings) {
                bindings.ints.insert(key, value);
            }
        }
    }
    if let Some(body) = &decl.body {
        match eval_stmts(std::slice::from_ref(body), nested, &mut bindings) {
            Flow::ReturnVoid | Flow::Fallthrough => {}
            _ => return None,
        }
    }
    let fields: Vec<_> = bindings
        .ints
        .iter()
        .filter_map(|(key, val)| Some((key.strip_prefix("this.")?.to_string(), *val)))
        .collect();
    bindings.ints.retain(|key, _| !key.starts_with("this."));
    bindings.ints.extend(fields);
    let float_fields: Vec<_> = bindings
        .floats
        .iter()
        .filter_map(|(key, val)| Some((key.strip_prefix("this.")?.to_string(), *val)))
        .collect();
    bindings.floats.retain(|key, _| !key.starts_with("this."));
    bindings.floats.extend(float_fields);
    Some(bindings)
}
