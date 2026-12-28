//! Template-argument comparison helpers.

use crate::ast::expr::ExprPos;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::TemplateArg;

pub(in crate::sema) fn template_args_match(a: &TemplateArg, b: &TemplateArg) -> bool {
    match (a, b) {
        (TemplateArg::Type(t1), TemplateArg::Type(t2)) => {
            t1 == t2 || t1.to_c_type() == t2.to_c_type()
        }
        (TemplateArg::TypePack(p1), TemplateArg::TypePack(p2)) => {
            p1.len() == p2.len()
                && p1
                    .iter()
                    .zip(p2.iter())
                    .all(|(t1, t2)| t1 == t2 || t1.to_c_type() == t2.to_c_type())
        }
        (TemplateArg::Template(a, _), TemplateArg::Template(b, _)) => a == b,
        (TemplateArg::TypedNonType(a, at), TemplateArg::TypedNonType(b, bt)) => a == b && at == bt,
        (TemplateArg::NonType(v1), TemplateArg::NonType(v2)) => v1 == v2,
        (TemplateArg::NonTypePack(v1), TemplateArg::NonTypePack(v2)) => v1 == v2,
        (TemplateArg::NonTypeAddress(a), TemplateArg::NonTypeAddress(b)) => a == b,
        (TemplateArg::NonTypeReference(a), TemplateArg::NonTypeReference(b)) => a == b,
        (TemplateArg::NonTypeNull(_), TemplateArg::NonTypeNull(_)) => true,
        _ => false,
    }
}
pub(in crate::sema) fn format_template_arg(arg: &TemplateArg) -> String {
    match arg {
        TemplateArg::Type(t) => t.to_c_type(),
        TemplateArg::Template(name, _) => name.clone(),
        TemplateArg::NonType(v) => v.to_string(),
        TemplateArg::TypedNonType(v, ty) => format!("static_cast<{}>({v})", ty.to_c_type()),
        TemplateArg::NonTypeAddress(addr) => format!("&{addr}"),
        TemplateArg::NonTypeReference(name) => name.clone(),
        TemplateArg::NonTypeNull(_) => "nullptr".to_string(),
        TemplateArg::TypePack(ts) => {
            let names: Vec<_> = ts.iter().map(|t| t.to_c_type()).collect();
            names.join(", ")
        }
        TemplateArg::NonTypePack(vs) => {
            let names: Vec<_> = vs.iter().map(|v| v.to_string()).collect();
            names.join(", ")
        }
    }
}
pub(in crate::sema) fn record_deduced(
    name: &str,
    deduced_arg: TemplateArg,
    deduced: &mut HashMap<String, TemplateArg>,
    pos: ExprPos,
) -> Result<(), CompileError> {
    if let Some(existing) = deduced.get(name) {
        if !template_args_match(existing, &deduced_arg) {
            return Err(CompileError::new(
                format!(
                    "template argument deduction conflict for '{}': deduced '{}' and '{}'",
                    name,
                    format_template_arg(existing),
                    format_template_arg(&deduced_arg)
                ),
                pos.line,
                pos.col,
            ));
        }
    } else {
        deduced.insert(name.to_string(), deduced_arg);
    }
    Ok(())
}

/// Deduces one argument nested inside a composed type. Unlike a top-level
/// by-value parameter, a nested argument keeps its cv-qualifiers
/// ([temp.deduct.call]/4), so a bare type parameter binds `arg` unchanged.
pub(in crate::sema) fn deduce_nested_type(
    param: &Type,
    arg: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: super::types::DeductionSite<'_>,
) -> Result<(), CompileError> {
    if let Type::TypeParam(name) = param {
        // A non-type argument deduces a non-type parameter, not a type.
        let deduced_arg = match arg {
            Type::NonType(value) => TemplateArg::NonType(*value),
            Type::TypedNonType(value, ty) => TemplateArg::TypedNonType(*value, ty.clone()),
            _ => TemplateArg::Type(arg.clone()),
        };
        return record_deduced(name, deduced_arg, deduced, site.0);
    }
    super::types::deduce_type(param, arg, deduced, true, site)
}
