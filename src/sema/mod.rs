//! Semantic analysis: symbols, overloads, record layout, and type checks.
//! See `docs/book/internals/semantic-analysis.md`.
mod analyze;
mod analyze_decls;
mod analyze_field_init;
mod analyze_global;
mod analyze_helpers;
mod assign;
mod builtins;
mod call_arity;
mod constexpr_assign;
mod constexpr_bindings;
mod constexpr_call;
mod constexpr_effects;
pub mod constexpr_eval;
mod constexpr_float;
mod constexpr_globals;
mod constexpr_ops;
mod constexpr_overload;
mod constexpr_scope_fields;
mod constexpr_stmts;
mod constexpr_types;
mod constexpr_value;
mod constructor;
mod constructor_helpers;
mod conversion_apply;
mod ctad;
mod decltype_resolve;
pub mod exception_types;
mod expected_type;
mod expr;
mod expr_call;
mod expr_call_helpers;
mod expr_call_member;
mod expr_lambda;
mod expr_lambda_free_vars;
mod expr_member;
mod expr_noexcept;
mod expr_ops;
mod expr_ops_unary;
mod expr_subscript;
pub mod fold_expansion;
#[cfg(test)]
mod fold_tests;
mod function_sig;
mod init;
mod init_aggregate;
mod init_list;
#[cfg(test)]
mod instantiation_tests;
mod layout;
mod layout_dump;
mod layout_types;
mod layout_vtables;
mod local_constants;
mod lookup;
mod method_return_type;
mod noexcept_helpers;
mod virtual_key;
mod virtual_validate;
pub(super) use lookup::MemberPointerBaseConversion;
pub(crate) use virtual_key::{
    VirtualKey, find_sig, noexcept_compatible, return_adjustment, return_compatible,
};
mod member_pointer;
#[cfg(test)]
mod member_ptr_tests;
mod member_template;
mod overload;
mod overload_adl;
pub mod pack_expansion;
mod pack_expansion_query;
#[cfg(test)]
mod pack_expansion_tests;
mod receiver;
mod sema_state;
mod sema_types;
mod stmt;
mod stmt_decl;
mod stmt_range_for;
mod stmt_return;
mod stmt_structured_binding;
mod synthesize;
mod synthesize_ops;
mod template_alias;
pub mod template_arg_match;
mod template_call_dependence;
mod template_callee;
mod template_deduce;
mod template_deduce_member;
mod template_deduce_type;
mod template_defaults;
mod template_func;
mod template_func_helpers;
mod template_match;
mod template_match_args;
mod template_match_confirm;
mod template_match_deduce;
mod template_match_order;
mod template_name;
mod template_narrowing;
mod template_nested;
mod template_nested_lookup;
pub mod template_partial_order;
mod template_redecl;
mod template_registry;
mod template_registry_helpers;
mod template_registry_instantiate;
mod template_registry_lookup;
mod template_registry_members;
mod template_registry_nontype;
mod template_registry_types;
mod template_registry_variable;
mod template_spec;
mod template_state;
pub mod template_subst;
mod template_subst_align;
mod template_subst_array;
mod template_subst_expr_helpers;
mod template_subst_func;
mod template_subst_helpers;
mod template_subst_lambda;
mod template_subst_nontype;
mod template_subst_pack;
mod template_subst_stmt;
mod template_variable_explicit;
mod template_variable_lookup;
mod template_variable_member;
#[cfg(test)]
mod tests;
mod type_trait_builtins;

pub(crate) use expected_type::is_member_pointer_address;
pub use init::InitContext;
pub(crate) use layout_types::RecordLayout;
#[cfg(test)]
pub use pack_expansion::TemplateArg;
pub(crate) use stmt_decl::VarDecl;

use crate::ast::types::Type;
use crate::ast::*;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
pub(crate) use function_sig::FunctionSig;
pub(crate) use layout_types::VTableSlotInfo;
pub use layout_types::{StructField, StructLayout};
pub(crate) use receiver::{receiver_is_const_type, sig_receiver_is_const};
pub use sema_state::{AliasVisibility, Sema};
pub(crate) use sema_types::{ConversionFailure, DeferredMethod};
pub use sema_types::{Scope, VarSymbol};
use std::collections::{HashMap, HashSet};

impl Sema {
    pub(super) fn active_visible_functions(&self) -> Option<&std::collections::HashSet<String>> {
        if let Some(vis) = &self.active_alias_visibility {
            return Some(&vis.functions);
        }
        self.current_template_identity
            .as_ref()
            .and_then(|id| self.template_definition_functions.get(id))
    }

    pub fn new() -> Self {
        let mut sema = Self {
            current_line: 1,
            current_col: 1,
            ..Self::default()
        };
        sema.register_builtins();
        sema
    }

    /// Registers an overload under its source name, mangled name, and any
    /// implicit `std::` alias so every spelling resolves to the same symbol.
    pub fn register_function(&mut self, sig: FunctionSig) {
        // The same specialization can be reached from several call sites;
        // record it once per spelling so overload lookup never sees a false
        // ambiguity between two identical entries.
        for key in [
            sig.name.clone(),
            sig.mangled_name.clone(),
            QualifiedName::new(&sig.name)
                .implicit_alias()
                .map_or(String::new(), |alias| alias.into_owned()),
        ] {
            if key.is_empty() {
                continue;
            }
            let list = self.functions.entry(key).or_default();
            if !list
                .iter()
                .any(|existing| existing.mangled_name == sig.mangled_name)
            {
                list.push(sig.clone());
            }
        }
    }

    // A namespace alias may be validated later, but lookup uses the using
    // declarations and directives visible at its declaration.
    fn visible_using_target(&self, name: &str) -> Option<&String> {
        let alias_visibility = self.active_alias_visibility.as_ref();
        let visible_usings = alias_visibility.map(|vis| &vis.usings).or_else(|| {
            self.current_template_identity
                .as_ref()
                .and_then(|id| self.template_definition_usings.get(id))
        });
        if visible_usings.is_some_and(|visible| !visible.contains(name)) {
            return None;
        }
        alias_visibility
            .and_then(|vis| vis.using_targets.as_ref())
            .and_then(|targets| targets.get(name))
            .or_else(|| self.using_decls.get(name))
    }

    fn visible_open_namespaces(&self) -> &[String] {
        self.active_alias_visibility
            .as_ref()
            .map(|vis| vis.namespaces.as_slice())
            .or_else(|| {
                self.current_template_identity
                    .as_ref()
                    .and_then(|id| self.template_definition_namespaces.get(id))
                    .map(Vec::as_slice)
            })
            .unwrap_or(&self.open_namespaces)
    }

    /// Ordinary (non-ADL) lookup at the active declaration position.
    fn ordinary_lookup_candidates(&self, name: &str) -> Option<Vec<FunctionSig>> {
        if let Some(overloads) = self.functions.get(name)
            && overloads.iter().any(|sig| sig.name == name)
        {
            return Some(
                overloads
                    .iter()
                    .filter(|sig| sig.name == name)
                    .cloned()
                    .collect(),
            );
        }
        let q1 = name.to_string();
        let q2 = QualifiedName::new(name).alternate().into_owned();
        self.functions
            .get(&q1)
            .or_else(|| self.functions.get(&q2))
            .or_else(|| {
                self.visible_using_target(name)
                    .and_then(|full| self.functions.get(full))
            })
            .or_else(|| {
                self.visible_open_namespaces()
                    .iter()
                    .find_map(|ns| self.functions.get(&format!("{}::{}", ns, name)))
            })
            .cloned()
    }

    /// Registers a member under its mangled name only, so ordinary unqualified
    /// lookup cannot treat it as a free function.
    pub fn register_member_function(&mut self, sig: FunctionSig) {
        let list = self.functions.entry(sig.mangled_name.clone()).or_default();
        if !list
            .iter()
            .any(|existing| existing.mangled_name == sig.mangled_name)
        {
            list.push(sig);
        }
    }

    pub fn enter_scope(&mut self) {
        self.scopes.push(Scope {
            vars: HashMap::new(),
            const_values: HashMap::new(),
            float_values: HashMap::new(),
            namespace_aliases: HashMap::new(),
            type_aliases: HashMap::new(),
        });
    }

    pub fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    pub fn lookup_var(&self, name: &str) -> Option<&VarSymbol> {
        self.lookup_var_in_context(name, self.current_func_name.as_deref().unwrap_or(""))
    }

    /// A namespace-scope variable is visible in an alias context only if it
    /// was declared before the alias. Class members (qualified names) and
    /// everything outside alias validation stay unrestricted.
    fn visible_global(&self, name: &str) -> Option<&VarSymbol> {
        let snapshot = self
            .active_alias_visibility
            .as_ref()
            .and_then(|vis| vis.variables.as_ref());
        let visible = snapshot.is_none()
            || !name.contains("::") && snapshot.is_some_and(|names| names.contains(name));
        if visible {
            self.global_vars.get(name)
        } else {
            None
        }
    }

    pub fn lookup_var_in_context(&self, name: &str, func_name: &str) -> Option<&VarSymbol> {
        if let Some(stripped) = name.strip_prefix("::") {
            return self.visible_global(stripped);
        }
        for scope in self.scopes.iter().rev() {
            if let Some(var) = scope.vars.get(name) {
                return Some(var);
            }
        }
        let effective_func = func_name;
        if !effective_func.is_empty() {
            let mut curr = effective_func;
            while let Some((ns, _)) = curr.rsplit_once("::") {
                if let Some(var) = self.visible_global(&format!("{}::{}", ns, name)) {
                    return Some(var);
                }
                curr = ns;
            }
        }
        let resolved = self.resolve_alias_in_qualified_name(name);
        let name = resolved.as_str();
        if let Some(var) = self.visible_global(name) {
            return Some(var);
        }
        if let Some(alias) = QualifiedName::new(name).implicit_alias()
            && let Some(var) = self.visible_global(alias.as_ref())
        {
            return Some(var);
        }
        if let Some(target) = self.using_decls.get(name)
            && let Some(var) = self.visible_global(target)
        {
            return Some(var);
        }
        for ns in &self.open_namespaces {
            if let Some(var) = self.visible_global(&format!("{}::{}", ns, name)) {
                return Some(var);
            }
        }
        None
    }

    pub fn record_local_namespace_alias(
        &mut self,
        alias: &str,
        target: &str,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let canonical = self.resolve_alias_in_qualified_name(target);
        let table = match self.scopes.last_mut() {
            Some(scope) => &mut scope.namespace_aliases,
            None => &mut self.namespace_aliases,
        };
        if let Some(existing) = table.get(alias)
            && existing != &canonical
        {
            return Err(CompileError::new(
                format!("redefinition of namespace alias '{}'", alias),
                line,
                col,
            ));
        }
        table.insert(alias.to_string(), canonical);
        Ok(())
    }

    pub fn lookup_namespace_alias(&self, name: &str) -> Option<&String> {
        for scope in self.scopes.iter().rev() {
            if let Some(target) = scope.namespace_aliases.get(name) {
                return Some(target);
            }
        }
        if let Some(target) = self.namespace_aliases.get(name) {
            return Some(target);
        }
        if let Some(func) = &self.current_func_name {
            let mut curr = func.as_str();
            while let Some((ns, _)) = curr.rsplit_once("::") {
                let qualified = format!("{}::{}", ns, name);
                if let Some(target) = self.namespace_aliases.get(&qualified) {
                    return Some(target);
                }
                curr = ns;
            }
        }
        for ns in &self.open_namespaces {
            let qualified = format!("{}::{}", ns, name);
            if let Some(target) = self.namespace_aliases.get(&qualified) {
                return Some(target);
            }
        }
        None
    }

    pub fn lookup_type_alias(&self, name: &str) -> Option<Type> {
        let plain = QualifiedName::new(name).plain();
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope
                .type_aliases
                .get(name)
                .or_else(|| scope.type_aliases.get(plain))
            {
                return Some(ty.clone());
            }
        }
        self.type_aliases
            .get(name)
            .or_else(|| self.type_aliases.get(plain))
            .cloned()
    }

    /// Resolves a source-spelled class name through namespace and type aliases
    /// to the canonical name used in layouts and symbol tables. Only names are
    /// resolved; offsets stay untouched, so distinct base subobjects remain distinct.
    /// When `context` names an enclosing class, aliases declared there (e.g.
    /// `Outer::Alias` used by `Outer::Inner`) are resolved as well.
    pub(crate) fn canonical_class_name(&self, name: &str, context: Option<&str>) -> String {
        let mut current = name.to_string();
        if let Some(ctx) = context {
            let mut scope = ctx.rsplit_once("::").map(|(s, _)| s);
            while let Some(s) = scope {
                let qualified = format!("{}::{}", s, name);
                if self.lookup_type_alias(&qualified).is_some()
                    || self.struct_layouts.contains_key(&qualified)
                    || self.class_templates.contains_key(&qualified)
                {
                    current = qualified;
                    break;
                }
                scope = s.rsplit_once("::").map(|(p, _)| p);
            }
        }
        for _ in 0..16 {
            let qualified = self.resolve_alias_in_qualified_name(&current);
            let next = match self.lookup_type_alias(&qualified) {
                Some(Type::Struct(s)) => s,
                Some(Type::TemplateInstance { name, args }) => format!(
                    "{}<{}>",
                    name,
                    args.iter()
                        .map(|a| a.to_c_type())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => qualified,
            };
            if next == current {
                return current;
            }
            current = next;
        }
        current
    }

    /// Resolves leading namespace aliases in `name` to the canonical namespace.
    pub fn resolve_alias_in_qualified_name(&self, name: &str) -> String {
        let mut current = name.to_string();
        for _ in 0..16 {
            let mut matched = false;
            let parts: Vec<&str> = current.split("::").collect();
            for i in (1..parts.len()).rev() {
                let prefix = parts[..i].join("::");
                if let Some(target) = self.lookup_namespace_alias(&prefix) {
                    let suffix = parts[i..].join("::");
                    current = format!("{}::{}", target, suffix);
                    matched = true;
                    break;
                } else if let Some(target_ty) = self.lookup_type_alias(&prefix) {
                    let suffix = parts[i..].join("::");
                    current = format!("{}::{}", target_ty.to_c_type(), suffix);
                    matched = true;
                    break;
                }
            }
            if !matched && let Some(target) = self.lookup_namespace_alias(&current) {
                current = target.clone();
                matched = true;
            } else if !matched && let Some(target_ty) = self.lookup_type_alias(&current) {
                current = target_ty.to_c_type();
                matched = true;
            }
            if !matched {
                break;
            }
        }
        current
    }
}
