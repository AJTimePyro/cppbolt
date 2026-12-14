//! Template registration, lookup, instantiation caching, and lazy member instantiation.

use super::redeclaration::{merge_template_defaults, same_function_template_signature};
use crate::ast::decl::FunctionDecl;
use crate::ast::template::TemplateParam;
pub(crate) use crate::sema::templates::names::spellings::insert_template_aliases;
use crate::sema::*;

/// Stable identity for a function template definition, used to find the
/// ordinary lookup set captured when it was declared.
pub(crate) fn function_template_identity(name: &str, line: usize, col: usize) -> String {
    format!("{name}@{line}:{col}")
}

/// Key for the dependent-call position map.
///
/// The definition-time scan sees an out-of-line member under its qualified
/// name and own position, while instantiation analyzes the body under the
/// in-class declaration identity, so the two identities never match. Source
/// positions are unique, so positions are merged per plain function name and a
/// membership test stays exact.
pub(crate) fn dependent_call_key(name: &str) -> &str {
    let name = crate::sema::templates::deduction::arguments::split_template_call_name(name)
        .map_or(name, |(base, _)| base);
    let name = name.rsplit("::").next().unwrap_or(name);
    name.split('@').next().unwrap_or(name)
}

fn duplicate_template_defaults(existing: &[TemplateParam], incoming: &[TemplateParam]) -> bool {
    existing
        .iter()
        .zip(incoming)
        .any(|(old, new)| old.default_type.is_some() && new.default_type.is_some())
}

impl Sema {
    pub fn register_function_template(
        &mut self,
        decl: FunctionDecl,
        params: Vec<TemplateParam>,
    ) -> Result<(), CompileError> {
        let list = self
            .function_templates
            .entry(decl.name.clone())
            .or_default();
        let Some((existing_decl, existing_params)) = list
            .iter_mut()
            .find(|(d, p)| same_function_template_signature((d, p), (&decl, &params)))
        else {
            list.push((decl, params));
            return Ok(());
        };
        if duplicate_template_defaults(existing_params, &params) {
            return Err(CompileError::new(
                "redefinition of default template argument",
                decl.line,
                decl.col,
            ));
        }
        if existing_decl.body.is_some() && decl.body.is_some() {
            return Err(CompileError::new(
                format!("redefinition of function template '{}'", decl.name),
                decl.line,
                decl.col,
            ));
        }
        let existing_id =
            function_template_identity(&existing_decl.name, existing_decl.line, existing_decl.col);
        let incoming_id = function_template_identity(&decl.name, decl.line, decl.col);
        let (alias_id, target_id) = if existing_decl.body.is_none() && decl.body.is_some() {
            let (mut decl, mut params) = (decl, params);
            merge_template_defaults((existing_decl, existing_params), (&mut decl, &mut params));
            *existing_decl = decl;
            *existing_params = params;
            (existing_id, incoming_id)
        } else {
            merge_template_defaults((&decl, &params), (existing_decl, existing_params));
            (incoming_id, existing_id)
        };
        if alias_id != target_id {
            let mut aliases = self
                .template_redecl_identities
                .remove(&alias_id)
                .unwrap_or_default();
            aliases.push(alias_id);
            self.template_redecl_identities
                .entry(target_id)
                .or_default()
                .extend(aliases);
        }
        Ok(())
    }

    pub(in crate::sema) fn is_function_template_visible(
        &self,
        decl: &FunctionDecl,
        visible: &HashSet<String>,
    ) -> bool {
        let id = function_template_identity(&decl.name, decl.line, decl.col);
        visible.contains(&format!("T:{id}"))
            || self
                .template_redecl_identities
                .get(&id)
                .is_some_and(|aliases| {
                    aliases
                        .iter()
                        .any(|alias| visible.contains(&format!("T:{alias}")))
                })
    }
}
