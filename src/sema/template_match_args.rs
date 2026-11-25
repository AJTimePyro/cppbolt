//! Deduction over template argument lists, and specificity ranking.

use super::pack_expansion::TemplateArg;
use super::template_match_deduce::{MatchContext, bind_argument, match_pattern_arg};
use super::*;

pub(super) fn match_pattern_args(
    patterns: &[Type],
    concrete_args: &[Type],
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    let has_pack = patterns
        .last()
        .is_some_and(|p| matches!(p, Type::PackExpansion(_)));
    if !has_pack {
        if patterns.len() != concrete_args.len() {
            return false;
        }
        return patterns
            .iter()
            .zip(concrete_args.iter())
            .all(|(p, c)| match_pattern_arg(p, c, bindings, ctx));
    }
    let num_fixed = patterns.len().saturating_sub(1);
    if concrete_args.len() < num_fixed {
        return false;
    }
    for i in 0..num_fixed {
        if !match_pattern_arg(&patterns[i], &concrete_args[i], bindings, ctx) {
            return false;
        }
    }
    let Some(Type::PackExpansion(inner)) = patterns.last() else {
        return false;
    };
    let trailing = &concrete_args[num_fixed..];
    match_trailing_pack(inner, trailing, bindings, ctx)
}

fn match_trailing_pack(
    inner_pattern: &Type,
    trailing: &[Type],
    bindings: &mut HashMap<String, TemplateArg>,
    ctx: &MatchContext<'_>,
) -> bool {
    if let Type::TypeParam(p) = inner_pattern {
        let param_type = ctx
            .params
            .iter()
            .find(|param| param.name == *p)
            .and_then(|param| param.param_type.as_ref());
        if param_type.is_some()
            && ctx.argument_params.is_empty()
            && !trailing
                .iter()
                .all(|t| matches!(t, Type::NonType(_) | Type::TypedNonType(..)))
        {
            return false;
        }
        let is_nontype = param_type.is_some_and(|ty| *ty != Type::Auto);
        let arg = if is_nontype
            && ctx.argument_params.is_empty()
            && trailing.iter().all(|arg| matches!(arg, Type::NonType(_)))
        {
            let vals: Vec<i128> = trailing
                .iter()
                .filter_map(|t| match t {
                    Type::NonType(v) => Some(*v),
                    _ => None,
                })
                .collect();
            TemplateArg::NonTypePack(vals)
        } else {
            TemplateArg::TypePack(trailing.to_vec())
        };
        return bind_argument(p, arg, bindings);
    }
    if trailing.is_empty() {
        let mut params = Vec::new();
        collect_type_param_names(inner_pattern, &mut params);
        return params
            .into_iter()
            .filter(|name| ctx.params.iter().any(|p| p.name == *name && p.is_pack))
            .all(|name| bind_argument(&name, TemplateArg::TypePack(Vec::new()), bindings));
    }
    let mut collected: HashMap<String, Vec<Type>> = HashMap::new();
    for arg in trailing {
        let mut elem_bindings = HashMap::new();
        if !match_pattern_arg(inner_pattern, arg, &mut elem_bindings, ctx) {
            return false;
        }
        for (k, v) in elem_bindings {
            if ctx
                .params
                .iter()
                .any(|param| param.name == k && param.is_pack)
            {
                if let TemplateArg::Type(t) = v {
                    collected.entry(k).or_default().push(t);
                }
            } else if !bind_argument(&k, v, bindings) {
                return false;
            }
        }
    }
    collected
        .into_iter()
        .all(|(name, types)| bind_argument(&name, TemplateArg::TypePack(types), bindings))
}

fn collect_type_param_names(ty: &Type, out: &mut Vec<String>) {
    match ty {
        Type::TypeParam(name) => out.push(name.clone()),
        Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Const(inner)
        | Type::PackExpansion(inner) => {
            collect_type_param_names(inner, out);
        }
        Type::TemplateInstance { args, .. } => {
            for a in args {
                collect_type_param_names(a, out);
            }
        }
        _ => {}
    }
}

/// Specificity of a pattern, used to rank competing partial specializations.
pub(super) fn calculate_specificity(pattern: &Type, params: &[TemplateParam]) -> usize {
    let score = |ty| calculate_specificity(ty, params);
    match pattern {
        Type::TypeParam(_) => 0,
        Type::PackExpansion(inner) => score(inner),
        Type::Pointer(inner) => 2 + score(inner),
        Type::Const(inner) => 1 + score(inner),
        Type::Reference(inner) | Type::RvalueReference(inner) => 2 + score(inner),
        // `T[]` is the least specific array pattern, `T[N]` more so, and a
        // written bound (including `T[0]`) most specific.
        Type::Array(inner, crate::ast::types::UNBOUNDED_ARRAY) => 2 + score(inner),
        Type::DependentArray(inner, _) => 3 + score(inner),
        Type::Array(inner, _) => 4 + score(inner),
        Type::TemplateInstance { name, args } => {
            let deduced_head = params
                .iter()
                .any(|p| p.name == *name && p.template_params.is_some());
            let head_score = if deduced_head { 3 } else { 4 };
            head_score + args.iter().map(score).sum::<usize>()
        }
        _ => 10,
    }
}

/// C++17 [temp.arg.template] lets a parameter pack consume zero or more
/// parameters of the same kind. Defaults can supply omitted arguments.
pub(super) fn compatible_template_params(
    pattern: &[TemplateParam],
    actual: &[TemplateParam],
) -> bool {
    match_template_params(pattern, actual, HashMap::new(), true)
}

pub(super) fn equivalent_template_params(left: &[TemplateParam], right: &[TemplateParam]) -> bool {
    match_template_params(left, right, HashMap::new(), false)
}

fn match_template_params(
    mut pattern: &[TemplateParam],
    mut actual: &[TemplateParam],
    mut names: HashMap<String, TemplateArg>,
    relaxed: bool,
) -> bool {
    while let (Some((p, rest_p)), Some((a, rest_a))) = (pattern.split_first(), actual.split_first())
    {
        if (!relaxed && p.is_pack != a.is_pack) || !same_parameter_kind(p, a, &names, relaxed) {
            return false;
        }
        match (p.is_pack, a.is_pack) {
            (true, false) => actual = rest_a,
            (false, true) => pattern = rest_p,
            _ => {
                if !a.name.is_empty() {
                    names.insert(
                        a.name.clone(),
                        TemplateArg::Type(Type::TypeParam(p.name.clone())),
                    );
                }
                pattern = rest_p;
                actual = rest_a;
            }
        }
    }
    if relaxed {
        pattern.iter().all(|p| p.is_pack)
            && actual.iter().all(|a| a.is_pack || a.default_type.is_some())
    } else {
        pattern.is_empty() && actual.is_empty()
    }
}

fn same_parameter_kind(
    pattern: &TemplateParam,
    actual: &TemplateParam,
    names: &HashMap<String, TemplateArg>,
    relaxed: bool,
) -> bool {
    match (&pattern.template_params, &actual.template_params) {
        (Some(p), Some(a)) => return match_template_params(p, a, names.clone(), relaxed),
        (None, None) => {}
        _ => return false,
    }
    match (&pattern.param_type, &actual.param_type) {
        (Some(p), Some(a)) => {
            // Match `template<class T, T N>` with `template<class U, U M>` by renaming `U` to `T`.
            let builtin_integer =
                |ty: &Type| ty.is_integer() && !matches!(ty.strip_const(), Type::Enum(_));
            (relaxed
                && (*a == Type::Auto
                    || *p == Type::Auto
                    || (builtin_integer(p) && builtin_integer(a))))
                || super::template_subst::substitute_type(a, names, None)
                    .is_ok_and(|ty| ty.strip_const() == p.strip_const())
        }
        (None, None) => true,
        _ => false,
    }
}
