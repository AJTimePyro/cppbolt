use super::constexpr_value::{MAX_CONSTEXPR_CALL_DEPTH, consume_step};
use crate::ast::expr::{BinaryOp, Expr, ExprPos, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

const INVALID: &str = "expression is not an integer constant expression";

/// Environment for constant expression evaluation.
#[derive(Clone, Copy, Default)]
pub struct ConstexprEnv<'a> {
    pub struct_sizes: Option<&'a HashMap<String, usize>>,
    pub constants: Option<&'a HashMap<String, i128>>,
    pub pack_lengths: Option<&'a HashMap<String, usize>>,
    pub struct_aligns: Option<&'a HashMap<String, usize>>,
    pub pointers: Option<&'a HashMap<String, super::constexpr_value::ConstPointer>>,
    pub floats: Option<&'a HashMap<String, f64>>,
    pub locals: Option<&'a super::constexpr_bindings::Bindings>,
    pub sema: Option<&'a super::Sema>,
    /// Shared evaluation budget. C++17 [implimits] recommends at least 512
    /// nested constexpr calls and 1,048,576 full-expressions.
    pub steps: Option<&'a std::cell::Cell<u64>>,
    pub call_depth: u16,
}

pub(crate) fn convert_integral_constant(
    value: i128,
    ty: &Type,
    struct_sizes: &HashMap<String, usize>,
) -> i128 {
    if matches!(ty.strip_const(), Type::Bool) {
        return i128::from(value != 0);
    }
    let shift = 128 - ty.size_of(struct_sizes) * 8;
    if ty.is_signed() {
        (value << shift) >> shift
    } else {
        (((value as u128) << shift) >> shift) as i128
    }
}

/// Evaluates an expression as an integral constant expression.
pub fn eval_integral_constexpr(
    expr: &Expr,
    struct_sizes: Option<&HashMap<String, usize>>,
) -> Result<i128, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes,
        steps: Some(&steps),
        ..Default::default()
    };
    eval_integral_constexpr_with_env(expr, env)
}

/// Evaluates a constant expression with optional struct sizes, constants, and pack lengths.
pub fn eval_constexpr_with_context(
    expr: &Expr,
    struct_sizes: Option<&HashMap<String, usize>>,
    constants: Option<&HashMap<String, i128>>,
    pack_lengths: Option<&HashMap<String, usize>>,
) -> Result<i128, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes,
        constants,
        pack_lengths,
        steps: Some(&steps),
        ..Default::default()
    };
    eval_integral_constexpr_with_env(expr, env)
}

/// Evaluates a constant expression with access to semantic state.
pub fn eval_constexpr_with_sema(
    expr: &Expr,
    sema: &super::Sema,
    constants: Option<&HashMap<String, i128>>,
) -> Result<i128, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes: Some(&sema.struct_sizes),
        constants,
        struct_aligns: Some(&sema.struct_aligns),
        pointers: Some(&sema.static_pointer_values),
        floats: Some(&sema.static_float_values),
        sema: Some(sema),
        steps: Some(&steps),
        ..Default::default()
    };
    eval_integral_constexpr_with_env(expr, env)
}

/// Evaluates a constant expression with a template argument mapping.
pub fn eval_constexpr_with_mapping(
    expr: &Expr,
    struct_sizes: Option<&HashMap<String, usize>>,
    mapping: &HashMap<String, super::pack_expansion::TemplateArg>,
) -> Result<i128, CompileError> {
    let mut constants = HashMap::new();
    let mut pack_lengths = HashMap::new();
    for (k, v) in mapping {
        match v {
            super::pack_expansion::TemplateArg::NonType(n)
            | super::pack_expansion::TemplateArg::TypedNonType(n, _) => {
                constants.insert(k.clone(), *n);
            }
            super::pack_expansion::TemplateArg::TypePack(types) => {
                pack_lengths.insert(k.clone(), types.len());
            }
            super::pack_expansion::TemplateArg::NonTypePack(vals) => {
                pack_lengths.insert(k.clone(), vals.len());
            }
            _ => {}
        }
    }
    eval_constexpr_with_context(expr, struct_sizes, Some(&constants), Some(&pack_lengths))
}

/// Evaluates an expression as an integral constant expression with non-type template parameters or constants.
pub fn eval_integral_constexpr_with_env(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    consume_step(expr, env)?;
    match expr {
        Expr::IntLiteral(val, _) => Ok(*val as i128),
        Expr::BoolLiteral(b) => Ok(if *b { 1 } else { 0 }),
        Expr::CharLiteral(c) => Ok(*c as i128),
        Expr::Identifier(name) => {
            super::constexpr_value::lookup_identifier_constant(name, expr, env)
        }
        Expr::Unary {
            op,
            expr: inner,
            pos,
        } => eval_unary_op(*op, inner, *pos, env),
        Expr::Binary {
            op,
            left,
            right,
            pos,
        } => eval_binary_op(*op, left, right, *pos, env),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            let c = eval_integral_constexpr_with_env(cond, env)?;
            if c != 0 {
                eval_integral_constexpr_with_env(then_expr, env)
            } else {
                eval_integral_constexpr_with_env(else_expr, env)
            }
        }
        Expr::Cast {
            target_type,
            expr: inner,
            ..
        } if target_type.is_integer() => {
            let value = eval_integral_constexpr_with_env(inner, env).or_else(|_| {
                super::constexpr_float::eval_float(inner, env).map(|value| value as i64 as i128)
            })?;
            Ok(convert_integral_constant(
                value,
                target_type,
                env.struct_sizes.unwrap_or(&HashMap::new()),
            ))
        }
        Expr::Cast { expr: inner, .. } => eval_integral_constexpr_with_env(inner, env),
        Expr::Call { callee, args, .. } if env.call_depth < MAX_CONSTEXPR_CALL_DEPTH => {
            super::constexpr_call::eval_constexpr_call(callee, args, env)
        }
        Expr::SizeofType(..)
        | Expr::AlignofType(..)
        | Expr::SizeofExpr(..)
        | Expr::SizeofPack { .. }
        | Expr::ArraySubscript { .. }
        | Expr::MemberAccess { .. }
        | Expr::Noexcept(..) => eval_query_constexpr(expr, env),
        _ => {
            let pos = expr.pos();
            Err(CompileError::new(
                "expression is not an integer constant expression",
                pos.line,
                pos.col,
            ))
        }
    }
}

fn eval_sizeof_type(ty: &Type, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    if let Some(sema) = env.sema
        && (matches!(ty, Type::TemplateInstance { .. })
            || matches!(ty, Type::Struct(name) if name.contains('<')))
    {
        let mut probe = sema.clone();
        let mut ty = ty.clone();
        if probe.resolve_sizeof_variable_template(&mut ty, (sema.current_line, sema.current_col))? {
            return Ok(ty.size_of(&probe.struct_sizes) as i128);
        }
    }
    let empty = HashMap::new();
    Ok(ty.size_of(env.struct_sizes.unwrap_or(&empty)) as i128)
}

fn eval_query_constexpr(expr: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    match expr {
        Expr::SizeofType(ty) => eval_sizeof_type(ty, env),
        Expr::AlignofType(ty) => {
            let empty = HashMap::new();
            let aligns = env.struct_aligns.unwrap_or(&empty);
            Ok(ty.align_of(aligns) as i128)
        }
        Expr::ArraySubscript { array, index, .. } => {
            let (object_key, field_prefix) = match &**array {
                Expr::Identifier(name) => (name.clone(), String::new()),
                Expr::MemberAccess { object, member, .. } => {
                    let Expr::Identifier(name) = &**object else {
                        let pos = expr.pos();
                        return Err(CompileError::new(INVALID, pos.line, pos.col));
                    };
                    (name.clone(), member.clone())
                }
                _ => {
                    let pos = expr.pos();
                    return Err(CompileError::new(INVALID, pos.line, pos.col));
                }
            };
            let index = eval_integral_constexpr_with_env(index, env)?;
            env.sema
                .and_then(|sema| sema.static_object_values.get(object_key.as_str()))
                .and_then(|values| values.get(&format!("{}[{}]", field_prefix, index)))
                .copied()
                .ok_or_else(|| {
                    let pos = expr.pos();
                    CompileError::new(INVALID, pos.line, pos.col)
                })
        }
        Expr::SizeofExpr(inner) => eval_sizeof_expr(inner, env.struct_sizes),
        Expr::SizeofPack { name, pos } => {
            if let Some(len) = env.pack_lengths.and_then(|p| p.get(name)) {
                Ok(*len as i128)
            } else {
                Err(CompileError::new(
                    format!("'{name}' does not refer to the name of a parameter pack"),
                    pos.line,
                    pos.col,
                ))
            }
        }
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => env
            .constants
            .and_then(|constants| constants.get(member))
            .copied()
            .ok_or_else(|| {
                let pos = expr.pos();
                CompileError::new(INVALID, pos.line, pos.col)
            }),
        Expr::MemberAccess {
            object,
            member,
            is_arrow: false,
            pos,
        } => super::constexpr_value::eval_member_constexpr(object, member, *pos, env),
        Expr::Noexcept(inner, pos) => {
            if let Some(sema) = env.sema {
                let is_nothrow = sema.eval_noexcept_operand(inner, (pos.line, pos.col))?;
                Ok(if is_nothrow { 1 } else { 0 })
            } else if requires_sema_for_noexcept(inner) {
                Err(CompileError::new(
                    "expression is not an integer constant expression",
                    pos.line,
                    pos.col,
                ))
            } else {
                Ok(1)
            }
        }
        _ => Err(CompileError::new(
            "expression is not an integer constant expression",
            expr.pos().line,
            expr.pos().col,
        )),
    }
}

fn eval_unary_op(
    op: UnaryOp,
    inner: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if op == UnaryOp::Deref {
        return super::constexpr_value::eval_deref(inner, env);
    }
    let val = eval_integral_constexpr_with_env(inner, env)?;
    let integer_result = |value| {
        Ok(wrap_unsigned(
            value,
            constant_type(inner, env.sema).map(|ty| ty.integer_promotion()),
        ))
    };
    match op {
        UnaryOp::Plus => integer_result(val),
        UnaryOp::Neg => integer_result(-val),
        UnaryOp::Not => Ok(if val == 0 { 1 } else { 0 }),
        UnaryOp::BitNot => integer_result(!val),
        _ => Err(CompileError::new(
            "unsupported unary operator in constant expression",
            pos.line,
            pos.col,
        )),
    }
}

fn eval_binary_op(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    pos: ExprPos,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let Some(value) = super::constexpr_value::eval_pointer_binary(op, left, right, pos, env)? {
        return Ok(value);
    }
    // [expr.log.and]/[expr.log.or]: the right operand is not evaluated when
    // the left operand already decides the result. Comma evaluates both.
    if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
        let l = eval_integral_constexpr_with_env(left, env)?;
        let decided = match op {
            BinaryOp::LogicalAnd => l == 0,
            _ => l != 0,
        };
        if decided {
            return Ok(i128::from(op == BinaryOp::LogicalOr));
        }
        return Ok(i128::from(
            eval_integral_constexpr_with_env(right, env)? != 0,
        ));
    }
    let l = eval_integral_constexpr_with_env(left, env)?;
    let r = eval_integral_constexpr_with_env(right, env)?;
    if op == BinaryOp::Comma {
        return eval_binary_values(op, l, r, pos);
    }
    let (Some(lty), Some(rty)) = (
        constant_type(left, env.sema),
        constant_type(right, env.sema),
    ) else {
        return eval_binary_values(op, l, r, pos);
    };
    let shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
    let ty = if shift {
        lty.integer_promotion()
    } else {
        lty.usual_arithmetic_conversion(&rty)
    };
    if ty.is_signed() {
        return eval_binary_values(op, l, r, pos);
    }
    let convert = |value| convert_integral_constant(value, &ty, &HashMap::new());
    let r = if shift { r } else { convert(r) };
    eval_binary_values(op, convert(l), r, pos).map(convert)
}

pub(crate) use super::constexpr_types::{constant_type, typed_nontype_arg};

fn wrap_unsigned(value: i128, ty: Option<Type>) -> i128 {
    ty.filter(|ty| !ty.is_signed()).map_or(value, |ty| {
        convert_integral_constant(value, &ty, &HashMap::new())
    })
}

fn check_div_rem(l: i128, r: i128, pos: ExprPos) -> Result<(), CompileError> {
    if r == 0 {
        return Err(CompileError::new(
            "division by zero in constant expression",
            pos.line,
            pos.col,
        ));
    }
    if l == i128::MIN && r == -1 {
        return Err(CompileError::new(
            "integer overflow in constant expression division",
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

fn check_shift_count(r: i128, pos: ExprPos) -> Result<u32, CompileError> {
    if !(0..128).contains(&r) {
        return Err(CompileError::new(
            "shift count out of range in constant expression",
            pos.line,
            pos.col,
        ));
    }
    Ok(r as u32)
}

pub(super) fn eval_binary_values(
    op: BinaryOp,
    l: i128,
    r: i128,
    pos: ExprPos,
) -> Result<i128, CompileError> {
    match op {
        BinaryOp::Add => Ok(l.wrapping_add(r)),
        BinaryOp::Sub => Ok(l.wrapping_sub(r)),
        BinaryOp::Mul => Ok(l.wrapping_mul(r)),
        BinaryOp::Div => {
            check_div_rem(l, r, pos)?;
            Ok(l / r)
        }
        BinaryOp::Rem => {
            check_div_rem(l, r, pos)?;
            Ok(l % r)
        }
        BinaryOp::BitAnd => Ok(l & r),
        BinaryOp::BitOr => Ok(l | r),
        BinaryOp::BitXor => Ok(l ^ r),
        BinaryOp::Shl => Ok(l.wrapping_shl(check_shift_count(r, pos)?)),
        BinaryOp::Shr => Ok(l.wrapping_shr(check_shift_count(r, pos)?)),
        BinaryOp::LogicalAnd => Ok(if l != 0 && r != 0 { 1 } else { 0 }),
        BinaryOp::LogicalOr => Ok(if l != 0 || r != 0 { 1 } else { 0 }),
        BinaryOp::Eq => Ok(if l == r { 1 } else { 0 }),
        BinaryOp::Ne => Ok(if l != r { 1 } else { 0 }),
        BinaryOp::Lt => Ok(if l < r { 1 } else { 0 }),
        BinaryOp::Le => Ok(if l <= r { 1 } else { 0 }),
        BinaryOp::Gt => Ok(if l > r { 1 } else { 0 }),
        BinaryOp::Ge => Ok(if l >= r { 1 } else { 0 }),
        BinaryOp::Comma => Ok(r),
        BinaryOp::DotStar | BinaryOp::ArrowStar => Err(CompileError::new(
            "pointer-to-member operations are not supported in constant expressions",
            pos.line,
            pos.col,
        )),
    }
}

fn eval_sizeof_expr(
    inner: &Expr,
    struct_sizes: Option<&HashMap<String, usize>>,
) -> Result<i128, CompileError> {
    let empty = HashMap::new();
    let sizes = struct_sizes.unwrap_or(&empty);
    match inner {
        Expr::IntLiteral(_, ty) => Ok(ty.size_of(sizes) as i128),
        Expr::FloatLiteral(_, ty) => Ok(ty.size_of(sizes) as i128),
        Expr::BoolLiteral(_) => Ok(Type::Bool.size_of(sizes) as i128),
        Expr::CharLiteral(_) => Ok(Type::Char.size_of(sizes) as i128),
        Expr::StringLiteral(s) => Ok((s.len() + 1) as i128),
        _ => Err(CompileError::new(
            "unsupported expression in sizeof constant evaluation",
            0,
            0,
        )),
    }
}

fn requires_sema_for_noexcept(expr: &Expr) -> bool {
    match expr {
        Expr::IntLiteral(..)
        | Expr::FloatLiteral(..)
        | Expr::BoolLiteral(..)
        | Expr::CharLiteral(..)
        | Expr::StringLiteral(..) => false,
        Expr::Noexcept(inner, _)
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. } => requires_sema_for_noexcept(inner),
        Expr::Binary { left, right, .. } => {
            requires_sema_for_noexcept(left) || requires_sema_for_noexcept(right)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            requires_sema_for_noexcept(cond)
                || requires_sema_for_noexcept(then_expr)
                || requires_sema_for_noexcept(else_expr)
        }
        _ => true,
    }
}

pub(crate) use super::constexpr_types::integral_template_argument;

pub(super) fn eval_constexpr_with_env_query_index(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i64, CompileError> {
    eval_integral_constexpr_with_env(expr, env).map(|value| value as i64)
}
