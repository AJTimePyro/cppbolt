//! Dependent array bound evaluation during template substitution.

use super::expressions::substitute_expr;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::{CompileError, ErrorKind};
use crate::sema::templates::packs::expand::TemplateArg;

fn type_has_dependent_array(ty: &Type) -> bool {
    match ty {
        Type::DependentArray(..) => true,
        Type::Array(inner, _)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Const(inner) => type_has_dependent_array(inner),
        _ => false,
    }
}

pub(in crate::sema) fn class_has_dependent_array(
    fields: &[crate::ast::decl::StructFieldDecl],
    methods: &[crate::ast::decl::FunctionDecl],
) -> bool {
    fields.iter().any(|(_, ty, _)| type_has_dependent_array(ty))
        || methods.iter().any(|m| {
            type_has_dependent_array(&m.return_type)
                || m.params.iter().any(|p| type_has_dependent_array(&p.ty))
        })
}

pub(super) fn resolve_mapping_array_bound(
    param_name: &str,
    mapping: &HashMap<String, TemplateArg>,
) -> Option<usize> {
    if let Some(TemplateArg::NonType(n)) = mapping.get(param_name)
        && *n >= 0
    {
        return Some(*n as usize);
    }
    if let Some(pack) = param_name
        .strip_prefix("sizeof...(")
        .and_then(|s| s.strip_suffix(')'))
        && let Some(len) = mapping.get(pack).and_then(|a| a.pack_len())
    {
        return Some(len);
    }
    None
}

pub(super) fn substitute_dependent_bound(
    param_name: &str,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<Expr, CompileError> {
    // A bare template-id such as `sz<int>` is a variable-template
    // specialization, not a `<` comparison expression.
    let is_template_id = param_name.trim_end().ends_with('>')
        && !param_name.trim_start().starts_with('(')
        && param_name
            .trim_start_matches("::")
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let mut expr = if is_template_id {
        Expr::Identifier(param_name.to_string())
    } else {
        let tokens = crate::lexer::Lexer::new(param_name).tokenize()?;
        let mut parser = crate::parser::Parser::new(tokens);
        // The bound came from spelling a dependent type back to source. Read
        // its identifiers as types so `sizeof(T::member)` stays a sizeof node.
        parser.allow_unknown_types = true;
        parser.preserve_std_unknown_types = true;
        parser.parse_expr()?
    };
    substitute_expr(&mut expr, mapping, injected_class)?;
    Ok(expr)
}

pub fn evaluate_dependent_array_size(
    param_name: &str,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<usize, CompileError> {
    if let Some(len) = resolve_mapping_array_bound(param_name, mapping) {
        return Ok(len);
    }
    let mut expr = substitute_dependent_bound(param_name, mapping, injected_class)?;
    if let Some(sema) = sema.as_deref_mut() {
        // A variable-template specialization used as a bound must be
        // instantiated before its folded value can be read.
        if param_name.contains('<') {
            let _ = sema.instantiate_variable_template(param_name, 0, 0);
        }
        resolve_sizeof_operands(&mut expr, sema, "in array bound")?;
    }
    let constants: HashMap<String, i128> = sema
        .as_ref()
        .map(|s| s.static_const_values.clone())
        .unwrap_or_default();
    // Layout lives on Sema; without it `Type::size_of` falls back to 4.
    let steps = std::cell::Cell::new(0);
    let env = crate::sema::constexpr::eval::ConstexprEnv {
        struct_sizes: sema.as_ref().map(|s| &s.struct_sizes),
        constants: Some(&constants),
        pack_lengths: None,
        struct_aligns: sema.as_ref().map(|s| &s.struct_aligns),
        pointers: sema.as_ref().map(|s| &s.static_pointer_values),
        floats: sema.as_ref().map(|s| &s.static_float_values),
        locals: None,
        heap: None,
        frame: None,
        sema: sema.as_deref(),
        current_class: sema.as_ref().and_then(|s| s.current_class.as_deref()),
        namespace: None,
        steps: Some(&steps),
        call_depth: 0,
    };
    match crate::sema::constexpr::eval::eval_integral_constexpr_with_env(&expr, env) {
        Ok(val) if val >= 0 => Ok(val as usize),
        Ok(_) => Err(CompileError::new(
            "Array dimension must be non-negative integer constant",
            0,
            0,
        )),
        Err(error) => Err(error),
    }
}

/// Resolves qualified struct operands of every `sizeof`/`alignof` in `expr`,
/// including ones nested inside composite expressions such as
/// `sizeof(T::type) + 1`. `context` is used in the diagnostic for a missing
/// nested type.
pub(in crate::sema) fn resolve_sizeof_operands(
    expr: &mut Expr,
    sema: &mut crate::sema::Sema,
    context: &str,
) -> Result<(), CompileError> {
    match expr {
        Expr::SizeofType(ty) | Expr::AlignofType(ty) | Expr::IsEmptyType(ty) => {
            if let Type::Struct(name) = ty
                && name.contains("::")
            {
                let resolved = sema.resolve_type_name_for_sizeof(name)?.ok_or_else(|| {
                    CompileError::new(format!("unresolved type '{name}' {context}"), 0, 0)
                        .with_kind(ErrorKind::Substitution)
                })?;
                *ty = resolved;
            }
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::SizeofExpr(expr) => {
            resolve_sizeof_operands(expr, sema, context)?;
        }
        Expr::Binary { left, right, .. } => {
            resolve_sizeof_operands(left, sema, context)?;
            resolve_sizeof_operands(right, sema, context)?;
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            resolve_sizeof_operands(cond, sema, context)?;
            resolve_sizeof_operands(then_expr, sema, context)?;
            resolve_sizeof_operands(else_expr, sema, context)?;
        }
        _ => {}
    }
    Ok(())
}
