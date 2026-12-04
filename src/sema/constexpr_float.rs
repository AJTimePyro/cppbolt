//! Floating-point evaluation for constant expressions that use `float` or
//! `double`. C++17 permits floating literals and arithmetic in a constant
//! expression; only non-type template arguments exclude floating types.

use super::constexpr_eval::ConstexprEnv;
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

const INVALID: &str = "expression is not a floating constant expression";

fn error(pos: ExprPos) -> CompileError {
    CompileError::new(INVALID, pos.line, pos.col)
}

/// Evaluates an expression to a floating value using C++17 double arithmetic.
pub(super) fn eval_float(expr: &Expr, env: ConstexprEnv<'_>) -> Result<f64, CompileError> {
    super::constexpr_value::consume_step(expr, env)?;
    let integer = |expr| {
        super::constexpr_types::local_expression_type(expr, env).is_some_and(|ty| ty.is_integer())
    };
    if matches!(expr, Expr::Binary { left, right, .. } if integer(left) && integer(right))
        || matches!(expr, Expr::Unary { expr, .. } if integer(expr))
    {
        return super::constexpr_eval::eval_integral_constexpr_with_env(expr, env)
            .map(|value| value as f64);
    }
    match expr {
        Expr::FloatLiteral(value, _) => Ok(*value),
        Expr::IntLiteral(value, _) => Ok(*value as f64),
        Expr::BoolLiteral(value) => Ok(if *value { 1.0 } else { 0.0 }),
        Expr::CharLiteral(value) => Ok(f64::from(u32::from(*value))),
        Expr::Identifier(name) => env
            .local_float(name)
            .or_else(|| env.lookup_in_namespace(name, |key| env.floats?.get(key).copied()))
            .or_else(|| {
                super::constexpr_eval::eval_integral_constexpr_with_env(expr, env)
                    .ok()
                    .map(|value| value as f64)
            })
            .ok_or_else(|| error(expr.pos())),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Plus => eval_float(expr, env),
            UnaryOp::Neg => eval_float(expr, env).map(|value| -value),
            UnaryOp::Not => eval_float(expr, env).map(|value| f64::from(value == 0.0)),
            _ => Err(error(expr.pos())),
        },
        Expr::Binary {
            op, left, right, ..
        } => eval_float_binary(*op, left, right, env),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            if eval_float(cond, env)? != 0.0 {
                eval_float(then_expr, env)
            } else {
                eval_float(else_expr, env)
            }
        }
        Expr::Cast {
            target_type, expr, ..
        } => {
            let value = eval_float(expr, env)?;
            let target = target_type.strip_const();
            if matches!(target, Type::Float) {
                Ok(value as f32 as f64)
            } else if target.is_integer() {
                super::constexpr_assign::float_to_integer(value, target, expr.pos())
                    .map(|value| value as f64)
            } else {
                Ok(value)
            }
        }
        Expr::Call { callee, args, .. } => eval_float_call(callee, args, env),
        Expr::ArraySubscript { array, index, .. } => eval_float_subscript(expr, array, index, env),
        Expr::MemberAccess { object, member, .. } => {
            eval_float_member(object, member, expr.pos(), env)
        }
        _ => Err(error(expr.pos())),
    }
}

fn eval_float_member(
    object: &Expr,
    member: &str,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    let path = float_member_path(object, member);
    if let Some(key) = path
        && let Some(value) = env
            .local_float(&key)
            .or_else(|| env.floats.and_then(|floats| floats.get(&key)).copied())
    {
        return Ok(value);
    }
    if let Expr::Identifier(name) = object
        && let Some(value) = env
            .sema
            .and_then(|sema| sema.static_object_float_values.get(name))
            .and_then(|fields| fields.get(member))
            .copied()
    {
        return Ok(value);
    }
    if matches!(object, Expr::This)
        && let Some(value) = env.local_float(member)
    {
        return Ok(value);
    }
    Err(error(pos))
}

fn eval_float_subscript(
    expr: &Expr,
    array: &Expr,
    index: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    let index = super::constexpr_eval::eval_constexpr_with_env_query_index(index, env)?;
    let (object, member) = match array {
        Expr::Identifier(name) => (name.as_str(), None),
        Expr::MemberAccess { object, member, .. } => {
            if matches!(&**object, Expr::This) {
                ("", Some(member.as_str()))
            } else {
                let Expr::Identifier(name) = &**object else {
                    return Err(error(expr.pos()));
                };
                (name.as_str(), Some(member.as_str()))
            }
        }
        _ => return Err(error(expr.pos())),
    };
    let key = match member {
        Some(member) if object.is_empty() => format!("{}[{}]", member, index),
        Some(member) => format!("{}.{}[{}]", object, member, index),
        None => format!("{}[{}]", object, index),
    };
    let static_key = match member {
        Some(member) => format!("{}[{}]", member, index),
        None => format!("[{}]", index),
    };
    env.local_float(&key)
        .or_else(|| env.floats.and_then(|floats| floats.get(&key)).copied())
        .or_else(|| {
            env.sema
                .and_then(|sema| sema.static_object_float_values.get(object))
                .and_then(|values| values.get(&static_key))
                .copied()
        })
        .ok_or_else(|| error(expr.pos()))
}
/// Builds a scoped field key such as `s.p.x` from a member-access chain.
fn float_member_path(object: &Expr, member: &str) -> Option<String> {
    match object {
        Expr::Identifier(name) => Some(format!("{name}.{member}")),
        Expr::This => Some(member.to_string()),
        Expr::MemberAccess {
            object: inner,
            member: inner_member,
            ..
        } => Some(format!(
            "{}.{}",
            float_member_path(inner, inner_member)?,
            member
        )),
        _ => None,
    }
}

pub(super) fn eval_float_binary(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
        let l = eval_float(left, env)?;
        let decided = match op {
            BinaryOp::LogicalAnd => l == 0.0,
            _ => l != 0.0,
        };
        if decided {
            return Ok(f64::from(op == BinaryOp::LogicalOr));
        }
        return eval_float(right, env).map(|value| f64::from(value != 0.0));
    }
    let l = eval_float(left, env)?;
    let r = eval_float(right, env)?;
    let result = match op {
        BinaryOp::Add => l + r,
        BinaryOp::Sub => l - r,
        BinaryOp::Mul => l * r,
        BinaryOp::Div if r == 0.0 => return Err(error(left.pos())),
        BinaryOp::Div => l / r,
        BinaryOp::Eq => f64::from(l == r),
        BinaryOp::Ne => f64::from(l != r),
        BinaryOp::Lt => f64::from(l < r),
        BinaryOp::Le => f64::from(l <= r),
        BinaryOp::Gt => f64::from(l > r),
        BinaryOp::Ge => f64::from(l >= r),
        BinaryOp::Comma => r,
        _ => return Err(error(left.pos())),
    };
    Ok(result)
}

/// Builds an environment containing the program's floating constants and
/// evaluates a condition as a C++17 bool.
/// Evaluates an expression to a floating value with explicit float constants.
pub fn eval_float_with_sema(
    expr: &Expr,
    sema: &super::Sema,
    floats: &HashMap<String, f64>,
) -> Result<f64, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes: Some(&sema.struct_sizes),
        struct_aligns: Some(&sema.struct_aligns),
        floats: Some(floats),
        sema: Some(sema),
        steps: Some(&steps),
        ..Default::default()
    };
    eval_float(expr, env)
}

pub fn eval_float_condition(
    expr: &Expr,
    sema: &super::Sema,
    floats: &HashMap<String, f64>,
    namespace: Option<&str>,
) -> Result<bool, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes: Some(&sema.struct_sizes),
        struct_aligns: Some(&sema.struct_aligns),
        floats: Some(floats),
        sema: Some(sema),
        namespace,
        steps: Some(&steps),
        ..Default::default()
    };
    Ok(eval_float(expr, env)? != 0.0)
}

enum FloatFlow {
    Value(f64),
    Fallthrough,
    Unsupported,
}

fn float_call_target(
    callee: &Expr,
    sema: &super::Sema,
    env: ConstexprEnv<'_>,
) -> Result<(String, std::collections::HashMap<String, f64>), CompileError> {
    let mut object_fields = std::collections::HashMap::new();
    let name = match callee {
        Expr::Identifier(name) => name.clone(),
        Expr::MemberAccess { object, member, .. } => {
            let Expr::Identifier(object) = &**object else {
                return Err(error(callee.pos()));
            };
            if let Some(fields) = sema.static_object_float_values.get(object) {
                object_fields = fields.clone();
            } else {
                let prefix = format!("{object}.");
                let from_env = env.floats.map(|values| {
                    values
                        .iter()
                        .filter_map(|(key, value)| {
                            Some((key.strip_prefix(&prefix)?.to_string(), *value))
                        })
                        .collect::<std::collections::HashMap<_, _>>()
                });
                let from_locals = env.locals.map(|frame| {
                    frame
                        .borrow()
                        .floats
                        .iter()
                        .filter_map(|(key, value)| {
                            Some((key.strip_prefix(&prefix)?.to_string(), *value))
                        })
                        .collect::<std::collections::HashMap<_, _>>()
                });
                object_fields = from_env.or(from_locals).unwrap_or_default();
            }
            let class = sema
                .global_vars
                .get(object)
                .map(|var| var.ty.strip_const().clone())
                .or_else(|| {
                    sema.lookup_var(object)
                        .map(|var| var.ty.strip_const().clone())
                })
                .or_else(|| env.local_object(object).map(Type::Struct));
            let Type::Struct(class) = class.unwrap_or(Type::Int) else {
                return Err(error(callee.pos()));
            };
            format!("{}::{}", class, member)
        }
        _ => return Err(error(callee.pos())),
    };
    Ok((name, object_fields))
}
/// Evaluates a call to a constexpr function whose result is floating.
pub fn eval_float_call(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    if env.call_depth >= super::constexpr_value::MAX_CONSTEXPR_CALL_DEPTH {
        return Err(error(callee.pos()));
    }
    let nested = ConstexprEnv {
        call_depth: env.call_depth + 1,
        ..env
    };
    let env = nested;
    let Some(sema) = env.sema else {
        return Err(error(callee.pos()));
    };
    let (name, object_fields) = float_call_target(callee, sema, env)?;
    let candidates = super::constexpr_call::constexpr_candidates(sema, &name)
        .or_else(|| {
            super::constexpr_call::constexpr_candidates(
                sema,
                crate::name::QualifiedName::new(&name).plain(),
            )
        })
        .ok_or_else(|| error(callee.pos()))?;
    let arg_types: Vec<Type> = args
        .iter()
        .map(|arg| super::constexpr_types::constant_type(arg, Some(sema)).unwrap_or(Type::Double))
        .collect();
    let func = super::constexpr_overload::select_overload(candidates, &arg_types, args, sema)
        .ok_or_else(|| error(callee.pos()))?;
    let mut full_args = args.to_vec();
    for param in func.params.iter().skip(args.len()) {
        full_args.push(
            param
                .default_val
                .clone()
                .ok_or_else(|| error(callee.pos()))?,
        );
    }
    let mut locals = super::constexpr_bindings::Bindings {
        floats: object_fields,
        ..Default::default()
    };
    for (param, arg) in func.params.iter().zip(&full_args) {
        locals
            .floats
            .insert(param.name.clone(), eval_float(arg, env)?);
    }
    let body = func.body.as_ref().ok_or_else(|| error(callee.pos()))?;
    match eval_float_stmts(std::slice::from_ref(body), env, &mut locals) {
        FloatFlow::Value(value) => Ok(value),
        _ => Err(error(callee.pos())),
    }
}

fn eval_float_stmts(
    stmts: &[crate::ast::stmt::Stmt],
    env: ConstexprEnv<'_>,
    locals: &mut super::constexpr_bindings::Bindings,
) -> FloatFlow {
    for stmt in stmts {
        use crate::ast::stmt::StmtKind;
        match &stmt.kind {
            StmtKind::Compound(body) => {
                let saved = locals.clone();
                let flow = eval_float_stmts(body, env, locals);
                for stmt in body {
                    locals.restore_declarations(stmt, &saved);
                }
                if !matches!(flow, FloatFlow::Fallthrough) {
                    return flow;
                }
            }
            StmtKind::VarDecl { name, init, .. } => {
                if let Some(init) = init
                    && let Ok(value) = eval_float_local(init, env, locals)
                {
                    locals.floats.insert(name.clone(), value);
                }
            }
            StmtKind::Return(Some(expr), _) => {
                return match eval_float_local(expr, env, locals) {
                    Ok(value) => FloatFlow::Value(value),
                    Err(_) => FloatFlow::Unsupported,
                };
            }
            StmtKind::If {
                branches,
                else_stmt,
            } => {
                let mut selected = else_stmt.as_deref();
                for (cond, body) in branches {
                    match eval_float_local(cond, env, locals) {
                        Ok(0.0) => {}
                        Ok(_) => {
                            selected = Some(body);
                            break;
                        }
                        Err(_) => return FloatFlow::Unsupported,
                    }
                }
                if let Some(body) = selected {
                    let flow = eval_float_stmts(std::slice::from_ref(body), env, locals);
                    if !matches!(flow, FloatFlow::Fallthrough) {
                        return flow;
                    }
                }
            }
            StmtKind::Expr(expr) => {
                if let Expr::CompoundAssign {
                    op, target, value, ..
                } = expr
                    && let Expr::Identifier(name) = &**target
                    && let (Some(current), Ok(other)) = (
                        locals.floats.get(name).copied(),
                        eval_float_local(value, env, locals),
                    )
                {
                    let result = match op {
                        crate::ast::expr::BinaryOp::Add => current + other,
                        crate::ast::expr::BinaryOp::Sub => current - other,
                        crate::ast::expr::BinaryOp::Mul => current * other,
                        crate::ast::expr::BinaryOp::Div if other != 0.0 => current / other,
                        _ => return FloatFlow::Unsupported,
                    };
                    locals.floats.insert(name.clone(), result);
                }
            }
            StmtKind::StaticAssert { .. } | StmtKind::Empty => {}
            _ => return FloatFlow::Unsupported,
        }
    }
    FloatFlow::Fallthrough
}

pub(super) fn eval_float_local(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    locals: &super::constexpr_bindings::Bindings,
) -> Result<f64, CompileError> {
    super::constexpr_bindings::with_locals(env, locals, |scoped| eval_float(expr, scoped))
}

/// Field values produced by a constexpr constructor with floating members.
pub fn eval_constructor_float_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> std::collections::HashMap<String, f64> {
    if env.call_depth >= super::constexpr_value::MAX_CONSTEXPR_CALL_DEPTH {
        return HashMap::new();
    }
    let nested = ConstexprEnv {
        call_depth: env.call_depth + 1,
        ..env
    };
    let mut locals = super::constexpr_bindings::Bindings::default();
    for (param, arg) in decl.params.iter().zip(args) {
        if let Ok(value) = eval_float(arg, env) {
            locals.floats.insert(param.name.clone(), value);
        }
    }
    for (field, initializers) in &decl.ctor_initializers {
        if let Some(init) = initializers.first()
            && let Ok(value) = eval_float_local(init, nested, &locals)
        {
            locals.floats.insert(field.clone(), value);
        }
    }
    locals.floats
}
