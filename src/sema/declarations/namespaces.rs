//! Declared namespace tracking for lookup context.

use crate::sema::*;

impl Sema {
    /// Records the declared namespace of every class and function template
    /// so lookup can open the enclosing scopes even when a name is stored
    /// std-stripped.
    pub(in crate::sema) fn record_declared_namespaces(&mut self, program: &Program) {
        for decl in &program.declarations {
            self.record_declared_namespace(decl);
        }
    }

    fn record_declared_namespace(&mut self, decl: &Decl) {
        match decl {
            Decl::StructDecl {
                name,
                nested_structs,
                ..
            } => {
                if let Some(namespace) = QualifiedName::new(name).parent() {
                    self.record_class_namespace(name, &namespace);
                }
                for nested in nested_structs {
                    self.record_declared_namespace(nested);
                }
            }
            Decl::Template(template) => match &template.kind {
                TemplateKind::Class(class) => {
                    if !template.namespace.is_empty() {
                        self.record_class_namespace(&class.name, &template.namespace);
                    }
                    for nested in &class.nested_structs {
                        self.record_declared_namespace(nested);
                    }
                }
                TemplateKind::Function(func) if !template.namespace.is_empty() => {
                    let identity =
                        crate::sema::templates::functions::registry::function_template_identity(
                            &func.name, func.line, func.col,
                        );
                    self.template_namespaces
                        .entry(identity)
                        .or_insert_with(|| template.namespace.clone());
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn record_class_namespace(&mut self, name: &str, namespace: &str) {
        let plain = QualifiedName::new(name).plain();
        let mut keys = vec![name.to_string(), plain.to_string()];
        for spelling in [name, plain] {
            if let Some((head, _)) = spelling.split_once('<') {
                keys.push(head.to_string());
            }
        }
        for key in keys {
            self.class_namespaces
                .entry(key)
                .or_insert_with(|| namespace.to_string());
        }
    }
}
