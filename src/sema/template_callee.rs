//! Canonicalization of template-id spellings in constexpr callee names.

use crate::sema::Sema;
use crate::sema::template_deduce::split_template_call_name;

impl Sema {
    pub fn canonical_callee_name(sema: &Self, name: &str) -> Option<String> {
        let (class_part, member) = name.rsplit_once("::")?;
        let (base, args_str) = split_template_call_name(class_part)?;
        let prefix = format!("{base}<");
        if sema
            .class_specializations
            .keys()
            .any(|key| key.starts_with(&prefix))
        {
            return None;
        }
        let known: Vec<String> = sema.class_templates.keys().cloned().collect();
        let mut args = crate::sema::template_deduce::parse_types_list(args_str, &known).ok()?;
        let constants = sema.local_constants();
        for arg in &mut args {
            if let crate::ast::types::Type::Struct(arg_name) = arg
                && let Some(value) = constants.get(arg_name)
            {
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
}
