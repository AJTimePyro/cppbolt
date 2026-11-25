//! Alias template registration and expansion.

use super::template_subst::substitute_type;
use super::*;
use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::name::QualifiedName;

pub(super) fn nested_template_names(nested: &[Decl]) -> Vec<String> {
    nested
        .iter()
        .filter_map(|decl| match decl {
            Decl::Template(super::TemplateDecl {
                kind: super::TemplateKind::Class(class),
                ..
            }) => Some(
                class
                    .name
                    .rsplit_once("::")
                    .map_or(class.name.as_str(), |(_, short)| short)
                    .to_string(),
            ),
            Decl::Template(super::TemplateDecl {
                kind: super::TemplateKind::Alias(name, _),
                ..
            }) => Some(
                name.rsplit_once("::")
                    .map_or(name.as_str(), |(_, short)| short)
                    .to_string(),
            ),
            _ => None,
        })
        .collect()
}

/// Qualifies an unqualified nested template mentioned in a member alias
/// target. Inside `Outer<T>`, `using A = Inner<U>` names `Outer<T>::Inner<U>`.
pub(super) fn qualify_nested_template_target(ty: &mut Type, owner: &str, nested: &[String]) {
    match ty {
        Type::TemplateInstance { name, args } => {
            if !name.contains("::") && nested.contains(name) {
                *name = format!("{owner}::{name}");
            }
            for arg in args {
                qualify_nested_template_target(arg, owner, nested);
            }
        }
        Type::Const(inner)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Array(inner, _)
        | Type::PackExpansion(inner) => qualify_nested_template_target(inner, owner, nested),
        _ => {}
    }
}

impl Sema {
    pub(super) fn register_nested_alias_templates(&mut self, owner: &str, nested: &[Decl]) {
        let names = nested_template_names(nested);
        for decl in nested {
            if let Decl::Template(super::TemplateDecl {
                params,
                kind: super::TemplateKind::Alias(name, ty),
                ..
            }) = decl
                && name.starts_with(&format!("{owner}::"))
            {
                let mut qualified_ty = ty.clone();
                qualify_nested_template_target(&mut qualified_ty, owner, &names);
                self.register_alias_template(name.clone(), qualified_ty, params.clone());
            }
        }
    }

    pub(super) fn register_instantiated_alias_templates(
        &mut self,
        class: &TemplateClass,
        instance: &str,
        mapping: &HashMap<String, super::pack_expansion::TemplateArg>,
    ) -> Result<(), CompileError> {
        let nested = nested_template_names(&class.nested_structs);
        for decl in &class.nested_structs {
            let Decl::Template(TemplateDecl {
                params,
                kind: TemplateKind::Alias(name, ty),
                ..
            }) = decl
            else {
                continue;
            };
            let Some((_, member)) = name.rsplit_once("::") else {
                continue;
            };
            let mut params = params.clone();
            super::template_defaults::substitute_template_param_defaults(
                &mut params,
                mapping,
                None,
            )?;
            let mut target = substitute_type(ty, mapping, None)?;
            qualify_nested_template_target(&mut target, instance, &nested);
            let qualified = format!("{instance}::{member}");
            self.alias_templates
                .insert(qualified.clone(), (params, target));
            if let Some(visibility) = self.alias_visibility.get(name).cloned() {
                self.alias_visibility.insert(qualified, visibility);
            }
        }
        Ok(())
    }

    pub fn register_alias_template(&mut self, name: String, ty: Type, params: Vec<TemplateParam>) {
        if let Some(short) = name.split("::").last() {
            self.alias_templates
                .insert(short.to_string(), (params.clone(), ty.clone()));
        }
        let qualified = QualifiedName::new(&name);
        if qualified.is_global() {
            self.alias_templates.insert(
                qualified.std_name().into_owned(),
                (params.clone(), ty.clone()),
            );
        } else if qualified.in_std() {
            self.alias_templates
                .insert(qualified.plain().to_string(), (params.clone(), ty.clone()));
        }
        self.alias_templates.insert(name, (params, ty));
    }

    pub fn lookup_alias_template(&self, name: &str) -> Option<(Vec<TemplateParam>, Type)> {
        self.alias_templates
            .get(name)
            .cloned()
            .or_else(|| {
                let plain = QualifiedName::new(name).plain();
                self.alias_templates.get(plain).cloned()
            })
            .or_else(|| {
                // A member alias template of `C<Args>` is registered under the
                // uninstantiated `C::alias` spelling. Strip template arguments
                // from every qualified segment as a last resort; instantiation
                // registers a more precise entry when the enclosing class is
                // actually needed.
                let erased = name
                    .split("::")
                    .map(|part| part.split('<').next().unwrap_or(part))
                    .collect::<Vec<_>>()
                    .join("::");
                self.alias_templates.get(&erased).cloned()
            })
    }

    pub fn expand_alias_template(
        &mut self,
        name: &str,
        args: &[Type],
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        // `C<int>::alias` may name `C<int, Default>::alias`. Instantiate the
        // owner and retry with its canonical name before falling back to the
        // uninstantiated member alias, whose target still has unbound owners.
        let mut canonical_name = None;
        if !self.alias_templates.contains_key(name)
            && let Some((owner, member)) = name.rsplit_once("::")
            && owner.ends_with('>')
            && let Some((base, args_str)) = super::template_deduce::split_template_call_name(owner)
        {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            if let Ok(ty_args) = super::template_deduce::parse_types_list(args_str, &known)
                && let Ok(canonical) = self.instantiate_class_template(base, &ty_args, line, col)
            {
                canonical_name = Some(format!("{canonical}::{member}"));
            }
        }
        let lookup = canonical_name.as_deref().unwrap_or(name);
        let Some((params, target_ty)) = self.lookup_alias_template(lookup) else {
            return Ok(None);
        };
        let mut resolved_args = args.to_vec();
        self.resolve_nontype_template_args(&params, &mut resolved_args, (line, col))?;
        let effective_args =
            self.resolve_template_defaults(name, &params, &resolved_args, (line, col))?;
        let mapping = super::template_deduce::build_template_arg_map(&params, &effective_args);
        let mut expanded = substitute_type(&target_ty, &mapping, None)?;
        // A qualified result such as `enable_if<false, T>::type` is a nested
        // type of the instantiated class. If it has no member alias, convert
        // it to `DependentNested` so resolution reports a substitution failure
        // instead of leaving an opaque struct that looks like a valid type.
        if let Type::Struct(nested) = &expanded
            && nested.contains("::")
            && self.lookup_type_alias(nested).is_none()
        {
            expanded = Type::DependentNested(nested.clone());
        }
        // An alias template is a namespace-scope declaration too. Resolve its
        // target with the visibility that applied where it was defined.
        let visibility = self.alias_visibility.get(name).cloned().or_else(|| {
            let plain = QualifiedName::new(name).plain();
            self.alias_visibility.get(plain).cloned()
        });
        let previous = std::mem::replace(&mut self.active_alias_visibility, visibility);
        let result = self.resolve_and_instantiate_type(&mut expanded, line, col);
        self.active_alias_visibility = previous;
        result?;
        Ok(Some(expanded))
    }
}
