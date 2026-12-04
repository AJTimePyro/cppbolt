//! Constant evaluation of calls to constexpr functions.

use super::constexpr_bindings::{Bindings, eval_with_locals};
use super::constexpr_eval::{
    ConstexprEnv, constant_type, convert_integral_constant, eval_integral_constexpr_with_env,
};
use super::constexpr_overload::{resolve_callee, select_overload};
use super::constexpr_stmts::eval_stmts;
use super::constexpr_value::ConstPointer;
use crate::ast::expr::Expr;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(super) const INVALID: &str = "expression is not an integer constant expression";

/// Control flow out of a statement list. `Unsupported` keeps the whole call
/// unevaluated instead of guessing a value for a construct we cannot model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Value(i128),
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
    pos: crate::ast::expr::ExprPos,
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

/// Finds a constexpr function, following base classes for inherited members.
pub(super) fn constexpr_candidates<'a>(
    sema: &'a super::Sema,
    name: &str,
) -> Option<&'a [crate::ast::decl::FunctionDecl]> {
    if let Some(list) = sema.constexpr_functions.get(name) {
        return Some(list);
    }
    if let Some(canonical) = super::Sema::canonical_callee_name(sema, name)
        && let Some(list) = sema.constexpr_functions.get(&canonical)
    {
        return Some(list);
    }
    // Semantic analysis may rewrite a callee to its mangled name; the
    // constexpr registry keeps the source spelling.
    if let Some(sig) = sema.functions.get(name).and_then(|list| list.first())
        && sig.name != name
    {
        if let Some((class, _)) = sig.mangled_name.rsplit_once("::")
            && let Some(list) = sema
                .constexpr_functions
                .get(&format!("{}::{}", class, sig.name))
        {
            return Some(list);
        }
        return constexpr_candidates(sema, &sig.name);
    }
    let (class, member) = name.rsplit_once("::")?;
    let bases = sema.struct_layouts.get(class)?.base_classes.clone();
    for base in bases {
        if let Some(list) = constexpr_candidates(sema, &format!("{base}::{member}")) {
            return Some(list);
        }
    }
    None
}

fn call_arg_types(
    args: &[Expr],
    env: ConstexprEnv<'_>,
    sema: &super::Sema,
) -> Vec<crate::ast::types::Type> {
    args.iter()
        .map(|arg| {
            constant_type(arg, Some(sema)).unwrap_or_else(|| {
                if let Expr::Identifier(name) = arg {
                    if let Some(class) = env.local_object(name) {
                        return crate::ast::types::Type::Struct(class);
                    }
                    if let Some(sym) = sema.lookup_var(name) {
                        return sym.ty.strip_reference().clone();
                    }
                }
                crate::ast::types::Type::Int
            })
        })
        .collect()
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
    let (Expr::Identifier(name), Some(caller)) = (arg, env.locals) else {
        return false;
    };
    let caller = caller.borrow();
    let prefix = format!("{name}.");
    if !caller.objects.contains_key(name) {
        return false;
    }
    locals
        .ints
        .extend(caller.ints.iter().filter_map(|(key, value)| {
            Some((
                format!("{}.{}", param.name, key.strip_prefix(&prefix)?),
                *value,
            ))
        }));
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
        if bind_struct_param(param, arg, env, locals) {
            if param.ty.is_reference()
                && let Expr::Identifier(name) = arg
            {
                ref_params.push((param.name.clone(), name.clone()));
            }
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
            if let Some(key) = super::constexpr_value::pointer_target_key(&ptr, env)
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
            locals.pointers.insert(param.name.clone(), ptr);
            continue;
        }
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
        locals.ints.insert(param.name.clone(), value);
    }
    Ok(ref_params)
}

fn func_namespace<'a>(sema: &'a super::Sema, name: &str) -> Option<&'a str> {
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
    sema: &super::Sema,
    env: ConstexprEnv<'_>,
) -> Option<(String, Bindings)> {
    this_member_call(callee).and_then(|member| {
        let class = env.current_class?;
        constexpr_candidates(sema, &format!("{}::{}", class, member))?;
        Some((
            format!("{}::{}", class, member),
            Bindings {
                ints: env
                    .locals
                    .map(|frame| {
                        frame
                            .borrow()
                            .ints
                            .iter()
                            .filter_map(|(key, value)| {
                                Some((key.strip_prefix("this.")?.to_string(), *value))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                ..Default::default()
            },
        ))
    })
}

/// Resolves a callee and binds its parameters. `object_fields` names the
fn prepare_call<'a>(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'a>,
) -> Result<CallFrame<'a>, CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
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
    let Some(candidates) =
        constexpr_candidates(sema, &name).or_else(|| constexpr_candidates(sema, &plain))
    else {
        return Err(invalid());
    };
    let mut nested = env;
    nested.call_depth += 1;
    nested.namespace = func_namespace(sema, &name);
    let arg_types = call_arg_types(args, env, sema);
    let Some(func) = select_overload(candidates, &arg_types, args, sema) else {
        return Err(invalid());
    };
    let mut full_args = args.to_vec();
    for param in func.params.iter().skip(args.len()) {
        let Some(default) = &param.default_val else {
            return Err(invalid());
        };
        full_args.push(default.clone());
    }
    let fields = object_fields.unwrap_or_default();
    let object_fields = fields.ints.keys().cloned().collect();
    let mut locals = Bindings::default();
    locals.ints.extend(
        fields
            .ints
            .into_iter()
            .map(|(key, value)| (format!("this.{key}"), value)),
    );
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
        pos,
        this_call,
    })
}

/// Executes a prepared call. A `void` call falls through and returns `None`.
fn run_call(frame: &CallFrame<'_>) -> Result<(Option<i128>, Bindings), CompileError> {
    let invalid = || CompileError::new(INVALID, frame.pos.line, frame.pos.col);
    let Some(body) = &frame.func.body else {
        return Err(invalid());
    };
    let mut locals = frame.locals.clone();
    let value = match eval_stmts(std::slice::from_ref(body), frame.env, &mut locals) {
        Flow::Value(value) => Some(convert_integral_constant(
            value,
            &frame.func.return_type,
            frame.env.struct_sizes.unwrap_or(&HashMap::new()),
        )),
        Flow::Fallthrough | Flow::ReturnVoid
            if frame.func.return_type == crate::ast::types::Type::Void =>
        {
            None
        }
        _ => return Err(invalid()),
    };
    Ok((value, locals))
}

pub(super) fn eval_constexpr_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    eval_constexpr_call_effect(callee, args, env)?
        .ok_or_else(|| CompileError::new(INVALID, callee.pos().line, callee.pos().col))
}

pub(super) fn eval_constexpr_pointer_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<ConstPointer, CompileError> {
    let frame = prepare_call(callee, args, env)?;
    let invalid = || CompileError::new(INVALID, frame.pos.line, frame.pos.col);
    let body = frame.func.body.as_ref().ok_or_else(invalid)?;
    let mut locals = frame.locals.clone();
    match eval_stmts(std::slice::from_ref(body), frame.env, &mut locals) {
        Flow::Pointer(ptr) => {
            write_call_effects(
                callee_local_object(callee, env).as_deref(),
                &frame,
                &locals,
                env,
            )?;
            Ok(ptr)
        }
        _ => Err(invalid()),
    }
}

pub(super) fn eval_constexpr_call_effect(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    if env.call_depth >= super::constexpr_value::MAX_CONSTEXPR_CALL_DEPTH {
        return Err(CompileError::new(
            INVALID,
            callee.pos().line,
            callee.pos().col,
        ));
    }
    let object = callee_local_object(callee, env);
    let frame = prepare_call(callee, args, env)?;
    let (value, locals) = run_call(&frame)?;
    write_call_effects(object.as_deref(), &frame, &locals, env)?;
    Ok(value)
}

fn write_call_effects(
    object: Option<&str>,
    frame: &CallFrame<'_>,
    locals: &Bindings,
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    let mut mutated = Bindings::default();
    for field in &frame.object_fields {
        let Some(value) = locals.ints.get(&format!("this.{field}")) else {
            continue;
        };
        let key = match (frame.this_call, &object) {
            (true, _) => format!("this.{field}"),
            (false, Some(object)) => format!("{}.{}", object, field),
            (false, None) => continue,
        };
        mutated.ints.insert(key, *value);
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
    }
    if env.locals.is_some() {
        for (key, value) in mutated.ints {
            env.write_int(&key, value)?;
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
        if let Some(super::constexpr_value::ConstPointer::Object(target, 0)) =
            env.local_pointer(name)
            && env.local_object(&target).is_some()
        {
            return Some(target);
        }
    }
    None
}

/// Evaluates a constexpr constructor call into field values for a constexpr
/// object initializer such as `constexpr P p(5);`.
pub(super) fn eval_constructor_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Option<Bindings> {
    if env.call_depth >= super::constexpr_value::MAX_CONSTEXPR_CALL_DEPTH {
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
                super::constexpr_float::eval_float(arg, env).ok()?,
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
    Some(bindings)
}
