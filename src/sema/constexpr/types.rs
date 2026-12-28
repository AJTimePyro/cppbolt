//! Type inference for constants folded into non-type template arguments.

use super::eval::convert_integral_constant;
use crate::ast::expr::{BinaryOp, Expr, UnaryOp};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::sema::Sema;
use crate::sema::templates::packs::expand::NULL_ARG_PREFIX;

pub(crate) fn constant_type(expr: &Expr, sema: Option<&Sema>) -> Option<Type> {
    local_expression_type(
        expr,
        super::eval::ConstexprEnv {
            sema,
            ..Default::default()
        },
    )
}

pub(in crate::sema) fn local_expression_type(
    expr: &Expr,
    env: super::eval::ConstexprEnv<'_>,
) -> Option<Type> {
    let sema = env.sema;
    match expr {
        Expr::IntLiteral(_, ty)
        | Expr::Cast {
            target_type: ty, ..
        } if ty.is_integer()
            || ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. }) =>
        {
            Some(ty.strip_const().clone())
        }
        Expr::FloatLiteral(_, ty)
        | Expr::Cast {
            target_type: ty, ..
        } => Some(ty.strip_const().clone()),
        Expr::Identifier(name) => identifier_type(name, env),
        Expr::ArraySubscript { array, .. } => local_expression_type(array, env)?
            .deref_type()
            .map(|ty| ty.strip_const().clone()),
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            if let Some(class) = expression_class(object, *is_arrow, env)
                && let Some(field) = sema.and_then(|sema| sema.find_field_in_class(&class, member))
            {
                return Some(field.ty.clone());
            }
            if let Some(heap_cell) = env.heap
                && env.frame.is_some()
                && let Some((place, offset)) = super::values::resolve_place(expr, env)
            {
                let heap = heap_cell.borrow();
                let (id, _) = heap.resolve_slot(&place, offset)?;
                return Some(heap.get(id)?.ty.clone());
            }
            None
        }
        Expr::Call { callee, args, .. } => call_result_type(callee, args, env),
        Expr::TypedInitList { ty, .. } => Some(ty.strip_const().clone()),
        Expr::BoolLiteral(_) | Expr::Noexcept(..) => Some(Type::Bool),
        Expr::CharLiteral(_) => Some(Type::Char),
        Expr::WideCharLiteral(_) => Some(Type::WideChar),
        Expr::U16CharLiteral(_) => Some(Type::Char16),
        Expr::U32CharLiteral(_) => Some(Type::Char32),
        Expr::SizeofType(_)
        | Expr::SizeofExpr(_)
        | Expr::SizeofPack { .. }
        | Expr::AlignofType(_) => Some(Type::UnsignedInt),
        Expr::IsEmptyType(_) => Some(Type::Bool),
        Expr::Unary { op, expr, .. } => unary_expression_type(*op, expr, env),
        Expr::Assign { target, .. } | Expr::CompoundAssign { target, .. } => {
            local_expression_type(target, env)
        }
        Expr::Binary {
            op: BinaryOp::Comma,
            right,
            ..
        } => local_expression_type(right, env),
        Expr::Binary {
            op, left, right, ..
        } => Some(crate::ast::types::arithmetic::builtin_binary_result_type(
            op,
            &local_expression_type(left, env)?,
            &local_expression_type(right, env)?,
        )),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let left = local_expression_type(then_expr, env)?;
            let right = local_expression_type(else_expr, env)?;
            Some(if left == right {
                left
            } else {
                left.conditional_result_type(&right)
            })
        }
        _ => None,
    }
}

pub(crate) fn typed_nontype_arg(expr: &Expr, value: i128, sema: Option<&Sema>) -> Type {
    match constant_type(expr, sema) {
        Some(ty)
            if value == 0
                && (ty.is_pointer()
                    || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. })) =>
        {
            Type::DependentNonType(NULL_ARG_PREFIX.to_string())
        }
        Some(ty) => integral_template_argument(value, &ty),
        None => Type::NonType(value),
    }
}

pub(crate) fn integral_template_argument(value: i128, ty: &Type) -> Type {
    let ty = ty.strip_const();
    if !ty.is_integer() || *ty == Type::Int {
        return Type::NonType(value);
    }
    let value = convert_integral_constant(value, ty, &HashMap::default());
    Type::TypedNonType(value, Box::new(ty.clone()))
}

fn unary_expression_type(
    op: UnaryOp,
    expr: &Expr,
    env: super::eval::ConstexprEnv<'_>,
) -> Option<Type> {
    // Class operands type by their operator's declared return type,
    // mirroring codegen's type_of_unary; promotion applies otherwise.
    let operand_ty = local_expression_type(expr, env);
    let operator_name = match op {
        UnaryOp::Not => Some("operator!"),
        UnaryOp::BitNot => Some("operator~"),
        UnaryOp::Neg => Some("operator-"),
        UnaryOp::Plus => Some("operator+"),
        _ => None,
    };
    if let (Some(name), Some(ty)) = (operator_name, &operand_ty)
        && let Type::Struct(sname) = ty.strip_const()
        && let Some(sema) = env.sema
        && let Some(sig) = sema.find_method_with_param_count(
            sname,
            name,
            1,
            crate::sema::receiver_is_const_type(ty),
        )
    {
        return Some(sig.return_type.clone());
    }
    match op {
        UnaryOp::Not => Some(Type::Bool),
        UnaryOp::Deref => operand_ty?.deref_type().cloned(),
        UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec => operand_ty,
        UnaryOp::Plus | UnaryOp::Neg | UnaryOp::BitNot => Some(operand_ty?.integer_promotion()),
        UnaryOp::AddrOf => Some(Type::Pointer(Box::new(
            local_expression_type(expr, env)?.strip_reference().clone(),
        ))),
    }
}

fn identifier_type(name: &str, env: super::eval::ConstexprEnv<'_>) -> Option<Type> {
    let sema = env.sema;
    if let (Some(heap_cell), Some(frame_cell)) = (env.heap, env.frame) {
        let frame = frame_cell.borrow();
        let heap = heap_cell.borrow();
        if let Some(id) = frame.scopes.lookup(name)
            && let Some(slot) = heap.get(id)
        {
            return Some(slot.ty.strip_reference().strip_const().clone());
        }
        if let Some(this_place) = &frame.this
            && let Some((id, _)) = heap.resolve(&this_place.field(name))
            && let Some(slot) = heap.get(id)
        {
            return Some(slot.ty.strip_reference().strip_const().clone());
        }
    }
    sema.and_then(|_| {
        env.lookup_in_namespace(name, |key| sema?.lookup_var(key).map(|var| var.ty.clone()))
    })
    .or_else(|| {
        let layout = sema?.struct_layouts.get(env.current_class?)?;
        layout
            .fields
            .iter()
            .find(|field| field.name == *name)
            .map(|field| field.ty.clone())
    })
    .map(|ty| ty.strip_reference().strip_const().clone())
    .or_else(|| {
        let sema = sema?;
        let name = sema.enum_types.get(name)?;
        Some(sema.enum_type(name))
    })
}

fn expression_class(
    object: &Expr,
    is_arrow: bool,
    env: super::eval::ConstexprEnv<'_>,
) -> Option<String> {
    if matches!(object, Expr::This) {
        return env.current_class.map(str::to_owned);
    }
    let ty = local_expression_type(object, env)?;
    let ty = if is_arrow { ty.deref_type()? } else { &ty };
    if let Type::Struct(class) = ty.strip_const() {
        Some(class.clone())
    } else {
        None
    }
}

fn call_result_type(
    callee: &Expr,
    args: &[Expr],
    env: super::eval::ConstexprEnv<'_>,
) -> Option<Type> {
    if let Expr::Identifier(name) = callee {
        if name == "__builtin_ctzg" {
            return Some(Type::Int);
        }
        if name == "__builtin_mul_overflow" {
            return Some(Type::Bool);
        }
        if name == "__builtin_addressof"
            && let [arg] = args
        {
            return Some(Type::Pointer(Box::new(
                local_expression_type(arg, env)?.strip_reference().clone(),
            )));
        }
    }
    let sema = env.sema?;
    let name = match callee {
        Expr::Identifier(name) => {
            if sema.struct_layouts.contains_key(name) {
                return Some(Type::Struct(name.clone()));
            }
            name.clone()
        }
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            ..
        } => {
            format!("{}::{member}", expression_class(object, *is_arrow, env)?)
        }
        _ => return None,
    };
    let candidates = super::calls::constexpr_candidates(sema, &name);
    if candidates.is_empty() {
        return None;
    }
    let types: Vec<_> = args
        .iter()
        .map(|arg| local_expression_type(arg, env).unwrap_or(Type::Int))
        .collect();
    super::overloads::select_overload(&candidates, &types, args, sema)
        .map(|func| func.return_type.strip_reference().strip_const().clone())
}
