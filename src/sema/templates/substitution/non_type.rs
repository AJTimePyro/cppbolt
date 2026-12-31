//! Dependent non-type template argument substitution and evaluation.

use super::expressions::substitute_expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::templates::names::substitute::substitute_template_name;
use crate::sema::templates::packs::expand::TemplateArg;

/// Substitutes the class part of a constructor initializer. A base named
/// through a template parameter (`template <class B> struct D : B { D() : B() {} };`)
/// keeps its dependent spelling otherwise; members cannot share a template
/// parameter's name, so a simple name in the mapping is a base.
pub(in crate::sema) fn substitute_ctor_initializer_name(
    name: &str,
    mapping: &HashMap<String, TemplateArg>,
) -> Result<String, CompileError> {
    if name.contains('<') {
        return substitute_template_name(name, mapping);
    }
    match mapping.get(name) {
        Some(TemplateArg::Type(ty)) => Ok(ty.to_c_type()),
        _ => Ok(name.to_string()),
    }
}

pub(in crate::sema) fn evaluate_dependent_nontype_with_sema(
    expr_str: &str,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&crate::sema::Sema>,
) -> Result<Type, CompileError> {
    if let Some(pack) = expr_str
        .strip_prefix("sizeof...")
        .and_then(|s| s.trim().strip_prefix('('))
        .and_then(|s| s.strip_suffix(')'))
        .map(str::trim)
        && let Some(arg) = mapping.get(pack)
    {
        return arg
            .pack_len()
            .map(|len| Type::NonType(len as i128))
            .ok_or_else(|| {
                CompileError::new(
                    format!("'{pack}' does not refer to the name of a parameter pack"),
                    0,
                    0,
                )
            });
    }
    match mapping.get(expr_str) {
        Some(TemplateArg::NonType(n)) => return Ok(Type::NonType(*n)),
        Some(TemplateArg::TypedNonType(n, ty)) => return Ok(Type::TypedNonType(*n, ty.clone())),
        _ => {}
    }
    let Ok(tokens) = crate::lexer::Lexer::new(expr_str).tokenize() else {
        return Ok(Type::DependentNonType(expr_str.to_string()));
    };
    let mut parser = crate::parser::Parser::new(tokens);
    // Register known templates so nested template-ids inside dependent
    // expressions are not mis-parsed as `<` comparisons.
    if let Some(sema) = sema {
        for name in sema
            .class_templates
            .keys()
            .chain(sema.alias_templates.keys())
            .chain(sema.variable_templates.keys())
        {
            parser.register_template_name(name);
        }
    }
    // Seed type parameters from mapping so `sizeof(T)` parses as a type.
    parser.active_type_params.push(
        mapping
            .iter()
            .filter(|(_, arg)| matches!(arg, TemplateArg::Type(_)))
            .map(|(name, _)| name.clone())
            .collect(),
    );
    let substitute_text = || {
        Ok(Type::DependentNonType(
            crate::sema::templates::names::substitute::substitute_dependent_text(expr_str, mapping),
        ))
    };
    let Ok(mut expr) = parser.parse_expr() else {
        return substitute_text();
    };
    substitute_expr(&mut expr, mapping, injected_class)?;
    let val = crate::sema::constexpr::eval::eval_constexpr_with_mapping(&expr, None, mapping)
        .or_else(|_| crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None));
    if let Ok(val) = val {
        return Ok(crate::sema::constexpr::eval::typed_nontype_arg(
            &expr, val, None,
        ));
    }
    // Avoid mis-parsing `<` in template-ids without Sema's template table.
    if sema.is_none() && expr_str.contains('<') {
        substitute_text()
    } else if let Some(dep) = crate::parser::types::arrays::expr_to_dependent_str(&expr) {
        Ok(Type::DependentNonType(dep))
    } else {
        Ok(Type::DependentNonType(expr_str.to_string()))
    }
}
