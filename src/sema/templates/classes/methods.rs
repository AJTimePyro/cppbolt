//! Instantiated member method setup.

use crate::ast::decl::FunctionDecl;
use crate::ast::expr::Expr;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::ErrorKind;
use crate::name::QualifiedName;
use crate::sema::declarations::program::this_param;
use crate::sema::templates::aliases::qualify_nested_template_target;
use crate::sema::templates::functions::registry::function_template_identity;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn analyze_struct_method(
        &mut self,
        class_name: &str,
        m: &mut FunctionDecl,
    ) -> Result<(), CompileError> {
        let mut func_decl = m.clone();
        if !m.is_static {
            func_decl
                .params
                .insert(0, this_param(class_name, m.is_const));
        }
        if m.line == 0 && m.col == 0 && m.name == "operator=" {
            if self.analyze_function(&mut func_decl).is_err() {
                let mangled = self.mangle_func_decl(&func_decl);
                self.deleted_functions.insert(mangled);
                m.qualifiers.is_deleted = true;
                m.body = None;
                return Ok(());
            }
        } else {
            self.analyze_function(&mut func_decl)?;
        }
        m.body = func_decl.body;
        m.ctor_initializers = func_decl.ctor_initializers;
        m.return_type = func_decl.return_type;
        self.update_registered_method_return_type(class_name, m);
        if m.qualifiers.is_constexpr && m.body.is_some() {
            self.constexpr_functions
                .entry(format!("{}::{}", class_name, m.name))
                .or_default()
                .push(m.clone());
        }
        Ok(())
    }

    pub(in crate::sema) fn add_synthesized_method(
        &mut self,
        class_name: &str,
        method: FunctionDecl,
    ) {
        for decl in self.synthesized_decls.iter_mut() {
            if let Decl::StructDecl { name, methods, .. } = decl
                && name == class_name
            {
                methods.push(method);
                return;
            }
        }
    }

    /// Registers member declarations and pending bodies for a specialization.
    /// Friend bodies are analyzed after this step but before virtual and
    /// destructor bodies run eagerly in `setup_instantiated_methods`.
    pub(in crate::sema) fn register_instantiated_member_signatures(
        &mut self,
        inst_name: &str,
        methods: &[FunctionDecl],
    ) {
        // Synthesized specializations are appended after the registry pass,
        // so constexpr methods must be registered here to fold in constants.
        for m in methods.iter().filter(|m| {
            m.template_params.is_empty() && m.qualifiers.is_constexpr && m.body.is_some()
        }) {
            let list = self
                .constexpr_functions
                .entry(format!("{}::{}", inst_name, m.name))
                .or_default();
            if !list
                .iter()
                .any(|d| d.params == m.params && d.return_type == m.return_type)
            {
                list.push(m.clone());
            }
        }
        methods
            .iter()
            .filter(|m| m.template_params.is_empty())
            .for_each(|m| self.register_struct_method(inst_name, m));
        for m in methods {
            if !m.template_params.is_empty() {
                // Some templates were registered early for static const
                // folding; do not register them twice.
                self.register_instantiated_member_templates(inst_name, std::slice::from_ref(m));
            } else if !m.is_virtual && !m.name.starts_with('~') {
                let qual_name = format!("{}::{}", inst_name, m.name);
                let params = Self::method_parameters(inst_name, m);
                let mangled = self.mangle_method(
                    &qual_name,
                    &params,
                    m.ref_qualifier,
                    m.qualifiers.is_variadic,
                );
                self.pending_template_methods
                    .insert(mangled, (inst_name.to_string(), m.clone()));
            }
        }
    }

    pub(in crate::sema) fn setup_instantiated_methods(
        &mut self,
        inst_name: &str,
        all_methods: Vec<FunctionDecl>,
    ) -> Result<(), CompileError> {
        self.register_instantiated_member_signatures(inst_name, &all_methods);
        for m in all_methods {
            if m.template_params.is_empty() && (m.is_virtual || m.name.starts_with('~')) {
                self.analyze_instantiated_virtual_method(inst_name, m)?;
            }
        }
        Ok(())
    }

    fn analyze_instantiated_method_body(
        &mut self,
        class_name: &str,
        identity: String,
        method: &mut FunctionDecl,
    ) -> Result<(), CompileError> {
        self.with_current_class(class_name, |sema| {
            sema.with_template_identity(identity, |sema| {
                if !method.is_static {
                    method
                        .params
                        .insert(0, this_param(class_name, method.is_const));
                }

                let result = sema.analyze_function(method);

                if !method.is_static && !method.params.is_empty() {
                    method.params.remove(0);
                }
                result
            })
        })
    }

    fn is_deferred_incomplete_type(&self, error: &CompileError) -> bool {
        if error.kind != ErrorKind::IncompleteType || self.incomplete_structs.is_empty() {
            return false;
        }
        let Some(name) = error.incomplete_type.as_deref() else {
            return false;
        };
        let stripped = QualifiedName::new(name).strip_root();
        self.incomplete_structs.contains(name)
            || self.incomplete_structs.contains(stripped)
            || self
                .incomplete_structs
                .contains(QualifiedName::new(stripped).plain())
    }

    fn analyze_instantiated_virtual_method(
        &mut self,
        inst_name: &str,
        mut m: FunctionDecl,
    ) -> Result<(), CompileError> {
        let mut vmethod = m.clone();
        let identity = function_template_identity(&m.name, m.line, m.col);
        match self.analyze_instantiated_method_body(inst_name, identity, &mut vmethod) {
            Ok(()) => {
                m.body = vmethod.body;
                m.ctor_initializers = vmethod.ctor_initializers;
                self.add_synthesized_method(inst_name, m);
            }
            Err(e)
                if e.kind == ErrorKind::UnresolvedName || self.is_deferred_incomplete_type(&e) =>
            {
                // Globals, functions, and enclosing self-referential structs may
                // complete in a later pass. Hold the body for bounded retry.
                self.deferred_methods.push(DeferredMethod {
                    class_name: inst_name.to_string(),
                    method: m,
                });
            }
            Err(e)
                if e.kind == ErrorKind::Internal || self.object_use_classes.contains(inst_name) =>
            {
                return Err(e);
            }
            Err(_) => {
                // Only a pointer reaches this specialization: Clang
                // never instantiates its body, so neither do we.
            }
        }
        Ok(())
    }

    pub(in crate::sema) fn fold_instantiated_static_constants(
        &mut self,
        static_fields: &mut [(String, Type, Option<Expr>)],
        inst_name: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        self.resolve_instantiated_static_field_types(static_fields, inst_name, pos)?;
        self.with_current_class(inst_name, |sema| {
            for sf in static_fields.iter() {
                let qual_name = format!("{}::{}", inst_name, sf.0);
                sema.global_vars.insert(
                    qual_name.clone(),
                    VarSymbol {
                        name: qual_name,
                        ty: sf.1.clone(),
                        is_global: true,
                        is_param: false,
                        stack_offset: 0,
                    },
                );
                if sf.2.is_some() {
                    sema.fold_static_const_member(inst_name, sf)?;
                }
            }
            Ok(())
        })
    }

    pub(in crate::sema) fn resolve_instantiated_static_field_types(
        &mut self,
        static_fields: &mut [(String, Type, Option<Expr>)],
        inst_name: &str,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        self.with_current_class(inst_name, |sema| {
            for (_, fty, finit) in static_fields.iter_mut() {
                sema.resolve_and_instantiate_type(fty, line, col)?;
                if let Some(init) = finit {
                    sema.resolve_initializer_types(init, line, col)?;
                }
            }
            Ok(())
        })
    }

    pub(in crate::sema) fn register_instantiated_static_fields(
        &mut self,
        inst_name: &str,
        static_fields: &[(String, Type, Option<Expr>)],
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for sf in static_fields.iter() {
            let qual_name = format!("{}::{}", inst_name, sf.0);
            self.global_vars.insert(
                qual_name.clone(),
                VarSymbol {
                    name: qual_name.clone(),
                    ty: sf.1.clone(),
                    is_global: true,
                    is_param: false,
                    stack_offset: 0,
                },
            );
            self.instantiate_static_field_initialization(inst_name, sf, (line, col))?;
            if sf.2.is_some() {
                // Unqualified calls in the initializer look up members of
                // the enclosing class, so give the fold that scope.
                self.with_current_class(inst_name, |sema| {
                    sema.fold_static_const_member(inst_name, sf)
                })?;
            }
        }
        Ok(())
    }

    /// Analyzes a static data member's initialization like a variable
    /// declaration, so the selected constructor is instantiated and
    /// registered for codegen even when no call site names it.
    fn instantiate_static_field_initialization(
        &mut self,
        inst_name: &str,
        sf: &(String, Type, Option<Expr>),
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        if let Err(e) = self.instantiate_static_field_initialization_now(inst_name, sf, (line, col))
        {
            // Instantiation during the registration phase can reach a
            // nested class type (e.g. locale::id) whose methods are not
            // registered yet; retry after registration completes.
            let nested =
                matches!(sf.1.strip_const().strip_reference(), Type::Struct(s) if s.contains("::"));
            if nested && e.kind != crate::diagnostics::ErrorKind::Internal {
                self.deferred_static_inits
                    .push(crate::sema::DeferredStaticInit {
                        class_name: inst_name.to_string(),
                        field: sf.clone(),
                        pos: (line, col),
                    });
                return Ok(());
            }
            return Err(e);
        }
        Ok(())
    }

    /// Retries static-field initializations deferred during instantiation
    /// before declaration registration completed.
    pub(in crate::sema) fn retry_deferred_static_inits(&mut self) -> Result<(), CompileError> {
        const MAX_PASSES: usize = 8;
        for pass in 0..MAX_PASSES {
            if self.deferred_static_inits.is_empty() {
                return Ok(());
            }
            let batch = std::mem::take(&mut self.deferred_static_inits);
            for deferred in batch {
                let last = pass + 1 == MAX_PASSES;
                match self.instantiate_static_field_initialization_now(
                    &deferred.class_name,
                    &deferred.field,
                    deferred.pos,
                ) {
                    Ok(()) => {}
                    Err(e) if !last => {
                        self.deferred_static_inits.push(deferred);
                        let _ = e;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(())
    }

    fn instantiate_static_field_initialization_now(
        &mut self,
        inst_name: &str,
        sf: &(String, Type, Option<Expr>),
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        if !matches!(sf.1.strip_const().strip_reference(), Type::Struct(_)) {
            return Ok(());
        }
        let pos = ExprPos::new(line, col);
        self.with_current_class(inst_name, |sema| match &sf.2 {
            Some(Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. }) => {
                let mut init = Expr::TypedInitList {
                    ty: sf.1.clone(),
                    elements: elements.clone(),
                    pos,
                };
                sema.analyze_expr(&mut init)?;
                Ok(())
            }
            Some(expr) => {
                // `= expr` is copy-initialization: no braced-list narrowing.
                let mut expr = expr.clone();
                sema.with_expected_type(Some(&sf.1), |s| s.analyze_expr(&mut expr))?;
                Ok(())
            }
            None => {
                let mut init = Expr::TypedInitList {
                    ty: sf.1.clone(),
                    elements: Vec::new(),
                    pos,
                };
                sema.analyze_expr(&mut init)?;
                Ok(())
            }
        })
    }

    pub(in crate::sema) fn register_instantiated_member_aliases(
        &mut self,
        tmpl_name: &str,
        inst_name: &str,
        mapping: &HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
        line: usize,
        col: usize,
    ) {
        let plain_tmpl = QualifiedName::new(tmpl_name).plain();
        let plain_inst = QualifiedName::new(inst_name).plain();
        let target_ty = Type::Struct(inst_name.to_string());
        let injected = Some((tmpl_name, &target_ty));
        let is_std =
            QualifiedName::new(inst_name).in_std() || QualifiedName::new(tmpl_name).in_std();
        // Nested templates live under their canonical `Outer<Args>::Member`
        // spelling. Collect the member names so a bare target is qualified the
        // same way before resolving it.
        let prefix = format!("{inst_name}::");
        let nested: HashSet<String> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .filter_map(|key| key.strip_prefix(&prefix))
            .map(|rest| rest.split("::").next().unwrap_or(rest).to_string())
            .collect();
        let mut new_aliases = Vec::new();
        let existing: Vec<(String, Type)> = self
            .type_aliases
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (alias_name, ty) in &existing {
            let Some((owner, member)) = alias_name.rsplit_once("::") else {
                continue;
            };
            let target_key = format!("{inst_name}::{member}");
            if QualifiedName::new(owner).plain() == plain_tmpl
                && let Ok(mut subst_ty) = crate::sema::templates::substitution::substitute_type_full(
                    ty,
                    &mut crate::sema::templates::substitution::SubstContext {
                        mapping,
                        injected_class: injected,
                        pos: (line, col),
                        struct_aligns: None,
                        sema: Some(self),
                    },
                )
            {
                // Re-registration must not replace the canonical alias with a
                // bare `N<int>` spelling, so qualify before resolving.
                qualify_nested_template_target(&mut subst_ty, inst_name, &nested);
                // Path 2 is a best-effort re-registration; a resolution error
                // leaves the partially resolved type as it did before.
                let _ = self.resolve_member_alias_chain_with_mode(
                    &mut subst_ty,
                    ResolveMode::FormClass,
                    line,
                    col,
                );
                new_aliases.push((target_key, subst_ty.clone()));
                if is_std {
                    new_aliases.push((format!("std::{plain_inst}::{member}"), subst_ty.clone()));
                }
                if plain_inst != inst_name {
                    new_aliases.push((format!("{plain_inst}::{member}"), subst_ty));
                }
            }
        }
        for (name, ty) in new_aliases {
            self.type_aliases.insert(name, ty);
        }
    }

    pub(in crate::sema) fn retry_deferred_methods(&mut self) -> Result<(), CompileError> {
        const MAX_PASSES: usize = 8;
        for _ in 0..MAX_PASSES {
            if self.deferred_methods.is_empty() {
                return Ok(());
            }
            // Take the batch so retry-triggered instantiations can queue more.
            let batch = std::mem::take(&mut self.deferred_methods);
            for deferred in batch {
                let DeferredMethod { class_name, method } = deferred;
                let method_identity =
                    function_template_identity(&method.name, method.line, method.col);
                let mut analyzed = method;
                if let Err(e) = self.analyze_instantiated_method_body(
                    &class_name,
                    method_identity,
                    &mut analyzed,
                ) {
                    if e.kind == ErrorKind::Internal
                        || self.object_use_classes.contains(&class_name)
                    {
                        return Err(e);
                    }
                    continue;
                }
                self.update_registered_method_return_type(&class_name, &analyzed);
                self.add_synthesized_method(&class_name, analyzed);
            }
        }
        if self.deferred_methods.is_empty() {
            Ok(())
        } else {
            Err(crate::internal_error!(
                1,
                1,
                "deferred method analysis did not converge"
            ))
        }
    }

    pub fn instantiate_pending_method(&mut self, mangled_name: &str) -> Result<(), CompileError> {
        if let Some((class_name, mut method_decl)) =
            self.pending_template_methods.remove(mangled_name)
        {
            let mut func_decl = method_decl.clone();
            // Signatures only form class specializations; instantiating a body
            // requires completing its by-value parameter and return types.
            let completion_result = (|| -> Result<(), CompileError> {
                if matches!(func_decl.return_type.strip_const(), Type::Struct(_)) {
                    self.complete_object_type(
                        &mut func_decl.return_type,
                        func_decl.line,
                        func_decl.col,
                    )?;
                }
                for param in &mut func_decl.params {
                    if matches!(param.ty.strip_const(), Type::Struct(_)) {
                        self.complete_object_type(&mut param.ty, func_decl.line, func_decl.col)?;
                    }
                }
                Ok(())
            })();
            if let Err(error) = completion_result {
                self.pending_template_methods
                    .insert(mangled_name.to_string(), (class_name, method_decl));
                return Err(error);
            }
            // A specialization's name spells its arguments (`f<int>`); the
            // definition-time lookup context is keyed by the template's own
            // name, so strip the arguments before restoring that identity.
            let definition_name =
                crate::sema::templates::deduction::arguments::split_template_call_name(
                    &method_decl.name,
                )
                .map_or(method_decl.name.as_str(), |(base, _)| base);
            let identity =
                function_template_identity(definition_name, method_decl.line, method_decl.col);
            if let Err(error) =
                self.analyze_instantiated_method_body(&class_name, identity, &mut func_decl)
            {
                // Keep the method pending: a failed analysis can depend on a
                // declaration synthesized later, and dropping it here leaves
                // callers with a method that no longer exists.
                self.pending_template_methods
                    .insert(mangled_name.to_string(), (class_name, method_decl));
                return Err(error);
            }
            method_decl.body = func_decl.body;
            method_decl.ctor_initializers = func_decl.ctor_initializers;
            method_decl.return_type = func_decl.return_type;
            self.update_registered_method_return_type(&class_name, &method_decl);
            let mut found = false;
            for decl in self.synthesized_decls.iter_mut() {
                if let Decl::StructDecl { name, methods, .. } = decl
                    && name == &class_name
                {
                    if let Some(existing) = methods.iter_mut().find(|m| {
                        m.name == method_decl.name
                            && m.params == method_decl.params
                            && m.is_const == method_decl.is_const
                            && m.is_static == method_decl.is_static
                    }) {
                        *existing = method_decl.clone();
                    } else {
                        methods.push(method_decl.clone());
                    }
                    found = true;
                    break;
                }
            }
            if !found {
                self.synthesized_decls.push(Decl::StructDecl {
                    name: class_name,
                    is_class: false,
                    is_final: false,
                    base_classes: vec![],
                    base_access: vec![],
                    base_virtual: vec![],
                    fields: vec![],
                    methods: vec![method_decl],
                    static_fields: vec![],
                    private_members: vec![],
                    protected_members: vec![],
                    mutable_members: vec![],
                    inherited_ctor_bases: vec![],
                    using_members: vec![],
                    nested_structs: vec![],
                    static_asserts: vec![],
                    friend_types: vec![],
                    alignment: None,
                    is_forward: false,
                    line: 0,
                    col: 0,
                });
            }
        }
        Ok(())
    }
}
