//! Type resolution and on-demand template instantiation.

use super::classes::nested_lookup::{template_declares_nested_member, type_is_dependent};
use crate::diagnostics::{ErrorKind, SubstitutionFailure, TemplateFailure};
use crate::name::QualifiedName;
use crate::sema::templates::deduction::arguments::{parse_types_list, split_template_call_name};
use crate::sema::templates::substitution::alignment::collapse_reference;
use crate::sema::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) enum ResolveMode {
    Complete,
    FormClass,
}

impl Sema {
    /// Resolves a member alias target through any chain of dependent nested
    /// types, so a registered alias holds the final type instead of an opaque
    /// `Template<...>::type` spelling.
    pub(in crate::sema) fn resolve_member_alias_chain_with_mode(
        &mut self,
        ty: &mut Type,
        mode: ResolveMode,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        // Cycles are detected by revisiting a name; the separate limit only
        // guards aliases that generate ever-growing nested type names.
        const MAX_ALIAS_CHAIN: usize = 500;
        let mut visited = HashSet::default();
        self.resolve_type_with_mode(ty, mode, line, col)?;
        while let Type::Struct(name) = &*ty {
            let name = name.clone();
            if !name.contains(">::") || !visited.insert(name) {
                break;
            }
            if visited.len() > MAX_ALIAS_CHAIN {
                return Err(CompileError::internal(
                    "dependent alias chain exceeded the resolution limit",
                    line,
                    col,
                ));
            }
            self.resolve_type_with_mode(ty, mode, line, col)?;
        }
        Ok(())
    }

    pub fn resolve_and_instantiate_type(
        &mut self,
        ty: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        self.resolve_type_with_mode(ty, ResolveMode::Complete, line, col)
    }

    pub(in crate::sema) fn resolve_type_with_mode(
        &mut self,
        ty: &mut Type,
        mode: ResolveMode,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        match ty {
            Type::TemplateInstance { name, args } => {
                let resolved = self.resolve_template_instance(name, args, mode, line, col)?;
                *ty = resolved;
            }
            Type::Decltype {
                expr,
                parenthesized,
                alias,
            } => {
                let resolved =
                    self.resolve_decltype_type(expr, *parenthesized, alias.as_deref(), line, col)?;
                *ty = resolved;
                self.resolve_type_with_mode(ty, mode, line, col)?;
            }
            Type::DependentNested(name) => {
                if let Some(resolved) = self.resolve_dependent_nested_type(name, line, col)? {
                    *ty = resolved;
                    self.resolve_type_with_mode(ty, mode, line, col)?;
                }
            }
            Type::Struct(sname) => {
                if mode == ResolveMode::FormClass
                    && !sname.contains(">::")
                    && self.specialization_keys.contains_key(sname.as_str())
                {
                    return Ok(());
                }
                let sname_clone = sname.clone();
                self.resolve_struct_type_alias(ty, &sname_clone, line, col)?;
                if let Type::Struct(resolved_name) = ty {
                    self.check_nested_type_access(&sname_clone, line, col)?;
                    if resolved_name != &sname_clone {
                        self.check_nested_type_access(resolved_name, line, col)?;
                    }
                } else {
                    self.resolve_type_with_mode(ty, mode, line, col)?;
                }
            }
            Type::Pointer(inner) => {
                self.resolve_type_with_mode(inner, ResolveMode::FormClass, line, col)?;
            }
            Type::Const(inner) => {
                self.resolve_type_with_mode(inner, mode, line, col)?;
            }
            Type::Reference(inner) => {
                self.resolve_type_with_mode(inner, ResolveMode::FormClass, line, col)?;
                let collapsed = collapse_reference(false, (**inner).clone());
                *ty = collapsed;
            }
            Type::RvalueReference(inner) => {
                self.resolve_type_with_mode(inner, ResolveMode::FormClass, line, col)?;
                let collapsed = collapse_reference(true, (**inner).clone());
                *ty = collapsed;
            }
            Type::Array(..) => self.resolve_array_type(ty, line, col)?,
            Type::DependentArray(..) => self.resolve_dependent_array_type(ty, line, col)?,
            Type::MemberPointer {
                class_name,
                member_type,
            } => {
                *class_name = self.resolve_alias_in_qualified_name(class_name);
                self.resolve_and_instantiate_type(member_type, line, col)?;
            }
            Type::Function {
                return_type,
                param_types,
                ..
            } => {
                self.resolve_and_instantiate_type(return_type, line, col)?;
                for p in param_types.iter_mut() {
                    self.resolve_and_instantiate_type(p, line, col)?;
                }
            }
            Type::BoundMemberFunction { member_type, .. } => {
                self.resolve_and_instantiate_type(member_type, line, col)?;
            }
            Type::Aligned(inner, _) | Type::DependentAlignas(inner, _) => {
                self.resolve_and_instantiate_type(inner, line, col)?;
            }
            Type::AlignedToType(inner, align_ty) => {
                self.resolve_and_instantiate_type(inner, line, col)?;
                self.resolve_and_instantiate_type(align_ty, line, col)?;
                if !super::classes::nested_lookup::type_is_dependent(align_ty) {
                    self.complete_object_type(align_ty, line, col)?;
                    let align = align_ty.align_of(&self.struct_aligns).max(1);
                    *ty = Type::Aligned(inner.clone(), align);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_array_type(
        &mut self,
        ty: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let Type::Array(inner, size) = ty else {
            return Ok(());
        };
        if *size == usize::MAX {
            return Err(CompileError::new(
                "Array dimension must be non-negative integer constant",
                line,
                col,
            ));
        }
        self.resolve_and_instantiate_type(inner, line, col)
    }

    fn resolve_dependent_array_type(
        &mut self,
        ty: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let Type::DependentArray(inner, bound) = ty else {
            return Ok(());
        };
        let elem = (**inner).clone();
        let bound = bound.clone();
        let size =
            crate::sema::templates::substitution::array_bounds::evaluate_dependent_array_size(
                &bound,
                &crate::collections::HashMap::default(),
                None,
                Some(self),
            )
            .map_err(|mut error| {
                if error.line == 0 {
                    error.line = line;
                    error.col = col;
                }
                error
            })?;
        *ty = Type::Array(Box::new(elem), size);
        self.resolve_and_instantiate_type(ty, line, col)
    }

    /// Resolves a `Template<...>` use: folds variable-template constants,
    /// expands alias templates, and forms or completes class templates.
    fn resolve_template_instance(
        &mut self,
        name: &str,
        args: &mut [Type],
        mode: ResolveMode,
        line: usize,
        col: usize,
    ) -> Result<Type, CompileError> {
        let plain = QualifiedName::new(name).plain();
        if self.variable_templates.contains_key(name) || self.variable_templates.contains_key(plain)
        {
            let rendered = format!(
                "{}<{}>",
                name,
                args.iter()
                    .map(|a| a.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if self
                .instantiate_variable_template(&rendered, line, col)?
                .is_some()
                && let Some(value) = self.static_const_values.get(&rendered).copied()
            {
                return Ok(Type::NonType(value));
            }
        }
        self.resolve_template_arg_types_with_mode(
            name,
            args,
            false,
            ResolveMode::FormClass,
            (line, col),
        )?;
        if let Some(expanded) = self.expand_alias_template_with_mode(name, args, mode, line, col)? {
            return Ok(expanded);
        }
        if mode == ResolveMode::FormClass {
            let formed = self.form_class_specialization(name, args, (line, col))?;
            return Ok(Type::Struct(formed.spelling().to_owned()));
        }
        let inst_name = self.instantiate_class_template(name, args, line, col)?;
        Ok(Type::Struct(inst_name))
    }

    fn template_params_for_name(&self, name: &str) -> Option<Vec<TemplateParam>> {
        let plain = QualifiedName::new(name).plain();
        self.lookup_alias_template(name)
            .map(|(params, _)| params)
            .or_else(|| {
                self.class_templates
                    .get(name)
                    .or_else(|| self.class_templates.get(plain))
                    .map(|(_, params)| params.clone())
            })
            .or_else(|| {
                self.variable_templates
                    .get(name)
                    .or_else(|| self.variable_templates.get(plain))
                    .map(|(params, _, _)| params.clone())
            })
    }

    pub(in crate::sema) fn resolve_args_for_params(
        &mut self,
        params: &[TemplateParam],
        args: &mut [Type],
        resolve_nontypes: bool,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        self.resolve_args_for_params_with_mode(
            params,
            args,
            resolve_nontypes,
            ResolveMode::Complete,
            pos,
        )
    }

    pub(in crate::sema) fn resolve_args_for_params_with_mode(
        &mut self,
        params: &[TemplateParam],
        args: &mut [Type],
        resolve_nontypes: bool,
        mode: ResolveMode,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        for (i, arg) in args.iter_mut().enumerate() {
            let param = params
                .get(i)
                .or_else(|| params.last().filter(|p| p.is_pack));
            if param.is_some_and(|p| p.template_params.is_some()) {
                continue;
            }
            if let Some(p) = param
                && let Some(param_ty) = &p.param_type
            {
                if resolve_nontypes && !param_ty.is_reference() {
                    self.resolve_bound_nontype_arg(arg, pos)?;
                }
                continue;
            }
            self.resolve_type_with_mode(arg, mode, pos.0, pos.1)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::sema) fn resolve_template_arg_types(
        &mut self,
        name: &str,
        args: &mut [Type],
        resolve_nontypes: bool,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        self.resolve_template_arg_types_with_mode(
            name,
            args,
            resolve_nontypes,
            ResolveMode::Complete,
            pos,
        )
    }

    pub(in crate::sema) fn resolve_template_arg_types_with_mode(
        &mut self,
        name: &str,
        args: &mut [Type],
        resolve_nontypes: bool,
        mode: ResolveMode,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        if let Some(params) = self.template_params_for_name(name) {
            return self.resolve_args_for_params_with_mode(
                &params,
                args,
                resolve_nontypes,
                mode,
                (line, col),
            );
        }
        for arg in args.iter_mut() {
            if resolve_nontypes {
                self.try_resolve_nontype_arg(arg, line, col)?;
            }
            self.resolve_type_with_mode(arg, mode, line, col)?;
        }
        Ok(())
    }

    /// Resolves a dependent qualified name used as a type. A static const
    /// member is a constant rather than a nested type.
    fn resolve_dependent_nested_type(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        if let Some(value) = self.resolve_static_const_nontype(name, line, col)? {
            return Ok(Some(value));
        }
        let Some((_, Some(resolved))) = self.resolve_nested_type_name(name, line, col)? else {
            let (base, member) = name.rsplit_once("::").unwrap_or(("", name));
            return Err(CompileError::new(
                format!("no type named '{}' in '{}'", member, base),
                line,
                col,
            )
            .with_kind(ErrorKind::Substitution));
        };
        Ok(Some(resolved))
    }

    /// Resolves a signature type: a missing nested type discards the template
    /// candidate, while an error from instantiating another template stays hard.
    pub(in crate::sema) fn resolve_signature_type(
        &mut self,
        ty: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), TemplateFailure> {
        self.resolve_and_instantiate_type(ty, line, col)
            .map_err(|error| {
                if error.kind == ErrorKind::Substitution {
                    TemplateFailure::Substitution(SubstitutionFailure::new(
                        error.message,
                        error.line,
                        error.col,
                    ))
                } else {
                    TemplateFailure::Hard(error)
                }
            })
    }

    pub(in crate::sema) fn resolve_qualified_member_template(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<(String, Option<Type>)>, CompileError> {
        let Some((base, args_str)) = split_template_call_name(name) else {
            return Ok(None);
        };
        let Some((owner, member)) = base.rsplit_once("::") else {
            return Ok(None);
        };
        let known: Vec<String> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect();
        let Ok(mut args) = parse_types_list(args_str, &known) else {
            return Ok(None);
        };
        if args.iter().any(type_is_dependent) {
            return Ok(None);
        }
        let inst_owner = if owner.contains('<') {
            let mut owner_ty = Type::Struct(owner.to_string());
            self.resolve_and_instantiate_type(&mut owner_ty, line, col)?;
            if type_is_dependent(&owner_ty) {
                return Ok(None);
            }
            owner_ty.to_c_type()
        } else if let Some(aliased) = self.lookup_type_alias(owner) {
            let mut owner_ty = aliased;
            self.resolve_and_instantiate_type(&mut owner_ty, line, col)?;
            owner_ty.to_c_type()
        } else if self.struct_layouts.contains_key(owner) {
            owner.to_string()
        } else {
            return Ok(None);
        };
        let plain_owner = QualifiedName::new(&inst_owner).plain().to_string();
        let candidates = [
            format!("{inst_owner}::{member}"),
            format!("{plain_owner}::{member}"),
        ];
        if let Some(key) = candidates
            .iter()
            .find(|k| self.alias_templates.contains_key(*k))
        {
            let key = key.clone();
            self.resolve_template_arg_types_with_mode(
                &key,
                &mut args,
                true,
                ResolveMode::FormClass,
                (line, col),
            )?;
            let expanded = self.expand_alias_template(&key, &args, line, col)?;
            return Ok(Some((inst_owner, expanded)));
        }
        if let Some(key) = candidates
            .iter()
            .find(|k| self.class_templates.contains_key(*k))
        {
            let key = key.clone();
            self.resolve_template_arg_types_with_mode(
                &key,
                &mut args,
                true,
                ResolveMode::FormClass,
                (line, col),
            )?;
            let inst_member = self.instantiate_class_template(&key, &args, line, col)?;
            return Ok(Some((inst_owner, Some(Type::Struct(inst_member)))));
        }
        Ok(Some((inst_owner, None)))
    }

    fn resolve_struct_type_alias(
        &mut self,
        ty: &mut Type,
        sname: &str,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        // A fresh parser has no declaration context, so an enum written in a
        // template argument can arrive spelled as a struct. Enums are complete
        // types, unlike a struct with no layout.
        if !self.struct_layouts.contains_key(sname)
            && let Some(enum_name) = self.enum_types.get(sname).cloned()
        {
            *ty = self.enum_type(&enum_name);
            return Ok(());
        }
        let q = QualifiedName::new(sname);
        if q.has_root_qualifier() && !q.strip_root().contains("::") {
            // A root-qualified global type name (`::Box`) has no nested member
            // to resolve; keep the leading `::` so later injected-class and
            // deduction checks distinguish it from `ns::Box` and `std::Box`.
            return Ok(());
        }
        let plain = q.plain();
        if plain != sname
            && !plain.contains("::")
            && !self.struct_layouts.contains_key(sname)
            && self.struct_layouts.contains_key(plain)
            && !self.struct_order.iter().any(|s| s == plain)
        {
            *ty = Type::Struct(plain.to_string());
            return Ok(());
        }
        let owner = match self.resolve_nested_type_name(sname, line, col)? {
            Some((_, Some(alias))) => {
                *ty = alias;
                return Ok(());
            }
            Some((owner, None)) => owner,
            None => String::new(),
        };
        // A member of a concrete class-template specialization must exist:
        // `enable_if<false, T>::type` has no `type` member and is a hard error
        self.validate_unresolved_struct_alias(sname, &owner, line, col)
    }

    fn validate_unresolved_struct_alias(
        &self,
        sname: &str,
        owner: &str,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let Some(gt_pos) = sname.rfind('>') else {
            let Some((class_part, member)) = sname.rsplit_once("::") else {
                return Ok(());
            };
            let plain = QualifiedName::new(class_part).plain();
            if self.struct_layouts.contains_key(class_part)
                || self.class_templates.contains_key(plain)
                || self.class_specializations.contains_key(plain)
            {
                return Err(missing_member_error(member, class_part, line, col));
            }
            return Ok(());
        };
        if !sname[gt_pos..].starts_with(">::") {
            if !owner.is_empty() {
                let member = split_template_call_name(sname)
                    .and_then(|(b, _)| b.rsplit_once("::").map(|(_, m)| m))
                    .unwrap_or(sname);
                return Err(missing_member_error(member, owner, line, col));
            }
            return Ok(());
        }
        let inst_part = &sname[..gt_pos + 1];
        let Some((_base, args_str)) = split_template_call_name(inst_part) else {
            return Ok(());
        };
        let known: Vec<String> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect();
        let Ok(args) = parse_types_list(args_str, &known) else {
            return Ok(());
        };
        if args.iter().any(type_is_dependent) {
            return Ok(());
        }
        let check_name = if owner.is_empty() { inst_part } else { owner };
        if template_declares_nested_member(self, check_name, &sname[gt_pos + 3..]) {
            return Ok(());
        }
        Err(missing_member_error(
            &sname[gt_pos + 3..],
            check_name,
            line,
            col,
        ))
    }
}

fn missing_member_error(member: &str, owner: &str, line: usize, col: usize) -> CompileError {
    CompileError::new(
        format!("no type named '{}' in '{}'", member, owner),
        line,
        col,
    )
    .with_kind(ErrorKind::Substitution)
}
