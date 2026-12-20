//! Class template instantiation.

use crate::ast::expr::Expr;
use crate::ast::template::{TemplateClass, TemplateParam};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::sema::templates::functions::registry::function_template_identity;
use crate::sema::templates::substitution::{SubstContext, substitute_struct};
use crate::sema::*;

struct InstantiatedClassServices<'a> {
    template_class: &'a TemplateClass,
    mapping: &'a HashMap<String, crate::sema::templates::packs::expand::TemplateArg>,
    inst_name: &'a str,
    methods: &'a [FunctionDecl],
    static_fields: &'a [(String, Type, Option<Expr>)],
    base_classes: &'a [String],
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

        let (template_class, template_params, matched_key) =
            self.resolve_class_template(name, line, col)?;

        // A non-type argument spelled as a static const member of another
        // class template (`Trait<T>::value`) must be folded to its constant
        // value before argument-kind validation.
        let mut resolved_args = args.to_vec();
        self.resolve_nontype_template_args(&template_params, &mut resolved_args, (line, col))?;

        let effective_args =
            self.resolve_template_defaults(name, &template_params, &resolved_args, (line, col))?;

        if self.instantiation_depth >= 500 {
            return Err(CompileError::new(
                "template instantiation depth exceeded (limit: 500)",
                line,
                col,
            ));
        }

        let inst_name = specialization_name(&matched_key, &effective_args);
        // A completed specialization is cached. An in-progress one is still
        // on the stack and must satisfy recursive references without being
        // treated as finished.
        if self.instantiated_classes.contains(&inst_name) {
            self.record_decl_class_instantiation(&inst_name);
            return Ok(inst_name);
        }
        if self.instantiation_stack.iter().any(|s| s == &inst_name) {
            return Ok(inst_name);
        }

        self.instantiation_stack.push(inst_name.clone());
        self.instantiation_depth += 1;
        let snapshot = super::transaction::InstantiationSnapshot::capture(self);

        // The class body is analyzed in its own definition context. A
        // namespace alias being validated outside must not restrict lookup
        // inside the instantiated template.
        let alias_visibility = self.active_alias_visibility.take();
        let result = self
            .resolve_instantiation_target(
                super::registry::InstantiationTarget {
                    name,
                    inst_name: &inst_name,
                    template_params: &template_params,
                    effective_args: &effective_args,
                    pos: (line, col),
                },
                template_class,
            )
            .and_then(|(target_class, mapping)| {
                self.execute_class_instantiation(&target_class, mapping, &inst_name, (line, col))
            });
        self.active_alias_visibility = alias_visibility;

        let finished = self.finish_class_instantiation(result, &inst_name, snapshot)?;
        self.record_decl_class_instantiation(&finished);
        Ok(finished)
    }

    fn record_decl_class_instantiation(&mut self, inst_name: &str) {
        if self.in_decl_order_walk && !self.speculating {
            let plain = QualifiedName::new(inst_name).plain().to_string();
            self.decl_instantiated_classes.insert(inst_name.to_string());
            self.decl_instantiated_classes.insert(plain);
        }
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

    fn finish_class_instantiation(
        &mut self,
        result: Result<(), CompileError>,
        inst_name: &str,
        snapshot: super::transaction::InstantiationSnapshot,
    ) -> Result<String, CompileError> {
        self.instantiation_stack.pop();
        self.instantiation_depth -= 1;
        match result {
            Ok(()) => {
                self.instantiated_classes.insert(inst_name.to_string());
                Ok(inst_name.to_string())
            }
            Err(error) => {
                if self.speculating {
                    self.speculative_hard = true;
                }
                snapshot.restore(self);
                Err(error)
            }
        }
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
                // shortcut: only struct annotations are resolved, upgrade if
                // another annotation kind reaches codegen unresolved.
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

    /// Resolves the types of a class template's static data members in the
    /// specialization's scope: their declarations can name class-scope aliases
    /// (`static NT s;`), exactly like field types.
    fn resolve_instantiated_bases(
        &mut self,
        template_class: &TemplateClass,
        inst_name: &str,
        base_classes: &mut [String],
        (line, col): (usize, usize),
    ) {
        for base in base_classes.iter_mut() {
            if let Ok(Some(name)) = self.ensure_class_instantiated(base, line, col) {
                *base = name;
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

    fn execute_class_instantiation(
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
            is_class,
            private_members,
            mutable_members,
            inherited_ctor_bases,
            static_asserts,
            alignment,
            ..
        } = &mut struct_decl
        else {
            return Ok(());
        };

        self.resolve_instantiated_bases(template_class, inst_name, base_classes, pos);
        if crate::sema::templates::substitution::array_bounds::class_has_dependent_array(
            fields, methods,
        ) {
            self.fold_instantiated_static_constants(static_fields, base_classes, inst_name, pos)?;
        } else {
            self.resolve_instantiated_static_field_types(static_fields, inst_name, pos)?;
        }
        self.resolve_instantiated_record_types(fields, inst_name, pos)?;
        self.resolve_instantiated_method_signatures(methods, inst_name, line, col)?;

        self.synthesize_instantiation_lifecycle(inst_name, base_classes, fields, methods, true);
        methods.extend(self.inherited_ctor_decls(inst_name, inherited_ctor_bases, line, col)?);

        self.compute_struct_layout(RecordLayout {
            name: inst_name,
            is_class: *is_class,
            is_final: false,
            base_classes,
            base_access,
            fields,
            methods,
            private_members,
            mutable_members: mutable_members.as_slice(),
            line,
            col,
            alignment: alignment
                .as_ref()
                .map(|ty| ty.align_of(&self.struct_aligns)),
        })?;

        self.register_instantiated_class_services(&InstantiatedClassServices {
            template_class,
            mapping: &mapping,
            inst_name,
            methods,
            static_fields,
            base_classes,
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
            base_classes,
            line,
            col,
        } = *services;
        self.register_instantiated_alias_templates(template_class, inst_name, mapping)?;
        // Register member templates before folding static initializers that may call them.
        self.register_instantiated_member_templates(inst_name, methods);
        self.register_instantiated_static_fields(
            inst_name,
            static_fields,
            base_classes,
            line,
            col,
        )?;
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
                let saved_identity = self.current_template_identity.take();
                self.current_template_identity =
                    Some(function_template_identity(&m.name, m.line, m.col));
                let result = (|| {
                    self.resolve_and_instantiate_type(&mut m.return_type, line, col)?;
                    for p in &mut m.params {
                        self.resolve_and_instantiate_type(&mut p.ty, line, col)?;
                    }
                    Ok(())
                })();
                self.current_template_identity = saved_identity;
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
            let prev_class = self.current_class.take();
            self.current_class = Some(inst_name.to_string());
            let analyzed = self.analyze_function(&mut instantiated);
            self.current_class = prev_class;
            analyzed?;
            self.synthesized_decls
                .push(crate::ast::Decl::Function(instantiated));
        }
        Ok(())
    }
}

/// Names a class-template specialization from the key that matched: `N`
/// looked up in `A<int>` is `A<int>::N`, so the specialization is
/// `A<int>::N<...>` and one type has one spelling.
fn specialization_name(matched_key: &str, effective_args: &[Type]) -> String {
    let canonical_args = effective_args
        .iter()
        .map(|a| a.to_c_type())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{}<{}>",
        QualifiedName::new(matched_key).plain(),
        canonical_args
    )
}
