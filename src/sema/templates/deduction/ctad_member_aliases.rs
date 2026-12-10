//! Member-alias expansion for CTAD constructor SFINAE.

use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::name::QualifiedName;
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
            for (alias, replacement) in aliases {
                *text = replace_unqualified_identifier(text, alias, &replacement.to_c_type());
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

/// Replaces `needle` only where it is a whole unqualified identifier, so
/// `Adaptor::container_type` keeps its qualifier.
fn replace_unqualified_identifier(text: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(needle) {
        let before = out.chars().last();
        let after = rest[index + needle.len()..].chars().next();
        let starts_token = before.is_none_or(|c| !is_identifier_char(c) && c != ':');
        let ends_token = after.is_none_or(|c| !is_identifier_char(c));
        out.push_str(&rest[..index]);
        if starts_token && ends_token {
            out.push_str(replacement);
        } else {
            out.push_str(needle);
        }
        rest = &rest[index + needle.len()..];
    }
    out.push_str(rest);
    out
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
