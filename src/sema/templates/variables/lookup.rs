//! Lookup of variable templates and class template owners.

use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::templates::names::callees::parse_types_list_preserving_std;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn register_primary_variable_template(
        &mut self,
        name: &str,
        mut definition: super::instantiate::VariableDefinition,
        pos: (usize, usize),
        member: bool,
    ) -> Result<(), crate::diagnostics::CompileError> {
        if definition.0.is_empty() {
            return Err(crate::diagnostics::CompileError::new(
                "expected a variable template-id",
                pos.0,
                pos.1,
            ));
        }
        if let Some(previous) = self.variable_templates.get_mut(name) {
            if !crate::sema::templates::functions::redeclaration::equivalent_template_types(
                (&previous.0, &previous.1),
                (&definition.0, &definition.1),
            ) {
                return Err(crate::diagnostics::CompileError::new(
                    format!("conflicting declaration of variable template '{name}'"),
                    pos.0,
                    pos.1,
                ));
            }
            match (
                !member || previous.2.is_some(),
                !member || definition.2.is_some(),
            ) {
                (true, true) => {
                    return Err(crate::diagnostics::CompileError::new(
                        format!("redefinition of variable template '{name}'"),
                        pos.0,
                        pos.1,
                    ));
                }
                (true, false) => {
                    crate::sema::templates::functions::redeclaration::merge_class_template_param_defaults(
                        &definition.0,
                        &mut previous.0,
                    );
                    return Ok(());
                }
                _ => crate::sema::templates::functions::redeclaration::merge_class_template_param_defaults(
                    &previous.0,
                    &mut definition.0,
                ),
            }
        }
        self.variable_templates.insert(name.to_string(), definition);
        Ok(())
    }

    pub(in crate::sema) fn parse_variable_template_arguments(
        &self,
        arguments: &str,
    ) -> Result<Vec<Type>, CompileError> {
        let known = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect::<Vec<_>>();
        parse_types_list_preserving_std(arguments, &known)
    }

    pub(in crate::sema) fn lookup_variable_template_base(&self, base: &str) -> String {
        if let Some(global) = base.strip_prefix("::") {
            return QualifiedName::new(global).plain().to_string();
        }
        let resolved = self.resolve_alias_in_qualified_name(base);
        let base = QualifiedName::new(&resolved).plain();
        let mut scope = self.current_func_name.as_deref().unwrap_or_default();
        while let Some((owner, _)) = Self::split_static_member_name(scope) {
            let qualified = format!("{owner}::{base}");
            if self.variable_templates.contains_key(&qualified) {
                return qualified;
            }
            scope = owner;
        }
        if !base.contains("::") {
            if let Some(target) = self.using_target(base) {
                return QualifiedName::new(target).plain().to_string();
            }
            if !self.variable_templates.contains_key(base) {
                for ns in &self.open_namespaces {
                    let qualified = format!("{ns}::{base}");
                    if self.variable_templates.contains_key(&qualified) {
                        return qualified;
                    }
                }
            }
        }
        base.to_string()
    }

    pub(in crate::sema) fn resolve_variable_template_owner(
        &mut self,
        base: &str,
        pos: (usize, usize),
    ) -> Result<Option<String>, CompileError> {
        if self.variable_templates.contains_key(base) {
            return Ok(None);
        }
        let Some((owner, member)) = Self::split_static_member_name(base) else {
            return Ok(None);
        };
        let Some((head, args)) = split_template_call_name(owner) else {
            return Ok(None);
        };
        if !self
            .class_templates
            .contains_key(QualifiedName::new(head).plain())
            && let Some((parent, _)) = head.rsplit_once("::")
        {
            let _ = self.ensure_class_instantiated(parent, pos.0, pos.1)?;
        }
        if !self
            .class_templates
            .contains_key(QualifiedName::new(head).plain())
        {
            return Ok(None);
        }
        let mut args = self.parse_variable_template_arguments(args)?;
        for arg in &mut args {
            self.resolve_and_instantiate_type(arg, pos.0, pos.1)?;
        }
        let owner = self.instantiate_class_template(head, &args, pos.0, pos.1)?;
        Ok(Some(format!("{owner}::{member}")))
    }
}
