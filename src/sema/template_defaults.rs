use super::pack_expansion::TemplateArg;
use super::template_deduce::bind_template_arg;
use super::*;
use crate::diagnostics::{SubstitutionFailure, TemplateFailure};

pub(super) fn complete_template_args<F>(
    name: &str,
    template_params: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
    mut resolve: F,
) -> Result<Vec<Type>, CompileError>
where
    F: FnMut(&TemplateParam, &Type, &HashMap<String, TemplateArg>) -> Result<Type, CompileError>,
{
    let has_pack = template_params.last().is_some_and(|p| p.is_pack);
    let non_pack_params = if has_pack {
        &template_params[..template_params.len().saturating_sub(1)]
    } else {
        template_params
    };
    let min_args = non_pack_params
        .iter()
        .take_while(|p| p.default_type.is_none())
        .count();
    if args.len() < min_args || (!has_pack && args.len() > template_params.len()) {
        let expected_str = if !has_pack && min_args == template_params.len() {
            format!("{}", template_params.len())
        } else {
            format!("at least {}", min_args)
        };
        return Err(CompileError::new(
            format!(
                "wrong number of template arguments for '{}': expected {}, found {}",
                name,
                expected_str,
                args.len()
            ),
            pos.0,
            pos.1,
        ));
    }

    let mut result = args.to_vec();
    normalize_integral_arguments(template_params, &mut result);
    let mut mapping = HashMap::new();
    for (param, arg) in non_pack_params.iter().zip(&result) {
        mapping.insert(param.name.clone(), bind_template_arg(param, arg));
    }
    for param in non_pack_params.iter().skip(args.len()) {
        let Some(def_ty) = param.default_type.as_ref() else {
            return Err(CompileError::new(
                format!(
                    "missing default argument for template parameter '{}'",
                    param.name
                ),
                pos.0,
                pos.1,
            ));
        };
        let mut subst_ty = resolve(param, def_ty, &mapping)?;
        normalize_integral_argument(param, &mut subst_ty);
        mapping.insert(param.name.clone(), bind_template_arg(param, &subst_ty));
        result.push(subst_ty);
    }
    Ok(result)
}

pub(super) fn normalize_integral_arguments(params: &[TemplateParam], args: &mut [Type]) {
    for (index, arg) in args.iter_mut().enumerate() {
        if let Some(param) = params
            .get(index)
            .or_else(|| params.last().filter(|p| p.is_pack))
        {
            normalize_integral_argument(param, arg);
        }
    }
}

fn normalize_integral_argument(param: &TemplateParam, arg: &mut Type) {
    if let Type::TypedNonType(value, _) = arg
        && param
            .param_type
            .as_ref()
            .is_some_and(|ty| !matches!(ty.strip_const(), Type::Auto | Type::Enum(_)))
    {
        *arg = Type::NonType(*value);
    }
}

pub(super) fn complete_unresolved_args(
    name: &str,
    params: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
) -> Result<Vec<Type>, CompileError> {
    complete_template_args(name, params, args, pos, |_, default, mapping| {
        super::template_subst::substitute_type(default, mapping, None)
    })
}

impl Sema {
    pub(super) fn deduce_with_explicit_args(
        &mut self,
        params: &[TemplateParam],
        decl: &FunctionDecl,
        explicit_args: &[Type],
        call_args: (&[Type], &[Expr]),
        pos: ExprPos,
    ) -> Result<HashMap<String, TemplateArg>, CompileError> {
        let mut explicit_args = explicit_args.to_vec();
        let pack = params.iter().position(|param| param.is_pack);
        if pack.is_none() && explicit_args.len() > params.len() {
            return Err(CompileError::new(
                format!(
                    "too many explicit template arguments: expected at most {}, found {}",
                    params.len(),
                    explicit_args.len()
                ),
                pos.line,
                pos.col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Substitution));
        }
        let mut earlier = HashMap::new();
        for (index, arg) in explicit_args.iter_mut().enumerate() {
            let index = index.min(pack.unwrap_or(index));
            if let Some(param) = params.get(index) {
                if let Some(expected) = param.template_params.as_deref() {
                    let expected = substitute_formal_template_params(expected, &earlier)?;
                    self.resolve_template_head_argument(&expected, arg, (pos.line, pos.col))?;
                } else if param.param_type.is_some() {
                    self.resolve_bound_nontype_arg(arg, (pos.line, pos.col))?;
                    if let Some(param_ty) = &param.param_type {
                        let resolved_ty =
                            super::template_subst::substitute_type(param_ty, &earlier, None)?;
                        super::template_deduce::validate_nontype_narrowing(
                            &resolved_ty,
                            arg,
                            &self.struct_sizes,
                            (pos.line, pos.col),
                        )?;
                    }
                    normalize_integral_argument(param, arg);
                } else {
                    self.resolve_and_instantiate_type(arg, pos.line, pos.col)?;
                    self.validate_explicit_type_argument(arg, (pos.line, pos.col))?;
                }
                if !param.is_pack {
                    earlier.insert(param.name.clone(), bind_template_arg(param, arg));
                }
            }
        }
        super::template_deduce::deduce_template_arguments(
            (params, self),
            decl,
            &explicit_args,
            call_args,
            pos,
        )
    }

    pub(super) fn fill_deduced_defaults(
        &mut self,
        name: &str,
        params: &[TemplateParam],
        mapping: &mut HashMap<String, TemplateArg>,
        pos: ExprPos,
    ) -> Result<(), TemplateFailure> {
        // Deduction can bind later parameters, but a default sees only preceding ones.
        let mut earlier = HashMap::new();
        let nttp_types: HashMap<String, Type> = params
            .iter()
            .filter_map(|p| p.param_type.as_ref().map(|ty| (p.name.clone(), ty.clone())))
            .collect();
        let saved_identity = self.current_template_identity.take();
        if let Some((func, _)) = self
            .function_templates
            .get(name)
            .and_then(|v| v.iter().find(|(_, p)| p.len() == params.len()))
        {
            self.current_template_identity =
                Some(super::template_registry::function_template_identity(
                    &func.name, func.line, func.col,
                ));
        }
        let result = (|| {
            for param in params {
                if let Some(bound) = mapping.get(&param.name) {
                    earlier.insert(param.name.clone(), bound.clone());
                    continue;
                }
                let binding = if param.is_pack {
                    TemplateArg::TypePack(Vec::new())
                } else if let Some(default) = &param.default_type {
                    let previous = self.current_func_name.replace(name.to_string());
                    let arg = self.evaluate_template_default(
                        param,
                        default,
                        &earlier,
                        &nttp_types,
                        (pos.line, pos.col),
                    );
                    self.current_func_name = previous;
                    let mut arg = arg.map_err(|error| {
                        if error.kind == crate::diagnostics::ErrorKind::Substitution {
                            SubstitutionFailure::new(error.message, pos.line, pos.col).into()
                        } else {
                            TemplateFailure::Hard(error)
                        }
                    })?;
                    normalize_integral_argument(param, &mut arg);
                    bind_template_arg(param, &arg)
                } else {
                    return Err(SubstitutionFailure::new(
                        format!("could not deduce template argument for '{}'", param.name),
                        pos.line,
                        pos.col,
                    )
                    .into());
                };
                earlier.insert(param.name.clone(), binding.clone());
                mapping.insert(param.name.clone(), binding);
            }
            Ok(())
        })();
        self.current_template_identity = saved_identity;
        result
    }

    pub(super) fn resolve_template_defaults(
        &mut self,
        name: &str,
        params: &[TemplateParam],
        args: &[Type],
        pos: (usize, usize),
    ) -> Result<Vec<Type>, CompileError> {
        let mut effective =
            if args.len() >= params.len() || params[args.len()].default_type.is_none() {
                super::template_deduce::fill_default_template_args(name, params, args, pos)?
            } else {
                self.evaluate_missing_template_arguments(name, params, args, pos)?
            };
        let mut earlier = HashMap::new();
        for (index, arg) in effective.iter_mut().take(args.len()).enumerate() {
            if let Some(param) = params
                .get(index)
                .or_else(|| params.last().filter(|p| p.is_pack))
            {
                if let Some(expected) = param.template_params.as_deref() {
                    let expected = substitute_formal_template_params(expected, &earlier)?;
                    self.resolve_template_head_argument(&expected, arg, pos)?;
                } else if param.param_type.is_none() {
                    self.validate_explicit_type_argument(arg, pos)?;
                }
                if !param.is_pack {
                    earlier.insert(param.name.clone(), bind_template_arg(param, arg));
                }
            }
        }
        Ok(effective)
    }

    fn evaluate_missing_template_arguments(
        &mut self,
        name: &str,
        params: &[TemplateParam],
        args: &[Type],
        pos: (usize, usize),
    ) -> Result<Vec<Type>, CompileError> {
        let key = format!("defaults {name}<{args:?}>");
        if self.instantiation_stack.contains(&key) || self.instantiation_stack.len() >= 500 {
            return Err(CompileError::new(
                format!("recursive or excessively deep template defaults for '{name}'"),
                pos.0,
                pos.1,
            ));
        }
        self.instantiation_stack.push(key);
        let previous = self.current_func_name.replace(name.to_string());
        // A default argument is part of the template definition, so calls in
        // it see only the overloads visible where the template was declared.
        let saved_identity = self.current_template_identity.take();
        if let Some((func, _)) = self
            .function_templates
            .get(name)
            .and_then(|v| v.iter().find(|(_, p)| p.len() == params.len()))
        {
            self.current_template_identity =
                Some(super::template_registry::function_template_identity(
                    &func.name, func.line, func.col,
                ));
        }
        let nttp_types: HashMap<String, Type> = params
            .iter()
            .filter_map(|p| p.param_type.as_ref().map(|ty| (p.name.clone(), ty.clone())))
            .collect();
        let result = complete_template_args(name, params, args, pos, |param, default, mapping| {
            self.evaluate_template_default(param, default, mapping, &nttp_types, pos)
        });
        self.current_func_name = previous;
        self.current_template_identity = saved_identity;
        self.instantiation_stack.pop();
        let args = result?;
        super::template_deduce::validate_template_arg_kinds(params, &args, pos)?;
        Ok(args)
    }

    fn evaluate_template_default(
        &mut self,
        param: &TemplateParam,
        default: &Type,
        mapping: &HashMap<String, TemplateArg>,
        nttp_types: &HashMap<String, Type>,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        let mut arg = if param.param_type.is_some()
            && let Type::DependentNonType(expr) = default
            && !expr.starts_with(super::pack_expansion::ADDRESS_ARG_PREFIX)
            && expr != super::pack_expansion::NULL_ARG_PREFIX
        {
            self.resolve_nontype_expression_with_nttp_types(expr, Some(mapping), nttp_types, pos)?
        } else {
            substitute_template_default(default, mapping, None).map_err(|error| {
                CompileError::new(error.message, pos.0, pos.1)
                    .with_kind(crate::diagnostics::ErrorKind::Substitution)
            })?
        };
        if let Some(declared_type) = &param.param_type {
            self.try_resolve_nontype_arg(&mut arg, pos.0, pos.1)?;
            super::template_deduce::validate_template_arg_kinds(
                std::slice::from_ref(param),
                std::slice::from_ref(&arg),
                pos,
            )
            .map_err(|e| e.with_kind(crate::diagnostics::ErrorKind::Substitution))?;
            self.validate_default_conversion(declared_type, &arg, mapping, pos)?;
        } else if let Some(expected) = param.template_params.as_deref() {
            let expected = substitute_formal_template_params(expected, mapping)?;
            self.resolve_template_head_argument(&expected, &mut arg, pos)?;
        } else {
            super::template_subst_func::mark_dependent_nested(default, &mut arg, mapping);
            self.resolve_and_instantiate_type(&mut arg, pos.0, pos.1)?;
        }
        Ok(arg)
    }

    fn validate_default_conversion(
        &mut self,
        declared_type: &Type,
        arg: &Type,
        mapping: &HashMap<String, TemplateArg>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let mut ty = super::template_subst::substitute_type(declared_type, mapping, None)?;
        self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)?;
        super::template_deduce::validate_nontype_narrowing(&ty, arg, &self.struct_sizes, pos)
    }
}

fn substitute_template_default(
    default: &Type,
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<Type, CompileError> {
    if let Type::DependentNonType(expr) = default
        && !expr.contains("sizeof...")
    {
        // Keep layout queries unevaluated until sema resolves their types.
        return Ok(Type::DependentNonType(
            super::template_name::substitute_dependent_text(expr, mapping),
        ));
    }
    super::template_subst::substitute_type(default, mapping, injected)
}

fn substitute_formal_template_params(
    expected: &[TemplateParam],
    enclosing: &HashMap<String, TemplateArg>,
) -> Result<Vec<TemplateParam>, CompileError> {
    if enclosing.is_empty() {
        return Ok(expected.to_vec());
    }
    let mut substituted = expected.to_vec();
    substitute_template_param_defaults(&mut substituted, enclosing, None)?;
    Ok(substituted)
}

pub(super) fn substitute_template_param_defaults(
    params: &mut [TemplateParam],
    enclosing: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    let mut visible = enclosing.clone();
    for param in params.iter() {
        visible.remove(&param.name);
    }
    for param in params {
        if let Some(default) = &mut param.default_type {
            *default = substitute_template_default(default, &visible, injected)?;
        }
        if let Some(ty) = &mut param.param_type {
            *ty = super::template_subst::substitute_type(ty, &visible, injected)?;
        }
        if let Some(nested) = &mut param.template_params {
            substitute_template_param_defaults(nested, &visible, injected)?;
        }
    }
    Ok(())
}

impl Sema {
    pub(super) fn check_omitted_template_args(
        &self,
        name: &str,
        written: usize,
        concrete: &[Type],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        if written >= concrete.len() {
            return Ok(());
        }
        let Some((_, params)) = self
            .class_templates
            .get(name)
            .or_else(|| self.class_templates.get(QualifiedName::new(name).plain()))
        else {
            return Ok(());
        };
        let defaults =
            complete_unresolved_args(name, params, &concrete[..written], (pos.line, pos.col))?;
        if defaults.len() != concrete.len()
            || defaults[written..]
                .iter()
                .zip(&concrete[written..])
                .any(|(expected, actual)| {
                    !QualifiedName::new(&expected.to_c_type())
                        .matches(QualifiedName::new(&actual.to_c_type()))
                })
        {
            return Err(CompileError::new(
                "type mismatch in deduction: non-default trailing template argument",
                pos.line,
                pos.col,
            ));
        }
        Ok(())
    }
}
