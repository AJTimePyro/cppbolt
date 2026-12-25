//! Deduction: matching a pattern against a concrete type to bind parameters.

use super::arguments::match_pattern_args;
use super::select::{alias_definition, expand_alias_pattern};
use crate::sema::constexpr::eval::integral_template_argument;
use crate::sema::templates::deduction::argument_match::record_deduced;
use crate::sema::templates::deduction::arguments::validate_template_name_form;
use crate::sema::templates::deduction::arguments::{
    build_template_arg_map, fill_default_template_args, split_template_call_name,
};
use crate::sema::templates::names::callees::parse_types_list_preserving_std;
use crate::sema::templates::names::substitute::complete_template_head_arguments;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::substitution::substitute_type;
use crate::sema::*;

pub(in crate::sema) struct MatchContext<'a> {
    pub sema: &'a Sema,
    pub params: &'a [TemplateParam],
    pub argument_params: &'a [TemplateParam],
}

impl MatchContext<'_> {
    fn named_template(&self, name: &str) -> Option<(&str, &[TemplateParam])> {
        if let Some(param) = self.argument_params.iter().find(|p| p.name == name) {
            return Some((&param.name, param.template_params.as_deref()?));
        }
        self.sema.named_template(name)
    }

    pub(in crate::sema) fn template_params(&self, name: &str) -> Option<&[TemplateParam]> {
        self.params
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.template_params.as_deref())
    }
}

impl Sema {
    pub(in crate::sema) fn named_template(&self, name: &str) -> Option<(&str, &[TemplateParam])> {
        let plain = QualifiedName::new(name).plain();
        if let Some((class, params)) = self
            .class_templates
            .get(name)
            .or_else(|| self.class_templates.get(plain))
        {
            return Some((&class.name, params));
        }
        self.alias_templates
            .get_key_value(name)
            .or_else(|| self.alias_templates.get_key_value(plain))
            .map(|(identity, (params, _))| (identity.as_str(), params.as_slice()))
    }

    pub(in crate::sema) fn validate_explicit_type_argument(
        &self,
        arg: &Type,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if let Type::Struct(name) = arg
            && {
                let stripped = crate::name::QualifiedName::new(name).strip_root();
                !self.struct_layouts.contains_key(stripped)
                    && !self.incomplete_structs.contains(stripped)
            }
            && self.named_template(name).is_some()
        {
            return Err(CompileError::new(
                format!("template argument '{name}' names a template where a type is required"),
                pos.0,
                pos.1,
            )
            .with_kind(crate::diagnostics::ErrorKind::Substitution));
        }
        Ok(())
    }

    pub(in crate::sema) fn resolve_template_head_argument(
        &mut self,
        expected: &[TemplateParam],
        arg: &mut Type,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        validate_template_name_form(arg, pos)?;
        let (Type::Struct(name) | Type::DependentNested(name)) = arg else {
            return Ok(());
        };
        let mut resolved = self.resolve_alias_in_qualified_name(name);
        if self.named_template(&resolved).is_none()
            && let Some((owner, member)) = Self::split_static_member_name(&resolved)
            && let Some(canonical) = self.ensure_class_instantiated(owner, pos.0, pos.1)?
        {
            resolved = format!("{canonical}::{member}");
        }
        let (canonical, actual) = self.named_template(&resolved).ok_or_else(|| {
            CompileError::new(
                format!("template argument '{name}' does not name a class or alias template"),
                pos.0,
                pos.1,
            )
            .with_kind(crate::diagnostics::ErrorKind::Substitution)
        })?;
        if !super::arguments::compatible_template_params(expected, actual) {
            return Err(CompileError::new(
                format!("incompatible signature for template argument '{name}'"),
                pos.0,
                pos.1,
            )
            .with_kind(crate::diagnostics::ErrorKind::Substitution));
        }
        *arg = Type::Struct(canonical.to_string());
        Ok(())
    }
}

pub(in crate::sema) fn match_pattern_arg(
    pattern: &Type,
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    if let Some(result) = match_alias_arg(pattern, concrete, bindings, ctx) {
        return result;
    }
    if let Some(result) = match_wrapper_arg(pattern, concrete, bindings, ctx) {
        return result;
    }
    if let Some(result) = match_array_arg(pattern, concrete, bindings, ctx) {
        return result;
    }
    match pattern {
        Type::TypeParam(p) => {
            let Some(params) = ctx.template_params(p) else {
                if let Some(TemplateArg::Type(existing)) = bindings.get(p) {
                    return ctx.sema.is_same_implicit_std_type(existing, concrete);
                }
                return bind_type_param(p, concrete, bindings);
            };
            let (Type::Struct(name) | Type::TypeParam(name)) = concrete else {
                return false;
            };
            ctx.named_template(name).is_some_and(|(identity, actual)| {
                super::arguments::compatible_template_params(params, actual)
                    && bind_argument(
                        p,
                        TemplateArg::Template(identity.to_string(), params.into()),
                        bindings,
                    )
            })
        }
        Type::DependentNonType(p)
            if ctx
                .params
                .iter()
                .any(|param| &param.name == p && param.param_type.is_some()) =>
        {
            (matches!(concrete, Type::DependentNonType(_)) || is_folded_nontype(concrete))
                && bind_type_param(p, concrete, bindings)
        }
        Type::Function {
            return_type: p_ret,
            param_types: p_params,
            qualifiers: p_qual,
        } => match concrete {
            Type::Function {
                return_type: c_ret,
                param_types: c_params,
                qualifiers: c_qual,
            } => {
                p_qual == c_qual
                    && match_pattern_arg(p_ret, c_ret, bindings, ctx)
                    && match_pattern_args(p_params, c_params, bindings, ctx)
            }
            _ => false,
        },
        Type::MemberPointer {
            class_name: p_class,
            member_type: p_member,
        } => match_member_pointer_arg(p_class, p_member, concrete, bindings, ctx),
        Type::TemplateInstance { name, args } => {
            match_template_instance_arg(name, args, concrete, bindings, ctx)
        }
        // Defer these non-deduced contexts until the other arguments bind their parameters.
        Type::Decltype { .. } | Type::DependentNested(_) => {
            ctx.argument_params.is_empty() || pattern == concrete
        }
        Type::DependentNonType(_) if is_folded_nontype(concrete) => true,
        Type::Struct(name) if name.contains("decltype") => true,
        _ => pattern == concrete,
    }
}

fn match_alias_arg(
    pattern: &Type,
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> Option<bool> {
    // A template parameter can shadow an alias. Defer unresolved aliases to
    // `confirm_resolved_pattern`.
    if let Type::TemplateInstance { name, .. } = pattern
        && ctx.template_params(name).is_none()
    {
        if let Some(expanded) = expand_alias_pattern(pattern, &ctx.sema.alias_templates) {
            return Some(match_pattern_arg(&expanded, concrete, bindings, ctx));
        }
        if alias_definition(name, &ctx.sema.alias_templates).is_some() {
            return Some(true);
        }
    }
    if !ctx.argument_params.is_empty()
        && let Type::TemplateInstance { name, .. } = concrete
        && !ctx.argument_params.iter().any(|param| &param.name == name)
        && let Some(expanded) = expand_alias_pattern(concrete, &ctx.sema.alias_templates)
    {
        return Some(match_pattern_arg(pattern, &expanded, bindings, ctx));
    }
    None
}

fn is_folded_nontype(ty: &Type) -> bool {
    matches!(ty, Type::NonType(_) | Type::TypedNonType(..))
}

fn bind_type_param(p: &str, concrete: &Type, bindings: &mut HashMap<String, TemplateArg>) -> bool {
    bind_argument(p, TemplateArg::from(concrete.clone()), bindings)
}

pub(in crate::sema) fn bind_argument(
    p: &str,
    arg: TemplateArg,
    bindings: &mut HashMap<String, TemplateArg>,
) -> bool {
    if let Some(existing) = bindings.get(p) {
        existing == &arg
    } else {
        bindings.insert(p.to_string(), arg);
        true
    }
}

/// Matches the four wrapper kinds against a concrete type of the same kind.
/// Returns `None` only when `pattern` is not a wrapper.
fn match_wrapper_arg(
    pattern: &Type,
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> Option<bool> {
    let (inner_p, inner_c) = match (pattern, concrete) {
        (Type::Const(p), Type::Const(c))
        | (Type::Pointer(p), Type::Pointer(c))
        | (Type::Reference(p), Type::Reference(c))
        | (Type::RvalueReference(p), Type::RvalueReference(c)) => (p.as_ref(), c.as_ref()),
        (Type::Const(_) | Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_), _) => {
            return Some(false);
        }
        _ => return None,
    };
    Some(match_pattern_arg(inner_p, inner_c, bindings, ctx))
}

fn match_array_arg(
    pattern: &Type,
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> Option<bool> {
    let matched = match pattern {
        // `T[]` matches only an unbounded array; a written bound, including
        // `T[0]`, matches only that exact bound.
        Type::Array(p_inner, p_n) => match concrete {
            Type::Array(c_inner, c_n) if *p_n == *c_n => {
                match_pattern_arg(p_inner, c_inner, bindings, ctx)
            }
            _ => false,
        },
        // A deduced bound names a real array bound. It cannot bind to the
        // unbounded-array marker, which is a distinct type in C++.
        Type::DependentArray(p_inner, bound) => match concrete {
            Type::Array(c_inner, c_n) if *c_n != crate::ast::types::UNBOUNDED_ARRAY => {
                bind_argument(bound, TemplateArg::NonType(*c_n as i128), bindings)
                    && match_pattern_arg(p_inner, c_inner, bindings, ctx)
            }
            Type::DependentArray(c_inner, c_bound) => {
                bind_type_param(bound, &Type::DependentNonType(c_bound.clone()), bindings)
                    && match_pattern_arg(p_inner, c_inner, bindings, ctx)
            }
            _ => false,
        },
        _ => return None,
    };
    Some(matched)
}

fn match_member_pointer_arg(
    p_class: &str,
    p_member: &Type,
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    let Type::MemberPointer {
        class_name: c_class,
        member_type: c_member,
    } = concrete
    else {
        return false;
    };
    if ctx.params.iter().any(|p| p.name == p_class) {
        let arg = TemplateArg::Type(Type::Struct(c_class.clone()));
        if !bind_argument(p_class, arg, bindings) {
            return false;
        }
    } else if !QualifiedName::new(p_class).matches(QualifiedName::new(c_class)) {
        return false;
    }
    match_pattern_arg(p_member, c_member, bindings, ctx)
}

fn match_template_instance_arg(
    p_name: &str,
    p_args: &[Type],
    concrete: &Type,
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    let mut match_instance = |c_name: &str, c_args: &[Type]| {
        let Some(params) = ctx.template_params(p_name) else {
            return QualifiedName::new(p_name).matches(QualifiedName::new(c_name))
                && match_pattern_args(p_args, c_args, bindings, ctx);
        };
        let Some((identity, actual)) = ctx.named_template(c_name) else {
            return false;
        };
        if !super::arguments::compatible_template_params(params, actual)
            || !bind_argument(
                p_name,
                TemplateArg::Template(identity.to_string(), params.into()),
                bindings,
            )
        {
            return false;
        }
        let completed;
        let p_args = if p_args.len() < params.len()
            && !matches!(p_args.last(), Some(Type::PackExpansion(_)))
        {
            let Ok(args) =
                complete_template_head_arguments(p_name, params, p_args, bindings, (0, 0))
            else {
                return false;
            };
            completed = args;
            &completed
        } else {
            p_args
        };
        let mut matched_args = c_args;
        // Omitted trailing arguments must match the concrete template's defaults.
        if p_args.len() < c_args.len()
            && !p_args
                .last()
                .is_some_and(|p| matches!(p, Type::PackExpansion(_)))
        {
            matched_args = &c_args[..p_args.len()];
            if !fill_default_template_args(c_name, actual, matched_args, (0, 0))
                .is_ok_and(|args| args == c_args)
            {
                return false;
            }
        }
        if (0..matched_args.len())
            .any(|i| nontype_param_at(params, i) != nontype_param_at(actual, i))
        {
            match_relaxed_nontype_args((params, actual), p_args, matched_args, bindings, ctx)
        } else {
            match_pattern_args(p_args, matched_args, bindings, ctx)
        }
    };
    match concrete {
        Type::TemplateInstance { name, args } => match_instance(name, args),
        Type::Struct(sname) => {
            let Some((base, args)) = split_template_call_name(sname) else {
                return false;
            };
            parse_types_list_preserving_std(args, &[base.to_string()])
                .is_ok_and(|args| match_instance(base, &args))
        }
        _ => false,
    }
}

fn match_relaxed_nontype_args(
    (params, actual): (&[TemplateParam], &[TemplateParam]),
    pattern: &[Type],
    concrete: &[Type],
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    let mapping = build_template_arg_map(params, concrete);
    let actual_mapping = build_template_arg_map(actual, concrete);
    let mut pattern = pattern.to_vec();
    let mut concrete = concrete.to_vec();
    for (i, arg) in concrete.iter_mut().enumerate() {
        let (Some(expected), Some(declared)) =
            (nontype_param_at(params, i), nontype_param_at(actual, i))
        else {
            continue;
        };
        if expected == declared {
            continue;
        }
        let Ok(expected) = substitute_type(expected, &mapping, None) else {
            return false;
        };
        if *declared != Type::Auto {
            let Ok(actual_type) = substitute_type(declared, &actual_mapping, None) else {
                return false;
            };
            if expected == Type::Auto {
                if let Some(value) = integral_argument_value(arg) {
                    *arg = integral_template_argument(value, &actual_type);
                }
            } else if expected.strip_const() != actual_type.strip_const() {
                return false;
            }
            continue;
        }
        if argument_value_type(arg, ctx).is_none_or(|ty| ty.strip_const() != expected.strip_const())
        {
            return false;
        }
        if let Some(arg) = pattern.get_mut(i)
            && let Some(value) = integral_argument_value(arg)
        {
            // The template-id uses the non-type type declared on the template parameter.
            let converted = integral_template_argument(value, &expected);
            if integral_argument_value(&converted) != Some(value) {
                return false;
            }
            *arg = converted;
        }
    }
    match_pattern_args(&pattern, &concrete, bindings, ctx)
}

fn integral_argument_value(arg: &Type) -> Option<i128> {
    match arg {
        Type::NonType(value) | Type::TypedNonType(value, _) => Some(*value),
        _ => None,
    }
}

fn argument_value_type<'a>(arg: &'a Type, ctx: &'a MatchContext<'_>) -> Option<&'a Type> {
    match arg {
        Type::NonType(_) => Some(&Type::Int),
        Type::TypedNonType(_, ty) => Some(ty),
        Type::TypeParam(name) | Type::DependentNonType(name) => ctx
            .argument_params
            .iter()
            .find(|p| &p.name == name)
            .and_then(|p| p.param_type.as_ref()),
        _ => None,
    }
}

fn nontype_param_at(params: &[TemplateParam], index: usize) -> Option<&Type> {
    params
        .get(index)
        .or_else(|| params.last().filter(|p| p.is_pack))?
        .param_type
        .as_ref()
}

pub(in crate::sema) fn deduce_template_head(
    pattern: &Type,
    concrete: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
    pos: ExprPos,
) -> Result<(), CompileError> {
    let mut bindings = HashMap::default();
    if !match_pattern_arg(
        pattern,
        concrete.strip_reference().strip_const(),
        &mut bindings,
        ctx,
    ) {
        return Err(CompileError::new(
            "incompatible template argument in deduction",
            pos.line,
            pos.col,
        ));
    }
    for param in ctx.params {
        if let Some(binding) = bindings.remove(&param.name) {
            record_deduced(&param.name, binding, deduced, pos)?;
        }
    }
    Ok(())
}
