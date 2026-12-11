//! Expression substitution helpers.

use super::member_packs::has_unexpanded_member_pack;
use super::types::substitute_type;
use crate::ast::decl::FunctionDecl;
use crate::ast::expr::Expr;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::diagnostics::CompileError;
use crate::sema::Sema;
use crate::sema::templates::names::substitute::substitute_template_name;
use crate::sema::templates::packs::expand::{TemplateArg, expand_expr_list};
use crate::collections::HashMap;

pub(in crate::sema) fn substitute_identifier(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
) -> Result<(), CompileError> {
    let name = match expr {
        Expr::Identifier(name) => name.clone(),
        _ => return Ok(()),
    };
    if let Some(TemplateArg::NonType(val)) = mapping.get(&name) {
        let ty = if (*val as i32 as i128) == *val {
            Type::Int
        } else {
            Type::LongLong
        };
        *expr = Expr::IntLiteral(*val, ty);
    } else if let Some(TemplateArg::TypedNonType(val, ty)) = mapping.get(&name) {
        *expr = Expr::IntLiteral(*val, (**ty).clone());
    } else if let Some(TemplateArg::NonTypeAddress(addr)) = mapping.get(&name) {
        let pos = expr.pos();
        *expr = Expr::Unary {
            op: crate::ast::UnaryOp::AddrOf,
            expr: Box::new(Expr::Identifier(addr.clone())),
            pos,
        };
    } else if let Some(TemplateArg::NonTypeReference(name)) = mapping.get(&name) {
        let pos = expr.pos();
        *expr = Expr::Identifier(name.clone());
        let _ = pos;
    } else if let Some(TemplateArg::NonTypeNull(declared)) = mapping.get(&name) {
        let null = Expr::IntLiteral(0, Type::Nullptr);
        *expr = match declared {
            Some(ty) => Expr::Cast {
                kind: crate::ast::CastKind::CStyle,
                target_type: ty.clone(),
                expr: Box::new(null),
            },
            None => null,
        };
    } else if let Some(arg) = mapping.get(&name)
        && arg.is_pack()
    {
        let pos = expr.pos();
        return Err(CompileError::new(
            format!("parameter pack '{}' used unexpanded", name),
            pos.line,
            pos.col,
        ));
    } else if name.contains('<')
        && let Expr::Identifier(id) = expr
    {
        *id = substitute_template_name(&name, mapping)?;
    } else if let Some((base, member)) = name.split_once("::")
        && let Some(TemplateArg::Type(target)) = mapping.get(base)
        && let Expr::Identifier(id) = expr
    {
        *id = format!("{}::{}", target.to_c_type(), member);
    }
    Ok(())
}
pub(in crate::sema) fn substitute_expr_typed(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    match expr {
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            for e in [cond, then_expr, else_expr] {
                substitute_expr(e, mapping, injected_class)?;
            }
        }
        Expr::Cast {
            target_type, expr, ..
        } => {
            *target_type = substitute_type(target_type, mapping, injected_class)?;
            substitute_expr(expr, mapping, injected_class)?;
        }
        Expr::SizeofType(ty) | Expr::AlignofType(ty) | Expr::IsEmptyType(ty) => {
            *ty = match substitute_type(ty, mapping, injected_class)? {
                Type::TypedNonType(_, ty) => *ty,
                ty => ty,
            };
        }
        Expr::TypedInitList { ty, elements, pos } => {
            *ty = substitute_type(ty, mapping, injected_class)?;
            substitute_init_elements(elements, mapping, injected_class, *pos)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(in crate::sema) fn substitute_sizeof_pack(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
) -> Result<(), CompileError> {
    if let Expr::SizeofPack { name, pos } = expr {
        if let Some(len) = mapping.get(name).and_then(|a| a.pack_len()) {
            *expr = Expr::IntLiteral(len as i128, Type::UnsignedInt);
        } else if mapping.contains_key(name) {
            return Err(CompileError::new(
                format!("'{name}' does not refer to the name of a parameter pack"),
                pos.line,
                pos.col,
            ));
        }
    }
    Ok(())
}

fn substitute_call(
    callee: &mut Expr,
    args: &mut Vec<Expr>,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    call_pos: crate::ast::expr::ExprPos,
) -> Result<(), CompileError> {
    if let Expr::Identifier(name) = callee {
        substitute_callee_identifier(name, mapping, injected_class)?;
    }
    substitute_expr(callee, mapping, injected_class)?;
    if !has_unexpanded_member_pack(args, mapping) {
        *args = expand_expr_list(args, mapping).map_err(|e| {
            if e.line == 0 && e.col == 0 {
                CompileError::new(e.message, call_pos.line, call_pos.col)
            } else {
                e
            }
        })?;
    } else {
        for arg in args.iter_mut() {
            substitute_expr(arg, mapping, injected_class)?;
        }
    }
    if injected_class.is_some() {
        for arg in args {
            substitute_expr(arg, mapping, injected_class)?;
        }
    }
    Ok(())
}

pub(in crate::sema) fn substitute_init_elements(
    elements: &mut Vec<Expr>,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    pos: crate::ast::expr::ExprPos,
) -> Result<(), CompileError> {
    if !has_unexpanded_member_pack(elements, mapping) {
        *elements = expand_expr_list(elements, mapping).map_err(|e| {
            if e.line == 0 && e.col == 0 {
                CompileError::new(e.message, pos.line, pos.col)
            } else {
                e
            }
        })?;
    } else {
        for el in elements.iter_mut() {
            substitute_expr(el, mapping, injected_class)?;
        }
    }
    if injected_class.is_some() {
        for el in elements {
            substitute_expr(el, mapping, injected_class)?;
        }
    }
    Ok(())
}

fn substitute_expr_children(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    let (left, right) = match expr {
        Expr::Binary { left, right, .. }
        | Expr::Assign {
            target: left,
            value: right,
            ..
        }
        | Expr::CompoundAssign {
            target: left,
            value: right,
            ..
        }
        | Expr::ArraySubscript {
            array: left,
            index: right,
            ..
        } => (left, right),
        _ => return Ok(()),
    };
    substitute_expr(left, mapping, injected_class)?;
    substitute_expr(right, mapping, injected_class)?;
    Ok(())
}

pub fn substitute_expr(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    match expr {
        Expr::Call {
            callee,
            args,
            pos,
            dependent,
        } => {
            let before_callee = callee.clone();
            let before_args = args.clone();
            substitute_call(callee, args, mapping, injected_class, *pos)?;
            // A changed callee or argument means the call depends on template
            // parameters, so its ADL must run at instantiation.
            *dependent |= *callee != before_callee || *args != before_args;
        }
        Expr::Unary { expr, .. }
        | Expr::SizeofExpr(expr)
        | Expr::Noexcept(expr, _)
        | Expr::Delete { expr, .. } => {
            substitute_expr(expr, mapping, injected_class)?;
        }
        Expr::Binary { .. }
        | Expr::Assign { .. }
        | Expr::CompoundAssign { .. }
        | Expr::ArraySubscript { .. } => {
            substitute_expr_children(expr, mapping, injected_class)?;
        }
        Expr::MemberAccess { object, member, .. } => {
            substitute_expr(object, mapping, injected_class)?;
            substitute_member_name(member, mapping)?;
        }
        Expr::Ternary { .. }
        | Expr::Cast { .. }
        | Expr::SizeofType(_)
        | Expr::AlignofType(_)
        | Expr::IsEmptyType(_)
        | Expr::TypedInitList { .. } => substitute_expr_typed(expr, mapping, injected_class)?,
        Expr::New { .. } => substitute_new(expr, mapping, injected_class)?,
        Expr::InitializerList { elements, pos } => {
            substitute_init_elements(elements, mapping, injected_class, *pos)?;
        }
        Expr::Identifier(_) => substitute_identifier(expr, mapping)?,
        Expr::SizeofPack { .. } => substitute_sizeof_pack(expr, mapping)?,
        Expr::PackExpansion { pattern, .. } => substitute_expr(pattern, mapping, injected_class)?,
        Expr::FoldExpr {
            op,
            left,
            right,
            pos,
        } => {
            *expr = crate::sema::templates::packs::folds::expand_fold_expr(
                *op,
                left.as_deref(),
                right.as_deref(),
                mapping,
                *pos,
            )?;
        }
        Expr::Lambda { .. } => {
            super::lambdas::substitute_lambda(expr, mapping, injected_class)?;
        }
        _ => {}
    }
    Ok(())
}

fn substitute_member_name(
    member: &mut String,
    mapping: &HashMap<String, TemplateArg>,
) -> Result<(), CompileError> {
    if let Some(rest) = member.strip_prefix('~')
        && let Some(TemplateArg::Type(ty)) = mapping.get(rest)
    {
        *member = format!("~{}", ty.strip_const().to_c_type());
    } else if let Some(rest) = member.strip_prefix("operator ")
        && let Ok(mut types) =
            crate::sema::templates::deduction::arguments::parse_types_list(rest, &[])
        && let Some(ty) = types.pop()
    {
        let subst = substitute_type(&ty, mapping, None)?;
        *member = format!("operator {}", subst.to_c_type());
    } else if member.contains('<') {
        *member = substitute_template_name(member, mapping)?;
    }
    Ok(())
}

fn substitute_new(
    expr: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    let new_pos = expr.pos();
    let Expr::New {
        ty,
        args,
        array_size,
        placement,
        ..
    } = expr
    else {
        return Ok(());
    };
    *ty = substitute_type(ty, mapping, injected_class)?;
    if !has_unexpanded_member_pack(args, mapping) {
        *args = expand_expr_list(args, mapping).map_err(|e| {
            if e.line == 0 && e.col == 0 {
                CompileError::new(e.message, new_pos.line, new_pos.col)
            } else {
                e
            }
        })?;
    } else {
        for arg in args.iter_mut() {
            substitute_expr(arg, mapping, injected_class)?;
        }
    }
    if injected_class.is_some() {
        for arg in args {
            substitute_expr(arg, mapping, injected_class)?;
        }
    }
    if let Some(size) = array_size {
        substitute_expr(size, mapping, injected_class)?;
    }
    for place in placement {
        substitute_expr(place, mapping, injected_class)?;
    }
    Ok(())
}

fn substitute_callee_identifier(
    name: &mut String,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    if let Some((_, target_ty)) = injected_class.filter(|(c, _)| *c == name.as_str()) {
        *name = target_ty.to_c_type();
    } else if let Some(TemplateArg::Type(target)) = mapping.get(name.as_str()) {
        *name = target.to_c_type();
    } else if let Some((target, member)) = name
        .split_once("::")
        .and_then(|(b, m)| mapping.get(b).and_then(|t| t.as_type()).map(|t| (t, m)))
    {
        *name = format!("{}::{}", target.to_c_type(), member);
    } else if name.contains('<') {
        *name = substitute_template_name(name, mapping)?;
    }
    Ok(())
}

pub(crate) fn substitute_noexcept_qualifiers(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&Sema>,
) -> (FunctionQualifiers, Option<Expr>) {
    let struct_sizes = sema.map(|s| &s.struct_sizes);
    let mut quals = func.qualifiers;
    let Some(expr) = func
        .substituted_noexcept_expr
        .as_ref()
        .or(func.noexcept_expr.as_ref())
    else {
        return (quals, None);
    };
    let mut subst_expr = expr.clone();
    if substitute_expr(&mut subst_expr, mapping, injected_class).is_err() {
        quals.is_noexcept = false;
        return (quals, Some(expr.clone()));
    }
    if let Some(sema) = sema {
        subst_expr = sema.resolve_value_expr(&subst_expr, injected_class.map(|(class, _)| class));
    }
    let mut constants = mapping.clone();
    if let Some(sema) = sema {
        for (name, value) in &sema.static_const_values {
            constants
                .entry(name.clone())
                .or_insert(TemplateArg::NonType(*value));
        }
    }
    let mut evaluated = crate::sema::constexpr::eval::eval_constexpr_with_mapping(
        &subst_expr,
        struct_sizes,
        &constants,
    );
    if evaluated.is_err()
        && let Some(sema) = sema
    {
        evaluated = eval_noexcept_on_probe(sema, func, &subst_expr, mapping, injected_class);
    }
    if let Ok(val) = evaluated {
        quals.is_noexcept = val != 0;
    } else {
        quals.is_noexcept = false;
    }
    (quals, Some(subst_expr))
}

/// Retries a dependent exception specification on a disposable probe that
/// knows the function's class, parameters and namespace.
pub(in crate::sema) fn eval_noexcept_on_probe(
    sema: &Sema,
    func: &FunctionDecl,
    subst_expr: &Expr,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<i128, CompileError> {
    let mut probe = sema.clone();
    let owner = injected_class
        .map(|(class, target)| match target {
            Type::Struct(_) | Type::TemplateInstance { .. } => target.to_c_type(),
            _ => class.to_string(),
        })
        .or_else(|| {
            func.name
                .rsplit_once("::")
                .map(|(owner, _)| owner.to_string())
        });
    if let Some(owner) = owner {
        if let Some((ns, _)) = owner.rsplit_once("::") {
            probe.open_namespace_prefixes(ns);
        }
        probe.current_func_name = Some(if func.name.starts_with(owner.as_str()) {
            func.name.clone()
        } else {
            format!("{owner}::{}", func.name)
        });
        probe.current_class = Some(owner);
    }
    probe.signature_params = func
        .params
        .iter()
        .map(|p| {
            let mut p = p.clone();
            if let Ok(ty) = substitute_type(&p.ty, mapping, injected_class) {
                p.ty = crate::sema::overloads::ics::normalize(&ty);
            }
            p
        })
        .collect();
    crate::sema::constexpr::eval::eval_constexpr_with_sema(
        subst_expr,
        &probe,
        Some(&probe.static_const_values),
    )
}
