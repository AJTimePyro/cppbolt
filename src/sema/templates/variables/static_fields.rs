//! Static data members of class templates.
//!
//! The out-of-class definition is the one definition of the object
//! ([class.static.data]/3), so its initializer attaches to the member rather
//! than to a shadow variable template.

use crate::ast::template::{TemplateClass, TemplateDecl, TemplateKind};
use crate::sema::templates::deduction::arguments::{
    parse_types_list_with_params, split_template_call_name,
};
use crate::sema::*;

/// Attaches an out-of-class definition's initializer to a static data member.
/// The definition is the one definition of the object ([class.static.data]/3),
/// so it is not registered as a variable template.
pub(super) fn attach_static_field_definition(
    class: &mut TemplateClass,
    member: &TemplateDecl,
    member_name: &str,
) -> bool {
    let Some(index) = class
        .static_fields
        .iter()
        .position(|(name, _, _)| name == member_name)
    else {
        return false;
    };
    if let TemplateKind::Variable(_, _, Some(init), _) = &member.kind {
        class.static_fields[index].2 = Some(init.clone());
    }
    true
}

impl Sema {
    /// Attaches `template<class T> NT A<T>::s{...};` to the static data member
    /// of `A`. A single header parses as a variable template whose owner is
    /// written with the definition's own parameters, so the owner matches a
    /// class template when the argument count matches and every argument is
    /// one of those parameters.
    pub(in crate::sema) fn attach_out_of_class_static_field(
        &mut self,
        params: &[TemplateParam],
        name: &str,
        init: &Option<Expr>,
    ) -> bool {
        let Some((owner, member)) = Self::split_static_member_name(name) else {
            return false;
        };
        let Some((head, args_str)) = split_template_call_name(owner) else {
            return false;
        };
        let known = self.class_templates.keys().cloned().collect::<Vec<_>>();
        let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        let Ok(args) = parse_types_list_with_params(args_str, &known, &param_names) else {
            return false;
        };
        let plain_head = QualifiedName::new(head).plain().to_string();
        for (class, class_params) in self.class_templates.values_mut() {
            if QualifiedName::new(&class.name).plain() != plain_head
                || class_params.len() != args.len()
                || !args.iter().all(|arg| matches!(arg, Type::TypeParam(_)))
            {
                continue;
            }
            if let Some(index) = class
                .static_fields
                .iter()
                .position(|(field, _, _)| field == member)
            {
                if let Some(init) = init {
                    class.static_fields[index].2 = Some(init.clone());
                }
                return true;
            }
        }
        false
    }
}
