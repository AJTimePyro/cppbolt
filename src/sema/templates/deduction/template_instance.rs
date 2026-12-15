//! Deduction of class template parameters from derived class arguments.

use super::arguments::split_template_call_name;
use super::types::{
    DeductionSite, DerivedToBase, deduce_pack_expansion, deduce_type,
    extract_concrete_template_args, template_names_match,
};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::templates::deduction::argument_match::record_deduced;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::collections::HashMap;

/// Deduces one argument nested inside a template-id. Unlike a top-level
/// by-value parameter, a nested argument keeps its cv-qualifiers
/// ([temp.deduct.call]/4), so a bare type parameter binds `arg` unchanged.
fn deduce_nested_arg(
    param: &Type,
    arg: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    if let Type::TypeParam(name) = param {
        return record_deduced(name, TemplateArg::Type(arg.clone()), deduced, site.0);
    }
    deduce_type(param, arg, deduced, true, site)
}

pub(super) fn deduce_template_instance(
    name: &str,
    args: &[Type],
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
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
            deduce_nested_arg(&args[i], &concrete_args[i], deduced, nested_site)?;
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
        deduce_nested_arg(p_arg, a_arg, deduced, nested_site)?;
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
            .all(|(p, a)| deduce_nested_arg(p, a, &mut trial, no_mode).is_ok())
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
