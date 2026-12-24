//! Member-alias expansion for CTAD constructor SFINAE.

use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::name::{QualifiedName, replace_identifier};
use crate::sema::*;

impl Sema {
    /// Class member aliases (e.g. `container_type`) that constructor SFINAE
    /// may reference, with the spelling they stand for.
    pub(super) fn ctad_member_aliases(
        &self,
        template_name: &str,
        class: &TemplateClass,
    ) -> Vec<(String, Type)> {
        let plain = QualifiedName::new(template_name).plain();
        let mut aliases = Vec::new();
        for alias in &class.member_aliases {
            let found = [
                format!("{template_name}::{alias}"),
                format!("{plain}::{alias}"),
                format!("std::{plain}::{alias}"),
            ]
            .into_iter()
            .find_map(|key| self.type_aliases.get(&key).cloned());
            if let Some(ty) = found {
                aliases.push((alias.clone(), ty));
            }
        }
        aliases
    }
}

/// Replaces unqualified member-alias names inside a constructor template
/// parameter so CTAD can evaluate SFINAE defaults such as
/// `uses_allocator<container_type, _Alloc>`.
pub(super) fn expand_member_aliases_in_param(
    param: &mut TemplateParam,
    aliases: &[(String, Type)],
) {
    if let Some(ty) = &mut param.param_type {
        expand_member_aliases_in_type(ty, aliases);
    }
    if let Some(nested) = &mut param.template_params {
        for p in nested {
            expand_member_aliases_in_param(p, aliases);
        }
    }
}

fn expand_member_aliases_in_type(ty: &mut Type, aliases: &[(String, Type)]) {
    match ty {
        Type::DependentNonType(text) | Type::DependentNested(text) => {
            // One alias can expand into another, so iterate to a fixpoint.
            for _ in 0..aliases.len() {
                let before = text.clone();
                for (alias, replacement) in aliases {
                    *text = replace_identifier(text, alias, &replacement.to_c_type());
                }
                if *text == before {
                    break;
                }
            }
        }
        Type::Const(inner)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Array(inner, _)
        | Type::DependentArray(inner, _)
        | Type::PackExpansion(inner)
        | Type::Aligned(inner, _)
        | Type::DependentAlignas(inner, _)
        | Type::TypedNonType(_, inner)
        | Type::MemberPointer {
            member_type: inner, ..
        }
        | Type::BoundMemberFunction {
            member_type: inner, ..
        } => expand_member_aliases_in_type(inner, aliases),
        Type::AlignedToType(inner, align_ty) => {
            expand_member_aliases_in_type(inner, aliases);
            expand_member_aliases_in_type(align_ty, aliases);
        }
        Type::TemplateInstance { args, .. } => {
            for a in args {
                expand_member_aliases_in_type(a, aliases);
            }
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            expand_member_aliases_in_type(return_type, aliases);
            for p in param_types {
                expand_member_aliases_in_type(p, aliases);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::expand_member_aliases_in_param;
    use crate::ast::template::TemplateParam;
    use crate::ast::types::Type;

    #[test]
    fn aliases_expand_to_a_fixpoint() {
        let aliases = vec![
            (
                "container_type".to_string(),
                Type::TypeParam("_C".to_string()),
            ),
            (
                "value_type".to_string(),
                Type::DependentNested("container_type::value_type".to_string()),
            ),
        ];
        let mut param = TemplateParam {
            name: "".to_string(),
            param_type: Some(Type::DependentNonType(
                "uses_allocator<value_type, _A>".to_string(),
            )),
            default_type: None,
            is_pack: false,
            template_params: None,
            line: 0,
            col: 0,
        };
        expand_member_aliases_in_param(&mut param, &aliases);
        assert_eq!(
            param.param_type,
            Some(Type::DependentNonType(
                "uses_allocator<_C::value_type, _A>".to_string()
            ))
        );
    }
}
