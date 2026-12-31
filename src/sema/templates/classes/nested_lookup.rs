//! Nested-type lookup helpers for class-template specializations.

use crate::ast::template::TemplateClass;
use crate::ast::types::Type;
use crate::collections::HashSet;
use crate::diagnostics::ErrorKind;
use crate::name::QualifiedName;
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::*;

/// The definition selected when this specialization was instantiated. Reading
/// the cache keeps nested-member validation on exactly the same selection path
/// as normal instantiation, including confirmation and ambiguity handling.
pub(in crate::sema) fn selected_class_definition(sema: &Sema, base: &str) -> Option<TemplateClass> {
    let base = sema.identity_spelling(base).unwrap_or(base);
    sema.instantiated_class_definitions.get(base).cloned()
}

pub(in crate::sema) fn declares_member_alias(class: &TemplateClass, member: &str) -> bool {
    class.member_aliases.iter().any(|name| name == member)
}

pub(in crate::sema) fn class_bases(sema: &Sema, class_name: &str) -> Vec<String> {
    let class_name = sema.identity_spelling(class_name).unwrap_or(class_name);
    let bases = if let Some(layout) = sema.struct_layouts.get(class_name) {
        &layout.base_classes
    } else if let Some(class) = sema.instantiated_class_definitions.get(class_name) {
        &class.base_classes
    } else if let Some((class, _)) = sema
        .class_templates
        .get(QualifiedName::new(class_name).plain())
    {
        &class.base_classes
    } else {
        return Vec::new();
    };
    bases
        .iter()
        .map(|base| sema.canonical_class_name(base, Some(class_name)))
        .collect()
}

pub(in crate::sema) fn nested_type_declarers(
    sema: &Sema,
    owner: &str,
    member: &str,
) -> Vec<String> {
    let mut visited = HashSet::default();
    let mut queue = vec![owner.to_string()];
    let mut found = Vec::new();
    while let Some(class_name) = queue.pop() {
        if !visited.insert(class_name.clone()) {
            continue;
        }
        let qualified = format!("{}::{}", class_name, member);
        if sema.lookup_type_alias(&qualified).is_some()
            || sema.struct_layouts.contains_key(&qualified)
            || sema.enum_types.contains_key(&qualified)
        {
            found.push(class_name);
            continue;
        }
        // A non-type member declared directly in this class hides any nested
        // type of the same name in a base, so stop the search here.
        if class_declares_nontype_member(sema, &class_name, member) {
            continue;
        }
        queue.extend(class_bases(sema, &class_name));
    }
    found
}

/// True when the class itself declares a non-type member (data field, static
/// member, enumerator or method) named `member`. The layout's `fields` include
/// inherited entries laid out before the class's own, so compare offsets with
/// the end of the direct base subobjects.
fn class_declares_nontype_member(sema: &Sema, class_name: &str, member: &str) -> bool {
    let Some(layout) = sema.struct_layouts.get(class_name) else {
        return false;
    };
    let own_start = layout
        .direct_base_offsets
        .iter()
        .filter_map(|(name, offset)| {
            let base = sema.struct_layouts.get(name)?;
            // An empty base at offset zero does not advance the cursor, so its
            // size must not be counted as space before the derived fields.
            if *offset == 0 && base.fields.is_empty() && !base.has_vtable {
                Some(0)
            } else {
                Some(offset.saturating_add(base.size))
            }
        })
        .max()
        .unwrap_or(0);
    layout
        .fields
        .iter()
        .any(|field| field.name == member && field.offset >= own_start)
        || sema
            .global_vars
            .contains_key(&format!("{}::{}", class_name, member))
        || sema
            .enum_values
            .contains_key(&format!("{}::{}", class_name, member))
        || sema
            .functions
            .contains_key(&format!("{}::{}", class_name, member))
}

pub(in crate::sema) fn count_base_paths(
    sema: &Sema,
    from: &str,
    target: &str,
    visiting: &mut HashSet<String>,
) -> usize {
    if from == target {
        return 1;
    }
    if !visiting.insert(from.to_string()) {
        return 0;
    }
    let total: usize = class_bases(sema, from)
        .iter()
        .map(|base| count_base_paths(sema, base, target, visiting))
        .sum();
    visiting.remove(from);
    total
}

fn class_declares_nested_struct(class: &TemplateClass, member: &str) -> bool {
    use crate::ast::Decl;
    class.nested_structs.iter().any(|nested| {
        matches!(nested, Decl::StructDecl { name, .. }
            if name.rsplit("::").next().is_some_and(|short| short == member))
    })
}

/// Checks the plain (non-template) base classes for a nested type, either
/// under the qualified spelling or the uninstantiated spelling used by member
/// alias templates.
fn plain_base_declares_nested_member(
    sema: &Sema,
    name: &str,
    member: &str,
    selected: bool,
) -> bool {
    let qualified = format!("{}::{}", name, member);
    if sema.struct_layouts.contains_key(&qualified) || sema.lookup_type_alias(&qualified).is_some()
    {
        return true;
    }
    if selected {
        // Only the selected definition counts. Falling back to the plain
        // template spelling would accept an alias declared by the primary
        // even though this specialization does not have that member.
        return false;
    }
    // Member aliases of nested member templates are registered under the
    // uninstantiated spelling, without template argument lists.
    let plain: String = name
        .split("::")
        .map(|part| part.split('<').next().unwrap_or(part))
        .collect::<Vec<_>>()
        .join("::");
    let plain_qualified = format!("{}::{}", plain, member);
    sema.struct_layouts.contains_key(&plain_qualified)
        || sema.lookup_type_alias(&plain_qualified).is_some()
}

/// True when a class template or one of its partial specializations declares
/// a nested member with the given name. Such members are valid types even
/// without a registered type alias.
pub(in crate::sema) fn template_declares_nested_member(
    sema: &Sema,
    base: &str,
    member: &str,
) -> bool {
    let (tmpl_name, _) = split_template_call_name(base).unwrap_or((base, ""));
    let selected = selected_class_definition(sema, base);
    if selected
        .as_ref()
        .is_some_and(|class| declares_member_alias(class, member))
    {
        return true;
    }
    let primary = sema.class_templates.values().map(|(class, _)| class);
    let partials = sema
        .partial_specializations
        .values()
        .flatten()
        .map(|spec| &spec.template_class);
    let classes: Vec<_> = if let Some(class) = &selected {
        vec![class]
    } else {
        primary.chain(partials).collect()
    };

    // A member may come from the class itself or from one of its bases.
    let mut visited: Vec<String> = Vec::new();
    let mut queue = vec![selected.as_ref().map_or_else(
        || QualifiedName::new(tmpl_name).plain().to_string(),
        |c| c.name.clone(),
    )];
    while let Some(name) = queue.pop() {
        if visited.contains(&name) {
            continue;
        }
        visited.push(name.clone());
        for class in classes
            .iter()
            .filter(|c| QualifiedName::new(&c.name).plain() == name)
        {
            if class_declares_nested_struct(class, member) {
                return true;
            }
            // A base written without qualification lives in the template's
            // namespace, so search both its raw and namespace-qualified names.
            let namespace = class.name.rsplit_once("::").map(|(n, _)| n).unwrap_or("");
            for base in &class.base_classes {
                queue.push(base.clone());
                queue.push(QualifiedName::new(base).plain().to_string());
                if !namespace.is_empty() && !base.contains("::") {
                    queue.push(format!("{}::{}", namespace, base));
                }
            }
        }
    }
    // Members of plain (non-template) bases live in the layout and alias maps.
    let selected = selected.is_some();
    visited
        .iter()
        .any(|name| plain_base_declares_nested_member(sema, name, member, selected))
}

/// True when a type still mentions template parameters or other dependent
/// nodes. Used to keep dependent member accesses out of the hard-error path
/// for concrete specializations.
pub(in crate::sema) fn type_is_dependent(ty: &Type) -> bool {
    match ty {
        Type::TypeParam(_)
        | Type::DependentNested(_)
        | Type::DependentNonType(_)
        | Type::DependentArray(..)
        | Type::DependentAlignas(..)
        | Type::Decltype { .. } => true,
        Type::Const(inner)
        | Type::Pointer(inner)
        | Type::Reference(inner)
        | Type::RvalueReference(inner)
        | Type::Array(inner, _)
        | Type::PackExpansion(inner)
        | Type::Aligned(inner, _) => type_is_dependent(inner),
        Type::AlignedToType(inner, align_ty) => {
            type_is_dependent(inner) || type_is_dependent(align_ty)
        }
        Type::TemplateInstance { args, .. } => args.iter().any(type_is_dependent),
        Type::Function {
            return_type,
            param_types,
            ..
        } => type_is_dependent(return_type) || param_types.iter().any(type_is_dependent),
        Type::MemberPointer { member_type, .. } | Type::BoundMemberFunction { member_type, .. } => {
            type_is_dependent(member_type)
        }
        _ => false,
    }
}

impl Sema {
    /// Resolve a nested type through the owner and, when absent there, its
    /// base classes. The search stops at a class that declares the name, so a
    /// derived member hides an inherited one.
    /// The class a nested-name-specifier names: an exact class spelling, or
    /// the innermost suffix that is one, since a prefix only names base
    /// subobjects (`Z::X` is the X subobject of Z).
    fn canonical_nested_owner(&self, owner: &str) -> String {
        if self.struct_layouts.contains_key(owner) || self.class_templates.contains_key(owner) {
            return owner.to_string();
        }
        let mut rest = owner;
        while let Some((_, suffix)) = rest.split_once("::") {
            if self.struct_layouts.contains_key(suffix) || self.class_templates.contains_key(suffix)
            {
                return suffix.to_string();
            }
            rest = suffix;
        }
        owner.to_string()
    }

    fn finish_nested_type_lookup(
        &self,
        owner: &str,
        member: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<(String, Option<Type>)>, CompileError> {
        // `Z::X` names the X subobject of Z, whose type is X: a nested-name
        // specifier may include base classes ([expr.prim.id.qual]).
        let canonical_owner = self.canonical_nested_owner(owner);
        let owner = canonical_owner.as_str();
        if let Some(enum_name) = self.enum_types.get(&format!("{}::{}", owner, member)) {
            return Ok(Some((owner.to_string(), Some(self.enum_type(enum_name)))));
        }
        let declarers = nested_type_declarers(self, owner, member);
        if declarers.len() > 1 {
            let paths: usize = declarers
                .iter()
                .map(|decl| count_base_paths(self, owner, decl, &mut HashSet::default()))
                .sum();
            if paths > 1 {
                let error = CompileError::new(
                    format!("ambiguous nested type '{}' in '{}'", member, owner),
                    line,
                    col,
                );
                return Err(if self.in_substitution_context {
                    error.with_kind(ErrorKind::Substitution)
                } else {
                    error
                });
            }
        }
        let Some(declarer) = declarers.first() else {
            return Ok(Some((owner.to_string(), None)));
        };
        let qualified = format!("{}::{}", declarer, member);
        if let Some(enum_name) = self.enum_types.get(&qualified) {
            return Ok(Some((declarer.clone(), Some(self.enum_type(enum_name)))));
        }
        let ty = self
            .lookup_type_alias(&qualified)
            .unwrap_or_else(|| Type::Struct(qualified.clone()));
        self.check_nested_type_access(&qualified, line, col)?;
        Ok(Some((declarer.clone(), Some(ty))))
    }

    /// Expands typedefs in the owner part of a qualified name so member lookup
    /// sees the underlying class. Returns `None` when nothing expanded.
    pub(in crate::sema) fn expand_alias_owner(&self, name: &str) -> Option<String> {
        let mut name = name.to_string();
        let mut changed = false;
        for _ in 0..8 {
            let Some((owner, member)) = name.rsplit_once("::") else {
                break;
            };
            let Some(alias) = self.lookup_type_alias(owner) else {
                break;
            };
            let expanded = alias.to_c_type();
            if expanded == owner {
                break;
            }
            name = format!("{}::{}", expanded, member);
            changed = true;
        }
        changed.then_some(name)
    }

    /// Resolves a qualified name to its type. Missing nested types yield
    /// `None`; instantiation errors stay hard.
    pub(in crate::sema) fn resolve_nested_type_name(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<(String, Option<Type>)>, CompileError> {
        // The owner may itself be a typedef of an instantiated class template
        // (`TreeType::iterator`), so resolve through the alias before looking
        // up the member. Instantiating the owner first makes the alias visible.
        if let Some(mut owner) = QualifiedName::new(name).parent() {
            let _ = self.ensure_class_instantiated(&owner, line, col);
            loop {
                self.check_nested_type_access(&owner, line, col)?;
                let Some(parent) = QualifiedName::new(&owner).parent() else {
                    break;
                };
                owner = parent;
            }
        }
        let expanded = self.expand_alias_owner(name);
        let name = expanded.as_deref().unwrap_or(name);
        // A nested member of a concrete specialization can have a stale alias
        // registered from a different definition (for example the primary).
        // Validate it against the selected definition below instead.
        if !name.contains(">::")
            && let Some(alias) = self.lookup_type_alias(name)
        {
            self.check_nested_type_access(name, line, col)?;
            return Ok(Some((name.to_string(), Some(alias))));
        }
        if !name.contains('<')
            && let Some((owner, member)) = name.rsplit_once("::")
        {
            return self.finish_nested_type_lookup(owner, member, line, col);
        }
        let Some(gt_pos) = name.rfind('>') else {
            return Ok(None);
        };
        if !name[gt_pos..].starts_with(">::") {
            return self.resolve_qualified_member_template(name, line, col);
        }
        let inst_part = &name[..gt_pos + 1];
        let Some((tmpl_name, args_str)) = split_template_call_name(inst_part) else {
            return Ok(None);
        };
        let Ok(mut args) = self.parse_class_template_args(args_str) else {
            return Ok(None);
        };
        self.resolve_template_arg_types_with_mode(
            tmpl_name,
            &mut args,
            true,
            ResolveMode::FormClass,
            (line, col),
        )?;
        // An error while instantiating the base template is outside the
        // signature's immediate context, even if it names a dependent type.
        let inst = self
            .instantiate_class_template(tmpl_name, &args, line, col)
            .map_err(|error| {
                // A missing nested template is a substitution failure in the
                // immediate context; an error from instantiating an existing
                // base template stays hard.
                if error.kind == ErrorKind::Substitution && !error.message.starts_with("Template '")
                {
                    error.with_kind(ErrorKind::Semantic)
                } else {
                    error
                }
            })?;
        let member = &name[gt_pos + 3..];
        if let Some((owner, Some(ty))) = self.finish_nested_type_lookup(&inst, member, line, col)? {
            return Ok(Some((owner, Some(ty))));
        }
        Ok(Some((inst, None)))
    }

    /// Resolves a delayed `sizeof` operand type, instantiating a qualified
    /// owner on demand when its nested type comes from a base class.
    pub(in crate::sema) fn resolve_type_name_for_sizeof(
        &mut self,
        name: &str,
    ) -> Result<Option<Type>, CompileError> {
        if self.struct_layouts.contains_key(name)
            || self
                .struct_layouts
                .contains_key(QualifiedName::new(name).plain())
        {
            return Ok(Some(Type::Struct(name.to_string())));
        }
        if !name.contains(">::")
            && let Some(inst) =
                self.ensure_class_instantiated(name, self.current_line, self.current_col)?
        {
            return Ok(Some(Type::Struct(inst)));
        }
        Ok(self
            .resolve_nested_type_name(name, 0, 0)?
            .and_then(|(_, ty)| ty))
    }
}
