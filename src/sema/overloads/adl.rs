//! Argument-dependent lookup.

use crate::sema::*;

pub(in crate::sema) fn expr_is_lvalue(expr: Option<&Expr>, ty: &Type) -> bool {
    let is_xvalue_ref = !matches!(expr, Some(Expr::Identifier(_))) && ty.is_rvalue_reference();
    !is_xvalue_ref && (expr.is_some_and(Expr::is_lvalue) || ty.is_lvalue_reference())
}

#[derive(Default)]
struct AssociatedEntities {
    namespaces: Vec<String>,
    classes: Vec<String>,
    seen: HashSet<String>,
}

/// Innermost enclosing scope of a qualified name. `::` inside template
/// arguments does not separate components.
fn enclosing_scope(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    let mut depth = 0i32;
    let mut found = None;
    for i in 0..bytes.len().saturating_sub(1) {
        match bytes[i] {
            b'<' => depth += 1,
            b'>' => depth -= 1,
            b':' if bytes[i + 1] == b':' && depth == 0 => found = Some(i),
            _ => {}
        }
    }
    found.map(|index| &name[..index])
}

fn add_namespace(out: &mut AssociatedEntities, namespace: &str) {
    if !out.namespaces.iter().any(|ns| ns == namespace) {
        out.namespaces.push(namespace.to_string());
    }
}

impl Sema {
    fn is_associated_class(&self, name: &str) -> bool {
        let plain = QualifiedName::new(name).plain();
        self.struct_layouts.contains_key(name)
            || self.struct_layouts.contains_key(plain)
            || self.class_templates.contains_key(name)
            || self.class_templates.contains_key(plain)
    }

    /// Layouts store base names as written; resolve them against the derived
    /// class's enclosing scopes so their friends are associated too.
    fn qualified_base(&self, derived: &str, base: &str) -> String {
        let canonical = self.canonical_class_name(base, Some(derived));
        if canonical != base && self.struct_layouts.contains_key(&canonical) {
            canonical
        } else {
            base.to_string()
        }
    }

    fn add_class(&mut self, key: &str, out: &mut AssociatedEntities) {
        out.classes.push(key.to_string());
        let plain = QualifiedName::new(key).plain().to_string();
        if plain != key && !out.classes.contains(&plain) {
            out.classes.push(plain.clone());
        }
        if let Some(layout) = self.struct_layouts.get(key).cloned() {
            for base in layout.base_classes {
                let base = self.qualified_base(key, &base);
                self.associate_name(&base, out);
            }
        }
        if let Some((template_class, _)) = self.class_templates.get(&plain).cloned() {
            for base in template_class.base_classes {
                self.associate_name(&base, out);
            }
        }
    }

    /// Adds a class or enum name and everything associated with it: enclosing
    /// classes, base classes, the innermost enclosing namespace, and (for a
    /// specialization) the entities of its template type arguments.
    fn associate_name(&mut self, name: &str, out: &mut AssociatedEntities) {
        let plain = QualifiedName::new(name).plain().to_string();
        let key = self.canonical_class_name(&plain, None);
        if !out.seen.insert(key.clone()) {
            return;
        }
        self.add_class(&key, out);
        let mut scope = key;
        let mut found_namespace = false;
        while let Some(parent) = enclosing_scope(&scope).map(str::to_string) {
            if self.is_associated_class(&parent) {
                if out.seen.insert(parent.clone()) {
                    self.add_class(&parent, out);
                }
                scope = parent;
            } else {
                add_namespace(out, &parent);
                found_namespace = true;
                break;
            }
        }
        if !found_namespace {
            add_namespace(out, "");
        }
    }

    fn associate_type(&mut self, ty: &Type, out: &mut AssociatedEntities) {
        match ty {
            Type::Const(inner)
            | Type::Pointer(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner) => self.associate_type(inner, out),
            Type::Array(inner, _) | Type::DependentArray(inner, _) => {
                self.associate_type(inner, out)
            }
            Type::Struct(name) => self.associate_name(name, out),
            Type::Enum(e) => self.associate_name(&e.name, out),
            Type::TemplateInstance { name, args } => {
                self.associate_name(name, out);
                for arg in args {
                    self.associate_type(arg, out);
                }
            }
            Type::Function {
                return_type,
                param_types,
                ..
            } => {
                self.associate_type(return_type, out);
                for param in param_types {
                    self.associate_type(param, out);
                }
            }
            Type::MemberPointer {
                class_name,
                member_type,
            }
            | Type::BoundMemberFunction {
                class_name,
                member_type,
            } => {
                self.associate_name(class_name, out);
                self.associate_type(member_type, out);
            }
            _ => {}
        }
    }

    fn associated_entities(&mut self, arg_types: &[Type]) -> AssociatedEntities {
        let mut out = AssociatedEntities::default();
        for arg in arg_types {
            self.associate_type(arg, &mut out);
        }
        out
    }

    /// Mangled names of hidden friends of the classes associated with
    /// `arg_types`. A hidden friend belongs to its class definition, so ADL may
    /// use it even when ordinary lookup at the template definition did not see
    /// it; unlike a namespace-scope declaration, it cannot be added later.
    pub(in crate::sema) fn hidden_friend_names(
        &mut self,
        name: &str,
        arg_types: &[Type],
    ) -> HashSet<String> {
        let out = self.associated_entities(arg_types);
        let mut names = HashSet::default();
        for class_name in out.classes {
            if let Some(friends) = self.hidden_friends.get(&class_name) {
                names.extend(
                    friends
                        .iter()
                        .filter(|sig| sig.name == name)
                        .map(|sig| sig.mangled_name.clone()),
                );
            }
        }
        names
    }

    /// Namespace-scope functions found by ADL for an unqualified call.
    pub(in crate::sema) fn adl_candidates(
        &mut self,
        name: &str,
        arg_types: &[Type],
    ) -> Vec<FunctionSig> {
        let out = self.associated_entities(arg_types);
        let mut found = Vec::new();
        for namespace in out.namespaces {
            let qualified = if namespace.is_empty() {
                name.to_string()
            } else {
                format!("{}::{}", namespace, name)
            };
            if let Some(sigs) = self.functions.get(&qualified).cloned() {
                found.extend(sigs);
            }
        }
        for class_name in out.classes {
            if let Some(friends) = self.hidden_friends.get(&class_name).cloned() {
                found.extend(friends.into_iter().filter(|sig| sig.name == name));
            }
        }
        found
    }

    /// Friend function templates associated with the argument types, found
    /// only through ADL. Each specialisation registers its own signature.
    pub(in crate::sema) fn adl_friend_templates(
        &mut self,
        name: &str,
        arg_types: &[Type],
    ) -> Vec<(FunctionDecl, Vec<TemplateParam>)> {
        let entities = self.associated_entities(arg_types);
        let mut found: Vec<(FunctionDecl, Vec<TemplateParam>)> = Vec::new();
        for class in entities.classes {
            let Some(list) = self.hidden_friend_templates.get(&class).cloned() else {
                continue;
            };
            for item in list {
                let plain = QualifiedName::new(&item.0.name).plain();
                if (item.0.name == name || plain == name)
                    && !found.iter().any(|(decl, _)| {
                        decl.params == item.0.params && decl.return_type == item.0.return_type
                    })
                {
                    found.push(item);
                }
            }
        }
        found
    }

    /// Namespace-scope function templates found through ADL on argument types.
    pub(in crate::sema) fn adl_namespace_templates(
        &mut self,
        name: &str,
        arg_types: &[Type],
    ) -> Vec<(FunctionDecl, Vec<TemplateParam>)> {
        let entities = self.associated_entities(arg_types);
        let mut found: Vec<(FunctionDecl, Vec<TemplateParam>)> = Vec::new();
        for namespace in entities.namespaces {
            let qualified = if namespace.is_empty() {
                name.to_string()
            } else {
                format!("{namespace}::{name}")
            };
            let Some(list) = self.function_templates_for_name(&qualified).cloned() else {
                continue;
            };
            for item in list {
                if !found.iter().any(|(decl, _)| {
                    decl.name == item.0.name && decl.line == item.0.line && decl.col == item.0.col
                }) {
                    found.push(item);
                }
            }
        }
        found
    }

    /// Appends ADL-associated hidden friend and namespace-scope function templates.
    pub(in crate::sema) fn extend_adl_templates(
        &mut self,
        candidates: &mut Vec<(FunctionDecl, Vec<TemplateParam>)>,
        name: &str,
        arg_types: &[Type],
        dependent: bool,
    ) {
        candidates.extend(self.adl_friend_templates(name, arg_types));
        if !name.contains("::") {
            let visible = if dependent {
                None
            } else {
                self.active_visible_functions().cloned()
            };
            for item in self.adl_namespace_templates(name, arg_types) {
                if let Some(vis) = &visible
                    && !self.is_function_template_visible(&item.0, vis)
                {
                    continue;
                }
                if !candidates.iter().any(|(decl, _)| {
                    decl.name == item.0.name && decl.line == item.0.line && decl.col == item.0.col
                }) {
                    candidates.push(item);
                }
            }
        }
    }

    /// Ordinary (non-ADL) lookup for function templates visible in the current
    /// or opened namespaces and active `using` declarations.
    pub(in crate::sema) fn ordinary_function_templates(
        &self,
        name: &str,
    ) -> Vec<(FunctionDecl, Vec<TemplateParam>)> {
        let mut found: Vec<(FunctionDecl, Vec<TemplateParam>)> = Vec::new();
        let mut push_list = |list: &[(FunctionDecl, Vec<TemplateParam>)]| {
            for item in list {
                if !found.iter().any(|(d, _)| {
                    d.name == item.0.name && d.line == item.0.line && d.col == item.0.col
                }) {
                    found.push(item.clone());
                }
            }
        };
        if let Some(list) = self.function_templates_for_name(name) {
            push_list(list);
        }
        if !name.contains("::") {
            if let Some(full) = self.visible_using_target(name) {
                // The target may lose its `std::` spelling in the alias tables,
                // so both keys can hold distinct overloads.
                if let Some(list) = self.function_templates_for_name(full) {
                    push_list(list);
                }
                if !full.contains("::")
                    && let Some(list) = self.function_templates_for_name(&format!("std::{full}"))
                {
                    push_list(list);
                }
            }
            for ns in self.visible_open_namespaces() {
                if let Some(list) = self.function_templates_for_name(&format!("{ns}::{name}")) {
                    push_list(list);
                }
            }
        }
        found
    }

    fn function_templates_for_name(
        &self,
        name: &str,
    ) -> Option<&Vec<(FunctionDecl, Vec<TemplateParam>)>> {
        self.function_templates.get(name).or_else(|| {
            self.function_templates
                .get(QualifiedName::new(name).alternate().as_ref())
        })
    }
}
