//! Non-integral compile-time values used by constant evaluation.

use super::eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;

const INVALID: &str = "expression is not an integer constant expression";

/// Identity of a pointer or member-pointer constant. An object pointer keeps
/// the object's identity plus an element offset, so arithmetic follows C++17
/// array semantics instead of becoming numeric address arithmetic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstPointer {
    Null,
    Object(String, i64),
    Member(String, String),
}

impl ConstPointer {
    pub(in crate::sema) fn supports_type(ty: &Type) -> bool {
        matches!(
            ty.strip_const(),
            Type::Pointer(_) | Type::MemberPointer { .. }
        )
    }

    fn addressof(inner: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        match inner {
            Expr::Identifier(name) => env.local_ref(name).or_else(|| {
                Some(match name.rsplit_once("::") {
                    Some((class, member))
                        if env
                            .sema
                            .is_none_or(|sema| !sema.global_vars.contains_key(name)) =>
                    {
                        Self::Member(class.to_string(), member.to_string())
                    }
                    _ => Self::Object(name.clone(), 0),
                })
            }),
            Expr::MemberAccess { .. } => {
                let key = assignment_target_key(inner, *env)?;
                Some(Self::Object(key, 0))
            }
            Expr::ArraySubscript { array, index, .. } => match &**array {
                Expr::Identifier(name) => {
                    Some(Self::Object(name.clone(), int_constant(index, env)?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn offset(self, by: i64) -> Option<Self> {
        match self {
            Self::Object(name, offset) => Some(Self::Object(name, offset.checked_add(by)?)),
            _ => None,
        }
    }

    /// Reads a pointer-valued operand from an expression. Integral operands
    /// are left to the integer evaluator.
    pub(in crate::sema) fn from_expr(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        match expr {
            Expr::Identifier(name) => env
                .local_pointer(name)
                .or_else(|| env.lookup_in_namespace(name, |key| env.pointers?.get(key).cloned())),
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => {
                let base = object_key(object, *is_arrow, *env)?;
                env.local_pointer(&format!("{base}.{member}"))
            }
            Expr::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
                ..
            } => Self::addressof(inner, env),
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n) if n == "__builtin_addressof")
                    && args.len() == 1 =>
            {
                Self::addressof(&args[0], env)
            }
            Expr::Call { callee, args, .. }
                if env.call_depth < MAX_CONSTEXPR_CALL_DEPTH
                    && super::types::local_expression_type(expr, *env)
                        .is_none_or(|ty| Self::supports_type(&ty)) =>
            {
                super::calls::eval_constexpr_pointer_call(callee, args, *env).ok()
            }
            Expr::Binary {
                op, left, right, ..
            } => match op {
                BinaryOp::Add | BinaryOp::Sub => {
                    let pointer = Self::from_expr(left, env)?;
                    let amount = int_constant(right, env)?;
                    pointer.offset(if *op == BinaryOp::Add {
                        amount
                    } else {
                        amount.checked_neg()?
                    })
                }
                _ => None,
            },
            Expr::Cast { expr, .. } => Self::from_expr(expr, env),
            _ => None,
        }
    }
}

/// Resolves an object expression to its binding-key prefix (`name`,
/// `name.field`, `name[2]`, or a reference/pointer target's key), for
/// building nested member keys like `name.field.sub`.
pub(in crate::sema) fn object_key(
    object: &Expr,
    is_arrow: bool,
    env: ConstexprEnv<'_>,
) -> Option<String> {
    if is_arrow {
        let ConstPointer::Object(base, 0) = ConstPointer::from_expr(object, &env)? else {
            return None;
        };
        return env.local_object(&base).map(|_| base);
    }
    match object {
        Expr::Identifier(name) => {
            if env.local_object(name).is_some() {
                return Some(name.clone());
            }
            if let Some(ConstPointer::Object(target, 0)) = env.local_ref(name)
                && env.local_object(&target).is_some()
            {
                return Some(target);
            }
            // An array variable decays to a pointer bound to its own name.
            if matches!(env.local_pointer(name), Some(ConstPointer::Object(target, 0)) if target == *name)
            {
                return Some(name.clone());
            }
            None
        }
        Expr::MemberAccess {
            object: inner,
            member,
            is_arrow: inner_arrow,
            ..
        } => {
            let base = object_key(inner, *inner_arrow, env)?;
            Some(format!("{base}.{member}"))
        }
        Expr::ArraySubscript { array, index, .. } => {
            let index = eval_integral_constexpr_with_env(index, env).ok()?;
            if index < 0 {
                return None;
            }
            let base = object_key(array, false, env)?;
            Some(format!("{base}[{index}]"))
        }
        _ => None,
    }
}

fn int_constant(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<i64> {
    match expr {
        Expr::IntLiteral(value, _) => i64::try_from(*value).ok(),
        Expr::Identifier(name) => env
            .local_int(name)
            .or_else(|| env.constants?.get(name).copied())
            .and_then(|value| i64::try_from(value).ok()),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Plus => int_constant(expr, env),
            UnaryOp::Neg => int_constant(expr, env)?.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

/// Resolves an assignment target to the binding key it writes. Only objects
/// with a recorded constexpr identity can be assigned during evaluation.
pub(in crate::sema) fn assignment_target_key(
    target: &Expr,
    env: ConstexprEnv<'_>,
) -> Option<String> {
    match target {
        Expr::Identifier(name)
            if env.local_int(name).is_none()
                && env.local_float(name).is_none()
                && (env.local_int(&format!("this.{name}")).is_some()
                    || env.local_float(&format!("this.{name}")).is_some()) =>
        {
            Some(format!("this.{name}"))
        }
        Expr::Identifier(name) => Some(name.clone()),
        Expr::Unary {
            op: UnaryOp::Deref,
            expr,
            ..
        } => pointer_target_key(&ConstPointer::from_expr(expr, &env)?, env),
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
            Some(format!("this.{member}"))
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            let base = object_key(object, *is_arrow, env)?;
            Some(format!("{base}.{member}"))
        }
        Expr::ArraySubscript { array, index, .. } => {
            let index = eval_integral_constexpr_with_env(index, env).ok()?;
            let stem = match &**array {
                Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
                    format!("this.{member}")
                }
                Expr::Identifier(name)
                    if env.local_int(&format!("this.{name}[0]")).is_some()
                        && env.local_pointer(name).is_none() =>
                {
                    format!("this.{name}")
                }
                Expr::Identifier(name) => name.clone(),
                _ => return None,
            };
            let key = format!("{stem}[{index}]");
            if index < 0 || env.local_int(&key).is_none() {
                return None;
            }
            Some(key)
        }
        _ => None,
    }
}

pub(in crate::sema) fn pointer_target_key(
    pointer: &ConstPointer,
    env: ConstexprEnv<'_>,
) -> Option<String> {
    let ConstPointer::Object(name, offset) = pointer else {
        return None;
    };
    let indexed = format!("{name}[{offset}]");
    if env.local_int(&indexed).is_some() {
        Some(indexed)
    } else if *offset == 0 && env.local_int(name).is_some() {
        Some(name.clone())
    } else {
        let frame = env.locals?.borrow();
        frame.refs.iter().find_map(|(name, reference)| {
            (reference == pointer && frame.int_value(name).is_some()).then(|| name.clone())
        })
    }
}

pub(in crate::sema) fn is_null_literal(expr: &Expr) -> bool {
    match expr {
        Expr::IntLiteral(0, _) | Expr::BoolLiteral(false) => true,
        Expr::Cast { expr, .. } => is_null_literal(expr),
        _ => false,
    }
}

fn eval_pointer_compare(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: &ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    let raw_left = ConstPointer::from_expr(left, env);
    let raw_right = ConstPointer::from_expr(right, env);
    if raw_left.is_none() && raw_right.is_none() {
        return Ok(None);
    }
    let to_pointer = |value: Option<ConstPointer>, other: &Expr| {
        value.or_else(|| is_null_literal(other).then_some(ConstPointer::Null))
    };
    let (Some(l), Some(r)) = (to_pointer(raw_left, left), to_pointer(raw_right, right)) else {
        return Err(CompileError::new(
            "pointer comparison with a non-constant operand in constant expression",
            pos.line,
            pos.col,
        ));
    };
    use std::cmp::Ordering;
    let equality = if l == r {
        Ordering::Equal
    } else if matches!(l, ConstPointer::Null) || matches!(r, ConstPointer::Null) {
        Ordering::Less
    } else {
        Ordering::Greater
    };
    if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
        return Ok(Some(i128::from(if op == BinaryOp::Eq {
            equality == Ordering::Equal
        } else {
            equality != Ordering::Equal
        })));
    }
    let (ConstPointer::Object(name, lo), ConstPointer::Object(other, ro)) = (&l, &r) else {
        return Err(CompileError::new(
            "pointer ordering requires pointers into the same object",
            pos.line,
            pos.col,
        ));
    };
    if name != other {
        return Err(CompileError::new(
            "pointer ordering requires pointers into the same object",
            pos.line,
            pos.col,
        ));
    }
    let order = lo.cmp(ro);
    let result = match op {
        BinaryOp::Lt => order == Ordering::Less,
        BinaryOp::Le => order != Ordering::Greater,
        BinaryOp::Gt => order == Ordering::Greater,
        BinaryOp::Ge => order != Ordering::Less,
        _ => unreachable!(),
    };
    Ok(Some(i128::from(result)))
}

pub(in crate::sema) fn eval_pointer_binary(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    if matches!(op, BinaryOp::DotStar | BinaryOp::ArrowStar) {
        let Expr::Identifier(object) = left else {
            return Err(CompileError::new(
                "member-pointer access requires a constexpr object",
                pos.line,
                pos.col,
            ));
        };
        let Some(ConstPointer::Member(_, field)) = ConstPointer::from_expr(right, &env) else {
            return Err(CompileError::new(
                "member-pointer operand is not a constant",
                pos.line,
                pos.col,
            ));
        };
        let value = env
            .constants
            .and_then(|constants| constants.get(&format!("{}.{}", object, field)))
            .copied()
            .or_else(|| {
                env.object_fields(object)
                    .and_then(|fields| fields.get(&field))
                    .copied()
            })
            .ok_or_else(|| {
                CompileError::new(
                    "member-pointer access is not a constant expression",
                    pos.line,
                    pos.col,
                )
            })?;
        return Ok(Some(value));
    }
    if matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    ) && let Some(value) = eval_pointer_compare(op, left, right, pos, &env)?
    {
        return Ok(Some(value));
    }
    if op == BinaryOp::Sub
        && let (Some(ConstPointer::Object(name, lo)), Some(ConstPointer::Object(other, ro))) = (
            ConstPointer::from_expr(left, &env),
            ConstPointer::from_expr(right, &env),
        )
        && name == other
    {
        return Ok(Some(i128::from(lo) - i128::from(ro)));
    }
    Ok(None)
}

pub(crate) const MAX_CONSTEXPR_STEPS: u64 = 1_048_576;
pub(crate) const MAX_CONSTEXPR_CALL_DEPTH: u16 = 512;

pub(in crate::sema) fn tick(env: ConstexprEnv<'_>) -> Result<(), CompileError> {
    let Some(steps) = env.steps else {
        return Ok(());
    };
    let used = steps.get() + 1;
    if used > MAX_CONSTEXPR_STEPS {
        return Err(CompileError::new(
            "constant expression evaluation limit exceeded",
            0,
            0,
        ));
    }
    steps.set(used);
    Ok(())
}

pub(in crate::sema) fn consume_step(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<(), CompileError> {
    tick(env).map_err(|error| {
        let pos = expr.pos();
        CompileError::new(error.message, pos.line, pos.col)
    })
}

/// Reads the object denoted by a pointer constant. An offset must name a
/// recorded array element; dereferencing one past the end has no value.
pub(in crate::sema) fn eval_deref(
    inner: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let pos = inner.pos();
    let Some(ConstPointer::Object(name, offset)) = ConstPointer::from_expr(inner, &env) else {
        return Err(CompileError::new(INVALID, pos.line, pos.col));
    };
    let key = format!("[{}]", offset);
    pointer_target_key(&ConstPointer::Object(name.clone(), offset), env)
        .and_then(|key| env.local_int(&key))
        .or_else(|| {
            env.object_fields(&name)
                .and_then(|values| values.get(&key))
                .copied()
        })
        .or_else(|| {
            if offset != 0 {
                return None;
            }
            env.constants
                .and_then(|constants| constants.get(&name))
                .or_else(|| {
                    env.sema
                        .and_then(|sema| sema.static_const_values.get(&name))
                })
                .copied()
        })
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))
}

/// Reads a constexpr array element from locals first, then from global
/// objects. A `this->member[index]` access uses the current object's fields.
pub(in crate::sema) fn eval_array_subscript(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    let invalid_at = || {
        let pos = expr.pos();
        CompileError::new(INVALID, pos.line, pos.col)
    };
    let Expr::ArraySubscript { array, index, .. } = expr else {
        return Err(invalid_at());
    };
    let index = eval_integral_constexpr_with_env(index, env)?;
    let (local_key, static_object, static_key) =
        array_subscript_keys(array, index, "this.").ok_or_else(invalid_at)?;
    env.local_int(&local_key)
        .or_else(|| env.local_int(&format!("this.{local_key}")))
        .or_else(|| {
            env.constants
                .and_then(|constants| constants.get(&local_key))
                .copied()
        })
        .or_else(|| {
            env.object_fields(static_object)
                .and_then(|values| values.get(&static_key))
                .copied()
        })
        .ok_or_else(invalid_at)
}

pub(in crate::sema) fn array_subscript_keys<'a>(
    array: &'a Expr,
    index: i128,
    this_prefix: &str,
) -> Option<(String, &'a str, String)> {
    match array {
        Expr::Identifier(name) => Some((format!("{name}[{index}]"), name, format!("[{index}]"))),
        Expr::MemberAccess { object, member, .. } => {
            let key = format!("{member}[{index}]");
            match &**object {
                Expr::This => {
                    let key = format!("{this_prefix}{key}");
                    Some((key.clone(), "", key))
                }
                Expr::Identifier(name) => Some((format!("{name}.{key}"), name, key)),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(in crate::sema) fn eval_member_constexpr(
    object: &Expr,
    member: &str,
    is_arrow: bool,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if matches!(object, Expr::This)
        && let Some(value) = env.local_int(&format!("this.{member}"))
    {
        return Ok(value);
    }
    if !is_arrow
        && let Expr::Identifier(name) = object
        && let Some(value) = env
            .local_int(&format!("{name}.{member}"))
            .or_else(|| {
                env.constants
                    .and_then(|constants| constants.get(&format!("{name}.{member}")))
                    .copied()
            })
            .or_else(|| {
                env.object_fields(name)
                    .and_then(|fields| fields.get(member))
                    .copied()
            })
    {
        return Ok(value);
    }
    if !is_arrow
        && let Expr::MemberAccess {
            object: inner_object,
            member: inner_member,
            is_arrow: false,
            ..
        } = object
        && let Expr::Identifier(name) = &**inner_object
        && let Some(value) = env
            .object_fields(name)
            .and_then(|fields| fields.get(&format!("{}.{}", inner_member, member)))
    {
        return Ok(*value);
    }
    if let Some(base) = object_key(object, is_arrow, env)
        && let Some(value) = env.local_int(&format!("{base}.{member}"))
    {
        return Ok(value);
    }
    env.sema
        .and_then(|sema| sema.resolve_static_member_constexpr(object, member, pos))
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))
}

impl<'a> ConstexprEnv<'a> {
    /// Looks up a static object's fields, preferring the enclosing namespace.
    pub(crate) fn object_fields(
        &self,
        name: &str,
    ) -> Option<&'a crate::collections::HashMap<String, i128>> {
        self.lookup_in_namespace(name, |key| self.sema?.static_object_values.get(key))
    }
}
