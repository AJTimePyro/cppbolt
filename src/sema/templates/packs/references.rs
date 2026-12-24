//! Type-pack scanning helpers shared by substitution and pack expansion.

use crate::ast::types::Type;
use crate::collections::HashSet;

pub fn scan_packs_in_type(
    ty: &Type,
    known: &HashSet<String>,
    expanded: bool,
    out: &mut Vec<(String, bool)>,
) {
    match ty {
        Type::PackExpansion(inner) => scan_packs_in_type(inner, known, true, out),
        Type::TypeParam(n) if known.contains(n) => out.push((n.clone(), expanded)),
        Type::TemplateInstance { args, .. } => args
            .iter()
            .for_each(|a| scan_packs_in_type(a, known, expanded, out)),
        Type::Pointer(i)
        | Type::Reference(i)
        | Type::RvalueReference(i)
        | Type::Const(i)
        | Type::Array(i, _)
        | Type::Aligned(i, _) => scan_packs_in_type(i, known, expanded, out),
        Type::DependentAlignas(i, pack) => {
            scan_packs_in_type(i, known, expanded, out);
            if known.contains(pack) {
                out.push((pack.clone(), true));
            }
        }
        Type::AlignedToType(i, align_ty) => {
            scan_packs_in_type(i, known, expanded, out);
            scan_packs_in_type(align_ty, known, expanded, out);
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            scan_packs_in_type(return_type, known, expanded, out);
            param_types
                .iter()
                .for_each(|p| scan_packs_in_type(p, known, expanded, out));
        }
        _ => {}
    }
}

pub fn collect_packs_in_type(ty: &Type, known: &HashSet<String>, out: &mut HashSet<String>) {
    let mut recorded = Vec::new();
    scan_packs_in_type(ty, known, true, &mut recorded);
    out.extend(recorded.into_iter().map(|(p, _)| p));
}

pub fn find_unexpanded_packs_in_type(ty: &Type, known: &HashSet<String>) -> Vec<String> {
    let mut recorded = Vec::new();
    scan_packs_in_type(ty, known, false, &mut recorded);
    recorded
        .into_iter()
        .filter(|(_, exp)| !*exp)
        .map(|(p, _)| p)
        .collect()
}

pub fn collect_type_params(ty: &Type, out: &mut HashSet<String>) {
    match ty {
        Type::TypeParam(name) => {
            out.insert(name.clone());
        }
        Type::PackExpansion(inner) => collect_type_params(inner, out),
        Type::TemplateInstance { args, .. } => {
            for arg in args {
                collect_type_params(arg, out);
            }
        }
        Type::Pointer(i)
        | Type::Reference(i)
        | Type::RvalueReference(i)
        | Type::Const(i)
        | Type::Array(i, _)
        | Type::Aligned(i, _) => collect_type_params(i, out),
        Type::AlignedToType(i, align_ty) => {
            collect_type_params(i, out);
            collect_type_params(align_ty, out);
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            collect_type_params(return_type, out);
            for param in param_types {
                collect_type_params(param, out);
            }
        }
        _ => {}
    }
}
