//! Member alias population for class-template instantiations.

use crate::ast::template::TemplateClass;
use crate::ast::types::Type;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::ErrorKind;
use crate::name::QualifiedName;
use crate::sema::templates::aliases::{nested_template_names, qualify_nested_template_target};
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::templates::substitution::functions::mark_dependent_nested;
use crate::sema::templates::substitution::substitute_type_with_sema;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn populate_instantiation_member_aliases(
        &mut self,
        template_class: &TemplateClass,
        inst_name: &str,
        mapping: &mut HashMap<String, TemplateArg>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let plain_tmpl = QualifiedName::new(&template_class.name).plain();
        let plain_inst = QualifiedName::new(inst_name).plain();
        let is_std = QualifiedName::new(inst_name).in_std()
            || QualifiedName::new(&template_class.name).in_std();
        let mut nested: HashSet<String> = template_class
            .nested_structs
            .iter()
            .filter_map(|decl| match decl {
                Decl::StructDecl { name, .. } => Some(
                    name.rsplit_once("::")
                        .map_or(name.as_str(), |(_, short)| short)
                        .to_string(),
                ),
                _ => None,
            })
            .collect();
        nested.extend(nested_template_names(&template_class.nested_structs));
        let target_ty = Type::Struct(inst_name.to_string());
        let injected = Some((template_class.name.as_str(), &target_ty));
        // Member aliases refer to each other unqualified (`NT::pointer`), so
        // make every substituted target visible before resolving any of them.
        self.enter_scope();
        let pending = match self
            .substituted_member_targets(plain_tmpl, mapping, &nested, injected, inst_name)
        {
            Ok(pending) => pending,
            Err(error) => {
                self.exit_scope();
                return Err(error);
            }
        };
        let mut deferred_error = None;
        for (member, mut subst_ty, resolve) in pending {
            if resolve {
                match self.resolve_member_alias_chain_with_mode(
                    &mut subst_ty,
                    ResolveMode::FormClass,
                    line,
                    col,
                ) {
                    Ok(()) => {}
                    // A member may fail through another alias that is still
                    // unresolved; report it after the remaining ones are tried.
                    Err(error) if error.kind == ErrorKind::Substitution => {
                        deferred_error = Some(error);
                        continue;
                    }
                    Err(error) => {
                        self.exit_scope();
                        return Err(error);
                    }
                }
            }
            mapping.insert(member.clone(), TemplateArg::Type(subst_ty.clone()));
            self.register_resolved_member_alias((inst_name, plain_inst), &member, subst_ty, is_std);
        }
        self.exit_scope();
        if let Some(error) = deferred_error {
            return Err(error);
        }
        Ok(())
    }

    /// Substitutes every member alias target of the current template and
    /// makes it visible in the scope opened by the caller.
    fn substituted_member_targets(
        &mut self,
        plain_tmpl: &str,
        mapping: &HashMap<String, TemplateArg>,
        nested: &HashSet<String>,
        injected: Option<(&str, &Type)>,
        inst_name: &str,
    ) -> Result<Vec<(String, Type, bool)>, CompileError> {
        let existing: Vec<(String, Type)> = self
            .type_aliases
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut pending = Vec::new();
        for (alias_name, ty) in &existing {
            let Some((owner, member)) = alias_name.rsplit_once("::") else {
                continue;
            };
            if QualifiedName::new(owner).plain() != plain_tmpl {
                continue;
            }
            let (subst_ty, resolve) =
                self.substitute_member_alias(ty, mapping, nested, injected, inst_name)?;
            if let Some(scope) = self.scopes.last_mut() {
                scope
                    .type_aliases
                    .insert(member.to_string(), subst_ty.clone());
            }
            pending.push((member.to_string(), subst_ty, resolve));
        }
        Ok(pending)
    }

    /// Substitutes a member alias target. The flag is false when the target
    /// names a nested template that is registered later in this instantiation.
    fn substitute_member_alias(
        &mut self,
        ty: &Type,
        mapping: &HashMap<String, TemplateArg>,
        nested: &HashSet<String>,
        injected: Option<(&str, &Type)>,
        inst_name: &str,
    ) -> Result<(Type, bool), CompileError> {
        let mut subst_ty = substitute_type_with_sema(ty, mapping, injected, Some(self))?;
        mark_dependent_nested(ty, &mut subst_ty, mapping);
        // A nested template does not exist yet under `inst_name`; keep the
        // owner-qualified spelling and let re-registration resolve it once
        // `instantiate_nested_structs` has run.
        if qualify_nested_template_target(&mut subst_ty, inst_name, nested) {
            return Ok((subst_ty, false));
        }
        if let Type::DependentNested(name) = &subst_ty {
            let member = name.rsplit_once("::").map_or(name.as_str(), |(_, m)| m);
            if nested.contains(member) {
                return Ok((Type::Struct(name.clone()), false));
            }
        }
        Ok((subst_ty, true))
    }

    fn register_resolved_member_alias(
        &mut self,
        (inst_name, plain_inst): (&str, &str),
        member: &str,
        subst_ty: Type,
        is_std: bool,
    ) {
        self.type_aliases
            .insert(format!("{inst_name}::{member}"), subst_ty.clone());
        if is_std {
            self.type_aliases
                .insert(format!("std::{plain_inst}::{member}"), subst_ty.clone());
        }
        if plain_inst != inst_name {
            self.type_aliases
                .insert(format!("{plain_inst}::{member}"), subst_ty);
        }
    }
}
