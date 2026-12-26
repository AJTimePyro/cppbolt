//! Floating-point evaluation for constant expressions that use `float` or
//! `double`. C++17 permits floating literals and arithmetic in a constant
//! expression; only non-type template arguments exclude floating types.

use super::eval::ConstexprEnv;
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;

const INVALID: &str = "expression is not a floating constant expression";

fn error(pos: ExprPos) -> CompileError {
    CompileError::new(INVALID, pos.line, pos.col)
}

/// Evaluates an expression to a floating value using C++17 double arithmetic.
pub(in crate::sema) fn eval_float(expr: &Expr, env: ConstexprEnv<'_>) -> Result<f64, CompileError> {
    super::values::consume_step(expr, env)?;
    let integer =
        |expr| super::types::local_expression_type(expr, env).is_some_and(|ty| ty.is_integer());
    if matches!(expr, Expr::Binary { left, right, .. } if integer(left) && integer(right))
        || matches!(expr, Expr::Unary { expr, .. } if integer(expr))
        || matches!(expr, Expr::Assign { target, .. } | Expr::CompoundAssign { target, .. } if integer(target))
    {
        return super::eval::eval_integral_constexpr_with_env(expr, env).map(|value| value as f64);
    }
    match expr {
        Expr::FloatLiteral(value, _) => Ok(*value),
        Expr::IntLiteral(value, _) => Ok(*value as f64),
        Expr::BoolLiteral(value) => Ok(if *value { 1.0 } else { 0.0 }),
        Expr::CharLiteral(value) => Ok(f64::from(u32::from(*value))),
        Expr::Identifier(name) => {
            if let (Some(heap_cell), Some(frame_cell)) = (env.heap, env.frame) {
                let is_bound = frame_cell.borrow().scopes.lookup(name).is_some();
                if let Some((place, offset)) = super::values::resolve_place(expr, env) {
                    return read_slot_float(&heap_cell.borrow(), &place, offset, expr.pos());
                }
                if is_bound {
                    return Err(error(expr.pos()));
                }
            }
            env.local_float(name)
                .or_else(|| env.local_int(name).map(|value| value as f64))
                .or_else(|| env.local_float(&format!("this.{name}")))
                .or_else(|| env.lookup_in_namespace(name, |key| env.floats?.get(key).copied()))
                .or_else(|| {
                    super::eval::eval_integral_constexpr_with_env(expr, env)
                        .ok()
                        .map(|value| value as f64)
                })
                .ok_or_else(|| error(expr.pos()))
        }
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
                super::assignment::float_to_integer(value, target, expr.pos())
                    .map(|value| value as f64)
            } else {
                Ok(value)
            }
        }
        Expr::Assign { target, value, .. } | Expr::CompoundAssign { target, value, .. } => {
            eval_float_assignment(expr, target, value, env)
        }
        Expr::Call { callee, args, .. } => {
            if let Expr::Identifier(name) = &**callee
                && let Some((_, Expr::FloatLiteral(value, _))) =
                    Sema::try_builtin_float_constant(name)
            {
                return Ok(value);
            }
            super::calls::eval_constexpr_float_call(callee, args, env)
        }
        Expr::ArraySubscript { array, index, .. } => eval_float_subscript(expr, array, index, env),
        Expr::MemberAccess { object, member, .. } => {
            eval_float_member(expr, object, member, expr.pos(), env)
        }
        _ => Err(error(expr.pos())),
    }
}

fn read_slot_float(
    heap: &super::heap::ConstHeap,
    place: &super::heap::Place,
    offset: i64,
    pos: ExprPos,
) -> Result<f64, CompileError> {
    let (id, _) = heap.resolve_slot(place, offset).ok_or_else(|| error(pos))?;
    match heap.get(id).ok_or_else(|| error(pos))?.value {
        super::heap::ConstValue::Float(value) => Ok(value),
        super::heap::ConstValue::Int(value) => Ok(value as f64),
        _ => Err(error(pos)),
    }
}

fn eval_float_assignment(
    expr: &Expr,
    target: &Expr,
    value: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    if let (Some(heap_cell), Some(_frame_cell)) = (env.heap, env.frame) {
        let (place, offset) =
            super::values::resolve_place(target, env).ok_or_else(|| error(expr.pos()))?;
        let current = {
            let heap = heap_cell.borrow();
            let (id, is_const) = heap
                .resolve_slot(&place, offset)
                .ok_or_else(|| error(expr.pos()))?;
            if is_const {
                return Err(error(expr.pos()));
            }
            if matches!(expr, Expr::CompoundAssign { .. }) {
                Some(match heap.get(id).ok_or_else(|| error(expr.pos()))?.value {
                    super::heap::ConstValue::Float(v) => v,
                    super::heap::ConstValue::Int(v) => v as f64,
                    _ => return Err(error(expr.pos())),
                })
            } else {
                None
            }
        };
        let result = if let Expr::CompoundAssign { op, .. } = expr {
            let current = current.ok_or_else(|| error(expr.pos()))?;
            eval_float_values(*op, current, eval_float(value, env)?, expr.pos())?
        } else {
            eval_float(value, env)?
        };
        let mut heap = heap_cell.borrow_mut();
        let (id, is_const) = heap
            .resolve_slot(&place, offset)
            .ok_or_else(|| error(expr.pos()))?;
        if is_const || !heap.write_float(&super::heap::Place::root(id), result) {
            return Err(error(expr.pos()));
        }
        return Ok(result);
    }
    let frame = env.locals.ok_or_else(|| error(expr.pos()))?;
    let key = super::values::assignment_target_key(target, env).ok_or_else(|| error(expr.pos()))?;
    let result = if let Expr::CompoundAssign { op, .. } = expr {
        let current = env.local_float(&key).ok_or_else(|| error(expr.pos()))?;
        eval_float_values(*op, current, eval_float(value, env)?, expr.pos())?
    } else {
        eval_float(value, env)?
    };
    frame.borrow_mut().floats.insert(key, result);
    Ok(result)
}

fn eval_float_member(
    expr: &Expr,
    object: &Expr,
    member: &str,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<f64, CompileError> {
    if let (Some(heap_cell), Some(_frame_cell)) = (env.heap, env.frame)
        && let Some((place, offset)) = super::values::resolve_place(expr, env)
    {
        return read_slot_float(&heap_cell.borrow(), &place, offset, pos);
    }
    if let Expr::TypedInitList { ty, .. } = object
        && let Type::Struct(class) = ty.strip_const()
    {
        let owned_heap;
        let run_env = if env.heap.is_some() {
            env
        } else {
            owned_heap = std::cell::RefCell::new(super::heap::ConstHeap::default());
            ConstexprEnv {
                heap: Some(&owned_heap),
                ..env
            }
        };
        let mut temp_frame = super::bindings::LocalFrame::default();
        if let Some(obj_id) = super::statements::alloc_object_slot(
            class,
            Some(object),
            true,
            ty.clone(),
            false,
            run_env,
            &mut temp_frame,
        ) && let Some(heap_cell) = run_env.heap
            && let Some(value) = heap_cell
                .borrow()
                .read_float(&super::heap::Place::root(obj_id).field(member))
        {
            return Ok(value);
        }
    }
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
    if let (Some(heap_cell), Some(_frame_cell)) = (env.heap, env.frame)
        && let Some((place, offset)) = super::values::resolve_place(expr, env)
    {
        return read_slot_float(&heap_cell.borrow(), &place, offset, expr.pos());
    }
    let index = super::eval::eval_constexpr_with_env_query_index(index, env)?;
    let (key, object, static_key) =
        super::values::array_subscript_keys(array, i128::from(index), "")
            .ok_or_else(|| error(expr.pos()))?;
    env.local_float(&key)
        .or_else(|| env.local_float(&format!("this.{key}")))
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
        Expr::This => Some(format!("this.{member}")),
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

pub(in crate::sema) fn eval_float_binary(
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
    eval_float_values(op, l, r, left.pos())
}

fn eval_float_values(op: BinaryOp, l: f64, r: f64, pos: ExprPos) -> Result<f64, CompileError> {
    let result = match op {
        BinaryOp::Add => l + r,
        BinaryOp::Sub => l - r,
        BinaryOp::Mul => l * r,
        BinaryOp::Div if r == 0.0 => return Err(error(pos)),
        BinaryOp::Div => l / r,
        BinaryOp::Eq => f64::from(l == r),
        BinaryOp::Ne => f64::from(l != r),
        BinaryOp::Lt => f64::from(l < r),
        BinaryOp::Le => f64::from(l <= r),
        BinaryOp::Gt => f64::from(l > r),
        BinaryOp::Ge => f64::from(l >= r),
        BinaryOp::Comma => r,
        _ => return Err(error(pos)),
    };
    Ok(result)
}

/// Builds an environment containing the program's floating constants and
/// evaluates a condition as a C++17 bool.
/// Evaluates an expression to a floating value with explicit float constants.
pub fn eval_float_with_sema(
    expr: &Expr,
    sema: &Sema,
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
    sema: &Sema,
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

pub(in crate::sema) fn eval_float_local(
    expr: &Expr,
    env: ConstexprEnv<'_>,
    locals: &mut super::bindings::Bindings,
) -> Result<f64, CompileError> {
    super::bindings::with_mut_locals(env, locals, |scoped| eval_float(expr, scoped))
}

/// Field values produced by a constexpr constructor with floating members.
pub fn eval_constructor_float_fields(
    decl: &crate::ast::decl::FunctionDecl,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> crate::collections::HashMap<String, f64> {
    super::calls::eval_constructor_fields(decl, args, env)
        .map(|fields| fields.floats)
        .unwrap_or_default()
}
