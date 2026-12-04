use super::constexpr_assign::{
    eval_assign, eval_compound_assign, eval_increment, eval_integral_cast, eval_ternary,
};
use super::constexpr_ops::{eval_binary_op, eval_unary_op};
use super::constexpr_value::{MAX_CONSTEXPR_CALL_DEPTH, consume_step};
use crate::ast::expr::{Expr, UnaryOp};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(crate) const INVALID: &str = "expression is not an integer constant expression";

/// Environment for constant expression evaluation.
#[derive(Clone, Copy, Default)]
pub struct ConstexprEnv<'a> {
    pub struct_sizes: Option<&'a HashMap<String, usize>>,
    pub constants: Option<&'a HashMap<String, i128>>,
    pub pack_lengths: Option<&'a HashMap<String, usize>>,
    pub struct_aligns: Option<&'a HashMap<String, usize>>,
    pub pointers: Option<&'a HashMap<String, super::constexpr_value::ConstPointer>>,
    pub floats: Option<&'a HashMap<String, f64>>,
    /// Mutable local frame. Assignments in value contexts write here, and all
    /// local reads go through it so later operands observe earlier side effects.
    pub locals: Option<&'a std::cell::RefCell<super::constexpr_bindings::Bindings>>,
    pub sema: Option<&'a super::Sema>,
    /// Enclosing member function's class, so unqualified calls and `this->`
    /// calls resolve to members of the same object.
    pub current_class: Option<&'a str>,
    pub namespace: Option<&'a str>,
    /// Shared evaluation budget. C++17 [implimits] recommends at least 512
    /// nested constexpr calls and 1,048,576 full-expressions.
    pub steps: Option<&'a std::cell::Cell<u64>>,
    pub call_depth: u16,
}

impl ConstexprEnv<'_> {
    pub(crate) fn local_int(&self, name: &str) -> Option<i128> {
        self.locals?.borrow().int_value(name)
    }

    pub(crate) fn local_pointer(&self, name: &str) -> Option<super::constexpr_value::ConstPointer> {
        self.locals?.borrow().pointers.get(name).cloned()
    }

    pub(crate) fn local_ref(&self, name: &str) -> Option<super::constexpr_value::ConstPointer> {
        self.locals?.borrow().refs.get(name).cloned()
    }

    pub(crate) fn local_float(&self, name: &str) -> Option<f64> {
        self.locals?.borrow().floats.get(name).copied()
    }

    pub(crate) fn local_object(&self, name: &str) -> Option<String> {
        self.locals?.borrow().objects.get(name).cloned()
    }

    /// Records an assignment. Assignment is invalid outside a mutable frame,
    /// so callers that only read locals reject it rather than dropping it.
    pub(crate) fn write_int(&self, name: &str, value: i128) -> Result<(), CompileError> {
        let Some(frame) = self.locals else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        let mut frame = frame.borrow_mut();
        let key = frame.int_key(name).to_owned();
        frame.ints.insert(key, value);
        Ok(())
    }

    pub(crate) fn write_pointer(
        &self,
        name: &str,
        value: super::constexpr_value::ConstPointer,
    ) -> Result<(), CompileError> {
        let Some(frame) = self.locals else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        frame.borrow_mut().pointers.insert(name.to_string(), value);
        Ok(())
    }
}

pub(crate) fn convert_integral_constant(
    value: i128,
    ty: &Type,
    struct_sizes: &HashMap<String, usize>,
) -> i128 {
    let ty = ty.strip_const();
    // Non-integral types (notably an undeduced `auto` on a constexpr static
    // member) carry no width to truncate to; the value keeps its deduced type.
    if !ty.is_integer() {
        return value;
    }
    if matches!(ty, Type::Bool) {
        return i128::from(value != 0);
    }
    let bits = ty.size_of(struct_sizes) * 8;
    if bits == 0 || bits >= 128 {
        return value;
    }
    let shift = 128 - bits;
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
    eval_constexpr_with_sema_and_floats(expr, sema, constants, &sema.static_float_values, None)
}

/// Like `eval_constexpr_with_sema`, but with an explicit floating table so
/// local constexpr values can participate in casts and comparisons, and an
/// enclosing namespace for unqualified constant names.
pub fn eval_constexpr_with_sema_and_floats(
    expr: &Expr,
    sema: &super::Sema,
    constants: Option<&HashMap<String, i128>>,
    floats: &HashMap<String, f64>,
    namespace: Option<&str>,
) -> Result<i128, CompileError> {
    let steps = std::cell::Cell::new(0);
    let env = ConstexprEnv {
        struct_sizes: Some(&sema.struct_sizes),
        constants,
        struct_aligns: Some(&sema.struct_aligns),
        pointers: Some(&sema.static_pointer_values),
        floats: Some(floats),
        sema: Some(sema),
        namespace,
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
        Expr::Identifier(name) => lookup_identifier_constant(name, expr, env),
        Expr::Assign { target, value, .. } => eval_assign(expr, target, value, env),
        Expr::CompoundAssign {
            op, target, value, ..
        } => eval_compound_assign(*op, target, value, expr.pos(), env),
        Expr::Unary {
            op,
            expr: inner,
            pos,
        } if matches!(
            op,
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
        ) =>
        {
            eval_increment(*op, inner, *pos, env)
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
        } => eval_ternary(cond, then_expr, else_expr, env),
        Expr::Cast {
            target_type,
            expr: inner,
            ..
        } if target_type.is_integer() => eval_integral_cast(target_type, inner, env),
        Expr::Cast { expr: inner, .. } => eval_integral_constexpr_with_env(inner, env),
        Expr::Call { callee, args, .. } if env.call_depth < MAX_CONSTEXPR_CALL_DEPTH => {
            if let Expr::Identifier(name) = &**callee
                && args.is_empty()
                && let Some(value) = env
                    .sema
                    .and_then(|sema| sema.type_trait_builtin_value(name))
            {
                return Ok(i128::from(value));
            }
            super::constexpr_call::eval_constexpr_call(callee, args, env)
        }
        Expr::SizeofType(..)
        | Expr::AlignofType(..)
        | Expr::IsEmptyType(..)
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

fn lookup_identifier_constant(
    name: &str,
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i128, CompileError> {
    if let Some(value) = env
        .local_int(name)
        .or_else(|| env.local_int(&format!("this.{name}")))
        .or_else(|| {
            env.lookup_in_namespace(name, |key| {
                env.constants
                    .and_then(|values| values.get(key))
                    .copied()
                    .or_else(|| env.sema?.static_const_values.get(key).copied())
            })
        })
    {
        return Ok(value);
    }
    if let Some(sema) = env.sema {
        if let Some(cls) = env.current_class.or(sema.current_class.as_deref())
            && let Some(value) = sema.static_const_values.get(&format!("{cls}::{name}"))
        {
            return Ok(*value);
        }
        let plain = crate::name::QualifiedName::new(name).plain();
        if let Some(v) = sema
            .enum_values
            .get(name)
            .or_else(|| sema.enum_values.get(plain))
        {
            return Ok(i128::from(*v));
        }
    }
    let pos = expr.pos();
    Err(CompileError::new(INVALID, pos.line, pos.col))
}

fn eval_query_constexpr(expr: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    match expr {
        Expr::SizeofType(ty) => eval_sizeof_type(ty, env),
        Expr::AlignofType(ty) => {
            let empty = HashMap::new();
            let aligns = env.struct_aligns.unwrap_or(&empty);
            Ok(ty.align_of(aligns) as i128)
        }
        Expr::IsEmptyType(ty) => {
            let Some(sema) = env.sema else {
                return Err(CompileError::new(INVALID, 0, 0));
            };
            let mut probe = sema.clone();
            let mut resolved = ty.clone();
            probe.resolve_and_instantiate_type(
                &mut resolved,
                sema.current_line,
                sema.current_col,
            )?;
            let is_empty = probe.is_empty_type(&resolved, (sema.current_line, sema.current_col))?;
            Ok(i128::from(is_empty))
        }
        Expr::ArraySubscript { .. } => super::constexpr_value::eval_array_subscript(expr, env),
        Expr::SizeofExpr(inner) => eval_sizeof_expr(inner, env),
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
        Expr::MemberAccess { object, member, .. } if matches!(&**object, Expr::This) => {
            env.local_int(&format!("this.{member}")).ok_or_else(|| {
                let pos = expr.pos();
                CompileError::new(INVALID, pos.line, pos.col)
            })
        }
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

pub(crate) use super::constexpr_types::{constant_type, typed_nontype_arg};

fn eval_sizeof_expr(inner: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    let empty = HashMap::new();
    let sizes = env.struct_sizes.unwrap_or(&empty);
    match inner {
        Expr::IntLiteral(_, ty) | Expr::FloatLiteral(_, ty) => Ok(ty.size_of(sizes) as i128),
        Expr::BoolLiteral(_) => Ok(Type::Bool.size_of(sizes) as i128),
        Expr::CharLiteral(_) => Ok(Type::Char.size_of(sizes) as i128),
        Expr::StringLiteral(s) => Ok((s.len() + 1) as i128),
        _ => {
            if let Some(sema) = env.sema {
                let mut probe = sema.clone();
                let mut expr_clone = inner.clone();
                if let Ok(ty) = probe.analyze_unevaluated_expr(&mut expr_clone) {
                    return Ok(ty.size_of(&probe.struct_sizes) as i128);
                }
            }
            Err(CompileError::new(
                "unsupported expression in sizeof constant evaluation",
                0,
                0,
            ))
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> HashMap<String, usize> {
        HashMap::new()
    }

    #[test]
    fn truncates_integral_constants_to_target_width() {
        assert_eq!(
            convert_integral_constant(0x1_0000_0080, &Type::Int, &sizes()),
            128
        );
        assert_eq!(
            convert_integral_constant(-1, &Type::UnsignedChar, &sizes()),
            255
        );
        assert_eq!(convert_integral_constant(42, &Type::Bool, &sizes()), 1);
    }

    #[test]
    fn keeps_undeduced_auto_and_non_integral_values_unchanged() {
        let auto_ty = Type::Const(Box::new(Type::Auto));
        assert_eq!(
            convert_integral_constant(0x1_0000_0001, &auto_ty, &sizes()),
            0x1_0000_0001
        );
        let wide = Type::Array(Box::new(Type::Int), 64);
        assert_eq!(convert_integral_constant(7, &wide, &sizes()), 7);
    }
}
