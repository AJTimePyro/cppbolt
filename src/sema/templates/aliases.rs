//! Alias template registration and expansion.

use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::collections::HashSet;
use crate::name::QualifiedName;
use crate::sema::templates::deduction::arguments::{
    build_template_arg_map, parse_types_list, split_template_call_name,
};
use crate::sema::templates::substitution::substitute_type;
use crate::sema::*;
use std::collections::VecDeque;

pub(in crate::sema) fn nested_template_names(nested: &[Decl]) -> HashSet<String> {
    nested
        .iter()
        .filter_map(|decl| match decl {
            Decl::Template(TemplateDecl {
                kind: TemplateKind::Class(class),
                ..
            }) => Some(
                class
                    .name
                    .rsplit_once("::")
                    .map_or(class.name.as_str(), |(_, short)| short)
                    .to_string(),
            ),
            Decl::Template(TemplateDecl {
                kind: TemplateKind::Alias(name, _),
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
/// Returns whether a name was rewritten, so a caller can defer resolution
/// until the nested template is registered under its owner-qualified spelling.
pub(in crate::sema) fn qualify_nested_template_target(
    ty: &mut Type,
    owner: &str,
    nested: &HashSet<String>,
) -> bool {
    let mut rewritten = false;
    match ty {
        Type::TemplateInstance { name, args } => {
            if !name.contains("::") && nested.contains(name) {
                *name = format!("{owner}::{name}");
                rewritten = true;
            }
            for arg in args {
                rewritten |= qualify_nested_template_target(arg, owner, nested);
            }
        }
        Type::Const(inner)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Array(inner, _)
        | Type::PackExpansion(inner) => {
            rewritten |= qualify_nested_template_target(inner, owner, nested);
        }
        _ => {}
    }
    rewritten
}

impl Sema {
    pub(in crate::sema) fn register_nested_alias_templates(
        &mut self,
        owner: &str,
        nested: &[Decl],
    ) {
        let names = nested_template_names(nested);
        for decl in nested {
            if let Decl::Template(TemplateDecl {
                params,
                kind: TemplateKind::Alias(name, ty),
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

    pub(in crate::sema) fn register_instantiated_alias_templates(
        &mut self,
        class: &TemplateClass,
        instance: &str,
        mapping: &HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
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
            crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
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
                if self.class_templates.contains_key(name) {
                    return None;
                }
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

    /// Finds an alias template declared by a base class and registers it under
    /// `owner::member` with the base's template arguments substituted. C++17
    /// member lookup finds base declarations, so `D<int>::A<U>` is valid when
    /// `D` derives from `B<int>` and `B` declares `A`.
    fn inherit_alias_template(
        &mut self,
        owner: &str,
        member: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<String>, CompileError> {
        let known: Vec<String> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect();
        let mut visited = HashSet::default();
        let mut queue: VecDeque<String> =
            crate::sema::templates::classes::nested_lookup::class_bases(self, owner)
                .into_iter()
                .collect();
        let mut found: Option<(String, String, Vec<TemplateParam>, Type)> = None;
        while let Some(base) = queue.pop_front() {
            if !visited.insert(base.clone()) {
                continue;
            }
            let key = format!("{base}::{member}");
            if let Some((params, target)) = self.lookup_alias_template(&key) {
                self.check_nested_type_access(&key, line, col)?;
                if found.is_some() {
                    return Err(CompileError::new(
                        format!("reference to '{member}' is ambiguous"),
                        line,
                        col,
                    ));
                }
                found = Some((base, key, params, target));
                // A declaration in this base hides the same name in its bases.
                continue;
            }
            queue.extend(crate::sema::templates::classes::nested_lookup::class_bases(
                self, &base,
            ));
        }
        let Some((base, key, params, target)) = found else {
            return Ok(None);
        };
        let target = self.substitute_base_arguments(&base, &target, &known)?;
        let inherited = format!("{owner}::{member}");
        self.alias_templates
            .insert(inherited.clone(), (params, target));
        if let Some(visibility) = self.alias_visibility.get(&key).cloned() {
            self.alias_visibility.insert(inherited.clone(), visibility);
        }
        Ok(Some(inherited))
    }

    /// Replaces the base template's parameters in an inherited alias target.
    fn substitute_base_arguments(
        &self,
        base: &str,
        target: &Type,
        known: &[String],
    ) -> Result<Type, CompileError> {
        let Some((template, args_text)) = split_template_call_name(base) else {
            return Ok(target.clone());
        };
        let plain = QualifiedName::new(template).plain().to_string();
        let Some(params) = self
            .class_templates
            .get(template)
            .or_else(|| self.class_templates.get(&plain))
            .map(|(_, params)| params.clone())
        else {
            return Ok(target.clone());
        };
        let args = parse_types_list(args_text, known)?;
        let mapping = build_template_arg_map(&params, &args);
        substitute_type(target, &mapping, None)
    }

    pub fn expand_alias_template(
        &mut self,
        name: &str,
        args: &[Type],
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        self.expand_alias_template_with_mode(
            name,
            args,
            crate::sema::templates::resolve_types::ResolveMode::Complete,
            line,
            col,
        )
    }

    pub(in crate::sema) fn expand_alias_template_with_mode(
        &mut self,
        name: &str,
        args: &[Type],
        mode: crate::sema::templates::resolve_types::ResolveMode,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        if self.instantiation_depth >= 500 {
            return Err(CompileError::new(
                "template instantiation depth exceeded (limit: 500)",
                line,
                col,
            ));
        }
        self.instantiation_depth += 1;
        let result = self.expand_alias_template_inner(name, args, mode, line, col);
        self.instantiation_depth -= 1;
        result
    }

    fn expand_alias_template_inner(
        &mut self,
        name: &str,
        args: &[Type],
        mode: crate::sema::templates::resolve_types::ResolveMode,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        self.check_nested_type_access(name, line, col)?;
        let source_name = name;
        // The owner may be a typedef of the class that declares the member
        // template (`NT::pointer`), so expand it before looking the member up.
        let expanded_owner = self.expand_alias_owner(name);
        let name = expanded_owner.as_deref().unwrap_or(name);
        // `C<int>::alias` may name `C<int, Default>::alias`. Instantiate the
        // owner and retry with its canonical name before falling back to the
        // uninstantiated member alias, whose target still has unbound owners.
        let mut canonical_name = None;
        if !self.alias_templates.contains_key(name)
            && let Some((owner, member)) = name.rsplit_once("::")
            && owner.ends_with('>')
            && let Some((base, args_str)) =
                crate::sema::templates::deduction::arguments::split_template_call_name(owner)
        {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            if let Ok(mut ty_args) =
                crate::sema::templates::deduction::arguments::parse_types_list(args_str, &known)
                && self
                    .resolve_template_arg_types_with_mode(
                        base,
                        &mut ty_args,
                        true,
                        crate::sema::templates::resolve_types::ResolveMode::FormClass,
                        (line, col),
                    )
                    .is_ok()
                && let Ok(canonical) = self.instantiate_class_template(base, &ty_args, line, col)
            {
                canonical_name = Some(format!("{canonical}::{member}"));
            }
        }
        let mut lookup = canonical_name.unwrap_or_else(|| name.to_string());
        if self.lookup_alias_template(&lookup).is_none()
            && let Some((owner, member)) = lookup.rsplit_once("::")
            && let Some(inherited) = self.inherit_alias_template(owner, member, line, col)?
        {
            lookup = inherited;
        }
        let Some((params, target_ty)) = self.lookup_alias_template(&lookup) else {
            return Ok(None);
        };
        let mut resolved_args = args.to_vec();
        self.resolve_nontype_template_args(&params, &mut resolved_args, (line, col))?;
        let effective_args =
            self.resolve_template_defaults(name, &params, &resolved_args, (line, col))?;
        let mapping = crate::sema::templates::deduction::arguments::build_template_arg_map(
            &params,
            &effective_args,
        );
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
        let visibility = self.alias_visibility.get(source_name).cloned().or_else(|| {
            let plain = QualifiedName::new(source_name).plain();
            self.alias_visibility.get(plain).cloned()
        });
        let previous = std::mem::replace(&mut self.active_alias_visibility, visibility);
        let result = self.resolve_type_with_mode(&mut expanded, mode, line, col);
        self.active_alias_visibility = previous;
        result?;
        Ok(Some(expanded))
    }
}
