//! Template registration, lookup, instantiation caching, and lazy member instantiation.

use super::template_redecl::{merge_template_defaults, same_function_template_signature};
pub(crate) use super::template_registry_helpers::insert_template_aliases;
use super::*;
use crate::ast::decl::FunctionDecl;
use crate::ast::template::TemplateParam;
use crate::name::QualifiedName;

/// Stable identity for a function template definition, used to find the
/// ordinary lookup set captured when it was declared.
pub(crate) fn function_template_identity(name: &str, line: usize, col: usize) -> String {
    format!("{name}@{line}:{col}")
}

fn function_template_keys(decl: &FunctionDecl) -> Vec<String> {
    let short = decl
        .name
        .rsplit("::")
        .next()
        .unwrap_or(&decl.name)
        .to_string();
    let q = QualifiedName::new(&decl.name);
    let mut keys = Vec::new();
    for key in [
        decl.name.clone(),
        short,
        q.plain().to_string(),
        q.std_name().into_owned(),
    ] {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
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
        let keys = function_template_keys(&decl);
        let item = (decl, params);
        let mut merged_identity: Option<(String, String)> = None;
        for key in keys {
            let list = self.function_templates.entry(key).or_default();
            if let Some((existing_decl, existing_params)) = list
                .iter_mut()
                .find(|(d, p)| same_function_template_signature((d, p), (&item.0, &item.1)))
            {
                if duplicate_template_defaults(existing_params, &item.1) {
                    return Err(CompileError::new(
                        "redefinition of default template argument",
                        item.0.line,
                        item.0.col,
                    ));
                }
                if existing_decl.body.is_some() && item.0.body.is_some() {
                    return Err(CompileError::new(
                        format!("redefinition of function template '{}'", item.0.name),
                        item.0.line,
                        item.0.col,
                    ));
                }
                let existing_id = function_template_identity(
                    &existing_decl.name,
                    existing_decl.line,
                    existing_decl.col,
                );
                let incoming_id = function_template_identity(&item.0.name, item.0.line, item.0.col);
                if existing_decl.body.is_none() && item.0.body.is_some() {
                    let (mut new_decl, mut new_params) = item.clone();
                    merge_template_defaults(
                        (existing_decl, existing_params),
                        (&mut new_decl, &mut new_params),
                    );
                    *existing_decl = new_decl;
                    *existing_params = new_params;
                    merged_identity = Some((existing_id, incoming_id));
                } else {
                    merge_template_defaults((&item.0, &item.1), (existing_decl, existing_params));
                    merged_identity = Some((incoming_id, existing_id));
                }
            } else {
                list.push(item.clone());
            }
        }
        if let Some((alias_id, target_id)) = merged_identity
            && alias_id != target_id
        {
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

    pub(super) fn is_function_template_visible(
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
