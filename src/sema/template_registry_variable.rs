//! Variable template registration and instantiation.

use super::pack_expansion::TemplateArg;
use super::template_deduce::{build_template_arg_map, parse_types_list, split_template_call_name};
use super::*;

type VariableDefinition = (Vec<TemplateParam>, Type, Option<Expr>);
type VariableBindings = HashMap<String, TemplateArg>;

#[derive(Debug, Clone)]
pub(super) struct VariableSpecialization {
    pub(super) pattern: Vec<Type>,
    pub(super) definition: VariableDefinition,
    canonicalized: bool,
}

impl Sema {
    pub(super) fn register_variable_template(
        &mut self,
        name: &str,
        definition: VariableDefinition,
        pattern: Option<&[Type]>,
        pos: (usize, usize),
        member: bool,
    ) -> Result<(), CompileError> {
        let name = QualifiedName::new(name).plain();
        let Some(pattern) = pattern else {
            if definition.0.is_empty() {
                return Err(CompileError::new(
                    "expected a variable template-id",
                    pos.0,
                    pos.1,
                ));
            }
            self.variable_templates.insert(name.to_string(), definition);
            return Ok(());
        };
        let Some((primary, _, _)) = self.variable_templates.get(name) else {
            return Err(CompileError::new(
                format!("variable template '{}' has no primary declaration", name),
                pos.0,
                pos.1,
            ));
        };
        let written_len = pattern.len();
        let mut pattern = if matches!(pattern.last(), Some(Type::PackExpansion(_))) {
            let mut args = pattern.to_vec();
            super::template_defaults::normalize_integral_arguments(primary, &mut args);
            args
        } else {
            super::template_defaults::complete_unresolved_args(name, primary, pattern, pos)?
        };
        super::template_match_order::validate_variable_pattern_kinds(primary, &pattern, pos)?;
        let params = &definition.0;
        if !params.is_empty() {
            let symbolic = params
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        TemplateArg::Type(Type::TypeParam(p.name.clone())),
                    )
                })
                .collect();
            for arg in &mut pattern {
                super::template_subst_func::mark_dependent_nested(&arg.clone(), arg, &symbolic);
            }
            self.validate_variable_partial(&pattern, params, primary, written_len, pos)?;
        }
        let candidate = VariableSpecialization {
            pattern,
            definition,
            canonicalized: false,
        };
        if (member || !candidate.definition.0.is_empty())
            && self
                .variable_specializations
                .get(name)
                .is_some_and(|specs| {
                    specs
                        .iter()
                        .any(|spec| self.equivalent_variable_patterns(spec, &candidate))
                })
        {
            return Err(CompileError::new(
                format!("redefinition of variable template specialization '{name}'"),
                pos.0,
                pos.1,
            ));
        }
        self.variable_specializations
            .entry(name.to_string())
            .or_default()
            .push(candidate);
        Ok(())
    }

    pub(super) fn resolve_explicit_variable_specialization(
        &mut self,
        decl: &TemplateDecl,
    ) -> Result<(), CompileError> {
        let TemplateKind::Variable(name, _, _, Some(written)) = &decl.kind else {
            return Ok(());
        };
        if !decl.params.is_empty() {
            return Ok(());
        }
        let name = QualifiedName::new(name).plain();
        let params = self.variable_templates[name].0.clone();
        let pos = (decl.line, decl.col);
        let context = (!decl.namespace.is_empty()).then(|| format!("{}::", decl.namespace));
        let previous = std::mem::replace(&mut self.current_func_name, context);
        let resolved = self.resolve_variable_args(name, &params, written.clone(), pos);
        self.current_func_name = previous;
        let resolved = resolved?;
        let specs = self.variable_specializations.get_mut(name).ok_or_else(|| {
            CompileError::internal(
                "missing registered variable template specialization",
                pos.0,
                pos.1,
            )
        })?;
        // Registration and the declaration walk visit specializations in source order.
        for spec in specs {
            if !spec.definition.0.is_empty() {
                continue;
            }
            if !spec.canonicalized {
                spec.pattern = resolved;
                spec.canonicalized = true;
                break;
            }
            if spec.pattern == resolved {
                return Err(CompileError::new(
                    format!("redefinition of variable template specialization '{name}'"),
                    pos.0,
                    pos.1,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn register_member_variable_template(
        &mut self,
        decl: &TemplateDecl,
        owner: &str,
        outer: &VariableBindings,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let TemplateKind::Variable(name, original, init, pattern) = &decl.kind else {
            return Ok(());
        };
        let name = format!("{owner}::{}", QualifiedName::new(name).class_short_name());
        let mut ty = super::template_subst::substitute_type(original, outer, None)?;
        super::template_subst_func::mark_dependent_nested(original, &mut ty, outer);
        let mut init = init.clone();
        if let Some(expr) = &mut init {
            super::template_subst::substitute_expr(expr, outer, None)?;
        }
        let mut params = decl.params.clone();
        super::template_defaults::substitute_template_param_defaults(&mut params, outer, None)?;
        let pattern = pattern
            .as_ref()
            .map(|args| {
                args.iter()
                    .map(|arg| super::template_subst::substitute_type(arg, outer, None))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        self.register_variable_template(&name, (params, ty, init), pattern.as_deref(), pos, true)
    }

    pub(super) fn instantiate_variable_template(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        self.resolve_variable_template_use(name, (line, col), false)
    }

    pub(super) fn resolve_variable_template_use(
        &mut self,
        name: &str,
        pos: (usize, usize),
        declaration_only: bool,
    ) -> Result<Option<Type>, CompileError> {
        let (line, col) = pos;
        let Some((base, args_str)) = split_template_call_name(name) else {
            return Ok(None);
        };
        let resolved_base = self.lookup_variable_template_base(base);
        let base = resolved_base.as_str();
        let canonical_base = self.resolve_variable_template_owner(base, (line, col))?;
        let base = canonical_base.as_deref().unwrap_or(base);
        let Some(primary) = self.variable_templates.get(base).cloned() else {
            return Ok(None);
        };
        if let Some((owner, member)) = Self::split_static_member_name(base) {
            self.check_member_access(owner, member, ExprPos::new(line, col))?;
        }
        let known = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect::<Vec<_>>();
        let args = parse_types_list(args_str, &known)?;
        let effective = self.resolve_variable_args(base, &primary.0, args, (line, col))?;
        let canonical = format!(
            "{}<{}>",
            base,
            effective
                .iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ")
        );
        if !self.instantiated_variable_templates.contains(&canonical) {
            self.instantiate_variable_definition(
                base,
                &canonical,
                primary,
                &effective,
                (pos, declaration_only),
            )?;
        }
        // Constant evaluation uses the source spelling. Codegen uses the canonical symbol.
        if let Some(&value) = self.static_const_values.get(&canonical) {
            self.static_const_values.insert(name.to_string(), value);
        }
        let symbol = self.global_vars[&canonical].clone();
        let ty = symbol.ty.clone();
        self.global_vars.insert(name.to_string(), symbol);
        Ok(Some(ty))
    }

    fn lookup_variable_template_base(&self, base: &str) -> String {
        if let Some(global) = base.strip_prefix("::") {
            return QualifiedName::new(global).plain().to_string();
        }
        let resolved = self.resolve_alias_in_qualified_name(base);
        let base = QualifiedName::new(&resolved).plain();
        if !base.contains("::") {
            let mut scope = self.current_func_name.as_deref().unwrap_or_default();
            while let Some((owner, _)) = Self::split_static_member_name(scope) {
                let qualified = format!("{owner}::{base}");
                if self.variable_templates.contains_key(&qualified) {
                    return qualified;
                }
                scope = owner;
            }
            if let Some(target) = self.using_decls.get(base) {
                return QualifiedName::new(target).plain().to_string();
            }
            if !self.variable_templates.contains_key(base) {
                for ns in &self.open_namespaces {
                    let qualified = format!("{ns}::{base}");
                    if self.variable_templates.contains_key(&qualified) {
                        return qualified;
                    }
                }
            }
        }
        base.to_string()
    }

    fn resolve_variable_template_owner(
        &mut self,
        base: &str,
        pos: (usize, usize),
    ) -> Result<Option<String>, CompileError> {
        if self.variable_templates.contains_key(base) {
            return Ok(None);
        }
        let Some((owner, member)) = Self::split_static_member_name(base) else {
            return Ok(None);
        };
        let Some((head, args)) = split_template_call_name(owner) else {
            return Ok(None);
        };
        if !self
            .class_templates
            .contains_key(QualifiedName::new(head).plain())
        {
            return Ok(None);
        }
        let known = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect::<Vec<_>>();
        let mut args = parse_types_list(args, &known)?;
        for arg in &mut args {
            self.resolve_and_instantiate_type(arg, pos.0, pos.1)?;
        }
        let owner = self.instantiate_class_template(head, &args, pos.0, pos.1)?;
        Ok(Some(format!("{owner}::{member}")))
    }

    fn resolve_variable_args(
        &mut self,
        base: &str,
        params: &[TemplateParam],
        mut args: Vec<Type>,
        pos: (usize, usize),
    ) -> Result<Vec<Type>, CompileError> {
        for (i, arg) in args.iter_mut().enumerate() {
            if params
                .get(i)
                .or_else(|| params.last().filter(|p| p.is_pack))
                .is_some_and(|p| p.param_type.is_some())
            {
                self.resolve_bound_nontype_arg(arg, pos)?;
            } else {
                self.resolve_and_instantiate_type(arg, pos.0, pos.1)?;
            }
        }
        self.resolve_template_defaults(base, params, &args, pos)
    }

    fn instantiate_variable_definition(
        &mut self,
        base: &str,
        canonical: &str,
        primary: VariableDefinition,
        args: &[Type],
        (pos, declaration_only): ((usize, usize), bool),
    ) -> Result<(), CompileError> {
        let key = format!("variable {canonical}");
        if self.instantiation_stack.contains(&key) || self.instantiation_stack.len() >= 500 {
            return Err(CompileError::new(
                format!(
                    "recursive or excessively deep variable template instantiation of '{canonical}'"
                ),
                pos.0,
                pos.1,
            ));
        }
        self.instantiation_stack.push(key);
        let result = self
            .select_variable_definition(base, primary, args, pos)
            .and_then(|(definition, bindings)| {
                let original = &definition.1;
                let mut ty = super::template_subst::substitute_type(original, &bindings, None)?;
                super::template_subst_func::mark_dependent_nested(original, &mut ty, &bindings);
                self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)?;
                if declaration_only && !Self::variable_type_requires_initializer(&ty) {
                    // A decltype probe needs a symbol for lookup, but no definition for codegen.
                    self.check_and_complete_var_type(&mut ty, &None, pos.0, pos.1)?;
                    self.global_vars.insert(
                        canonical.to_string(),
                        VarSymbol {
                            name: canonical.to_string(),
                            ty,
                            is_global: true,
                            is_param: false,
                            stack_offset: 0,
                        },
                    );
                    Ok(())
                } else {
                    self.emit_variable_definition(canonical, (ty, definition.2), &bindings, pos)
                }
            });
        self.instantiation_stack.pop();
        result
    }

    fn select_variable_definition(
        &mut self,
        base: &str,
        primary: VariableDefinition,
        args: &[Type],
        pos: (usize, usize),
    ) -> Result<(VariableDefinition, VariableBindings), CompileError> {
        let specs = self
            .variable_specializations
            .get(base)
            .cloned()
            .unwrap_or_default();
        let mut matches = Vec::new();
        for spec in specs {
            let params = &spec.definition.0;
            if params.is_empty() {
                let pattern = if spec.canonicalized {
                    spec.pattern
                } else {
                    self.resolve_variable_args(base, &primary.0, spec.pattern, pos)?
                };
                if pattern == args {
                    return Ok((spec.definition, HashMap::new()));
                }
            } else if let Some(bindings) =
                self.deduce_partial_pattern(&spec.pattern, params, args, pos)?
            {
                matches.push((spec, bindings));
            }
        }
        if matches.is_empty() {
            let bindings = build_template_arg_map(&primary.0, args);
            return Ok((primary, bindings));
        }
        let best = matches.iter().position(|(candidate, _)| {
            matches.iter().all(|(other, _)| {
                std::ptr::eq(candidate, other)
                    || self.pattern_is_more_specialized(
                        (&candidate.pattern, &candidate.definition.0),
                        (&other.pattern, &other.definition.0),
                    )
            })
        });
        let Some(best) = best else {
            return Err(CompileError::new(
                format!("ambiguous partial specializations for variable template '{base}'"),
                pos.0,
                pos.1,
            ));
        };
        let (spec, bindings) = matches.swap_remove(best);
        Ok((spec.definition, bindings))
    }

    fn variable_type_requires_initializer(ty: &Type) -> bool {
        match ty {
            Type::Auto | Type::Array(_, crate::ast::types::UNBOUNDED_ARRAY) => true,
            Type::Const(inner)
            | Type::Pointer(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner) => Self::variable_type_requires_initializer(inner),
            _ => false,
        }
    }

    fn emit_variable_definition(
        &mut self,
        name: &str,
        (mut ty, mut init): (Type, Option<Expr>),
        mapping: &VariableBindings,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let (line, col) = pos;
        let saved_pos = (self.current_line, self.current_col);
        let saved_evaluation = std::mem::take(&mut self.in_decltype_operand);
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_context = self.current_func_name.replace(name.to_string());
        let owner = Self::split_static_member_name(name)
            .map(|(owner, _)| owner)
            .filter(|owner| self.struct_layouts.contains_key(*owner))
            .map(str::to_string);
        let saved_class = std::mem::replace(&mut self.current_class, owner);
        let result = (|| {
            if let Some(expr) = &mut init {
                super::template_subst::substitute_expr(expr, mapping, None)?;
            }
            self.analyze_global_var(name, &mut ty, &mut init, line, col)
        })();
        (self.current_line, self.current_col) = saved_pos;
        self.in_decltype_operand = saved_evaluation;
        self.scopes = saved_scopes;
        self.current_func_name = saved_context;
        self.current_class = saved_class;
        result?;
        let value = init
            .as_ref()
            .filter(|_| ty.is_const() && ty.is_integer())
            .and_then(|expr| {
                super::constexpr_eval::eval_constexpr_with_sema(
                    expr,
                    self,
                    Some(&self.static_const_values),
                )
                .ok()
            })
            .map(|value| {
                super::constexpr_eval::convert_integral_constant(value, &ty, &self.struct_sizes)
            });
        if let Some(value) = value {
            self.static_const_values.insert(name.to_string(), value);
        }
        self.synthesized_decls.push(Decl::GlobalVar {
            name: name.to_string(),
            ty,
            init,
            line,
            col,
        });
        self.instantiated_variable_templates
            .insert(name.to_string());
        Ok(())
    }
}
