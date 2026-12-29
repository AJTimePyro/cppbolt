use super::records::{collect_object_use_classes, method_matches_out_of_class};
use crate::collections::HashSet;
use crate::sema::*;
impl Sema {
    pub fn analyze_program(&mut self, program: &mut Program) -> Result<(), CompileError> {
        self.deleted_functions = program.deleted_functions.iter().cloned().collect();
        self.record_declared_namespaces(program);
        self.object_use_classes = collect_object_use_classes(program);
        self.attach_out_of_class_methods(program);
        self.seed_lifecycle_types(program);
        self.seed_global_symbols(program);
        self.register_types(program)?;
        self.synthesize_destructors(program);
        self.synthesize_constructors(program);
        self.register_declarations(program)?;
        self.retry_deferred_static_inits()?;
        // Using-declarations can name methods and statics, which exist only
        // after declaration registration.
        self.resolve_using_members(program);
        self.synthesize_inherited_constructors(program)?;
        self.analyze_field_initializers(program)?;
        // Namespace aliases can name nested members selected through a
        // `decltype` pattern. Resolve them after methods and function templates
        // are registered; confirmation needs that lookup context.
        self.validate_namespace_aliases(program)?;
        self.validate_virtual_returns(program)?;
        self.analyze_declarations(program)?;
        // Bodies deferred during early template instantiation are retried now
        // that globals and functions are registered. A permanent error here
        // aborts before code generation.
        self.retry_deferred_methods()?;
        let synthesized_start = program.declarations.len();
        program.declarations.append(&mut self.synthesized_decls);
        // Class-template specializations are synthesized after the first
        // initializer pass. Analyze their NSDMIs now so unqualified member
        // calls bind to the specialization's methods before codegen.
        self.analyze_field_initializers(program)?;
        // Member calls in those NSDMIs can instantiate pending methods into
        // `synthesized_decls`; surface them to the program for codegen.
        program.declarations.append(&mut self.synthesized_decls);
        // Stabilize the storage order of synthesized declarations while preserving source order.
        program.declarations[synthesized_start..]
            .sort_by(|a, b| synthesized_decl_name(a).cmp(synthesized_decl_name(b)));
        self.finalize_exception_specs(program);
        Ok(())
    }

    fn attach_out_of_class_methods(&mut self, program: &mut Program) {
        for i in 0..program.declarations.len() {
            let (before, rest) = program.declarations.split_at_mut(i);
            let Some((Decl::Function(func), after)) = rest.split_first_mut() else {
                continue;
            };
            let Some((owner, method)) = func.name.rsplit_once("::") else {
                continue;
            };
            if func.body.is_none() {
                continue;
            }
            let existing = before.iter_mut().chain(after).find_map(|decl| {
                let methods = match decl {
                    Decl::StructDecl { name, methods, .. }
                        if crate::name::class_part_matches(owner, name) =>
                    {
                        methods
                    }
                    Decl::Template(t) if t.params.is_empty() => match &mut t.kind {
                        TemplateKind::Class(class)
                            if QualifiedName::new(owner)
                                .matches(QualifiedName::new(&class.name)) =>
                        {
                            &mut class.methods
                        }
                        _ => return None,
                    },
                    _ => return None,
                };
                methods
                    .iter_mut()
                    .find(|m| method_matches_out_of_class(m, method, &func.params, func.is_const))
            });
            if let Some(existing) = existing {
                existing.body = func.body.take();
                super::records::merge_definition_parameter_names(
                    &mut existing.params,
                    &func.params,
                );
                if !func.ctor_initializers.is_empty() {
                    existing.ctor_initializers = std::mem::take(&mut func.ctor_initializers);
                }
                func.name.clear();
            }
        }
        program.declarations.retain(|d| match d {
            Decl::Function(f) => !f.name.is_empty(),
            _ => true,
        });
    }

    /// Registers global symbols before type expressions are resolved, so a
    /// `decltype` operand can name a global in a field or parameter type. The
    /// declared type is refined later by `analyze_global_var`.
    fn seed_global_symbols(&mut self, program: &Program) {
        for decl in &program.declarations {
            let Decl::GlobalVar { name, ty, .. } = decl else {
                continue;
            };
            let symbol = VarSymbol {
                name: name.clone(),
                ty: ty.clone(),
                is_global: true,
                is_param: false,
                stack_offset: 0,
            };
            self.global_vars.insert(name.clone(), symbol.clone());
            if let Some(alias) = QualifiedName::new(name).implicit_alias() {
                self.global_vars.insert(alias.into_owned(), symbol);
            }
        }
    }

    fn register_types(&mut self, program: &mut Program) -> Result<(), CompileError> {
        self.type_aliases = program.type_aliases.clone();
        let mut class_scope_enums: HashSet<String> = HashSet::default();
        for decl in &program.declarations {
            collect_class_scope_enums(decl, &mut class_scope_enums);
        }
        for decl in &mut program.declarations {
            match decl {
                Decl::EnumDecl {
                    name,
                    is_scoped,
                    variants,
                    underlying,
                } => self.register_enum_decl(
                    name,
                    *is_scoped,
                    variants,
                    underlying.as_ref(),
                    class_scope_enums.contains(name),
                ),
                Decl::StructDecl {
                    name,
                    is_class,
                    is_final,
                    base_classes,
                    base_access,
                    base_virtual,
                    fields,
                    methods,
                    private_members,
                    protected_members,
                    mutable_members,
                    alignment,
                    is_forward,
                    line,
                    col,
                    ..
                } => {
                    if *is_forward {
                        if !self.struct_layouts.contains_key(name.as_str()) {
                            self.incomplete_structs.insert(name.clone());
                        }
                        continue;
                    }
                    // Keep `name` incomplete until its layout is recorded so
                    // queries inside field types see an incomplete object type.
                    self.incomplete_structs.insert(name.clone());
                    self.with_current_class(name, |sema| {
                        for (_, fty, _) in fields.iter_mut() {
                            sema.resolve_and_instantiate_type(fty, *line, *col)?;
                            sema.complete_object_type(fty, *line, *col)?;
                        }
                        Ok(())
                    })?;
                    // NSDMI expressions are analyzed after member declarations
                    // are registered; see analyze_field_initializers.
                    // A base that is a template specialization must have a
                    // layout before this class can inherit its vptr and slots.
                    self.complete_struct_bases(name, base_classes, *line, *col)?;
                    let resolved_alignment =
                        self.resolve_record_alignment(alignment, name, *line, *col)?;
                    self.compute_struct_layout(RecordLayout {
                        name: name.as_str(),
                        is_class: *is_class,
                        is_final: *is_final,
                        base_classes,
                        base_access,
                        base_virtual,
                        fields,
                        methods,
                        private_members,
                        protected_members,
                        mutable_members,
                        line: *line,
                        col: *col,
                        alignment: resolved_alignment,
                    })?;
                    self.incomplete_structs.remove(name.as_str());
                }
                Decl::Template(t) => self.register_template_declaration(t)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// Namespace-scope aliases are parsed straight into `type_aliases` and
    /// never pass through signature analysis. Resolve them once the full lookup
    /// context is registered so an invalid qualified member access is a hard
    /// error here, while dependent forms stay for substitution.
    fn validate_namespace_aliases(&mut self, program: &Program) -> Result<(), CompileError> {
        // Resolve in source order: the instantiation order of alias targets
        // flows into emitted code, so HashMap iteration must not decide it.
        let mut aliases: Vec<(String, Type, (usize, usize))> = program
            .namespace_type_aliases
            .iter()
            .filter_map(|(name, pos)| {
                self.type_aliases
                    .get(name)
                    .map(|ty| (name.clone(), ty.clone(), *pos))
            })
            .collect();
        aliases.sort_by_key(|(_, _, pos)| *pos);
        for (name, mut ty, pos) in aliases {
            let visibility = self.alias_visibility.get(&name).cloned();
            let previous = std::mem::replace(&mut self.active_alias_visibility, visibility.clone());
            let result = self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1);
            self.active_alias_visibility = previous;
            result?;
            if let Type::Decltype { .. } = self.type_aliases.get(&name).unwrap_or(&ty) {
                self.decltype_alias_context
                    .insert(name.clone(), visibility.unwrap_or_default());
            }
        }
        Ok(())
    }
    fn register_template_declaration(
        &mut self,
        t: &crate::ast::TemplateDecl,
    ) -> Result<(), CompileError> {
        match &t.kind {
            TemplateKind::Class(c) => {
                if t.params.is_empty() && c.name.contains('<') {
                    self.register_class_specialization(c.clone(), (t.line, t.col))?;
                } else if !t.params.is_empty() && c.name.contains('<') {
                    self.register_partial_specialization(
                        c.clone(),
                        t.params.clone(),
                        (t.line, t.col),
                    )?;
                } else {
                    self.register_class_template(c.clone(), t.params.clone(), (t.line, t.col))?;
                }
            }
            TemplateKind::Function(f) => {
                if f.name.contains("::") {
                    self.attach_out_of_class_template_method((**f).clone(), &t.params)?;
                } else {
                    self.register_function_template((**f).clone(), t.params.clone())?;
                }
            }
            TemplateKind::DeductionGuide(f) => {
                self.register_deduction_guide((**f).clone(), t.params.clone())
            }
            TemplateKind::Alias(name, ty) => {
                self.register_alias_template(name.clone(), ty.clone(), t.params.clone());
            }
            TemplateKind::VariableInstantiation(..) => {}
            TemplateKind::OutOfClassVariable { member, .. } => {
                self.attach_out_of_class_variable_template(t, member)?;
            }
            TemplateKind::Variable(name, ty, init, pattern) => {
                if self.attach_out_of_class_static_field(&t.params, name, init) {
                    return Ok(());
                }
                self.register_variable_template(
                    name,
                    (t.params.clone(), ty.clone(), init.clone()),
                    pattern.as_deref(),
                    (t.line, t.col),
                    false,
                )?;
            }
        }
        Ok(())
    }

    /// Analyze default member initializers once the class's methods are
    /// registered. Field types and layouts are already resolved; only the
    /// initializer expressions and their stored layout copies are updated.
    fn analyze_field_initializers(&mut self, program: &mut Program) -> Result<(), CompileError> {
        for decl in &mut program.declarations {
            let Decl::StructDecl { name, fields, .. } = decl else {
                continue;
            };
            let visibility = self.class_field_visibility.get(name).cloned().or_else(|| {
                let plain = QualifiedName::new(name).plain();
                self.class_field_visibility.get(plain).cloned()
            });
            let class_name = name.clone();
            let field_count = fields.len();
            let previous_visibility =
                std::mem::replace(&mut self.active_alias_visibility, visibility);
            let previous_class = self.current_class.replace(class_name.clone());
            let result = (|| {
                for (fname, fty, finit) in fields.iter_mut() {
                    if let Some((init_expr, line, col)) = finit {
                        self.check_field_default_init(fname, fty, init_expr, (*line, *col))?;
                    }
                }
                Ok(())
            })();
            self.current_class = previous_class;
            self.active_alias_visibility = previous_visibility;
            result?;
            if let Some(layout) = self.struct_layouts.get_mut(&class_name) {
                let start = layout.fields.len().saturating_sub(field_count);
                for (slot, (_, _, finit)) in layout.fields[start..].iter_mut().zip(fields.iter()) {
                    slot.default_init = finit.as_ref().map(|(expr, _, _)| expr.clone());
                }
            }
        }
        Ok(())
    }

    fn analyze_declarations(&mut self, program: &mut Program) -> Result<(), CompileError> {
        // static_assert folds against every constexpr in the program; NTTP
        // folding below stays declaration-ordered via register_constexpr_global.
        let all_constants = self.collect_constexpr_globals(&program.declarations)?;
        for decl in &mut program.declarations {
            // A namespace-scope constant is visible only after its declaration
            // is reached; earlier constants are available to later initializers.
            self.register_constexpr_global(decl, true)?;
            self.in_decl_order_walk = !matches!(decl, Decl::StructDecl { .. });
            let result = match decl {
                Decl::GlobalVar {
                    name,
                    ty,
                    init,
                    line,
                    col,
                } => {
                    let result = self.analyze_global_var(name.as_str(), ty, init, *line, *col);
                    let is_const = ty.is_const();
                    if result.is_ok() {
                        self.register_pointer_global(decl);
                        if is_const {
                            self.register_constexpr_global(decl, false)?;
                        }
                    }
                    result
                }
                Decl::Function(func) => {
                    self.current_line = func.line;
                    self.current_col = func.col;
                    let deduced = matches!(func.return_type, Type::Auto | Type::DecltypeAuto);
                    let owner = self
                        .friend_body_owners
                        .get(&(func.name.clone(), func.line, func.col))
                        .cloned();
                    let result = match owner {
                        // A friend defined in a class keeps that class's scope.
                        Some(owner) => {
                            self.with_current_class(&owner, |sema| sema.analyze_function(func))
                        }
                        None => self.analyze_function(func),
                    };
                    if result.is_ok() && deduced {
                        self.update_registered_function_return_type(func);
                    }
                    result
                }
                Decl::StaticAssert {
                    condition,
                    message,
                    namespace,
                    line,
                    col,
                } => self.analyze_static_assert(
                    condition,
                    message,
                    namespace,
                    (*line, *col),
                    &all_constants,
                ),
                Decl::StructDecl {
                    name,
                    methods,
                    static_fields,
                    static_asserts,
                    ..
                } => {
                    self.analyze_struct_decl(name, methods, static_fields)?;
                    self.analyze_class_static_asserts(name, static_asserts)
                }
                Decl::Template(decl) => self.analyze_template_declaration(decl),
                _ => Ok(()),
            };
            self.in_decl_order_walk = false;
            result?;
        }
        Ok(())
    }

    fn analyze_struct_decl(
        &mut self,
        name: &str,
        methods: &mut [FunctionDecl],
        static_fields: &[(String, Type, Option<Expr>)],
    ) -> Result<(), CompileError> {
        self.current_class = Some(name.to_string());
        // A static const integral member of a plain class can be
        // used as a non-type template argument. Fold it here, once
        // earlier namespace constants are in scope.
        for sf in static_fields {
            self.fold_static_const_member(name, sf)?;
        }
        for m in methods {
            if !m.template_params.is_empty() {
                continue;
            }
            self.analyze_struct_method(name, m)?;
        }
        self.current_class = None;
        Ok(())
    }

    /// Folds one const static data member into `static_const_values` under
    /// `Owner::member` when its initializer is a valid integral constant
    /// expression. Shared by plain classes and class-template specializations.
    pub(in crate::sema) fn fold_static_const_member(
        &mut self,
        owner: &str,
        sf: &(String, Type, Option<Expr>),
    ) -> Result<(), CompileError> {
        use crate::sema::constexpr::opt_unless_static_assert;
        if !sf.1.is_const() {
            return Ok(());
        }
        let Some(init) = &sf.2 else {
            return Ok(());
        };
        let mut init_clone = init.clone();
        opt_unless_static_assert(self.analyze_expr(&mut init_clone))?;
        let constants = self.static_const_values.clone();
        let value =
            match opt_unless_static_assert(crate::sema::constexpr::eval::eval_constexpr_with_sema(
                &init_clone,
                self,
                Some(&constants),
            ))? {
                Some(value) => Some(value),
                None => opt_unless_static_assert(self.fold_nontype_expression(init))?,
            };
        if let Some(value) = value {
            self.static_const_values
                .insert(format!("{}::{}", owner, sf.0), value);
        }
        Ok(())
    }
}
/// Builds the implicit `this` parameter of a non-static method.
pub(in crate::sema) fn this_param(class: &str, is_const: bool) -> Param {
    let inner = if is_const {
        Type::Const(Box::new(Type::Struct(class.to_string())))
    } else {
        Type::Struct(class.to_string())
    };
    Param {
        name: "this".to_string(),
        ty: Type::Pointer(Box::new(inner)),
        default_val: None,
        is_pack: false,
    }
}

fn synthesized_decl_name(decl: &Decl) -> &str {
    match decl {
        Decl::Function(func) | Decl::FriendFunction { func, .. } => &func.name,
        Decl::GlobalVar { name, .. } | Decl::StructDecl { name, .. } => name,
        _ => "",
    }
}

/// Names of enums declared inside a class member-specification, so their
/// enumerators are registered in the class scope instead of the namespace.
fn collect_class_scope_enums(decl: &Decl, out: &mut HashSet<String>) {
    let nested_structs = match decl {
        Decl::StructDecl { nested_structs, .. } => nested_structs,
        Decl::Template(t) => match &t.kind {
            TemplateKind::Class(c) => &c.nested_structs,
            _ => return,
        },
        _ => return,
    };
    for nested in nested_structs {
        if let Decl::EnumDecl { name, .. } = nested {
            out.insert(name.clone());
        }
        collect_class_scope_enums(nested, out);
    }
}
