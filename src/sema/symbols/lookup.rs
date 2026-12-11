//! Lexical scopes, name lookup, and symbol registration.

use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn active_visible_functions(
        &self,
    ) -> Option<&crate::collections::HashSet<String>> {
        if let Some(vis) = &self.active_alias_visibility {
            return Some(&vis.functions);
        }
        self.current_template_identity
            .as_ref()
            .and_then(|id| self.template_definition_functions.get(id))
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
    pub(in crate::sema) fn visible_using_target(&self, name: &str) -> Option<&String> {
        // Block-local using declarations are lexical and apply inside template
        // bodies too, unlike the definition-time snapshot below.
        if let Some(local) = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.using_decls.get(name))
        {
            return Some(local);
        }
        if let Some(identity) = self.current_template_identity.as_ref()
            && let Some(target) = self
                .template_definition_using_targets
                .get(identity)
                .and_then(|targets| targets.get(name))
        {
            return Some(target);
        }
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

    /// Records a using declaration for the current scope and, inside a
    /// template body, for the identity that instantiation later re-reads.
    pub(in crate::sema) fn record_using(&mut self, short: String, resolved: String) {
        if let Some(identity) = self.current_template_identity.clone() {
            self.template_definition_using_targets
                .entry(identity)
                .or_default()
                .insert(short.clone(), resolved.clone());
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.using_decls.insert(short, resolved);
        } else {
            self.using_decls.insert(short, resolved);
        }
    }

    /// The target of a using declaration visible from the current scope.
    pub(in crate::sema) fn using_target(&self, name: &str) -> Option<&String> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.using_decls.get(name))
            .or_else(|| self.using_decls.get(name))
    }

    /// Opens every namespace prefix of `namespace` and returns the namespace
    /// prefixes it names, whether or not they were already open.
    pub(in crate::sema) fn open_namespace_prefixes(&mut self, namespace: &str) -> Vec<String> {
        let mut prefixes = Vec::new();
        let mut prefix = String::new();
        for part in QualifiedName::new(namespace).segments() {
            if !prefix.is_empty() {
                prefix.push_str("::");
            }
            prefix.push_str(part);
            if self.struct_layouts.contains_key(&prefix) {
                continue;
            }
            if !self.open_namespaces.contains(&prefix) {
                self.open_namespaces.push(prefix.clone());
            }
            prefixes.push(prefix.clone());
        }
        prefixes
    }

    /// Opens the namespace of the function, template or class being analyzed
    /// and extends the frozen definition-time view with it.
    pub(in crate::sema) fn open_lookup_context_namespace(&mut self, func_name: &str) {
        let namespace = QualifiedName::new(func_name)
            .parent()
            .or_else(|| {
                self.current_template_identity
                    .as_ref()
                    .and_then(|id| self.template_namespaces.get(id).cloned())
            })
            .or_else(|| {
                self.current_class
                    .as_deref()
                    .and_then(|class| self.class_namespace(class))
            });
        let Some(namespace) = namespace else {
            return;
        };
        let prefixes = self.open_namespace_prefixes(&namespace);
        // The frozen definition-time view must include the owner's namespace,
        // or instantiation lookup cannot see it. A prefix that was already open
        // elsewhere is still missing from this template's snapshot.
        if let Some(identity) = self.current_template_identity.clone()
            && let Some(snapshot) = self.template_definition_namespaces.get_mut(&identity)
        {
            for prefix in prefixes {
                if !snapshot.contains(&prefix) {
                    snapshot.push(prefix);
                }
            }
        }
    }

    /// The declared namespace of a class, including specializations stored
    /// under their stripped spelling.
    pub(in crate::sema) fn class_namespace(&self, class: &str) -> Option<String> {
        if let Some(namespace) = self.class_namespaces.get(class).or_else(|| {
            class
                .split_once('<')
                .and_then(|(base, _)| self.class_namespaces.get(base))
        }) {
            return Some(namespace.clone());
        }
        // A nested class's parent may itself be a class; keep walking up to the
        // first enclosing name that is not a registered class.
        let mut current = class.to_string();
        while let Some(parent) = QualifiedName::new(&current).parent() {
            if !self.struct_layouts.contains_key(&parent) {
                return Some(parent);
            }
            current = parent;
        }
        None
    }

    pub(in crate::sema) fn visible_open_namespaces(&self) -> &[String] {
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
    pub(in crate::sema) fn ordinary_lookup_candidates(
        &self,
        name: &str,
    ) -> Option<Vec<FunctionSig>> {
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
            vars: HashMap::default(),
            const_values: HashMap::default(),
            float_values: HashMap::default(),
            namespace_aliases: HashMap::default(),
            type_aliases: HashMap::default(),
            using_decls: HashMap::default(),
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
        if let Some(target) = self.using_target(name)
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
