//! Deduction over template argument lists, and specificity ranking.

use super::deduce::{MatchContext, bind_argument, match_pattern_arg};
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::*;

pub(in crate::sema) fn match_pattern_args(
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
    let mut collected = HashMap::<String, Vec<Type>>::default();
    let mut collected_nontypes = HashMap::<String, Vec<i128>>::default();
    for arg in trailing {
        let mut elem_bindings = HashMap::default();
        if !match_pattern_arg(inner_pattern, arg, &mut elem_bindings, ctx) {
            return false;
        }
        for (k, v) in elem_bindings {
            if ctx
                .params
                .iter()
                .any(|param| param.name == k && param.is_pack)
            {
                match v {
                    TemplateArg::Type(t) => collected.entry(k).or_default().push(t),
                    TemplateArg::NonType(value) => {
                        collected_nontypes.entry(k).or_default().push(value)
                    }
                    _ => return false,
                }
            } else if !bind_argument(&k, v, bindings) {
                return false;
            }
        }
    }
    collected
        .into_iter()
        .all(|(name, types)| bind_argument(&name, TemplateArg::TypePack(types), bindings))
        && collected_nontypes
            .into_iter()
            .all(|(name, values)| bind_argument(&name, TemplateArg::NonTypePack(values), bindings))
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

/// C++17 [temp.arg.template] lets a parameter pack consume zero or more
/// parameters of the same kind. Defaults can supply omitted arguments.
pub(in crate::sema) fn compatible_template_params(
    pattern: &[TemplateParam],
    actual: &[TemplateParam],
) -> bool {
    match_template_params(pattern, actual, HashMap::default(), true)
}

pub(in crate::sema) fn equivalent_template_params(
    left: &[TemplateParam],
    right: &[TemplateParam],
) -> bool {
    match_template_params(left, right, HashMap::default(), false)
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
            // P0522R0 orders template-template parameters by partial ordering:
            // P is at least as specialized as A only when every value of P's
            // non-type parameter fits in A's type without narrowing. A
            // placeholder (`auto` on either side) stands for a deduced type.
            let widening = builtin_integer(p) && builtin_integer(a) && integer_argument_fits(p, a);
            (relaxed && (*a == Type::Auto || *p == Type::Auto || widening))
                || crate::sema::templates::substitution::substitute_type(a, names, None)
                    .is_ok_and(|ty| ty.strip_const() == p.strip_const())
        }
        (None, None) => true,
        _ => false,
    }
}

/// Whether every value of `from` fits in `to`. A signed source needs a signed
/// target at least as wide; an unsigned source needs a wider signed target or
/// an unsigned target at least as wide. `bool` carries one value bit.
fn integer_argument_fits(from: &Type, to: &Type) -> bool {
    let empty = HashMap::default();
    let from_bits = if matches!(from.strip_const(), Type::Bool) {
        1
    } else {
        from.size_of(&empty) * 8
    };
    let to_bits = to.size_of(&empty) * 8;
    if from.is_signed() {
        to.is_signed() && to_bits >= from_bits
    } else if to.is_signed() {
        to_bits > from_bits
    } else {
        to_bits >= from_bits
    }
}
