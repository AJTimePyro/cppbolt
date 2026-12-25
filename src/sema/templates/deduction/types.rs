//! Type-level deduction logic for function templates and partial ordering.
use super::argument_match::{deduce_nested_type, record_deduced};
use super::function_types::deduce_function;
use super::member_pointers::deduce_member_pointer;
use super::template_instance::deduce_template_instance;
use crate::sema::Sema;
use crate::sema::templates::specialization::deduce::{MatchContext, deduce_template_head};

use super::arguments::split_template_call_name;
use crate::ast::TemplateParam;
use crate::ast::expr::ExprPos;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
use crate::sema::templates::names::callees::parse_types_list_preserving_std;
use crate::sema::templates::packs::expand::TemplateArg;

/// How far derived-to-base adjustment may still reach in a parameter type.
/// Only top-level call deduction enables it, and a single pointer level
/// consumes it ([temp.deduct.call] p4.3).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) enum DerivedToBase {
    No,
    Allowed,
    AfterPointer,
}

pub(in crate::sema) type DeductionSite<'a> = (ExprPos, Option<&'a MatchContext<'a>>, DerivedToBase);

pub fn type_has_template_param(ty: &Type, params: &[TemplateParam]) -> bool {
    match ty {
        Type::TypeParam(_) => true,
        Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Const(inner)
        | Type::PackExpansion(inner)
        | Type::Array(inner, _)
        | Type::DependentArray(inner, _) => type_has_template_param(inner, params),
        Type::TemplateInstance { name, args } => {
            params
                .iter()
                .any(|param| param.name == *name && param.template_params.is_some())
                || args.iter().any(|arg| type_has_template_param(arg, params))
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            type_has_template_param(return_type, params)
                || param_types
                    .iter()
                    .any(|arg| type_has_template_param(arg, params))
        }
        Type::MemberPointer {
            class_name,
            member_type,
        } => {
            params.iter().any(|p| p.name == *class_name)
                || type_has_template_param(member_type, params)
        }
        _ => false,
    }
}

fn collect_type_param_names(ty: &Type, out: &mut Vec<String>) {
    match ty {
        Type::TypeParam(name) => out.push(name.clone()),
        Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Const(inner)
        | Type::PackExpansion(inner)
        | Type::Array(inner, _)
        | Type::DependentArray(inner, _) => {
            collect_type_param_names(inner, out);
        }
        Type::TemplateInstance { args, .. } => {
            for a in args {
                collect_type_param_names(a, out);
            }
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            collect_type_param_names(return_type, out);
            for p in param_types {
                collect_type_param_names(p, out);
            }
        }
        Type::MemberPointer {
            class_name,
            member_type,
        } => {
            if !class_name.contains("::") {
                out.push(class_name.clone());
            }
            collect_type_param_names(member_type, out);
        }
        _ => {}
    }
}

fn deduce_reference(
    inner: &Type,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    is_lvalue: bool,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Type::Const(tparam) = inner
        && let Type::TypeParam(name) = &**tparam
    {
        let deduced_arg = arg_ty.strip_reference().strip_const().clone();
        record_deduced(name, TemplateArg::Type(deduced_arg), deduced, pos)?;
        return Ok(());
    }
    if let Type::TypeParam(name) = inner {
        if !is_lvalue {
            return Err(CompileError::new(
                format!(
                    "cannot bind non-const lvalue reference of type '{}&' to an rvalue",
                    name
                ),
                pos.line,
                pos.col,
            ));
        }
        let deduced_arg = arg_ty.strip_reference().clone();
        record_deduced(name, TemplateArg::Type(deduced_arg), deduced, pos)?;
        return Ok(());
    }
    deduce_type(inner, arg_ty.strip_reference(), deduced, is_lvalue, site)
}

fn deduce_rvalue_reference(
    inner: &Type,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    is_lvalue: bool,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Type::TypeParam(name) = inner {
        let deduced_arg = if is_lvalue {
            Type::Reference(Box::new(arg_ty.strip_reference().clone()))
        } else {
            arg_ty.strip_reference().clone()
        };
        record_deduced(name, TemplateArg::Type(deduced_arg), deduced, pos)?;
        return Ok(());
    }
    if is_lvalue {
        return Err(CompileError::new(
            "cannot bind rvalue reference to an lvalue".to_string(),
            pos.line,
            pos.col,
        ));
    }
    deduce_type(inner, arg_ty.strip_reference(), deduced, is_lvalue, site)
}

pub fn deduce_type(
    param_ty: &Type,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    is_lvalue: bool,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Some(ctx) = site.1
        && matches!(param_ty, Type::TypeParam(name) | Type::TemplateInstance { name, .. }
            if ctx.template_params(name).is_some())
    {
        return deduce_template_head(param_ty, arg_ty, deduced, ctx, pos);
    }
    match param_ty {
        Type::TypeParam(name) => {
            let deduced_arg = arg_ty.strip_reference().strip_const().clone();
            record_deduced(name, TemplateArg::Type(deduced_arg), deduced, pos)?;
        }
        Type::Reference(inner) => deduce_reference(inner, arg_ty, deduced, is_lvalue, site)?,
        Type::RvalueReference(inner) => {
            deduce_rvalue_reference(inner, arg_ty, deduced, is_lvalue, site)?;
        }
        Type::Const(inner) => deduce_type(inner, arg_ty.strip_const(), deduced, is_lvalue, site)?,
        Type::Pointer(inner) => deduce_pointer(inner, arg_ty, deduced, site)?,
        Type::MemberPointer {
            class_name,
            member_type,
        } => {
            deduce_member_pointer(
                class_name,
                member_type,
                arg_ty,
                deduced,
                (site.0, site.1, DerivedToBase::No),
            )?;
        }
        Type::Array(inner, size) => {
            if let Type::Array(arg_inner, arg_size) = arg_ty.strip_reference().strip_const()
                && size == arg_size
            {
                deduce_array_element(inner, arg_inner, deduced, site)?;
            } else {
                return Err(CompileError::new(
                    "type mismatch in deduction: expected array".to_string(),
                    pos.line,
                    pos.col,
                ));
            }
        }
        Type::DependentArray(inner, bound) => {
            deduce_dependent_array(inner, bound, arg_ty, deduced, site)?;
        }
        Type::TemplateInstance { name, args } => {
            deduce_template_instance(name, args, arg_ty, deduced, site)?;
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            deduce_function(
                return_type,
                param_types,
                arg_ty,
                deduced,
                (site.0, site.1, DerivedToBase::No),
            )?;
        }
        _ => reject_concrete_mismatch(param_ty, arg_ty, pos)?,
    }
    Ok(())
}

fn deduce_pointer(
    inner: &Type,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    let stripped = arg_ty.strip_reference().strip_const();
    // A pointer consumes the derived-to-base allowance: the pointee may
    // match a base class, but a further pointer level may not.
    let next = if site.2 == DerivedToBase::Allowed {
        DerivedToBase::AfterPointer
    } else {
        DerivedToBase::No
    };
    let nested_site = (site.0, site.1, next);
    match stripped {
        Type::Pointer(arg_inner) => deduce_nested_type(inner, arg_inner, deduced, nested_site),
        Type::Function { .. } if matches!(inner, Type::Function { .. }) => {
            deduce_type(inner, stripped, deduced, true, nested_site)
        }
        _ => Err(CompileError::new(
            "type mismatch in deduction: expected pointer".to_string(),
            pos.line,
            pos.col,
        )),
    }
}

fn deduce_dependent_array(
    inner: &Type,
    bound: &str,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Type::Array(arg_inner, arg_size) = arg_ty.strip_reference().strip_const() {
        deduce_array_element(inner, arg_inner, deduced, site)?;
        record_deduced(bound, TemplateArg::NonType(*arg_size as i128), deduced, pos)
    } else {
        Err(CompileError::new(
            "type mismatch in deduction: expected array".to_string(),
            pos.line,
            pos.col,
        ))
    }
}

/// Binds the element type of a deduced array. A bare `T` keeps the element's
/// cv-qualifiers, so `T (&)[N]` deduces `T = const int` from `const int[N]`.
fn deduce_array_element(
    inner: &Type,
    arg_inner: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    if let Type::TypeParam(name) = inner {
        record_deduced(name, TemplateArg::Type(arg_inner.clone()), deduced, site.0)
    } else {
        deduce_type(
            inner,
            arg_inner,
            deduced,
            true,
            (site.0, site.1, DerivedToBase::No),
        )
    }
}

fn concrete_types_match(param_ty: &Type, arg_ty: &Type) -> bool {
    if param_ty == arg_ty {
        return true;
    }
    match (param_ty, arg_ty) {
        (Type::Struct(a), Type::Struct(b)) => {
            if QualifiedName::new(a).matches(QualifiedName::new(b)) {
                return true;
            }
            if let (Some((a_base, a_args)), Some((b_base, b_args))) =
                (split_template_call_name(a), split_template_call_name(b))
                && template_names_match(a_base, b_base)
                && let (Ok(parsed_a), Ok(parsed_b)) = (
                    parse_types_list_preserving_std(a_args, &[]),
                    parse_types_list_preserving_std(b_args, &[]),
                )
            {
                return parsed_a.len() == parsed_b.len()
                    && parsed_a
                        .iter()
                        .zip(&parsed_b)
                        .all(|(x, y)| concrete_types_match(x, y));
            }
            false
        }
        (Type::TemplateInstance { name, args }, Type::Struct(s))
        | (Type::Struct(s), Type::TemplateInstance { name, args }) => {
            let Some((s_base, s_args)) = split_template_call_name(s) else {
                return false;
            };
            if !template_names_match(name, s_base) {
                return false;
            }
            let Ok(parsed) = parse_types_list_preserving_std(s_args, std::slice::from_ref(name))
            else {
                return false;
            };
            args.len() == parsed.len()
                && args
                    .iter()
                    .zip(&parsed)
                    .all(|(x, y)| concrete_types_match(x, y))
        }
        (
            Type::TemplateInstance {
                name: a_name,
                args: a_args,
            },
            Type::TemplateInstance {
                name: b_name,
                args: b_args,
            },
        ) => {
            template_names_match(a_name, b_name)
                && a_args.len() == b_args.len()
                && a_args
                    .iter()
                    .zip(b_args)
                    .all(|(x, y)| concrete_types_match(x, y))
        }
        (Type::Const(a), Type::Const(b))
        | (Type::Pointer(a), Type::Pointer(b))
        | (Type::Reference(a), Type::Reference(b))
        | (Type::RvalueReference(a), Type::RvalueReference(b)) => concrete_types_match(a, b),
        (Type::Array(a, n1), Type::Array(b, n2)) => n1 == n2 && concrete_types_match(a, b),
        (Type::DependentArray(a, b1), Type::DependentArray(b, b2)) => {
            b1 == b2 && concrete_types_match(a, b)
        }
        (
            Type::Function {
                return_type: r1,
                param_types: p1,
                qualifiers: q1,
            },
            Type::Function {
                return_type: r2,
                param_types: p2,
                qualifiers: q2,
            },
        ) => {
            q1.is_variadic == q2.is_variadic
                && concrete_types_match(r1, r2)
                && p1.len() == p2.len()
                && p1
                    .iter()
                    .zip(p2)
                    .all(|(x, y)| concrete_types_match(x, y))
        }
        _ => false,
    }
}

fn reject_concrete_mismatch(
    param_ty: &Type,
    arg_ty: &Type,
    pos: ExprPos,
) -> Result<(), CompileError> {
    let arg = arg_ty.strip_reference().strip_const();
    if !concrete_types_match(param_ty, arg)
        && !crate::sema::templates::classes::nested_lookup::type_is_dependent(param_ty)
        && !crate::sema::templates::classes::nested_lookup::type_is_dependent(arg)
    {
        return Err(CompileError::new(
            "type mismatch in deduction",
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

pub(super) fn deduce_function_pack(
    inner: &Type,
    pack_slice: &[Type],
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Type::TypeParam(pack_name) = inner {
        record_deduced(
            pack_name,
            TemplateArg::TypePack(pack_slice.to_vec()),
            deduced,
            pos,
        )?;
    } else {
        let mut elem_types = Vec::new();
        for arg_p in pack_slice {
            let mut elem_map = HashMap::default();
            deduce_type(inner, arg_p, &mut elem_map, false, site)?;
            if let Some((_, TemplateArg::Type(t))) = elem_map.into_iter().next() {
                elem_types.push(t);
            }
        }
        let mut out = Vec::new();
        collect_type_param_names(inner, &mut out);
        if let Some(name) = out.first() {
            record_deduced(name, TemplateArg::TypePack(elem_types), deduced, pos)?;
        }
    }
    Ok(())
}

pub(super) fn template_names_match(param_name: &str, arg_name: &str) -> bool {
    QualifiedName::new(arg_name).matches(QualifiedName::new(param_name))
        || (!param_name.contains("::")
            && QualifiedName::new(arg_name).class_short_name() == param_name)
}

pub(super) fn extract_concrete_template_args(
    name: &str,
    arg_ty: &Type,
    pos: ExprPos,
) -> Result<Vec<Type>, CompileError> {
    let clean_arg = arg_ty.strip_reference().strip_const();
    if let Type::TemplateInstance {
        name: a_name,
        args: a_args,
    } = clean_arg
    {
        if !template_names_match(name, a_name) {
            return Err(CompileError::new(
                "type mismatch in deduction: template instance mismatch".to_string(),
                pos.line,
                pos.col,
            ));
        }
        return Ok(a_args.clone());
    } else if let Type::Struct(sname) = clean_arg
        && let Some((s_base, s_args_str)) = split_template_call_name(sname)
    {
        if !template_names_match(name, s_base) {
            return Err(CompileError::new(
                "type mismatch in deduction: template instance mismatch".to_string(),
                pos.line,
                pos.col,
            ));
        }
        let s_args = parse_types_list_preserving_std(s_args_str, &[name.to_string()])?;
        return Ok(s_args);
    }
    Err(CompileError::new(
        "type mismatch in deduction: expected template instance".to_string(),
        pos.line,
        pos.col,
    ))
}

pub(super) fn deduce_pack_expansion(
    pack_inner: &Type,
    pack_slice: &[Type],
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if let Type::TypeParam(pname) = pack_inner {
        let is_nontype = pack_slice.iter().any(|t| matches!(t, Type::NonType(_)));
        let arg = if is_nontype {
            let vals: Vec<i128> = pack_slice
                .iter()
                .filter_map(|t| {
                    if let Type::NonType(v) = t {
                        Some(*v)
                    } else {
                        None
                    }
                })
                .collect();
            TemplateArg::NonTypePack(vals)
        } else {
            TemplateArg::TypePack(pack_slice.to_vec())
        };
        record_deduced(pname, arg, deduced, pos)?;
    } else if type_has_template_param(pack_inner, site.1.map_or(&[], |ctx| ctx.params)) {
        if pack_slice.is_empty() {
            let mut params = Vec::new();
            collect_type_param_names(pack_inner, &mut params);
            params.sort();
            params.dedup();
            for p in params {
                record_deduced(&p, TemplateArg::TypePack(Vec::new()), deduced, pos)?;
            }
        } else {
            let mut collected_types: HashMap<String, Vec<Type>> = HashMap::default();
            let mut collected_nontypes: HashMap<String, Vec<i128>> = HashMap::default();
            for elem in pack_slice {
                let mut elem_deduced = HashMap::default();
                deduce_type(pack_inner, elem, &mut elem_deduced, true, site)?;
                for (k, v) in elem_deduced {
                    match v {
                        TemplateArg::Type(t) => collected_types.entry(k).or_default().push(t),
                        TemplateArg::NonType(n) => collected_nontypes.entry(k).or_default().push(n),
                        _ => {}
                    }
                }
            }
            for (k, types) in collected_types {
                record_deduced(&k, TemplateArg::TypePack(types), deduced, pos)?;
            }
            for (k, values) in collected_nontypes {
                record_deduced(&k, TemplateArg::NonTypePack(values), deduced, pos)?;
            }
        }
    }
    Ok(())
}

impl Sema {
    /// Constructor signatures spell their own class without template
    /// arguments. Guides deduce from the injected-class-name, so use the
    /// dependent specialization spelling while forming implicit guides.
    pub(in crate::sema) fn ctad_inject_self(ty: &mut Type, plain: &str, params: &[TemplateParam]) {
        let short = plain.rsplit("::").next().unwrap_or(plain);
        match ty {
            Type::Struct(name)
                if {
                    let q = QualifiedName::new(name);
                    let p = q.plain();
                    (p == plain || (!q.has_root_qualifier() && p == short)) && !name.contains('<')
                } =>
            {
                *ty = Self::ctad_class_type(plain, params);
            }
            Type::Const(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner)
            | Type::Pointer(inner)
            | Type::Array(inner, _)
            | Type::PackExpansion(inner) => {
                Self::ctad_inject_self(inner, plain, params);
            }
            Type::TemplateInstance { args, .. } => {
                for a in args {
                    Self::ctad_inject_self(a, plain, params);
                }
            }
            _ => {}
        }
    }
}
