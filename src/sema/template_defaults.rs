//! Arity checking and substitution of template defaults.

use super::pack_expansion::TemplateArg;
use super::*;

pub(super) fn complete_template_args(
    name: &str,
    template_params: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
) -> Result<Vec<Type>, CompileError> {
    let has_pack = template_params.last().is_some_and(|p| p.is_pack);
    let non_pack_params = if has_pack {
        &template_params[..template_params.len().saturating_sub(1)]
    } else {
        template_params
    };
    let min_args = non_pack_params
        .iter()
        .take_while(|p| p.default_type.is_none())
        .count();
    if args.len() < min_args || (!has_pack && args.len() > template_params.len()) {
        let expected_str = if !has_pack && min_args == template_params.len() {
            format!("{}", template_params.len())
        } else {
            format!("at least {}", min_args)
        };
        return Err(CompileError::new(
            format!(
                "wrong number of template arguments for '{}': expected {}, found {}",
                name,
                expected_str,
                args.len()
            ),
            pos.0,
            pos.1,
        ));
    }

    let mut result = args.to_vec();
    let mut mapping = HashMap::new();
    for (param, arg) in non_pack_params.iter().zip(args.iter()) {
        mapping.insert(param.name.clone(), TemplateArg::from(arg.clone()));
    }
    if args.len() < non_pack_params.len() {
        for param in &non_pack_params[args.len()..] {
            let Some(def_ty) = param.default_type.as_ref() else {
                return Err(CompileError::new(
                    format!(
                        "missing default argument for template parameter '{}'",
                        param.name
                    ),
                    pos.0,
                    pos.1,
                ));
            };
            let subst_ty = crate::sema::template_subst::substitute_type(def_ty, &mapping, None)?;
            mapping.insert(param.name.clone(), TemplateArg::from(subst_ty.clone()));
            result.push(subst_ty);
        }
    }
    Ok(result)
}
