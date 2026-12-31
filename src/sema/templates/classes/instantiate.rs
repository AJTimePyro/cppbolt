//! Class template instantiation.

use crate::ast::expr::Expr;
use crate::ast::template::{TemplateClass, TemplateParam};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::sema::templates::functions::registry::function_template_identity;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::templates::substitution::{SubstContext, substitute_struct};
use crate::sema::*;

struct InstantiatedClassServices<'a> {
    template_class: &'a TemplateClass,
    mapping: &'a HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
    inst_name: &'a str,
    methods: &'a [FunctionDecl],
    static_fields: &'a [(String, Type, Option<Expr>)],
    line: usize,
    col: usize,
}

impl Sema {
    pub fn instantiate_class_template(
        &mut self,
        name: &str,
        args: &[Type],
        line: usize,
        col: usize,
    ) -> Result<String, CompileError> {
        if let Some(expanded) = self.expand_alias_template(name, args, line, col)? {
            if let Type::Struct(sname) = expanded {
                return Ok(sname);
            }
            return Ok(expanded.to_c_type());
        }
        let formed = self.form_class_specialization(name, args, (line, col))?;
        self.complete_class_specialization(formed, (line, col))
    }

    pub(in crate::sema) fn resolve_nontype_template_args(
        &mut self,
        params: &[TemplateParam],
        args: &mut [Type],
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let (line, col) = pos;
        for (i, arg) in args.iter_mut().enumerate() {
            let param = params
                .get(i)
                .or_else(|| params.last().filter(|p| p.is_pack));
            if !param.is_some_and(|p| p.param_type.is_some()) {
                continue;
            }
            // A reference parameter binds to the object's identity, not to
            // its value, so two equal constants remain distinct arguments.
            if param.is_some_and(|p| p.param_type.as_ref().is_some_and(|ty| ty.is_reference())) {
                let name = match arg {
                    Type::Struct(name) => Some(name.clone()),
                    Type::DependentNonType(text) => Some(text.clone()),
                    _ => None,
                };
                if let Some(name) = name
                    && (self.lookup_var(&name).is_some()
                        || self.static_const_values.contains_key(&name))
                {
                    *arg = Type::DependentNonType(format!(
                        "{}{}",
                        crate::sema::templates::packs::expand::REFERENCE_ARG_PREFIX,
                        name
                    ));
                    continue;
                }
            }
            self.resolve_bound_nontype_arg(arg, (line, col))?;
        }
        Ok(())
    }

    fn resolve_instantiated_record_types(
        &mut self,
        fields: &mut [StructFieldDecl],
        inst_name: &str,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        // Field types can name members of this specialization (`NT` expands to
        // `N<T>`), so resolve them in the class's own scope.
        self.with_current_class(inst_name, |sema| {
            for (_, fty, finit) in fields.iter_mut() {
                sema.resolve_and_instantiate_type(fty, line, col)?;
                sema.complete_object_type(fty, line, col)?;
                if let Some((init, _, _)) = finit {
                    sema.resolve_initializer_types(init, line, col)?;
                }
            }
            Ok(())
        })
    }

    /// Resolves type annotations inside a substituted field initializer, which
    /// can still carry a class-scope alias spelling (`A<int>::NT`) while the
    /// field type has already been resolved to the specialization.
    pub(in crate::sema) fn resolve_initializer_types(
        &mut self,
        init: &mut Expr,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        match init {
            Expr::TypedInitList { ty, elements, .. } => {
                // Only record annotations are resolved here. Other annotations
                // keep their substituted types.
                if matches!(ty.strip_const().strip_reference(), Type::Struct(_)) {
                    self.resolve_and_instantiate_type(ty, line, col)?;
                }
                for element in elements {
                    self.resolve_initializer_types(element, line, col)?;
                }
            }
            Expr::InitializerList { elements, .. } => {
                for element in elements {
                    self.resolve_initializer_types(element, line, col)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_instantiated_bases(
        &mut self,
        template_class: &TemplateClass,
        inst_name: &str,
        base_classes: &mut [String],
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        for base in base_classes.iter_mut() {
            match self.ensure_class_instantiated(base, line, col) {
                Ok(Some(name)) => {
                    // A base class must be complete. Its own body is still on
                    // the stack, so only the identity exists.
                    if self.instantiation_stack.iter().any(|s| s == &name) {
                        return Err(CompileError::incomplete_type(
                            name.clone(),
                            format!("invalid use of incomplete type '{name}' as base class"),
                            line,
                            col,
                        ));
                    }
                    // The resolved name can be an alias target that was formed
                    // but not completed; a base needs its layout.
                    let mut base_ty = Type::Struct(name);
                    self.complete_object_type(&mut base_ty, line, col)?;
                    if let Type::Struct(completed) = base_ty {
                        *base = completed;
                    }
                }
                Ok(None) => {}
                Err(err) if err.kind == crate::diagnostics::ErrorKind::Substitution => {}
                Err(err) => return Err(err),
            }
        }
        // Qualified lookup can reach these bases while resolving field and
        // method types, before the derived layout exists.
        if !base_classes.is_empty() {
            let mut selected = template_class.clone();
            selected.base_classes = base_classes.to_vec();
            self.instantiated_class_definitions
                .insert(inst_name.to_string(), selected);
        }
        Ok(())
    }

    fn substitute_instantiated_struct(
        &mut self,
        template_class: &TemplateClass,
        mapping: &HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
        inst_name: &str,
        pos: (usize, usize),
    ) -> Result<Decl, CompileError> {
        let struct_aligns = self.struct_aligns.clone();
        self.with_deferred_array_bounds(|sema| {
            let mut ctx = SubstContext {
                mapping,
                injected_class: None,
                pos,
                struct_aligns: Some(&struct_aligns),
                sema: Some(sema),
            };
            substitute_struct(template_class, inst_name, &mut ctx)
        })
    }

    pub(in crate::sema) fn execute_class_instantiation(
        &mut self,
        template_class: &TemplateClass,
        mapping: HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
        inst_name: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let (line, col) = pos;
        self.instantiate_nested_structs(&template_class.nested_structs, inst_name, &mapping, pos)?;

        let mut struct_decl =
            self.substitute_instantiated_struct(template_class, &mapping, inst_name, pos)?;
        let Decl::StructDecl {
            fields,
            methods,
            static_fields,
            base_classes,
            base_access,
            base_virtual,
            is_class,
            private_members,
            protected_members,
            mutable_members,
            inherited_ctor_bases,
            using_members,
            static_asserts,
            alignment,
            ..
        } = &mut struct_decl
        else {
            return Ok(());
        };
        self.resolve_instantiated_bases(template_class, inst_name, base_classes, pos)?;
        // A using-declaration can select a constant used in a field's array bound.
        self.resolve_using_members_of(inst_name, using_members);
        if crate::sema::templates::substitution::array_bounds::class_has_dependent_array(
            fields, methods,
        ) {
            self.fold_instantiated_static_constants(static_fields, inst_name, pos)?;
        } else {
            self.resolve_instantiated_static_field_types(static_fields, inst_name, pos)?;
        }
        self.resolve_instantiated_record_types(fields, inst_name, pos)?;
        self.resolve_instantiated_method_signatures(methods, inst_name, line, col)?;

        self.synthesize_instantiation_lifecycle(inst_name, base_classes, fields, methods, true);
        methods.extend(self.inherited_ctor_decls(inst_name, inherited_ctor_bases, line, col)?);

        let resolved_alignment = self.resolve_record_alignment(alignment, inst_name, line, col)?;
        self.compute_struct_layout(RecordLayout {
            name: inst_name,
            is_class: *is_class,
            is_final: false,
            base_classes,
            base_access,
            base_virtual,
            fields,
            methods,
            private_members,
            protected_members,
            mutable_members: mutable_members.as_slice(),
            line,
            col,
            alignment: resolved_alignment,
        })?;
        self.register_instantiated_class_services(&InstantiatedClassServices {
            template_class,
            mapping: &mapping,
            inst_name,
            methods,
            static_fields,
            line,
            col,
        })?;
        self.analyze_class_static_asserts(inst_name, static_asserts)?;
        let all_methods = std::mem::take(methods);
        self.synthesized_decls.push(struct_decl);
        self.setup_instantiated_methods(inst_name, all_methods)?;
        Ok(())
    }

    fn register_instantiated_class_services(
        &mut self,
        services: &InstantiatedClassServices<'_>,
    ) -> Result<(), CompileError> {
        let InstantiatedClassServices {
            template_class,
            mapping,
            inst_name,
            methods,
            static_fields,
            line,
            col,
        } = *services;
        self.register_instantiated_alias_templates(template_class, inst_name, mapping)?;
        // Register member templates before folding static initializers that may call them.
        self.register_instantiated_member_templates(inst_name, methods);
        self.register_instantiated_static_fields(inst_name, static_fields, line, col)?;
        self.register_instantiated_member_aliases(
            &template_class.name,
            inst_name,
            mapping,
            line,
            col,
        );
        // A friend body may use members of its enclosing specialization, so
        // register their declarations and pending bodies first. Eager virtual
        // and destructor analysis stays in `setup_instantiated_methods`.
        self.register_instantiated_member_signatures(inst_name, methods);
        let inst_ty = Type::Struct(inst_name.to_string());
        self.instantiate_friend_functions(template_class, mapping, inst_name, &inst_ty, (line, col))
    }

    fn resolve_instantiated_method_signatures(
        &mut self,
        methods: &mut [FunctionDecl],
        inst_name: &str,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        // Return and parameter types may name members of this specialization,
        // so resolve them in the class's own scope.
        self.with_current_class(inst_name, |sema| {
            sema.resolve_method_signatures(methods, line, col)
        })
    }

    fn resolve_method_signatures(
        &mut self,
        methods: &mut [FunctionDecl],
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        for m in methods.iter_mut() {
            if m.template_params.is_empty() {
                let result = self.with_template_identity(
                    function_template_identity(&m.name, m.line, m.col),
                    |sema| {
                        // Member function declarations do not require class
                        // parameter or return types to be complete until the
                        // function is defined or called ([temp.inst]/2).
                        sema.resolve_type_with_mode(
                            &mut m.return_type,
                            ResolveMode::FormClass,
                            line,
                            col,
                        )?;
                        for p in &mut m.params {
                            sema.resolve_type_with_mode(
                                &mut p.ty,
                                ResolveMode::FormClass,
                                line,
                                col,
                            )?;
                        }
                        Ok(())
                    },
                );
                result?;
            }
        }
        Ok(())
    }

    fn instantiate_friend_functions(
        &mut self,
        template_class: &TemplateClass,
        mapping: &HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
        inst_name: &str,
        inst_ty: &Type,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        for friend_type in &template_class.friend_types {
            let substituted = match friend_type {
                crate::ast::FriendType::AllSpecializations(name) => {
                    crate::ast::FriendType::AllSpecializations(
                        crate::sema::templates::names::substitute::substitute_template_name(
                            name, mapping,
                        )?,
                    )
                }
                crate::ast::FriendType::Type(ty) => crate::ast::FriendType::Type(
                    crate::sema::templates::substitution::substitute_type(
                        ty,
                        mapping,
                        Some((template_class.name.as_str(), inst_ty)),
                    )?,
                ),
            };
            self.register_friend_type(inst_name, &substituted, (line, col))?;
        }
        for friend in &template_class.friends {
            let mut instantiated =
                crate::sema::templates::substitution::functions::substitute_function(
                    friend,
                    mapping,
                    Some((template_class.name.as_str(), inst_ty)),
                    None,
                )?;
            if !friend.template_params.is_empty() {
                // The enclosing class parameters are already substituted; the
                // friend keeps its own parameters until a call deduces them.
                if friend.body.is_some() {
                    self.register_hidden_friend_template(
                        inst_name,
                        instantiated.clone(),
                        friend.template_params.clone(),
                    );
                } else {
                    self.grant_friend_template_access(inst_name, &instantiated);
                }
                continue;
            }
            self.register_friend_function(inst_name, instantiated.clone())?;
            let analyzed =
                self.with_current_class(inst_name, |sema| sema.analyze_function(&mut instantiated));
            analyzed?;
            self.synthesized_decls
                .push(crate::ast::Decl::Function(instantiated));
        }
        Ok(())
    }
}
