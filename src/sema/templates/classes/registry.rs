//! Template specialization storage, lookup, and registration.

use crate::ast::template::TemplateClass;
use crate::collections::HashSet;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::*;

pub struct InstantiationTarget<'a> {
    pub name: &'a str,
    pub inst_name: &'a str,
    pub template_params: &'a [TemplateParam],
    pub effective_args: &'a [Type],
    pub pos: (usize, usize),
}

impl Sema {
    pub fn register_class_template(
        &mut self,
        decl: TemplateClass,
        mut params: Vec<TemplateParam>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let known_packs: HashSet<String> = params
            .iter()
            .filter(|p| p.is_pack)
            .map(|p| p.name.clone())
            .collect();
        if !known_packs.is_empty() {
            Self::validate_template_member_packs(&decl, &known_packs, pos)?;
        }
        if let Some((_, previous)) = self.class_templates.get(&decl.name)
            && previous
                .iter()
                .zip(&params)
                .any(|(old, new)| old.default_type.is_some() && new.default_type.is_some())
        {
            return Err(CompileError::new(
                "redefinition of default template argument",
                pos.0,
                pos.1,
            ));
        }
        if let Some((_, previous)) = self.class_templates.get(&decl.name) {
            crate::sema::templates::functions::redeclaration::merge_class_template_param_defaults(
                previous,
                &mut params,
            );
        }
        crate::sema::templates::functions::registry::insert_template_aliases(
            &mut self.class_templates,
            decl.name.clone(),
            (decl, params),
        );
        Ok(())
    }

    fn validate_template_member_packs(
        decl: &TemplateClass,
        known_packs: &HashSet<String>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        for (_, f_ty, _) in &decl.fields {
            if let Some(pack) =
                crate::sema::templates::packs::expand::find_unexpanded_packs_in_type(
                    f_ty,
                    known_packs,
                )
                .first()
            {
                return Err(CompileError::new(
                    format!("data member type contains unexpanded parameter pack '{pack}'"),
                    pos.0,
                    pos.1,
                ));
            }
        }
        for m in &decl.methods {
            for p in &m.params {
                if !p.is_pack
                    && let Some(pack) =
                        crate::sema::templates::packs::expand::find_unexpanded_packs_in_type(
                            &p.ty,
                            known_packs,
                        )
                        .first()
                {
                    return Err(CompileError::new(
                        format!("declaration type contains unexpanded parameter pack '{pack}'"),
                        pos.0,
                        pos.1,
                    ));
                }
            }
        }
        Ok(())
    }

    fn normalize_class_specialization_name(&self, decl: &mut TemplateClass) -> String {
        if let Some((head, _)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(&decl.name)
            && let Some((_, params)) = self.class_templates.get(QualifiedName::new(head).plain())
            && let Some(args) = &mut decl.pattern_args
        {
            crate::sema::templates::deduction::defaults::normalize_integral_arguments(params, args);
            let args = args
                .iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ");
            decl.name = format!("{head}<{args}>");
        }
        QualifiedName::new(&decl.name).plain().to_string()
    }

    pub fn register_class_specialization(
        &mut self,
        mut decl: TemplateClass,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let plain = self.normalize_class_specialization_name(&mut decl);
        if self.class_specializations.contains_key(&plain)
            || self.class_specializations.contains_key(&decl.name)
        {
            return Err(CompileError::new(
                format!(
                    "redefinition of explicit template specialization '{}'",
                    plain
                ),
                pos.0,
                pos.1,
            ));
        }
        if self.instantiated_classes.contains(&plain)
            || self.instantiated_classes.contains(&decl.name)
        {
            return Err(CompileError::new(
                format!("explicit specialization of '{plain}' after instantiation"),
                pos.0,
                pos.1,
            ));
        }
        self.class_specializations
            .insert(decl.name.clone(), decl.clone());
        self.class_specializations.insert(plain, decl);
        Ok(())
    }

    pub(in crate::sema) fn analyze_template_declaration(
        &mut self,
        decl: &TemplateDecl,
    ) -> Result<(), CompileError> {
        match &decl.kind {
            TemplateKind::VariableInstantiation(name, ty, args) => {
                self.analyze_explicit_variable_instantiation(decl, name, ty.clone(), args)
            }
            TemplateKind::Class(c) if decl.params.is_empty() && c.name.contains('<') => {
                self.check_explicit_class_specialization_order(c, (decl.line, decl.col))?;
                self.register_specialization_aliases(c, (decl.line, decl.col));
                Ok(())
            }
            _ => self.resolve_explicit_variable_specialization(decl),
        }
    }

    pub(in crate::sema) fn check_explicit_class_specialization_order(
        &self,
        decl: &TemplateClass,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let mut normalized = decl.clone();
        let plain = self.normalize_class_specialization_name(&mut normalized);
        if self.decl_instantiated_classes.contains(&plain)
            || self.decl_instantiated_classes.contains(&normalized.name)
        {
            return Err(CompileError::new(
                format!("explicit specialization of '{plain}' after instantiation"),
                pos.0,
                pos.1,
            ));
        }
        Ok(())
    }

    /// Registers the folded spelling of an explicit specialization. Globals
    /// are visible here, unlike during declaration registration, so a
    /// non-type argument written as a constant name folds to its value.
    fn register_specialization_aliases(&mut self, decl: &TemplateClass, pos: (usize, usize)) {
        let Some((head, _)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(&decl.name)
        else {
            return;
        };
        let Some(params) = self
            .class_templates
            .get(head)
            .map(|(_, params)| params.clone())
        else {
            return;
        };
        let mut args = decl.pattern_args.clone().unwrap_or_default();
        if args.is_empty()
            || self
                .resolve_nontype_template_args(&params, &mut args, pos)
                .is_err()
        {
            return;
        }
        let folded = format!(
            "{}<{}>",
            head,
            args.iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ")
        );
        if folded != decl.name {
            self.class_specializations.insert(folded, decl.clone());
        }
    }

    pub fn lookup_class_specialization(&self, name: &str) -> Option<TemplateClass> {
        let name = self.identity_spelling(name).unwrap_or(name);
        self.class_specializations.get(name).cloned().or_else(|| {
            let plain = QualifiedName::new(name).plain();
            self.class_specializations.get(plain).cloned()
        })
    }

    pub fn resolve_instantiation_target(
        &mut self,
        target: InstantiationTarget<'_>,
        template_class: TemplateClass,
    ) -> Result<(TemplateClass, HashMap<String, TemplateArg>), CompileError> {
        if let Some(spec) = self.lookup_class_specialization(target.inst_name) {
            self.instantiated_class_definitions
                .insert(target.inst_name.to_string(), spec.clone());
            let m = self.prepare_instantiation_mapping(
                &spec,
                target.template_params,
                target.effective_args,
                target.inst_name,
                target.pos,
            )?;
            Ok((spec, m))
        } else if let Some((spec, mut m)) =
            self.select_partial_specialization(target.name, target.effective_args, target.pos)?
        {
            self.instantiated_class_definitions
                .insert(target.inst_name.to_string(), spec.clone());
            self.register_instantiation_nested_and_aliases(
                &spec,
                target.inst_name,
                &mut m,
                target.pos,
            )?;
            Ok((spec, m))
        } else {
            let m = self.prepare_instantiation_mapping(
                &template_class,
                target.template_params,
                target.effective_args,
                target.inst_name,
                target.pos,
            )?;
            Ok((template_class, m))
        }
    }

    /// Completes any record type required by value (including through cv,
    /// array, or alignment wrappers) so layout never reads an absent size.
    pub(in crate::sema) fn complete_object_type(
        &mut self,
        ty: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        match ty {
            Type::Const(inner)
            | Type::Array(inner, _)
            | Type::Aligned(inner, _)
            | Type::DependentAlignas(inner, _) => self.complete_object_type(inner, line, col),
            Type::Struct(sname) => {
                if !self.struct_sizes.contains_key(sname.as_str())
                    && let Some(inst) = self.ensure_class_instantiated(sname, line, col)?
                {
                    *sname = inst;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub(in crate::sema) fn complete_struct_bases(
        &mut self,
        name: &str,
        base_classes: &mut [String],
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for base in base_classes.iter_mut() {
            let canonical = self.canonical_class_name(base, Some(name));
            if let Some(instantiated) = self.ensure_class_instantiated(&canonical, line, col)? {
                *base = instantiated;
            } else if self.struct_layouts.contains_key(&canonical) {
                *base = canonical;
            }
        }
        Ok(())
    }

    pub(in crate::sema) fn ensure_class_instantiated(
        &mut self,
        sname: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<String>, CompileError> {
        if self.struct_layouts.contains_key(sname) {
            return Ok(None);
        }
        let plain = QualifiedName::new(sname).plain();
        // A spelling variant of a formed specialization resolves to the
        // spelling its definition was registered under. Its members must stay
        // reachable through the written spelling, exactly as after a fresh
        // instantiation below.
        if let Some(canonical) = self.identity_spelling(sname).map(str::to_string)
            && canonical != sname
            && self.struct_layouts.contains_key(&canonical)
        {
            self.alias_static_fields(&canonical, sname);
            self.alias_static_fields(&canonical, plain);
            return Ok(Some(canonical));
        }
        if let Some(Type::TemplateInstance { name, args }) = self
            .type_aliases
            .get(sname)
            .or_else(|| self.type_aliases.get(plain))
            .cloned()
        {
            let mut args = args;
            self.resolve_template_arg_types(&name, &mut args, true, (line, col))?;
            let inst = self.instantiate_class_template(&name, &args, line, col)?;
            self.alias_static_fields(&inst, sname);
            self.alias_static_fields(&inst, plain);
            return Ok(Some(inst));
        }
        if let Some((base, args_str)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(sname)
            && let Ok(mut args) = self.parse_class_template_args(args_str)
        {
            self.resolve_template_arg_types(base, &mut args, true, (line, col))?;
            let inst = self.instantiate_class_template(base, &args, line, col)?;
            // The canonical name can differ from the written one when
            // default or folded non-type arguments are involved.
            self.alias_static_fields(&inst, sname);
            self.alias_static_fields(&inst, plain);
            return Ok(Some(inst));
        }
        if sname.contains('<') && sname.contains("::") {
            let mut ty = Type::Struct(sname.to_string());
            self.resolve_and_instantiate_type(&mut ty, line, col)?;
            if let Type::Struct(resolved) = ty
                && resolved != sname
            {
                let effective = self
                    .ensure_class_instantiated(&resolved, line, col)?
                    .unwrap_or(resolved);
                self.alias_static_fields(&effective, sname);
                return Ok(Some(effective));
            }
        }
        Ok(None)
    }

    pub fn alias_static_fields(&mut self, source: &str, target: &str) {
        let prefix = format!("{source}::");
        let matching: Vec<(String, VarSymbol)> = self
            .global_vars
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k[prefix.len()..].to_string(), v.clone()))
            .collect();
        for (fld, var) in matching {
            let qual = format!("{target}::{fld}");
            // A member declared on the target shadows the inherited one.
            self.global_vars.entry(qual).or_insert(VarSymbol {
                name: var.name.clone(),
                ty: var.ty.clone(),
                is_global: true,
                is_param: false,
                stack_offset: 0,
            });
        }
        // Inherited constants must be visible through the alias too, so a
        // derived trait's `value` can be used as a non-type argument. A member
        // declared on the target takes precedence over the inherited value.
        let constants: Vec<(String, i128)> = self
            .static_const_values
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k[prefix.len()..].to_string(), *v))
            .collect();
        for (fld, value) in constants {
            self.static_const_values
                .entry(format!("{target}::{fld}"))
                .or_insert(value);
        }
    }
}
