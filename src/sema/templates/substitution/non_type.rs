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

#[cfg(test)]
pub fn evaluate_dependent_nontype(
    expr_str: &str,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<Type, CompileError> {
    evaluate_dependent_nontype_with_sema(expr_str, mapping, injected_class, None)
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
    {
        let pack = pack.trim();
        if let Some(arg) = mapping.get(pack) {
            if let Some(len) = arg.pack_len() {
                return Ok(Type::NonType(len as i128));
            }
            return Err(CompileError::new(
                format!("'{pack}' does not refer to the name of a parameter pack"),
                0,
                0,
            ));
        }
    }
    if let Some(TemplateArg::NonType(n)) = mapping.get(expr_str) {
        return Ok(Type::NonType(*n));
    }

    if let Some(TemplateArg::TypedNonType(n, ty)) = mapping.get(expr_str) {
        return Ok(Type::TypedNonType(*n, ty.clone()));
    }

    let mut lexer = crate::lexer::Lexer::new(expr_str);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(_) => return Ok(Type::DependentNonType(expr_str.to_string())),
    };
    let mut parser = crate::parser::Parser::new(tokens);
    // Register known templates so nested template-ids inside dependent
    // expressions (e.g. `std::is_same<..., std::type_identity_t<V>>::value`)
    // are not mis-parsed as `<` comparisons and re-serialized with parens.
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
    // The spelling is re-parsed without the declaration's template scope, so
    // seed the type parameters the mapping knows about. Otherwise `sizeof(T)`
    // is read as `sizeof` of an expression and keeps the unresolved name.
    parser.active_type_params.push(
        mapping
            .iter()
            .filter(|(_, arg)| matches!(arg, TemplateArg::Type(_)))
            .map(|(name, _)| name.clone())
            .collect(),
    );
    let mut expr = match parser.parse_expr() {
        Ok(e) => e,
        Err(_) => {
            // The dependent spelling may not re-parse (e.g. `!Trait<T>::v`).
            // Substitute the parameters textually and let sema resolve it.
            return Ok(Type::DependentNonType(
                crate::sema::templates::names::substitute::substitute_dependent_text(
                    expr_str, mapping,
                ),
            ));
        }
    };
    substitute_expr(&mut expr, mapping, injected_class)?;
    match crate::sema::constexpr::eval::eval_constexpr_with_mapping(&expr, None, mapping) {
        Ok(val) => Ok(crate::sema::constexpr::eval::typed_nontype_arg(
            &expr, val, None,
        )),
        Err(_) => match crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None) {
            Ok(val) => Ok(crate::sema::constexpr::eval::typed_nontype_arg(
                &expr, val, None,
            )),
            Err(_) => {
                // Without Sema's template-name table, `<` inside nested
                // template-ids (e.g. `is_same<A, alias<V>>::value`) can be
                // mis-parsed as a comparison and corrupted by re-serialization.
                if sema.is_none() && expr_str.contains('<') {
                    Ok(Type::DependentNonType(
                        crate::sema::templates::names::substitute::substitute_dependent_text(
                            expr_str, mapping,
                        ),
                    ))
                } else if let Some(dep) = crate::parser::types::arrays::expr_to_dependent_str(&expr)
                {
                    Ok(Type::DependentNonType(dep))
                } else {
                    Ok(Type::DependentNonType(expr_str.to_string()))
                }
            }
        },
    }
}
