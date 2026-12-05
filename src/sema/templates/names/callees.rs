//! Canonicalization of template-id spellings in constexpr callee names.

use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::Sema;
use crate::sema::templates::deduction::arguments::{
    parse_types_list_inner, split_template_call_name,
};

pub(in crate::sema) fn parse_types_list_preserving_std(
    s: &str,
    known_templates: &[String],
) -> Result<Vec<Type>, CompileError> {
    parse_types_list_inner(s, known_templates, &[], true)
}

impl Sema {
    pub(in crate::sema) fn parse_class_template_args(
        &self,
        text: &str,
    ) -> Result<Vec<Type>, CompileError> {
        let known: Vec<_> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect();
        parse_types_list_preserving_std(text, &known)
    }

    pub fn canonical_callee_name(sema: &Self, name: &str) -> Option<String> {
        let (class_part, member) = name.rsplit_once("::")?;
        let (base, args_str) = split_template_call_name(class_part)?;
        let params = sema
            .class_templates
            .get(base)
            .map(|(_, params)| params.clone())?;
        let known: Vec<String> = sema.class_templates.keys().cloned().collect();
        let mut args = parse_types_list_preserving_std(args_str, &known).ok()?;
        let constants = sema.local_constants();
        for (i, arg) in args.iter_mut().enumerate() {
            let name = match arg {
                crate::ast::types::Type::Struct(name) => Some(name.clone()),
                crate::ast::types::Type::DependentNonType(text) => Some(text.clone()),
                _ => None,
            };
            let Some(name) = name else {
                continue;
            };
            let is_reference = params.get(i).is_some_and(|param| {
                param
                    .param_type
                    .as_ref()
                    .is_some_and(|ty| ty.is_reference())
            });
            if is_reference && constants.contains_key(&name) {
                *arg = crate::ast::types::Type::DependentNonType(format!(
                    "{}{}",
                    crate::sema::templates::packs::expand::REFERENCE_ARG_PREFIX,
                    name
                ));
            } else if let Some(value) = constants.get(&name) {
                *arg = crate::ast::types::Type::NonType(*value);
            }
        }
        Some(format!(
            "{}<{}>::{}",
            base,
            args.iter()
                .map(crate::ast::types::Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", "),
            member
        ))
    }

    pub(in crate::sema) fn is_same_implicit_std_type(&self, a: &Type, b: &Type) -> bool {
        if a == b {
            return true;
        }
        match (a, b) {
            (Type::Const(x), Type::Const(y))
            | (Type::Pointer(x), Type::Pointer(y))
            | (Type::Reference(x), Type::Reference(y))
            | (Type::RvalueReference(x), Type::RvalueReference(y)) => {
                self.is_same_implicit_std_type(x, y)
            }
            (Type::Struct(s1), Type::Struct(s2)) => {
                crate::name::QualifiedName::new(s1).matches(crate::name::QualifiedName::new(s2))
                    && !(self.struct_order.iter().any(|s| s == s1)
                        && self.struct_order.iter().any(|s| s == s2))
            }
            _ => false,
        }
    }
}
