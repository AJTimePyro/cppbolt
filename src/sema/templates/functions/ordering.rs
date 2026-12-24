//! Function template partial ordering ([temp.func.order], [temp.deduct.partial]).

use crate::ast::decl::FunctionDecl;
use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::sema::Sema;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::specialization::deduce::MatchContext;
use std::cmp::Ordering;

/// A candidate function template for partial ordering.
#[derive(Clone, Copy, Debug)]
pub struct FunctionTemplateCand<'a> {
    pub decl: &'a FunctionDecl,
    pub params: &'a [TemplateParam],
}

impl<'a> FunctionTemplateCand<'a> {
    pub fn new(decl: &'a FunctionDecl, params: &'a [TemplateParam]) -> Self {
        Self { decl, params }
    }
}

fn get_param_type<'a>(cand: &'a FunctionTemplateCand<'a>, i: usize) -> Option<&'a Type> {
    if i < cand.decl.params.len() {
        let p = &cand.decl.params[i];
        if p.is_pack {
            let inner_ty = match &p.ty {
                Type::PackExpansion(inner) => inner.as_ref(),
                other => other,
            };
            Some(inner_ty)
        } else {
            Some(&p.ty)
        }
    } else if let Some(last) = cand.decl.params.last() {
        if last.is_pack {
            let inner_ty = match &last.ty {
                Type::PackExpansion(inner) => inner.as_ref(),
                other => other,
            };
            Some(inner_ty)
        } else {
            None
        }
    } else {
        None
    }
}

fn is_pack_param(cand: &FunctionTemplateCand, i: usize) -> bool {
    if i < cand.decl.params.len() {
        cand.decl.params[i].is_pack
    } else {
        cand.decl.params.last().is_some_and(|p| p.is_pack)
    }
}

/// Whether a template parameter is named within a function parameter type.
/// Partial ordering ([temp.deduct.partial] p11) only deduces parameters that
/// occur in the types being compared; a defaulted or otherwise unused
/// parameter is ignored rather than making the comparison fail.
fn type_mentions_param(ty: &Type, name: &str) -> bool {
    match ty {
        Type::TypeParam(n) | Type::DependentNonType(n) => n == name,
        Type::DependentNested(n) | Type::Struct(n) => n
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|part| part == name),
        Type::DependentArray(inner, bound) => bound == name || type_mentions_param(inner, name),
        Type::DependentAlignas(inner, expr) => expr == name || type_mentions_param(inner, name),
        Type::AlignedToType(inner, align_ty) => {
            type_mentions_param(inner, name) || type_mentions_param(align_ty, name)
        }
        Type::TemplateInstance { name: n, args } => {
            n == name || args.iter().any(|a| type_mentions_param(a, name))
        }
        Type::Const(inner)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Array(inner, _)
        | Type::PackExpansion(inner)
        | Type::Aligned(inner, _) => type_mentions_param(inner, name),
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            type_mentions_param(return_type, name)
                || param_types.iter().any(|a| type_mentions_param(a, name))
        }
        Type::MemberPointer { member_type, .. } | Type::BoundMemberFunction { member_type, .. } => {
            type_mentions_param(member_type, name)
        }
        _ => false,
    }
}

fn synth_subst_type(ty: &Type, synth_map: &crate::collections::HashMap<String, Type>) -> Type {
    match ty {
        Type::TypeParam(name) => synth_map.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::Pointer(inner) => Type::Pointer(Box::new(synth_subst_type(inner, synth_map))),
        Type::Reference(inner) => Type::Reference(Box::new(synth_subst_type(inner, synth_map))),
        Type::RvalueReference(inner) => {
            Type::RvalueReference(Box::new(synth_subst_type(inner, synth_map)))
        }
        Type::Const(inner) => Type::Const(Box::new(synth_subst_type(inner, synth_map))),
        Type::PackExpansion(inner) => {
            Type::PackExpansion(Box::new(synth_subst_type(inner, synth_map)))
        }
        Type::TemplateInstance { name, args } => Type::TemplateInstance {
            name: name.clone(),
            args: args
                .iter()
                .map(|a| synth_subst_type(a, synth_map))
                .collect(),
        },
        _ => ty.clone(),
    }
}

/// Whether the deduced parameter type would be more cv-qualified than the
/// argument type. In partial ordering a direction whose deduced A is more
/// qualified than A does not make the parameter at least as specialized
/// ([temp.deduct.partial]/8); top-level cv is removed before the comparison
/// ([temp.deduct.partial]/7).
fn is_more_cv_qualified(p: &Type, a: &Type) -> bool {
    match (p, a) {
        (Type::Const(inner), Type::Const(arg)) => is_more_cv_qualified(inner, arg),
        (Type::Const(_), _) => true,
        (Type::Reference(inner) | Type::RvalueReference(inner), _) => {
            is_more_cv_qualified(inner, a.strip_reference())
        }
        (_, Type::Reference(_) | Type::RvalueReference(_)) => {
            is_more_cv_qualified(p, a.strip_reference())
        }
        (Type::Pointer(inner), Type::Pointer(arg))
        | (Type::Array(inner, _), Type::Array(arg, _)) => is_more_cv_qualified(inner, arg),
        (Type::PackExpansion(inner), _) => is_more_cv_qualified(inner, a),
        (
            Type::TemplateInstance { name, args },
            Type::TemplateInstance {
                name: arg_name,
                args: arg_args,
            },
        ) if name == arg_name => args
            .iter()
            .zip(arg_args.iter())
            .any(|(x, y)| is_more_cv_qualified(x, y)),
        (
            Type::MemberPointer { member_type, .. },
            Type::MemberPointer {
                member_type: arg_member,
                ..
            },
        ) => is_more_cv_qualified(member_type, arg_member),
        _ => false,
    }
}

fn deduces_from_synthetic(
    source_cand: &FunctionTemplateCand,
    target_cand: &FunctionTemplateCand,
    call_args_len: usize,
    sema: &Sema,
) -> bool {
    let context = MatchContext {
        sema,
        params: target_cand.params,
        argument_params: source_cand.params,
    };
    let mut synth_map = crate::collections::HashMap::default();
    for (i, p) in source_cand.params.iter().enumerate() {
        let synthesized = if p.template_params.is_some() {
            Type::TypeParam(p.name.clone())
        } else if p.param_type.is_some() {
            Type::DependentNonType(p.name.clone())
        } else {
            Type::Struct(format!("__synth_order_{}_{}", source_cand.decl.name, i))
        };
        synth_map.insert(p.name.clone(), synthesized);
    }
    let mut deduced = crate::collections::HashMap::default();
    for i in 0..call_args_len {
        let p_src = get_param_type(source_cand, i);
        let p_tgt = get_param_type(target_cand, i);
        let (Some(p_src), Some(p_tgt)) = (p_src, p_tgt) else {
            return false;
        };
        let synth_arg = synth_subst_type(p_src, &synth_map);
        // Deduction into a pack collects every synthetic argument instead of
        // conflicting on the second one.
        if is_pack_param(target_cand, i)
            && let Type::TypeParam(name) = p_tgt
        {
            let entry = deduced
                .entry(name.clone())
                .or_insert_with(|| TemplateArg::TypePack(Vec::new()));
            if let TemplateArg::TypePack(types) = entry {
                types.push(synth_arg);
            }
            continue;
        }
        let is_lvalue = matches!(p_src, Type::Reference(_));
        if crate::sema::templates::deduction::types::deduce_type(
            p_tgt,
            &synth_arg,
            &mut deduced,
            is_lvalue,
            (
                crate::ast::ExprPos::default(),
                Some(&context),
                crate::sema::templates::deduction::types::DerivedToBase::No,
            ),
        )
        .is_err()
        {
            return false;
        }
        // [temp.deduct.partial]/7 strips top-level cv for non-reference
        // parameters; keep it when both were references so const T& beats T& (/9).
        let (p_cmp, a_cmp) = if matches!(p_tgt, Type::Reference(_) | Type::RvalueReference(_))
            && matches!(synth_arg, Type::Reference(_) | Type::RvalueReference(_))
        {
            (p_tgt.strip_reference(), synth_arg.strip_reference())
        } else {
            (
                p_tgt.strip_reference().strip_const(),
                synth_arg.strip_reference().strip_const(),
            )
        };
        if is_more_cv_qualified(p_cmp, a_cmp) {
            return false;
        }
    }
    for p in target_cand.params {
        let appears = (0..call_args_len).any(|i| {
            get_param_type(target_cand, i).is_some_and(|ty| type_mentions_param(ty, &p.name))
        });
        if !p.is_pack && appears && !deduced.contains_key(&p.name) {
            return false;
        }
    }
    true
}

/// Compares two function templates for a call with `call_args_len` arguments
/// using standard deduction from synthetic types per ISO C++11 [temp.func.order].
pub fn compare_function_templates(
    cand1: &FunctionTemplateCand,
    cand2: &FunctionTemplateCand,
    call_args_len: usize,
    sema: &Sema,
) -> Option<Ordering> {
    let d1_to_2 = deduces_from_synthetic(cand1, cand2, call_args_len, sema);
    let d2_to_1 = deduces_from_synthetic(cand2, cand1, call_args_len, sema);

    if d1_to_2 && !d2_to_1 {
        return Some(Ordering::Less);
    }
    if d2_to_1 && !d1_to_2 {
        return Some(Ordering::Greater);
    }

    let has_pack1 =
        cand1.decl.params.iter().any(|p| p.is_pack) || cand1.params.iter().any(|p| p.is_pack);
    let has_pack2 =
        cand2.decl.params.iter().any(|p| p.is_pack) || cand2.params.iter().any(|p| p.is_pack);

    if !has_pack1 && has_pack2 {
        Some(Ordering::Less)
    } else if has_pack1 && !has_pack2 {
        Some(Ordering::Greater)
    } else if has_pack1 && has_pack2 {
        // When both candidates are variadic, the one with more fixed
        // parameters is the more specialized overload.
        let fixed1 = cand1.decl.params.iter().filter(|p| !p.is_pack).count();
        let fixed2 = cand2.decl.params.iter().filter(|p| !p.is_pack).count();
        Some(fixed2.cmp(&fixed1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::FunctionQualifiers;
    use crate::ast::decl::{Param, RefQualifier};

    fn make_fn_decl(name: &str, params: Vec<Param>) -> FunctionDecl {
        FunctionDecl {
            qualifiers: FunctionQualifiers::default(),
            noexcept_expr: None,
            substituted_noexcept_expr: None,
            name: name.to_string(),
            return_type: Type::Void,
            params,
            body: None,
            is_virtual: false,
            is_pure_virtual: false,
            is_const: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            is_static: false,
            ctor_initializers: Vec::new(),
            template_params: Vec::new(),
            line: 1,
            col: 1,
        }
    }

    fn make_param(ty: Type, is_pack: bool) -> Param {
        Param {
            name: "x".to_string(),
            ty,
            default_val: None,
            is_pack,
        }
    }

    #[test]
    fn test_deduction_based_pointer_more_specialized_than_type_param() {
        let t_param = Type::TypeParam("T".to_string());
        let t_ptr = Type::Pointer(Box::new(t_param.clone()));
        let decl_ptr = make_fn_decl("f", vec![make_param(t_ptr, false)]);
        let decl_param = make_fn_decl("f", vec![make_param(t_param, false)]);
        let tparams = vec![TemplateParam {
            name: "T".to_string(),
            param_type: None,
            template_params: None,
            default_type: None,
            is_pack: false,
            line: 1,
            col: 1,
        }];
        let cand_ptr = FunctionTemplateCand::new(&decl_ptr, &tparams);
        let cand_param = FunctionTemplateCand::new(&decl_param, &tparams);
        assert_eq!(
            compare_function_templates(&cand_ptr, &cand_param, 1, &Sema::new()),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_function_templates(&cand_param, &cand_ptr, 1, &Sema::new()),
            Some(Ordering::Greater)
        );
    }

    #[test]
    fn test_partial_order_non_pack_preferred_over_pack() {
        let t_param = Type::TypeParam("T".to_string());
        let rest_pack = Type::PackExpansion(Box::new(Type::TypeParam("Rest".to_string())));

        let decl_single = make_fn_decl("f", vec![make_param(t_param.clone(), false)]);
        let tparams_single = vec![TemplateParam {
            name: "T".to_string(),
            param_type: None,
            template_params: None,
            default_type: None,
            is_pack: false,
            line: 1,
            col: 1,
        }];
        let cand_single = FunctionTemplateCand::new(&decl_single, &tparams_single);

        let decl_var = make_fn_decl(
            "f",
            vec![
                make_param(t_param.clone(), false),
                make_param(rest_pack, true),
            ],
        );
        let tparams_var = vec![
            TemplateParam {
                name: "T".to_string(),
                param_type: None,
                template_params: None,
                default_type: None,
                is_pack: false,
                line: 1,
                col: 1,
            },
            TemplateParam {
                name: "Rest".to_string(),
                param_type: None,
                template_params: None,
                default_type: None,
                is_pack: true,
                line: 1,
                col: 1,
            },
        ];
        let cand_var = FunctionTemplateCand::new(&decl_var, &tparams_var);

        // For a 1-arg call, single template is preferred over variadic template
        assert_eq!(
            compare_function_templates(&cand_single, &cand_var, 1, &Sema::new()),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_function_templates(&cand_var, &cand_single, 1, &Sema::new()),
            Some(Ordering::Greater)
        );
    }

    #[test]
    fn test_partial_order_ambiguous() {
        let t_param = Type::TypeParam("T".to_string());
        let decl1 = make_fn_decl(
            "clash",
            vec![
                make_param(t_param.clone(), false),
                make_param(Type::Int, false),
            ],
        );
        let decl2 = make_fn_decl(
            "clash",
            vec![
                make_param(Type::Int, false),
                make_param(t_param.clone(), false),
            ],
        );
        let tparams = vec![TemplateParam {
            name: "T".to_string(),
            param_type: None,
            template_params: None,
            default_type: None,
            is_pack: false,
            line: 1,
            col: 1,
        }];
        let cand1 = FunctionTemplateCand::new(&decl1, &tparams);
        let cand2 = FunctionTemplateCand::new(&decl2, &tparams);

        assert_eq!(
            compare_function_templates(&cand1, &cand2, 2, &Sema::new()),
            None
        );
    }

    #[test]
    fn test_format_canonical_args_no_trailing_comma_when_pack_empty() {
        use crate::ast::template::TemplateParam;
        use crate::collections::HashMap;
        use crate::sema::templates::packs::expand::TemplateArg;

        let params = vec![
            TemplateParam {
                name: "T".to_string(),
                param_type: None,
                template_params: None,
                default_type: None,
                is_pack: false,
                line: 1,
                col: 1,
            },
            TemplateParam {
                name: "Rest".to_string(),
                param_type: None,
                template_params: None,
                default_type: None,
                is_pack: true,
                line: 1,
                col: 1,
            },
        ];
        let mut mapping = HashMap::default();
        mapping.insert("T".to_string(), TemplateArg::Type(Type::Int));
        mapping.insert("Rest".to_string(), TemplateArg::TypePack(Vec::new()));

        let s = super::super::resolve::format_canonical_args(&params, &mapping);
        assert_eq!(s, "int, pack[]");
    }
}
