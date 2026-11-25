//! Registration of namespace-scope definitions of member variable templates.

use super::template_deduce::{parse_types_list_with_params, split_template_call_name};
use super::template_match_args::equivalent_template_params;
use super::*;

impl Sema {
    pub(super) fn attach_out_of_class_variable_template(
        &mut self,
        outer: &TemplateDecl,
        member: &TemplateDecl,
    ) -> Result<(), CompileError> {
        let invalid_owner = || {
            CompileError::new(
                "member variable template definition does not match an enclosing class template",
                outer.line,
                outer.col,
            )
        };
        let TemplateKind::Variable(name, ..) = &member.kind else {
            return Err(invalid_owner());
        };
        let (owner, member_name) =
            Self::split_static_member_name(name).ok_or_else(invalid_owner)?;
        let (head, args) = split_template_call_name(owner).ok_or_else(invalid_owner)?;
        let head = QualifiedName::new(head).plain();
        let local_head = format!("{}::{head}", outer.namespace);
        let head = if self.class_templates.contains_key(&local_head) {
            local_head.as_str()
        } else {
            head
        };
        let known = self.class_templates.keys().cloned().collect::<Vec<_>>();
        let names = outer
            .params
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>();
        let written = parse_types_list_with_params(args, &known, &names)?;
        let is_primary_pattern = written.len() == outer.params.len()
            && written.iter().zip(&outer.params).all(|(arg, p)| {
                let (arg, expanded) = match arg {
                    Type::PackExpansion(inner) => (inner.as_ref(), true),
                    arg => (arg, false),
                };
                expanded == p.is_pack
                    && matches!(arg, Type::TypeParam(n) | Type::DependentNonType(n) if n == &p.name)
            });
        let mut attached = false;
        for (class, params) in self.class_templates.values_mut() {
            if QualifiedName::new(&class.name).plain() == head
                && is_primary_pattern
                && equivalent_template_params(params, &outer.params)
            {
                if !class.nested_structs.iter().any(|decl| {
                    matches!(decl, Decl::Template(TemplateDecl {
                        kind: TemplateKind::Variable(name, _, _, None), ..
                    }) if QualifiedName::new(name).class_short_name() == member_name)
                }) {
                    return Err(CompileError::new(
                        format!(
                            "member variable template '{member_name}' has no primary declaration"
                        ),
                        outer.line,
                        outer.col,
                    ));
                }
                let mut nested = outer.clone();
                nested.kind = TemplateKind::OutOfClassVariable {
                    member: Box::new(member.clone()),
                    owner_parameter_names: params.iter().map(|p| p.name.clone()).collect(),
                };
                class.nested_structs.push(Decl::Template(nested));
                attached = true;
            }
        }
        if !attached {
            return Err(invalid_owner());
        }
        Ok(())
    }
}
