use super::assignment::{
    eval_assign, eval_compound_assign, eval_increment, eval_integral_cast, eval_ternary,
};
use super::locals::lookup_identifier_constant;
use super::operators::{eval_binary_op, eval_unary_op};
use super::values::{MAX_CONSTEXPR_CALL_DEPTH, consume_step};
use crate::ast::expr::{Expr, UnaryOp};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;

pub(crate) const INVALID: &str = "expression is not an integer constant expression";

/// Environment for constant expression evaluation.
#[derive(Clone, Copy, Default)]
pub struct ConstexprEnv<'a> {
    pub struct_sizes: Option<&'a HashMap<String, usize>>,
    pub constants: Option<&'a HashMap<String, i128>>,
    pub pack_lengths: Option<&'a HashMap<String, usize>>,
    pub struct_aligns: Option<&'a HashMap<String, usize>>,
    pub pointers: Option<&'a HashMap<String, super::values::ConstPointer>>,
    pub floats: Option<&'a HashMap<String, f64>>,
    /// Mutable local frame. Assignments in value contexts write here, and all
    /// local reads go through it so later operands observe earlier side effects.
    pub locals: Option<&'a std::cell::RefCell<super::bindings::Bindings>>,
    pub(crate) heap: Option<&'a std::cell::RefCell<super::heap::ConstHeap>>,
    pub(crate) frame: Option<&'a std::cell::RefCell<super::bindings::LocalFrame>>,
    pub sema: Option<&'a Sema>,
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

    pub(crate) fn local_pointer(&self, name: &str) -> Option<super::values::ConstPointer> {
        self.locals?.borrow().pointers.get(name).cloned()
    }

    pub(crate) fn local_ref(&self, name: &str) -> Option<super::values::ConstPointer> {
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
        value: super::values::ConstPointer,
    ) -> Result<(), CompileError> {
        let Some(frame) = self.locals else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        frame.borrow_mut().pointers.insert(name.to_string(), value);
        Ok(())
    }

    pub(crate) fn slot_object_id(&self, name: &str) -> Option<super::heap::ObjectId> {
        self.frame?.borrow().scopes.lookup(name)
    }

    pub(crate) fn slot_int(&self, place: &super::heap::Place) -> Option<i128> {
        self.heap?.borrow().read_int(place)
    }
}

#[allow(dead_code)]
impl ConstexprEnv<'_> {
    pub(crate) fn slot_float(&self, place: &super::heap::Place) -> Option<f64> {
        self.heap?.borrow().read_float(place)
    }

    pub(crate) fn slot_pointer(
        &self,
        place: &super::heap::Place,
    ) -> Option<super::values::ConstPointer> {
        self.heap?.borrow().read_pointer(place)
    }

    pub(crate) fn slot_ref(&self, place: &super::heap::Place) -> Option<super::heap::Place> {
        let heap = self.heap?.borrow();
        let slot_id = if let Some((last, prefix)) = place.path.split_last() {
            let parent = super::heap::Place {
                root: place.root,
                path: prefix.to_vec(),
                const_access: place.const_access,
            };
            let (parent_id, _) = heap.resolve(&parent)?;
            let parent_slot = heap.get(parent_id)?;
            match (last, &parent_slot.value) {
                (
                    super::heap::PlaceStep::Field(name),
                    super::heap::ConstValue::Struct { fields, .. },
                ) => *fields.get(name)?,
                _ => return None,
            }
        } else {
            place.root
        };
        match &heap.get(slot_id)?.value {
            super::heap::ConstValue::Ref(target) => Some(target.clone()),
            _ => None,
        }
    }

    pub(crate) fn slot_type(&self, place: &super::heap::Place) -> Option<Type> {
        let heap = self.heap?.borrow();
        let (id, is_const) = heap.resolve(place)?;
        let ty = heap.get(id)?.ty.clone();
        Some(if is_const && !ty.is_const() {
            Type::Const(Box::new(ty))
        } else {
            ty
        })
    }

    pub(crate) fn write_place_int(
        &self,
        place: &super::heap::Place,
        value: i128,
    ) -> Result<(), CompileError> {
        let Some(heap) = self.heap else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        if heap.borrow_mut().write_int(place, value) {
            Ok(())
        } else {
            Err(CompileError::new(INVALID, 0, 0))
        }
    }

    pub(crate) fn write_place_float(
        &self,
        place: &super::heap::Place,
        value: f64,
    ) -> Result<(), CompileError> {
        let Some(heap) = self.heap else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        if heap.borrow_mut().write_float(place, value) {
            Ok(())
        } else {
            Err(CompileError::new(INVALID, 0, 0))
        }
    }

    pub(crate) fn write_place_pointer(
        &self,
        place: &super::heap::Place,
        value: super::values::ConstPointer,
    ) -> Result<(), CompileError> {
        let Some(heap) = self.heap else {
            return Err(CompileError::new(INVALID, 0, 0));
        };
        if heap.borrow_mut().write_pointer(place, value) {
            Ok(())
        } else {
            Err(CompileError::new(INVALID, 0, 0))
        }
    }

    pub(crate) fn alloc_slot(
        &self,
        ty: Type,
        is_mutable_member: bool,
        value: super::heap::ConstValue,
    ) -> Option<super::heap::ObjectId> {
        self.heap?.borrow_mut().alloc(ty, is_mutable_member, value)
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
    sema: &Sema,
    constants: Option<&HashMap<String, i128>>,
) -> Result<i128, CompileError> {
    eval_constexpr_with_sema_and_floats(expr, sema, constants, &sema.static_float_values, None)
}

/// Like `eval_constexpr_with_sema`, but with an explicit floating table so
/// local constexpr values can participate in casts and comparisons, and an
/// enclosing namespace for unqualified constant names.
pub fn eval_constexpr_with_sema_and_floats(
    expr: &Expr,
    sema: &Sema,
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
    mapping: &HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
) -> Result<i128, CompileError> {
    let mut constants = HashMap::default();
    let mut pack_lengths = HashMap::default();
    for (k, v) in mapping {
        match v {
            crate::sema::templates::packs::expand::TemplateArg::NonType(n)
            | crate::sema::templates::packs::expand::TemplateArg::TypedNonType(n, _) => {
                constants.insert(k.clone(), *n);
            }
            crate::sema::templates::packs::expand::TemplateArg::TypePack(types) => {
                pack_lengths.insert(k.clone(), types.len());
            }
            crate::sema::templates::packs::expand::TemplateArg::NonTypePack(vals) => {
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
        Expr::IntLiteral(val, _) => Ok(*val),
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
            if let Some(value) = eval_builtin_intrinsic(callee, args, env)? {
                return Ok(value);
            }
            super::calls::eval_constexpr_call(callee, args, env)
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

fn checked_sizeof_i128(
    ty: &Type,
    struct_sizes: &HashMap<String, usize>,
    line: usize,
    col: usize,
) -> Result<i128, CompileError> {
    ty.checked_size_of(struct_sizes)
        .map(|s| s as i128)
        .ok_or_else(|| {
            let name = ty
                .base_record_name()
                .map_or_else(|| ty.to_c_type(), str::to_owned);
            CompileError::incomplete_type(
                name,
                format!(
                    "invalid application of 'sizeof' to an incomplete type '{}'",
                    ty.to_c_type()
                ),
                line,
                col,
            )
        })
}

fn eval_sizeof_type(ty: &Type, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    if let Some(sema) = env.sema
        && (matches!(ty, Type::TemplateInstance { .. })
            || matches!(ty, Type::Struct(name) if name.contains('<')))
    {
        let mut probe = sema.clone();
        let mut ty = ty.clone();
        if !probe
            .resolve_sizeof_variable_template(&mut ty, (sema.current_line, sema.current_col))?
        {
            probe.resolve_and_instantiate_type(&mut ty, sema.current_line, sema.current_col)?;
            probe.complete_object_type(&mut ty, sema.current_line, sema.current_col)?;
        }
        return checked_sizeof_i128(
            &ty,
            &probe.struct_sizes,
            sema.current_line,
            sema.current_col,
        );
    }
    let empty = HashMap::default();
    checked_sizeof_i128(ty, env.struct_sizes.unwrap_or(&empty), 0, 0)
}

fn eval_query_constexpr(expr: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    match expr {
        Expr::SizeofType(ty) => eval_sizeof_type(ty, env),
        Expr::AlignofType(ty) => {
            let empty = HashMap::default();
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
            probe.complete_object_type(&mut resolved, sema.current_line, sema.current_col)?;
            let is_empty = probe.is_empty_type(&resolved, (sema.current_line, sema.current_col))?;
            Ok(i128::from(is_empty))
        }
        Expr::ArraySubscript { .. } => super::values::eval_array_subscript(expr, env),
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
        Expr::MemberAccess { object, member, .. }
            if matches!(&**object, Expr::This) && (env.heap.is_none() || env.frame.is_none()) =>
        {
            env.local_int(&format!("this.{member}")).ok_or_else(|| {
                let pos = expr.pos();
                CompileError::new(INVALID, pos.line, pos.col)
            })
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            pos,
        } => super::values::eval_member_constexpr(object, member, *is_arrow, *pos, env),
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

pub(crate) use super::types::{constant_type, typed_nontype_arg};

fn eval_sizeof_expr(inner: &Expr, env: ConstexprEnv<'_>) -> Result<i128, CompileError> {
    let empty = HashMap::default();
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
                if let Ok(mut ty) = probe.analyze_unevaluated_expr(&mut expr_clone) {
                    let _ =
                        probe.complete_object_type(&mut ty, sema.current_line, sema.current_col);
                    if let Some(size) = ty.checked_size_of(&probe.struct_sizes) {
                        return Ok(size as i128);
                    }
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

pub(crate) use super::types::integral_template_argument;

pub(in crate::sema) fn eval_constexpr_with_env_query_index(
    expr: &Expr,
    env: ConstexprEnv<'_>,
) -> Result<i64, CompileError> {
    eval_integral_constexpr_with_env(expr, env).map(|value| value as i64)
}

/// Evaluates an integer-valued compiler intrinsic call.
pub(super) fn eval_builtin_intrinsic(
    callee: &Expr,
    args: &[Expr],
    env: ConstexprEnv<'_>,
) -> Result<Option<i128>, CompileError> {
    let Expr::Identifier(name) = callee else {
        return Ok(None);
    };
    if name == "__builtin_ctzg" {
        return eval_builtin_ctzg(args, env, callee.pos()).map(Some);
    }
    if name == "__builtin_mul_overflow" {
        return eval_builtin_mul_overflow(args, env, callee.pos()).map(Some);
    }
    if !args.is_empty() {
        return Ok(None);
    }
    let Some(sema) = env.sema else {
        return Ok(None);
    };
    if Sema::is_trait_query(name) {
        let mut probe = sema.clone();
        probe.complete_trait_query_types(name, (sema.current_line, sema.current_col))?;
        return Ok(probe.type_trait_builtin_value(name).map(i128::from));
    }
    Ok(sema
        .type_trait_builtin_value(name)
        .map(i128::from)
        .or_else(|| sema.type_trait_builtin_int_value(name).map(i128::from)))
}

pub(crate) fn unwrap_enum_type(ty: &Type) -> &Type {
    let mut cur = ty.strip_const();
    while let Type::Enum(e) = cur {
        cur = e.underlying.strip_const();
    }
    cur
}

fn eval_builtin_ctzg(
    args: &[Expr],
    env: ConstexprEnv<'_>,
    pos: crate::ast::expr::ExprPos,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    let arg_types: Option<Vec<Type>> = args
        .iter()
        .map(|arg| super::types::local_expression_type(arg, env))
        .collect();
    let arg_types = arg_types.ok_or_else(invalid)?;
    Sema::validate_ctzg_args(&arg_types).map_err(|msg| CompileError::new(msg, pos.line, pos.col))?;
    let clean_arg0 = arg_types[0].strip_reference().strip_const();
    let empty = HashMap::default();
    let sizes = env.struct_sizes.unwrap_or(&empty);
    let value = convert_integral_constant(
        eval_integral_constexpr_with_env(&args[0], env)?,
        clean_arg0,
        sizes,
    );
    let is_64 = clean_arg0.is_i64();
    let (is_zero, count) = if is_64 {
        let v = value as u64;
        (v == 0, v.trailing_zeros())
    } else {
        let v = value as u32;
        (v == 0, v.trailing_zeros())
    };
    if args.len() == 2 {
        let default_val = eval_integral_constexpr_with_env(&args[1], env)?;
        if is_zero {
            return Ok(convert_integral_constant(default_val, &Type::Int, sizes));
        }
    }
    Ok(i128::from(count))
}

fn eval_builtin_mul_overflow(
    args: &[Expr],
    env: ConstexprEnv<'_>,
    pos: crate::ast::expr::ExprPos,
) -> Result<i128, CompileError> {
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    if args.len() != 3 {
        return Err(CompileError::new(
            "__builtin_mul_overflow requires 3 arguments",
            pos.line,
            pos.col,
        ));
    }
    let (a_ty, b_ty, p_ty) = (
        super::types::local_expression_type(&args[0], env).ok_or_else(invalid)?,
        super::types::local_expression_type(&args[1], env).ok_or_else(invalid)?,
        super::types::local_expression_type(&args[2], env).ok_or_else(invalid)?,
    );
    Sema::validate_mul_overflow_args(&[a_ty.clone(), b_ty.clone(), p_ty])
        .map_err(|msg| CompileError::new(msg, pos.line, pos.col))?;
    let empty = HashMap::default();
    let sizes = env.struct_sizes.unwrap_or(&empty);
    let a = convert_integral_constant(eval_integral_constexpr_with_env(&args[0], env)?, &a_ty, sizes);
    let b = convert_integral_constant(eval_integral_constexpr_with_env(&args[1], env)?, &b_ty, sizes);
    let ptr = super::values::ConstPointer::from_expr(&args[2], &env).ok_or_else(invalid)?;
    let target_key = super::values::pointer_target_key(&ptr, env)
        .or_else(|| match &ptr {
            // Uninitialized locals have a recorded type before their first
            // write, so `pointer_target_key` does not find them yet.
            super::values::ConstPointer::Object(name, 0)
                if env
                    .locals
                    .is_some_and(|frame| frame.borrow().types.contains_key(name)) =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .ok_or_else(invalid)?;
    // `identifier_type` strips top-level const, so verify the underlying
    // binding (and member path, respecting `mutable`) is writable.
    if let Some(frame) = env.locals {
        let frame = frame.borrow();
        let mut segments = target_key.split('.');
        let root_name = segments.next().unwrap_or(target_key.as_str());
        let root_key = root_name.split('[').next().unwrap_or(root_name);
        // Resolve the root variable directly from args[2] first so distinct
        // pointer parameters aliasing the same `&target` keep their own constness.
        let mut base_expr = &args[2];
        loop {
            match base_expr {
                Expr::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::Deref,
                    expr: inner,
                    ..
                }
                | Expr::Cast { expr: inner, .. } => base_expr = inner,
                Expr::MemberAccess { object: inner, .. } => base_expr = inner,
                Expr::ArraySubscript { array: inner, .. } => base_expr = inner,
                _ => break,
            }
        }
        let expr_root_ty = if let Expr::Identifier(name) = base_expr {
            // Only use `base_expr`'s type when `target_key` actually refers to
            // that variable (not an unrelated referent reached via `const Outer { int* p; }`).
            let matches_base = root_key == name
                || root_key == format!("&{name}")
                || frame.pointers.get(name).is_some_and(|ptr| {
                    matches!(ptr, super::values::ConstPointer::Object(obj, _) if obj == root_key)
                });
            matches_base
                .then(|| frame.types.get(name).cloned())
                .flatten()
        } else {
            None
        };
        let root_ty = expr_root_ty.or_else(|| frame.types.get(root_key).cloned());
        if let Some(root_ty) = root_ty {
            let mut cur_ty = root_ty.strip_reference().clone();
            let mut is_const = cur_ty.is_const();
            if cur_ty.strip_const().is_pointer()
                && let Some(pointee) = cur_ty.deref_type()
            {
                cur_ty = pointee.clone();
                is_const = cur_ty.is_const();
            } else if root_name.contains('[')
                && let Some(elem) = cur_ty.deref_type()
            {
                let elem_const = is_const || elem.is_const();
                cur_ty = elem.clone();
                is_const = elem_const;
            }
            for seg in segments {
                let field_name = seg.split('[').next().unwrap_or(seg);
                let Type::Struct(class) = cur_ty.strip_reference().strip_const() else {
                    break;
                };
                let Some(field) = env
                    .sema
                    .and_then(|sema| sema.struct_layouts.get(class))
                    .and_then(|layout| layout.fields.iter().find(|f| f.name == field_name))
                else {
                    break;
                };
                let is_ref = field.ty.is_reference();
                let mut field_ty = field.ty.strip_reference().clone();
                let mut field_const = field_ty.is_const();
                if seg.contains('[')
                    && let Some(elem) = field_ty.deref_type()
                {
                    field_const = field_const || elem.is_const();
                    field_ty = elem.clone();
                }
                is_const = if is_ref {
                    field_const
                } else {
                    (is_const && !field.is_mutable) || field_const
                };
                cur_ty = field_ty;
            }
            if is_const {
                return Err(CompileError::new(
                    "__builtin_mul_overflow requires a pointer to a non-const integer as its third argument",
                    pos.line,
                    pos.col,
                ));
            }
        }
    }
    let res_ty = match super::types::local_expression_type(&args[2], env) {
        Some(Type::Pointer(inner)) => inner.strip_const().clone(),
        _ => {
            let frame = env.locals.ok_or_else(invalid)?.borrow();
            let base_name = target_key
                .split_once('[')
                .map_or(target_key.as_str(), |(base, _)| base);
            let ty = frame.types.get(base_name).ok_or_else(invalid)?;
            if target_key.contains('[') {
                ty.deref_type().ok_or_else(invalid)?.strip_const().clone()
            } else {
                ty.strip_reference().strip_const().clone()
            }
        }
    };
    let (min, max) = crate::ast::types::integer_range(unwrap_enum_type(&res_ty))
        .ok_or_else(invalid)?;
    let a_abs = a.unsigned_abs();
    let b_abs = b.unsigned_abs();
    let (mag, mag_ov) = a_abs.overflowing_mul(b_abs);
    let is_neg = (a < 0) != (b < 0) && a_abs != 0 && b_abs != 0;
    let (overflow, wrapped_u128) = if mag_ov {
        (true, if is_neg { mag.wrapping_neg() } else { mag })
    } else if is_neg {
        (mag > min.unsigned_abs(), mag.wrapping_neg())
    } else {
        (mag > max as u128, mag)
    };
    let wrapped = if matches!(unwrap_enum_type(&res_ty), Type::Bool) {
        i128::from(wrapped_u128 & 1 != 0)
    } else {
        convert_integral_constant(wrapped_u128 as i128, &res_ty, sizes)
    };
    env.write_int(&target_key, wrapped)?;
    Ok(i128::from(overflow))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> HashMap<String, usize> {
        HashMap::default()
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
