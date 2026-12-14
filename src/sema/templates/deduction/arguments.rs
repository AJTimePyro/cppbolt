//! Template argument deduction and explicit template argument resolution.

use super::types::{DeductionSite, DerivedToBase, deduce_type, type_has_template_param};
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::{Expr, ExprPos};
use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::lexer::TokenKind;
use crate::sema::Sema;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::specialization::deduce::MatchContext;
use crate::sema::templates::substitution::substitute_explicit_params;

/// Splits a template call identifier such as `my_max<int>` into `("my_max", "int")`.
pub fn split_template_call_name(name: &str) -> Option<(&str, &str)> {
    if !name.ends_with('>') {
        return None;
    }
    let mut depth = 0;
    let mut paren = 0i32;
    let mut open = None;
    for (i, &b) in name.as_bytes().iter().enumerate().rev() {
        // Angle brackets inside a parenthesized expression (a comparison or
        // an `->`) are not template delimiters.
        match b {
            b')' => paren += 1,
            b'(' => paren -= 1,
            b'>' if paren == 0 => depth += 1,
            b'<' if paren == 0 => {
                depth -= 1;
                if depth == 0 {
                    open = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let open = open?;
    Some((&name[..open], &name[open + 1..name.len() - 1]))
}

/// Parses a comma-separated list of types using the compiler's lexer and parser.
pub(in crate::sema) fn parse_types_list_inner(
    s: &str,
    known_templates: &[String],
    type_params: &[String],
    preserve_std: bool,
) -> Result<Vec<Type>, CompileError> {
    let mut lexer = crate::lexer::Lexer::new(s);
    let tokens = lexer.tokenize()?;
    let mut parser = crate::parser::Parser::new(tokens);
    parser.allow_unknown_types = true;
    parser.preserve_std_unknown_types = preserve_std;
    for t in known_templates {
        parser.register_template_name(t);
    }
    if !type_params.is_empty() {
        let set: crate::collections::HashSet<String> = type_params.iter().cloned().collect();
        parser.active_type_params.push(set);
    }
    let mut types = Vec::new();
    while parser.peek() != &TokenKind::Eof {
        types.push(parser.parse_template_arg_type()?);
        if parser.peek() != &TokenKind::Comma {
            break;
        }
        parser.advance();
    }
    Ok(types)
}

pub fn parse_types_list_with_params(
    s: &str,
    known_templates: &[String],
    type_params: &[String],
) -> Result<Vec<Type>, CompileError> {
    parse_types_list_inner(s, known_templates, type_params, false)
}

/// Convenience wrapper for parsing type lists without active type parameters.
pub fn parse_types_list(s: &str, known_templates: &[String]) -> Result<Vec<Type>, CompileError> {
    parse_types_list_inner(s, known_templates, &[], false)
}

/// Deduces template arguments for a function template call.
fn deduce_pack_arguments(
    pack_param: &crate::ast::decl::Param,
    site: DeductionSite<'_>,
    call_args: (&[Type], &[Expr]),
    start: usize,
) -> Result<(String, Vec<Type>), CompileError> {
    let template_params: &[TemplateParam] = site.1.map_or(&[], |ctx| ctx.params);
    let (arg_types, args) = call_args;
    let pos = site.0;
    let pattern_ty = match &pack_param.ty {
        Type::PackExpansion(inner) => &**inner,
        other => other,
    };
    let pack_name = match pattern_ty {
        Type::TypeParam(name) => name.clone(),
        _ => template_params
            .iter()
            .find(|p| p.is_pack)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| pack_param.name.clone()),
    };

    let mut pack_types = Vec::new();
    for (i, arg_ty) in arg_types.iter().enumerate().skip(start) {
        let is_lval = crate::sema::overloads::adl::expr_is_lvalue(args.get(i), arg_ty);
        let adjusted_arg_ty = if !pattern_ty.is_reference() {
            arg_ty.strip_reference().decay_array()
        } else {
            arg_ty.clone()
        };
        let mut elem_deduced = HashMap::default();
        deduce_type(
            pattern_ty,
            &adjusted_arg_ty,
            &mut elem_deduced,
            is_lval,
            site,
        )?;
        let deduced_ty = elem_deduced
            .remove(&pack_name)
            .or_else(|| {
                template_params
                    .iter()
                    .find(|p| p.is_pack)
                    .and_then(|p| elem_deduced.remove(&p.name))
            })
            .or_else(|| {
                let mut items: Vec<_> = elem_deduced.into_iter().collect();
                items.sort_by(|a, b| a.0.cmp(&b.0));
                items.into_iter().next().map(|(_, ty)| ty)
            });
        match deduced_ty {
            Some(TemplateArg::Type(t)) => pack_types.push(t),
            Some(TemplateArg::NonType(v)) => pack_types.push(Type::NonType(v)),
            _ => {
                return Err(CompileError::new(
                    format!("could not deduce template argument for '{}'", pack_name),
                    pos.line,
                    pos.col,
                ));
            }
        }
    }
    Ok((pack_name, pack_types))
}

fn validate_arg_counts(
    has_pack: bool,
    fixed_params: &[&crate::ast::decl::Param],
    total_params: usize,
    arg_count: usize,
    pos: ExprPos,
) -> Result<(), CompileError> {
    if !has_pack && arg_count > total_params {
        return Err(CompileError::new(
            format!(
                "too many arguments for function template: expected at most {}, found {}",
                total_params, arg_count
            ),
            pos.line,
            pos.col,
        ));
    }
    let min_args = fixed_params
        .iter()
        .take_while(|p| p.default_val.is_none())
        .count();
    if arg_count < min_args {
        return Err(CompileError::new(
            format!(
                "too few arguments for function template: expected at least {}, found {}",
                min_args, arg_count
            ),
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

fn insert_explicit_template_args(
    template_params: &[TemplateParam],
    explicit_args: &[Type],
    deduced: &mut HashMap<String, TemplateArg>,
    explicit_pack: &mut Vec<Type>,
) {
    // A parameter pack need not be the last template parameter. Explicit
    // arguments fill the non-pack parameters before the pack, and every
    // remaining explicit argument is absorbed by the pack; parameters after
    // the pack are left for deduction from the call.
    let pack_index = template_params.iter().position(|p| p.is_pack);
    let non_pack_t_count = pack_index.unwrap_or(template_params.len());
    for (i, explicit_arg) in explicit_args.iter().enumerate() {
        if i < non_pack_t_count {
            let mut arg = bind_template_arg(&template_params[i], explicit_arg);
            // A null non-type argument needs the declared parameter type so
            // substitution can emit a correctly typed null member pointer.
            if let TemplateArg::NonTypeNull(ty) = &mut arg
                && ty.is_none()
            {
                *ty = template_params[i].param_type.clone();
            }
            deduced.insert(template_params[i].name.clone(), arg);
        } else if pack_index.is_some() {
            explicit_pack.push(explicit_arg.clone());
        }
    }
}

fn validate_explicit_pack_count(
    has_pack: bool,
    fixed_params: usize,
    explicit_pack: usize,
    args: usize,
    pos: ExprPos,
) -> Result<(), CompileError> {
    if has_pack && args < fixed_params + explicit_pack {
        return Err(CompileError::new(
            format!(
                "too few arguments for function template: expected at least {}, found {}",
                fixed_params + explicit_pack,
                args
            ),
            pos.line,
            pos.col,
        ));
    }
    Ok(())
}

/// Deduces template arguments for a function template call.
pub fn deduce_template_arguments(
    (template_params, sema): (&[TemplateParam], &Sema),
    func_decl: &FunctionDecl,
    explicit_args: &[Type],
    call_args: (&[Type], &[Expr]),
    pos: ExprPos,
) -> Result<HashMap<String, TemplateArg>, CompileError> {
    let context = MatchContext {
        sema,
        params: template_params,
        argument_params: &[],
    };
    let site = (pos, Some(&context), DerivedToBase::Allowed);
    let (arg_types, args) = call_args;
    let has_pack = func_decl.params.last().is_some_and(|p| p.is_pack);
    let non_pack_count = if has_pack {
        func_decl.params.len().saturating_sub(1)
    } else {
        func_decl.params.len()
    };
    // A function parameter pack before the deduced pack is a non-deduced
    // context: it contributes no arguments, so only fixed parameters consume
    // positions in the call.
    let fixed_params: Vec<_> = func_decl.params[..non_pack_count]
        .iter()
        .filter(|p| !p.is_pack)
        .collect();
    validate_arg_counts(
        has_pack || func_decl.qualifiers.is_variadic,
        &fixed_params,
        func_decl.params.len(),
        arg_types.len(),
        pos,
    )?;

    let pack_index = template_params.iter().position(|p| p.is_pack);
    let mut deduced: HashMap<String, TemplateArg> = HashMap::default();
    let mut explicit_pack = Vec::new();
    insert_explicit_template_args(
        template_params,
        explicit_args,
        &mut deduced,
        &mut explicit_pack,
    );
    validate_explicit_pack_count(
        has_pack,
        fixed_params.len(),
        explicit_pack.len(),
        arg_types.len(),
        pos,
    )?;

    let substituted_decl = substitute_explicit_params(func_decl, &deduced);
    let substituted_fixed: Vec<&crate::ast::decl::Param> = substituted_decl.params
        [..non_pack_count]
        .iter()
        .filter(|p| !p.is_pack)
        .collect();
    deduce_fixed_params(&substituted_fixed, (arg_types, args), &mut deduced, site)?;

    if has_pack {
        let (pack_name, deduced_pack) = deduce_pack_arguments(
            &func_decl.params[non_pack_count],
            site,
            call_args,
            fixed_params.len() + explicit_pack.len(),
        )?;
        let mut pack_types = explicit_pack;
        pack_types.extend(deduced_pack);
        deduced.insert(pack_name, TemplateArg::TypePack(pack_types));
    } else if let Some(index) = pack_index
        && !explicit_pack.is_empty()
    {
        deduced.insert(
            template_params[index].name.clone(),
            TemplateArg::TypePack(explicit_pack),
        );
    }
    Ok(deduced)
}

fn deduce_fixed_params(
    fixed_params: &[&Param],
    (arg_types, args): (&[Type], &[Expr]),
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let template_params: &[TemplateParam] = site.1.map_or(&[], |ctx| ctx.params);
    for (i, p) in fixed_params.iter().enumerate() {
        if i >= arg_types.len() {
            break;
        }
        if let Some(Expr::InitializerList { elements, .. }) = args.get(i)
            && let Type::TemplateInstance { name, args: inner } = &p.ty
            && crate::name::QualifiedName::new(name).plain() == "initializer_list"
            && inner.len() == 1
            && let Some(ctx) = site.1
        {
            let mut probe = ctx.sema.clone();
            for element in elements {
                let mut element = element.clone();
                let elem_ty = probe.analyze_expr_keeping_reference(&mut element)?;
                deduce_type(&inner[0], &elem_ty, deduced, false, site)?;
            }
            continue;
        }
        let arg_ty = &arg_types[i];
        let is_lval = crate::sema::overloads::adl::expr_is_lvalue(args.get(i), arg_ty);
        let adjusted_arg_ty = if !p.ty.is_reference() {
            arg_ty.strip_reference().decay_array()
        } else {
            arg_ty.clone()
        };
        if type_has_template_param(&p.ty, template_params) {
            deduce_type(&p.ty, &adjusted_arg_ty, deduced, is_lval, site)?;
        }
    }
    Ok(())
}

pub fn fill_default_template_args(
    name: &str,
    template_params: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
) -> Result<Vec<Type>, CompileError> {
    let result = super::defaults::complete_unresolved_args(name, template_params, args, pos)?;
    validate_template_arg_kinds(template_params, &result, pos)?;
    Ok(result)
}

pub(in crate::sema) fn validate_template_arg_kinds(
    params: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
) -> Result<(), CompileError> {
    for (i, arg) in args.iter().enumerate() {
        let Some(param) = params.get(i).or_else(|| params.last()) else {
            continue;
        };
        if param.template_params.is_some() {
            validate_template_name_form(arg, pos)?;
            continue;
        }
        // Only an address/reference dependent argument is known to be a
        // non-type expression. A bare DependentNonType may be unevaluable
        // (`T<bad()>`), so it is rejected now and checked at instantiation;
        // no corpus test needs a genuinely dependent non-prefixed expression.
        let is_nontype_arg = matches!(
            arg,
            Type::NonType(_) | Type::TypedNonType(..) | Type::TypeParam(_)
        ) || matches!(arg, Type::DependentNonType(s) if {
            let prefix = crate::sema::templates::packs::expand::ADDRESS_ARG_PREFIX;
            let ref_prefix = crate::sema::templates::packs::expand::REFERENCE_ARG_PREFIX;
            s.starts_with(prefix) || s.starts_with(ref_prefix)
        });
        let is_null_argument = matches!(arg, Type::DependentNonType(s)
            if s == crate::sema::templates::packs::expand::NULL_ARG_PREFIX)
            && matches!(
                param.param_type,
                Some(Type::Auto | Type::Nullptr | Type::Pointer(_) | Type::MemberPointer { .. })
            );
        if param.param_type.is_some() && !is_nontype_arg && !is_null_argument {
            return Err(CompileError::new(
                "template argument for non-type parameter must be a constant expression",
                pos.0,
                pos.1,
            ));
        }
        if let Some(param_ty) = &param.param_type
            && !is_null_argument
        {
            validate_nontype_narrowing(param_ty, arg, &HashMap::default(), pos)?;
        }
        if param.param_type.is_none() && matches!(arg, Type::NonType(_) | Type::TypedNonType(..)) {
            return Err(CompileError::new(
                format!(
                    "type template parameter '{}' cannot take non-type argument",
                    param.name
                ),
                pos.0,
                pos.1,
            ));
        }
    }
    Ok(())
}

pub(in crate::sema) use crate::sema::templates::non_type::narrowing::validate_nontype_narrowing;

pub(in crate::sema) fn validate_template_name_form(
    arg: &Type,
    pos: (usize, usize),
) -> Result<(), CompileError> {
    match arg {
        Type::Struct(name) | Type::DependentNested(name) if !name.ends_with('>') => Ok(()),
        Type::TypeParam(_) => Ok(()),
        Type::PackExpansion(inner) => validate_template_name_form(inner, pos),
        _ => Err(CompileError::new(
            "template template argument must name a template",
            pos.0,
            pos.1,
        )),
    }
}

pub(in crate::sema) fn bind_template_arg(param: &TemplateParam, arg: &Type) -> TemplateArg {
    match (arg, param.template_params.as_deref()) {
        (Type::Struct(name) | Type::TypeParam(name), Some(params)) => {
            TemplateArg::Template(name.clone(), params.into())
        }
        _ => TemplateArg::from(arg.clone()),
    }
}

pub fn build_template_arg_map(
    template_params: &[TemplateParam],
    effective_args: &[Type],
) -> HashMap<String, crate::sema::templates::packs::expand::TemplateArg> {
    use crate::sema::templates::packs::expand::TemplateArg;
    let mut mapping = HashMap::default();
    let has_pack = template_params.last().is_some_and(|p| p.is_pack);
    let non_pack_count = if has_pack {
        template_params.len().saturating_sub(1)
    } else {
        template_params.len()
    };
    for (param, arg) in template_params[..non_pack_count]
        .iter()
        .zip(effective_args.iter())
    {
        let binding = bind_template_arg(param, arg);
        mapping.insert(param.name.clone(), binding);
    }
    if has_pack && let Some(pack_param) = template_params.last() {
        let trailing = if effective_args.len() > non_pack_count {
            &effective_args[non_pack_count..]
        } else {
            &[]
        };
        if pack_param
            .param_type
            .as_ref()
            .is_some_and(|ty| *ty != Type::Auto)
        {
            let vals = trailing
                .iter()
                .filter_map(|t| match t {
                    Type::NonType(v) => Some(*v),
                    _ => None,
                })
                .collect();
            mapping.insert(pack_param.name.clone(), TemplateArg::NonTypePack(vals));
        } else {
            mapping.insert(
                pack_param.name.clone(),
                TemplateArg::TypePack(trailing.to_vec()),
            );
        }
    }
    mapping
}
