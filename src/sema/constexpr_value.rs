//! Non-integral compile-time values used by constant evaluation.

use super::constexpr_eval::{ConstexprEnv, eval_integral_constexpr_with_env};
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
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
    fn addressof(inner: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        match inner {
            Expr::Identifier(name) => env.local_ref(name).or_else(|| {
                Some(match name.rsplit_once("::") {
                    Some((class, member)) => Self::Member(class.to_string(), member.to_string()),
                    None => Self::Object(name.clone(), 0),
                })
            }),
            Expr::ArraySubscript { array, index, .. } => match &**array {
                Expr::Identifier(name) => {
                    Some(Self::Object(name.clone(), int_constant(index, env)?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn offset(self, by: i64) -> Self {
        match self {
            Self::Object(name, offset) => Self::Object(name, offset + by),
            other => other,
        }
    }

    /// Reads a pointer-valued operand from an expression. Integral operands
    /// are left to the integer evaluator.
    pub(super) fn from_expr(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<Self> {
        match expr {
            Expr::Identifier(name) => env
                .local_pointer(name)
                .or_else(|| env.pointers?.get(name).cloned()),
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
            Expr::Call { callee, args, .. } if env.call_depth < MAX_CONSTEXPR_CALL_DEPTH => {
                super::constexpr_call::eval_constexpr_pointer_call(callee, args, *env).ok()
            }
            Expr::Binary {
                op, left, right, ..
            } => match op {
                BinaryOp::Add | BinaryOp::Sub => {
                    let pointer = Self::from_expr(left, env)?;
                    let amount = int_constant(right, env)?;
                    Some(pointer.offset(if *op == BinaryOp::Add {
                        amount
                    } else {
                        -amount
                    }))
                }
                _ => None,
            },
            Expr::Cast { expr, .. } => Self::from_expr(expr, env),
            _ => None,
        }
    }
}

fn int_constant(expr: &Expr, env: &ConstexprEnv<'_>) -> Option<i64> {
    match expr {
        Expr::IntLiteral(value, _) => Some(*value),
        Expr::Identifier(name) => env
            .local_int(name)
            .or_else(|| env.constants?.get(name).copied())
            .map(|value| value as i64),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Plus => int_constant(expr, env),
            UnaryOp::Neg => int_constant(expr, env).map(|value| -value),
            _ => None,
        },
        _ => None,
    }
}

/// Resolves an assignment target to the binding key it writes. Only objects
/// with a recorded constexpr identity can be assigned during evaluation.
pub(super) fn assignment_target_key(target: &Expr, env: ConstexprEnv<'_>) -> Option<String> {
    match target {
        Expr::Identifier(name) => Some(name.clone()),
        Expr::Unary {
            op: UnaryOp::Deref,
            expr,
            ..
        } => match ConstPointer::from_expr(expr, &env)? {
            ConstPointer::Object(name, 0) => Some(name),
            ConstPointer::Object(name, offset) => Some(format!("{}[{}]", name, offset)),
            _ => None,
        },
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
            Some(member.clone())
        }
        Expr::MemberAccess { object, member, .. } => {
            let Expr::Identifier(name) = &**object else {
                return None;
            };
            env.local_object(name)?;
            Some(format!("{}.{}", name, member))
        }
        Expr::ArraySubscript { array, index, .. } => {
            let key = if let Expr::MemberAccess { object, member, .. } = &**array
                && matches!(&**object, Expr::This)
            {
                member.clone()
            } else if let Expr::Identifier(name) = &**array {
                let bound = eval_integral_constexpr_with_env(index, env).ok()?;
                if bound < 0 {
                    return None;
                }
                let declared = env
                    .sema
                    .and_then(|sema| sema.lookup_var(name))
                    .and_then(|symbol| match symbol.ty.strip_const() {
                        crate::ast::types::Type::Array(_, count)
                            if *count != crate::ast::types::UNBOUNDED_ARRAY =>
                        {
                            Some(*count as i128)
                        }
                        _ => None,
                    });
                let recorded = env.locals.and_then(|frame| {
                    let prefix = format!("{name}[");
                    frame
                        .borrow()
                        .ints
                        .keys()
                        .filter_map(|key| {
                            key.strip_prefix(&prefix)?
                                .strip_suffix(']')?
                                .parse::<i128>()
                                .ok()
                        })
                        .max()
                        .map(|last| last + 1)
                });
                if declared.or(recorded).is_some_and(|limit| bound >= limit) {
                    return None;
                }
                name.clone()
            } else {
                return None;
            };
            let index = eval_integral_constexpr_with_env(index, env).ok()?;
            Some(format!("{}[{}]", key, index))
        }
        _ => None,
    }
}

pub(super) fn is_null_literal(expr: &Expr) -> bool {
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

pub(super) fn eval_pointer_binary(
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
                env.sema
                    .and_then(|sema| sema.static_object_values.get(object.as_str()))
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
        return Ok(Some(i128::from(lo - ro)));
    }
    Ok(None)
}

pub(crate) const MAX_CONSTEXPR_STEPS: u64 = 1_048_576;
pub(crate) const MAX_CONSTEXPR_CALL_DEPTH: u16 = 512;

pub(super) fn tick(env: ConstexprEnv<'_>) -> Result<(), CompileError> {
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

pub(super) fn consume_step(expr: &Expr, env: ConstexprEnv<'_>) -> Result<(), CompileError> {
    tick(env).map_err(|error| {
        let pos = expr.pos();
        CompileError::new(error.message, pos.line, pos.col)
    })
}

/// Reads the object denoted by a pointer constant. An offset must name a
/// recorded array element; dereferencing one past the end has no value.
pub(super) fn eval_deref(inner: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    let pos = inner.pos();
    let Some(ConstPointer::Object(name, offset)) = ConstPointer::from_expr(inner, &env) else {
        return Err(CompileError::new(INVALID, pos.line, pos.col));
    };
    let key = format!("[{}]", offset);
    env.locals
        .and_then(|frame| {
            let locals = frame.borrow();
            locals.ints.get(&key).copied().or_else(|| {
                locals
                    .ints
                    .get(&format!("{}[{}]", name, offset))
                    .copied()
                    .or_else(|| locals.ints.get(&name).copied())
            })
        })
        .or_else(|| {
            env.sema
                .and_then(|sema| sema.static_object_values.get(name.as_str()))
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
pub(super) fn eval_array_subscript(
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
    let (local_key, static_object, static_key) = match &**array {
        Expr::Identifier(name) => (
            format!("{}[{}]", name, index),
            name.as_str(),
            format!("[{}]", index),
        ),
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
            let key = format!("{}[{}]", member, index);
            (key.clone(), "", key)
        }
        Expr::MemberAccess { object, member, .. } => {
            let Expr::Identifier(name) = &**object else {
                return Err(invalid_at());
            };
            (
                format!("{}.{}[{}]", name, member, index),
                name.as_str(),
                format!("{}[{}]", member, index),
            )
        }
        _ => return Err(invalid_at()),
    };
    env.local_int(&local_key)
        .or_else(|| {
            env.constants
                .and_then(|constants| constants.get(&local_key))
                .copied()
        })
        .or_else(|| {
            env.sema
                .and_then(|sema| sema.static_object_values.get(static_object))
                .and_then(|values| values.get(&static_key))
                .copied()
        })
        .ok_or_else(invalid_at)
}

pub(super) fn eval_member_constexpr(
    object: &Expr,
    member: &str,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if matches!(object, Expr::This)
        && let Some(value) = env.local_int(member).or_else(|| {
            env.constants
                .and_then(|constants| constants.get(member).copied())
        })
    {
        return Ok(value);
    }
    if let Expr::Identifier(name) = object
        && let Some(value) = env
            .local_int(&format!("{name}.{member}"))
            .or_else(|| {
                env.constants
                    .and_then(|constants| constants.get(&format!("{name}.{member}")))
                    .copied()
            })
            .or_else(|| {
                env.sema
                    .and_then(|sema| sema.static_object_values.get(name))
                    .and_then(|fields| fields.get(member))
                    .copied()
            })
    {
        return Ok(value);
    }
    if let Expr::MemberAccess {
        object: inner_object,
        member: inner_member,
        ..
    } = object
        && let Expr::Identifier(name) = &**inner_object
        && let Some(value) = env
            .sema
            .and_then(|sema| sema.static_object_values.get(name))
            .and_then(|fields| fields.get(&format!("{}.{}", inner_member, member)))
    {
        return Ok(*value);
    }
    env.sema
        .and_then(|sema| sema.resolve_static_member_constexpr(object, member, pos))
        .ok_or_else(|| CompileError::new(INVALID, pos.line, pos.col))
}

pub(super) fn lookup_identifier_constant(
    name: &str,
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let Some(value) = env.local_int(name) {
        return Ok(value);
    }
    if let Some(value) = env.constants.and_then(|constants| constants.get(name)) {
        return Ok(*value);
    }
    if let Some(value) = env.sema.and_then(|sema| sema.static_const_values.get(name)) {
        return Ok(*value);
    }
    if let Some(sema) = env.sema {
        let plain = crate::name::QualifiedName::new(name).plain();
        if let Some(value) = sema
            .enum_values
            .get(name)
            .or_else(|| sema.enum_values.get(plain))
        {
            return Ok(i128::from(*value));
        }
    }
    let pos = expr.pos();
    Err(CompileError::new(INVALID, pos.line, pos.col))
}
