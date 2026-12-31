//! Deduction of class template parameters from derived class arguments.

use super::arguments::split_template_call_name;
use super::types::{
    DeductionSite, DerivedToBase, deduce_pack_expansion, extract_concrete_template_args,
    template_names_match,
};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::templates::deduction::argument_match::deduce_nested_type;
use crate::sema::templates::packs::expand::TemplateArg;

pub(super) fn deduce_template_instance(
    name: &str,
    args: &[Type],
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    // [temp.alias]/2: an alias specialization is the type it denotes, so the
    // parameter pattern is expanded before it is matched.
    let expanded = site
        .1
        .and_then(|ctx| expand_alias_chain(name, args, &ctx.sema.alias_templates));
    let (name, args): (&str, &[Type]) = match &expanded {
        Some((expanded_name, expanded_args)) => (expanded_name.as_str(), expanded_args.as_slice()),
        None => (name, args),
    };
    let concrete_args = match extract_concrete_template_args(name, arg_ty, pos) {
        Ok(concrete_args) => concrete_args,
        Err(err) => {
            if site.2 == DerivedToBase::No {
                return Err(err);
            }
            return deduce_template_instance_from_base(name, args, arg_ty, deduced, site);
        }
    };
    let nested_site = (site.0, site.1, DerivedToBase::No);
    let pack_inner = args.last().and_then(|t| match t {
        Type::PackExpansion(inner) => Some(inner),
        _ => None,
    });

    if let Some(pack_inner) = pack_inner {
        let fixed_count = args.len() - 1;
        if concrete_args.len() < fixed_count {
            return Err(CompileError::new(
                "type mismatch in deduction: template instance mismatch".to_string(),
                pos.line,
                pos.col,
            ));
        }
        for i in 0..fixed_count {
            deduce_nested_type(&args[i], &concrete_args[i], deduced, nested_site)?;
        }
        let pack_slice = &concrete_args[fixed_count..];
        deduce_pack_expansion(pack_inner, pack_slice, deduced, nested_site)?;
    } else {
        deduce_instance_args(name, args, &concrete_args, deduced, site)?;
    }
    Ok(())
}

/// Deduces the parameter arguments from one concrete specialization's
/// arguments and validates an omitted trailing argument.
fn deduce_instance_args(
    name: &str,
    args: &[Type],
    concrete_args: &[Type],
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    if args.len() > concrete_args.len() {
        return Err(CompileError::new(
            "type mismatch in deduction: template instance mismatch".to_string(),
            pos.line,
            pos.col,
        ));
    }
    let nested_site = (pos, site.1, DerivedToBase::No);
    for (p_arg, a_arg) in args.iter().zip(concrete_args.iter()) {
        deduce_nested_type(p_arg, a_arg, deduced, nested_site)?;
    }
    if let Some(ctx) = site.1 {
        ctx.sema
            .check_omitted_template_args(name, args.len(), concrete_args, pos)?;
    }
    Ok(())
}

/// [temp.deduct.call] p4.3: the argument is a class and the parameter is a
/// simple-template-id, so deduce against a unique accessible base class.
fn deduce_template_instance_from_base(
    name: &str,
    args: &[Type],
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    let Type::Struct(sname) = arg_ty.strip_reference().strip_const() else {
        return Err(CompileError::new(
            "type mismatch in deduction: expected template instance".to_string(),
            pos.line,
            pos.col,
        ));
    };
    let base_args = find_matching_base(name, args, sname, deduced, site)?;
    deduce_instance_args(name, args, &base_args, deduced, site)
}

/// Finds the single base specialization of `sname` that matches `name<args>`,
/// rejecting distinct matching bases, repeated subobjects and inaccessible
/// paths ([temp.deduct.call] p5).
fn find_matching_base(
    name: &str,
    args: &[Type],
    sname: &str,
    deduced: &HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<Vec<Type>, CompileError> {
    let pos = site.0;
    let mismatch = || {
        CompileError::new(
            "type mismatch in deduction: expected template instance".to_string(),
            pos.line,
            pos.col,
        )
    };
    let Some(ctx) = site.1 else {
        return Err(mismatch());
    };
    let Some(layout) = ctx.sema.struct_layouts.get(sname) else {
        return Err(mismatch());
    };
    let no_mode = (pos, Some(ctx), DerivedToBase::No);
    let mut candidates: Vec<(String, Vec<Type>)> = Vec::new();
    for (base_name, _) in &layout.base_offsets {
        if candidates.iter().any(|(seen, _)| seen == base_name) {
            continue;
        }
        let Some((base_head, args_text)) = split_template_call_name(base_name) else {
            continue;
        };
        if !template_names_match(name, base_head) {
            continue;
        }
        let Ok(base_args) = ctx.sema.parse_class_template_args(args_text) else {
            continue;
        };
        if args.len() > base_args.len() {
            continue;
        }
        let mut trial = deduced.clone();
        if args
            .iter()
            .zip(base_args.iter())
            .all(|(p, a)| deduce_nested_type(p, a, &mut trial, no_mode).is_ok())
        {
            candidates.push((base_name.clone(), base_args));
        }
    }
    if candidates.len() != 1 {
        return Err(if candidates.is_empty() {
            mismatch()
        } else {
            CompileError::new(
                format!("ambiguous base class for deduction of '{}'", name),
                pos.line,
                pos.col,
            )
        });
    }
    let Some((base_name, base_args)) = candidates.into_iter().next() else {
        return Err(mismatch());
    };
    if ctx.sema.base_subobject_path_count(sname, &base_name) != 1 {
        return Err(CompileError::new(
            format!("ambiguous base class '{}'", base_name),
            pos.line,
            pos.col,
        ));
    }
    if !ctx.sema.base_path_is_accessible(sname, &base_name) {
        return Err(CompileError::new(
            format!("base class '{}' is inaccessible", base_name),
            pos.line,
            pos.col,
        ));
    }
    Ok(base_args)
}

/// Expands chained aliases in a deduction pattern, with a depth limit so an
/// alias cycle terminates.
fn expand_alias_chain(
    name: &str,
    args: &[Type],
    aliases: &crate::sema::templates::specialization::select::AliasMap,
) -> Option<(String, Vec<Type>)> {
    let mut name = name.to_string();
    let mut args = args.to_vec();
    let mut expanded = false;
    for _ in 0..8 {
        let Some((next_name, next_args)) = expand_alias_for_deduction(&name, &args, aliases) else {
            break;
        };
        if next_name == name && next_args == args {
            break;
        }
        name = next_name;
        args = next_args;
        expanded = true;
    }
    expanded.then_some((name, args))
}

/// Expands an alias template used as a deduction pattern into its target with
/// the pattern's arguments substituted ([temp.alias]/2).
fn expand_alias_for_deduction(
    name: &str,
    args: &[Type],
    aliases: &crate::sema::templates::specialization::select::AliasMap,
) -> Option<(String, Vec<Type>)> {
    let (params, target) =
        crate::sema::templates::specialization::select::alias_definition(name, aliases)?;
    let Type::TemplateInstance {
        name: target_name,
        args: target_args,
    } = target
    else {
        return None;
    };
    let has_pack = params.last().is_some_and(|p| p.is_pack);
    let fixed = if has_pack {
        params.len().saturating_sub(1)
    } else {
        params.len()
    };
    if args.len() < fixed {
        return None;
    }
    let mut map: HashMap<String, Type> = HashMap::default();
    for (param, arg) in params[..fixed].iter().zip(args.iter()) {
        map.insert(param.name.clone(), arg.clone());
    }
    if has_pack {
        // Only a plain trailing `P...` has a direct mapping to the remaining arguments.
        let pack = params.last()?;
        if args.len() != fixed + 1 || !matches!(args[fixed], Type::PackExpansion(_)) {
            return None;
        }
        map.insert(pack.name.clone(), args[fixed].clone());
    }
    let rewritten = target_args
        .iter()
        .map(|arg| substitute_alias_pattern(arg, &map))
        .collect();
    Some((target_name.clone(), rewritten))
}

/// Substitutes a pattern's arguments into an alias target. A pack expansion
/// is replaced as a whole, so the pack wrapper is neither nested nor lost.
fn substitute_alias_pattern(ty: &Type, map: &HashMap<String, Type>) -> Type {
    match ty {
        Type::PackExpansion(inner) => {
            if let Type::TypeParam(name) = &**inner
                && let Some(replacement) = map.get(name)
            {
                return replacement.clone();
            }
            Type::PackExpansion(Box::new(substitute_alias_pattern(inner, map)))
        }
        Type::TypeParam(name) | Type::DependentNonType(name) => {
            map.get(name).cloned().unwrap_or_else(|| ty.clone())
        }
        Type::Const(inner) => Type::Const(Box::new(substitute_alias_pattern(inner, map))),
        Type::Pointer(inner) => Type::Pointer(Box::new(substitute_alias_pattern(inner, map))),
        Type::Reference(inner) => Type::Reference(Box::new(substitute_alias_pattern(inner, map))),
        Type::RvalueReference(inner) => {
            Type::RvalueReference(Box::new(substitute_alias_pattern(inner, map)))
        }
        Type::Array(inner, len) => {
            Type::Array(Box::new(substitute_alias_pattern(inner, map)), *len)
        }
        Type::DependentArray(inner, bound) => Type::DependentArray(
            Box::new(substitute_alias_pattern(inner, map)),
            bound.clone(),
        ),
        Type::Aligned(inner, align) => {
            Type::Aligned(Box::new(substitute_alias_pattern(inner, map)), *align)
        }
        Type::AlignedToType(inner, align_ty) => Type::AlignedToType(
            Box::new(substitute_alias_pattern(inner, map)),
            Box::new(substitute_alias_pattern(align_ty, map)),
        ),
        Type::TemplateInstance { name, args } => Type::TemplateInstance {
            name: name.clone(),
            args: args
                .iter()
                .map(|arg| substitute_alias_pattern(arg, map))
                .collect(),
        },
        Type::Function {
            return_type,
            param_types,
            qualifiers,
        } => Type::Function {
            return_type: Box::new(substitute_alias_pattern(return_type, map)),
            param_types: param_types
                .iter()
                .map(|param| substitute_alias_pattern(param, map))
                .collect(),
            qualifiers: *qualifiers,
        },
        Type::MemberPointer {
            class_name,
            member_type,
        } => Type::MemberPointer {
            class_name: class_name.clone(),
            member_type: Box::new(substitute_alias_pattern(member_type, map)),
        },
        _ => ty.clone(),
    }
}
