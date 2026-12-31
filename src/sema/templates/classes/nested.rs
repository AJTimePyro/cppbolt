use crate::ast::decl::{Decl, FunctionDecl, StructFieldDecl};
use crate::ast::template::{TemplateClass, TemplateDecl, TemplateKind, TemplateParam};
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::name::QualifiedName;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::substitution::{substitute_function, substitute_type};
use crate::sema::*;

struct NestedStructParams<'a> {
    name: &'a str,
    nested_inst_name: &'a str,
    is_class: bool,
    base_classes: &'a [String],
    base_virtual: &'a [bool],
    fields: &'a [StructFieldDecl],
    methods: &'a [FunctionDecl],
    private_members: &'a [String],
    protected_members: &'a [String],
    mutable_members: &'a [String],
    inherited_ctor_bases: &'a [String],
    using_members: &'a [crate::ast::UsingMemberDecl],
    nested_structs: &'a [Decl],
    static_asserts: &'a [StaticAssertDecl],
    mapping: &'a HashMap<String, TemplateArg>,
    pos: (usize, usize),
}

struct NestedTemplateParams<'a> {
    inner_tmpl: &'a TemplateClass,
    inner_params: &'a [TemplateParam],
    inst_name: &'a str,
    mapping: &'a HashMap<String, TemplateArg>,
    pos: (usize, usize),
}

impl Sema {
    pub(in crate::sema) fn register_instantiation_nested_and_aliases(
        &mut self,
        template_class: &TemplateClass,
        inst_name: &str,
        mapping: &mut HashMap<String, TemplateArg>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let (line, col) = pos;
        Self::map_nested_names(
            &template_class.name,
            &template_class.nested_structs,
            inst_name,
            mapping,
        );
        self.register_instantiated_alias_templates(template_class, inst_name, mapping)?;
        self.populate_instantiation_member_aliases(template_class, inst_name, mapping, line, col)
    }

    fn map_nested_names(
        template_name: &str,
        nested_structs: &[Decl],
        inst_name: &str,
        mapping: &mut HashMap<String, TemplateArg>,
    ) {
        let plain_tmpl = QualifiedName::new(template_name).plain();
        for nested in nested_structs {
            let nested_name = match nested {
                Decl::StructDecl { name, .. } => Some(name.as_str()),
                Decl::Template(TemplateDecl {
                    kind: TemplateKind::Class(inner_tmpl),
                    ..
                }) => Some(inner_tmpl.name.as_str()),
                _ => None,
            };
            if let Some(name) = nested_name {
                let short = name.rsplit_once("::").map(|(_, s)| s).unwrap_or(name);
                let inst_nested = format!("{}::{}", inst_name, short);
                let inst_ty = Type::Struct(inst_nested.clone());
                mapping.insert(short.to_string(), TemplateArg::Type(inst_ty.clone()));
                mapping.insert(name.to_string(), TemplateArg::Type(inst_ty.clone()));
                mapping.insert(
                    format!("{}::{}", plain_tmpl, short),
                    TemplateArg::Type(inst_ty),
                );
            }
        }
    }

    pub(in crate::sema) fn prepare_instantiation_mapping(
        &mut self,
        template_class: &TemplateClass,
        template_params: &[TemplateParam],
        args: &[Type],
        inst_name: &str,
        pos: (usize, usize),
    ) -> Result<HashMap<String, TemplateArg>, CompileError> {
        let mut mapping = crate::sema::templates::deduction::arguments::build_template_arg_map(
            template_params,
            args,
        );
        self.register_instantiation_nested_and_aliases(
            template_class,
            inst_name,
            &mut mapping,
            pos,
        )?;
        Ok(mapping)
    }

    pub(in crate::sema) fn instantiate_nested_structs(
        &mut self,
        nested_structs: &[Decl],
        inst_name: &str,
        mapping: &HashMap<String, TemplateArg>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        for nested in nested_structs {
            match nested {
                Decl::StructDecl { name, .. } => {
                    let short = name.rsplit_once("::").map_or(name.as_str(), |(_, s)| s);
                    let nested_inst_name = format!("{inst_name}::{short}");
                    if !self.struct_layouts.contains_key(&nested_inst_name) {
                        self.instantiate_nested_struct_decl(
                            nested,
                            &nested_inst_name,
                            mapping,
                            pos,
                        )?;
                    }
                }
                Decl::Template(TemplateDecl {
                    params: inner_params,
                    kind: TemplateKind::Class(inner_tmpl),
                    ..
                }) => self.instantiate_single_nested_template(NestedTemplateParams {
                    inner_tmpl,
                    inner_params,
                    inst_name,
                    mapping,
                    pos,
                })?,
                Decl::Template(decl) if matches!(decl.kind, TemplateKind::Variable(..)) => {
                    self.register_member_variable_template(decl, inst_name, mapping, pos)?;
                }
                Decl::Template(decl)
                    if matches!(decl.kind, TemplateKind::OutOfClassVariable { .. }) =>
                {
                    self.instantiate_out_of_class_variable_decl(decl, inst_name, mapping, pos)?;
                }
                Decl::EnumDecl {
                    name,
                    is_scoped,
                    variants,
                    ..
                } => self.register_instantiated_class_enum(inst_name, name, *is_scoped, variants),
                _ => {}
            }
        }
        Ok(())
    }

    fn instantiate_nested_struct_decl(
        &mut self,
        nested: &Decl,
        nested_inst_name: &str,
        mapping: &HashMap<String, TemplateArg>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let Decl::StructDecl {
            name,
            is_class,
            base_classes,
            base_virtual,
            fields,
            methods,
            private_members,
            protected_members,
            mutable_members,
            inherited_ctor_bases,
            using_members,
            nested_structs,
            static_asserts,
            ..
        } = nested
        else {
            return Ok(());
        };
        self.instantiate_single_nested_struct(NestedStructParams {
            name,
            nested_inst_name,
            is_class: *is_class,
            base_classes,
            base_virtual,
            fields,
            methods,
            private_members,
            protected_members,
            mutable_members,
            inherited_ctor_bases,
            using_members,
            nested_structs,
            static_asserts,
            mapping,
            pos,
        })
    }

    fn instantiate_single_nested_template(
        &mut self,
        p: NestedTemplateParams<'_>,
    ) -> Result<(), CompileError> {
        let short_name = p
            .inner_tmpl
            .name
            .rsplit_once("::")
            .map(|(_, s)| s)
            .unwrap_or(&p.inner_tmpl.name);
        let nested_tmpl_name = format!("{}::{}", p.inst_name, short_name);
        let target_ty = Type::Struct(nested_tmpl_name.clone());
        let injected = Some((p.inner_tmpl.name.as_str(), &target_ty));

        let (subst_fields, subst_methods, subst_static_fields) =
            crate::sema::templates::variables::members::substitute_template_class_members(
                p.inner_tmpl,
                p.mapping,
                injected,
            )?;

        let nested_structs = crate::sema::templates::variables::members::substitute_nested_decls(
            &p.inner_tmpl.nested_structs,
            p.inner_params,
            p.mapping,
            injected,
        )?;
        let subst_inner_tmpl = TemplateClass {
            name: nested_tmpl_name.clone(),
            pattern_args: None,
            is_class: p.inner_tmpl.is_class,
            is_final: p.inner_tmpl.is_final,
            base_classes: p.inner_tmpl.base_classes.clone(),
            base_access: p.inner_tmpl.base_access.clone(),
            base_virtual: p.inner_tmpl.base_virtual.clone(),
            fields: subst_fields,
            methods: subst_methods,
            friends: Vec::new(),
            static_fields: subst_static_fields,
            private_members: p.inner_tmpl.private_members.clone(),
            protected_members: p.inner_tmpl.protected_members.clone(),
            mutable_members: p.inner_tmpl.mutable_members.clone(),
            inherited_ctor_bases: p.inner_tmpl.inherited_ctor_bases.clone(),
            using_members: crate::sema::templates::substitution::substitute_using_members(
                &p.inner_tmpl.using_members,
                p.mapping,
                injected,
            )?,
            nested_structs,
            member_aliases: p.inner_tmpl.member_aliases.clone(),
            friend_types: Vec::new(),
            static_asserts: p.inner_tmpl.static_asserts.clone(),
            alignment: p.inner_tmpl.alignment.clone(),
        };

        let mut params = p.inner_params.to_vec();
        crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
            &mut params,
            p.mapping,
            injected,
        )?;
        self.class_templates.insert(
            nested_tmpl_name.clone(),
            (subst_inner_tmpl.clone(), params.clone()),
        );
        let plain_nested = QualifiedName::new(&nested_tmpl_name).plain().to_string();
        if plain_nested != nested_tmpl_name {
            self.class_templates
                .insert(plain_nested, (subst_inner_tmpl, params));
        }
        self.re_register_nested_template_aliases(&p, &nested_tmpl_name);
        Ok(())
    }

    /// Member aliases of a nested template stay registered under the
    /// uninstantiated `Outer::Inner::alias` name until its own arguments are
    /// known. Re-register them under `Outer<T>::Inner::alias` so that
    /// instantiating `Inner<U>` can substitute U into them.
    fn re_register_nested_template_aliases(
        &mut self,
        p: &NestedTemplateParams<'_>,
        nested_tmpl_name: &str,
    ) {
        let (line, col) = p.pos;
        self.register_instantiated_member_aliases(
            &p.inner_tmpl.name,
            nested_tmpl_name,
            p.mapping,
            line,
            col,
        );
    }

    /// Resolves a class-template name to its declaration, parameters and the
    /// key that matched. Callers that name a specialization must use the
    /// matched key: `N` found in the scope of `A<int>` is `A<int>::N`, and the
    /// specialization is `A<int>::N<Args>`, never a bare `N<Args>`.
    pub(in crate::sema) fn resolve_class_template(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<(TemplateClass, Vec<TemplateParam>, String), CompileError> {
        if !self.class_templates.contains_key(name)
            && let Some((owner, member)) = name.rsplit_once("::")
            && let Ok(Some(effective)) = self.ensure_class_instantiated(owner, line, col)
        {
            let rewritten = format!("{effective}::{member}");
            if let Some((template_class, params)) = self.class_templates.get(&rewritten).cloned() {
                return Ok((template_class, params, rewritten));
            }
        }
        if !self.class_templates.contains_key(name)
            && let Some(cls) = &self.current_class
        {
            // A name used in a nested class may be declared by any enclosing
            // class, so try each enclosing scope from the innermost out
            // ([basic.scope.class]/1). `parent` ignores `::` inside template
            // arguments.
            let mut scope = Some(cls.clone());
            while let Some(current) = scope {
                let scoped = format!("{}::{}", current, name);
                if let Some((template_class, params)) = self.class_templates.get(&scoped).cloned() {
                    return Ok((template_class, params, scoped));
                }
                scope = QualifiedName::new(&current).parent();
            }
        }
        if let Some((template_class, params)) = self.class_templates.get(name).cloned() {
            return Ok((template_class, params, name.to_string()));
        }
        let plain = QualifiedName::new(name).plain();
        if let Some((template_class, params)) = self.class_templates.get(plain).cloned() {
            return Ok((template_class, params, plain.to_string()));
        }
        Err(
            CompileError::new(format!("Template '{}' not found", name), line, col).with_kind(
                if name.contains("::") {
                    crate::diagnostics::ErrorKind::Substitution
                } else {
                    crate::diagnostics::ErrorKind::Semantic
                },
            ),
        )
    }

    fn substitute_nested_fields(
        &mut self,
        fields: &[StructFieldDecl],
        arg_map: &HashMap<String, TemplateArg>,
        injected: Option<(&str, &Type)>,
        (line, col): (usize, usize),
    ) -> Result<Vec<StructFieldDecl>, CompileError> {
        let mut out = Vec::with_capacity(fields.len());
        for (fname, fty, finit) in fields {
            let mut ty = substitute_type(fty, arg_map, injected)?;
            self.resolve_and_instantiate_type(&mut ty, line, col)?;
            self.complete_object_type(&mut ty, line, col)?;
            let mut init = finit.clone();
            if let Some((init_expr, _, _)) = &mut init {
                crate::sema::templates::substitution::substitute_expr(
                    init_expr, arg_map, injected,
                )?;
            }
            out.push((fname.clone(), ty, init));
        }
        Ok(out)
    }

    fn substitute_nested_methods(
        &mut self,
        methods: &[FunctionDecl],
        arg_map: &HashMap<String, TemplateArg>,
        injected: Option<(&str, &Type)>,
        (line, col): (usize, usize),
    ) -> Result<Vec<FunctionDecl>, CompileError> {
        let mut out = Vec::with_capacity(methods.len());
        for m in methods {
            let mut sm = substitute_function(m, arg_map, injected, None)?;
            if sm.template_params.is_empty() {
                self.resolve_and_instantiate_type(&mut sm.return_type, line, col)?;
                for param in &mut sm.params {
                    self.resolve_and_instantiate_type(&mut param.ty, line, col)?;
                }
            }
            out.push(sm);
        }
        Ok(out)
    }

    /// Synthesizes the lifecycle of a nested instantiation and computes its
    /// layout.
    fn layout_nested_struct(
        &mut self,
        p: &NestedStructParams<'_>,
        fields: &[StructFieldDecl],
        methods: &mut Vec<FunctionDecl>,
    ) -> Result<(), CompileError> {
        let (line, col) = p.pos;
        self.synthesize_instantiation_lifecycle(
            p.nested_inst_name,
            p.base_classes,
            fields,
            methods,
            true,
        );
        self.compute_struct_layout(RecordLayout {
            name: p.nested_inst_name,
            is_class: p.is_class,
            is_final: false,
            base_classes: p.base_classes,
            base_access: &[],
            base_virtual: p.base_virtual,
            fields,
            methods,
            private_members: p.private_members,
            protected_members: p.protected_members,
            mutable_members: p.mutable_members,
            line,
            col,
            alignment: None,
        })
    }

    /// Builds the substituted declaration of one nested instantiation.
    fn build_nested_struct_decl(
        &mut self,
        p: &NestedStructParams<'_>,
        fields: Vec<StructFieldDecl>,
        methods: Vec<FunctionDecl>,
    ) -> Result<Decl, CompileError> {
        let (line, col) = p.pos;
        Ok(Decl::StructDecl {
            name: p.nested_inst_name.to_string(),
            is_class: p.is_class,
            is_final: false,
            base_classes: p.base_classes.to_vec(),
            base_access: Vec::new(),
            base_virtual: vec![false; p.base_classes.len()],
            fields,
            methods,
            static_fields: Vec::new(),
            private_members: p.private_members.to_vec(),
            protected_members: p.protected_members.to_vec(),
            mutable_members: p.mutable_members.to_vec(),
            inherited_ctor_bases:
                crate::sema::templates::substitution::alignment::substitute_base_classes(
                    p.inherited_ctor_bases,
                    p.mapping,
                    line,
                    col,
                )?,
            using_members: crate::sema::templates::substitution::substitute_using_members(
                p.using_members,
                p.mapping,
                None,
            )?,
            nested_structs: Vec::new(),
            static_asserts: Vec::new(),
            friend_types: Vec::new(),
            alignment: None,
            is_forward: false,
            line,
            col,
        })
    }

    fn instantiate_single_nested_struct(
        &mut self,
        p: NestedStructParams<'_>,
    ) -> Result<(), CompileError> {
        let (line, col) = p.pos;
        let target_ty = Type::Struct(p.nested_inst_name.to_string());
        let injected = Some((p.name, &target_ty));
        let mut mapping = p.mapping.clone();
        Self::map_nested_names(p.name, p.nested_structs, p.nested_inst_name, &mut mapping);
        let arg_map = &mapping;
        self.instantiate_nested_structs(p.nested_structs, p.nested_inst_name, arg_map, p.pos)?;
        self.register_instantiated_member_aliases(p.name, p.nested_inst_name, arg_map, line, col);

        // Members of the nested class are looked up in its own scope and in
        // the enclosing class scopes, so substitute them with the
        // instantiated nested class active ([basic.scope.class]/1).
        let nested_name = p.nested_inst_name.to_string();
        let (subst_fields, subst_methods) = self.with_current_class(&nested_name, |sema| {
            let fields = sema.substitute_nested_fields(p.fields, arg_map, injected, (line, col))?;
            let methods =
                sema.substitute_nested_methods(p.methods, arg_map, injected, (line, col))?;
            Ok::<_, CompileError>((fields, methods))
        })?;

        let mut methods_for_layout = subst_methods.clone();
        self.layout_nested_struct(&p, &subst_fields, &mut methods_for_layout)?;

        let all_methods = std::mem::take(&mut methods_for_layout);
        let subst_decl = self.build_nested_struct_decl(&p, subst_fields, subst_methods)?;

        let subst_static_asserts = crate::sema::templates::substitution::substitute_static_asserts(
            p.static_asserts,
            arg_map,
            injected,
            Some(self),
            (line, col),
        )?;
        self.synthesized_decls.push(subst_decl);
        self.setup_instantiated_methods(p.nested_inst_name, all_methods)?;
        self.analyze_class_static_asserts(p.nested_inst_name, &subst_static_asserts)?;
        Ok(())
    }
}
