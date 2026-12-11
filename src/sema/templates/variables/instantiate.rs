//! Variable template registration and instantiation.

use crate::sema::constexpr::eval::convert_integral_constant;
use crate::sema::constexpr::eval::eval_constexpr_with_sema;
use crate::sema::templates::deduction::arguments::{
    build_template_arg_map, split_template_call_name,
};
use crate::sema::templates::deduction::defaults::complete_unresolved_args;
use crate::sema::templates::deduction::defaults::normalize_integral_arguments;
use crate::sema::templates::deduction::defaults::substitute_template_param_defaults;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::specialization::ordering::validate_variable_pattern_kinds;
use crate::sema::templates::substitution::functions::mark_dependent_nested;
use crate::sema::templates::substitution::substitute_expr;
use crate::sema::templates::substitution::substitute_type;
use crate::sema::*;

pub(in crate::sema) type VariableDefinition = (Vec<TemplateParam>, Type, Option<Expr>);
type VariableBindings = HashMap<String, TemplateArg>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) enum VariableInstantiation {
    ImplicitDefinition,
    DeclarationOnly,
    ExplicitDefinition,
}

#[derive(Debug, Clone)]
pub(in crate::sema) struct VariableSpecialization {
    pub(in crate::sema) pattern: Vec<Type>,
    pub(in crate::sema) definition: VariableDefinition,
    canonicalized: bool,
}

impl Sema {
    pub(in crate::sema) fn register_variable_template(
        &mut self,
        name: &str,
        definition: VariableDefinition,
        pattern: Option<&[Type]>,
        pos: (usize, usize),
        member: bool,
    ) -> Result<(), CompileError> {
        let name = QualifiedName::new(name).plain();
        let Some(pattern) = pattern else {
            return self.register_primary_variable_template(name, definition, pos, member);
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
            normalize_integral_arguments(primary, &mut args);
            args
        } else {
            complete_unresolved_args(name, primary, pattern, pos)?
        };
        validate_variable_pattern_kinds(primary, &pattern, pos)?;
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
                mark_dependent_nested(&arg.clone(), arg, &symbolic);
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

    pub(in crate::sema) fn resolve_explicit_variable_specialization(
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
        let pos = (decl.line, decl.col);
        let base = self.lookup_variable_template_base(name);
        let canonical_base = self.resolve_variable_template_owner(&base, pos)?;
        let canonical_base = canonical_base.as_deref().unwrap_or(&base).to_string();
        let Some((params, _, _)) = self.variable_templates.get(&canonical_base).cloned() else {
            return Ok(());
        };
        let context = (!decl.namespace.is_empty()).then(|| format!("{}::", decl.namespace));
        let previous = std::mem::replace(&mut self.current_func_name, context);
        let resolved = self.resolve_variable_args(&canonical_base, &params, written.clone(), pos);
        self.current_func_name = previous;
        let resolved = resolved?;
        let canonical = format!(
            "{canonical_base}<{}>",
            resolved
                .iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ")
        );
        if self.decl_instantiated_variables.contains(&canonical) {
            return Err(CompileError::new(
                format!("explicit specialization of '{canonical}' after instantiation"),
                pos.0,
                pos.1,
            ));
        }
        let specs = self
            .variable_specializations
            .get_mut(&canonical_base)
            .ok_or_else(|| {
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

    pub(in crate::sema) fn register_member_variable_template(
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
        let mut ty = substitute_type(original, outer, None)?;
        mark_dependent_nested(original, &mut ty, outer);
        let mut init = init.clone();
        if let Some(expr) = &mut init {
            substitute_expr(expr, outer, None)?;
        }
        let mut params = decl.params.clone();
        substitute_template_param_defaults(&mut params, outer, None)?;
        let pattern = pattern
            .as_ref()
            .map(|args| {
                args.iter()
                    .map(|arg| substitute_type(arg, outer, None))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        self.register_variable_template(&name, (params, ty, init), pattern.as_deref(), pos, true)
    }

    pub(in crate::sema) fn instantiate_variable_template(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        self.resolve_variable_template_use(name, (line, col), false)
    }

    pub(in crate::sema) fn resolve_variable_template_use(
        &mut self,
        name: &str,
        pos: (usize, usize),
        declaration_only: bool,
    ) -> Result<Option<Type>, CompileError> {
        let Some((base, args_str)) = split_template_call_name(name) else {
            return Ok(None);
        };
        let Some((canonical, ty)) = self.instantiate_variable_template_id(
            base,
            |sema| sema.parse_variable_template_arguments(args_str),
            pos,
            if declaration_only {
                VariableInstantiation::DeclarationOnly
            } else {
                VariableInstantiation::ImplicitDefinition
            },
        )?
        else {
            return Ok(None);
        };
        if let Some(&value) = self.static_const_values.get(&canonical) {
            self.static_const_values.insert(name.to_string(), value);
        }
        self.global_vars
            .insert(name.to_string(), self.global_vars[&canonical].clone());
        Ok(Some(ty))
    }

    pub(in crate::sema) fn instantiate_variable_template_id(
        &mut self,
        base: &str,
        args: impl FnOnce(&Sema) -> Result<Vec<Type>, CompileError>,
        pos: (usize, usize),
        kind: VariableInstantiation,
    ) -> Result<Option<(String, Type)>, CompileError> {
        let (line, col) = pos;
        let resolved_base = self.lookup_variable_template_base(base);
        let base = resolved_base.as_str();
        let canonical_base = self.resolve_variable_template_owner(base, (line, col))?;
        let base = canonical_base.as_deref().unwrap_or(base);
        let Some(primary) = self.variable_templates.get(base).cloned() else {
            return Ok(None);
        };
        if kind == VariableInstantiation::ExplicitDefinition {
            if primary
                .0
                .first()
                .is_some_and(|param| (param.line, param.col) >= pos)
            {
                return Err(CompileError::new(
                    format!("explicit instantiation precedes the declaration of '{base}'"),
                    line,
                    col,
                ));
            }
        } else if let Some((owner, member)) = Self::split_static_member_name(base) {
            self.check_member_access(owner, member, ExprPos::new(line, col))?;
        }
        let effective = self.resolve_variable_args(base, &primary.0, args(self)?, pos)?;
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
                (pos, kind == VariableInstantiation::DeclarationOnly),
            )?;
        }
        let ty = self.global_vars[&canonical].ty.clone();
        if self.in_decl_order_walk
            && !self.speculating
            && (kind != VariableInstantiation::DeclarationOnly
                || self.instantiated_variable_templates.contains(&canonical))
        {
            self.decl_instantiated_variables.insert(canonical.clone());
        }
        Ok(Some((canonical, ty)))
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
                let mut ty = substitute_type(original, &bindings, None)?;
                mark_dependent_nested(original, &mut ty, &bindings);
                self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)?;
                if declaration_only && !Self::variable_type_requires_initializer(&ty) {
                    // Unevaluated operands need a lookup symbol without emitting a definition.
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
                    return Ok((spec.definition, HashMap::default()));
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
        let saved_evaluation = std::mem::take(&mut self.unevaluated_operand);
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_context = self.current_func_name.replace(name.to_string());
        let owner = Self::split_static_member_name(name)
            .map(|(owner, _)| owner)
            .filter(|owner| self.struct_layouts.contains_key(*owner))
            .map(str::to_string);
        let saved_class = std::mem::replace(&mut self.current_class, owner);
        let result = (|| {
            if let Some(expr) = &mut init {
                substitute_expr(expr, mapping, None)?;
            }
            self.analyze_global_var(name, &mut ty, &mut init, line, col)
        })();
        (self.current_line, self.current_col) = saved_pos;
        self.unevaluated_operand = saved_evaluation;
        self.scopes = saved_scopes;
        self.current_func_name = saved_context;
        self.current_class = saved_class;
        result?;
        let value = init
            .as_ref()
            .filter(|_| ty.is_const() && ty.is_integer())
            .and_then(|expr| {
                eval_constexpr_with_sema(expr, self, Some(&self.static_const_values)).ok()
            })
            .map(|value| convert_integral_constant(value, &ty, &self.struct_sizes));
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
