use super::ordering::{FunctionTemplateCand, compare_function_templates};
use crate::ast::decl::RefQualifier;
use crate::diagnostics::TemplateFailure;
use crate::sema::templates::deduction::arguments::{parse_types_list, split_template_call_name};
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::substitution::functions::{
    substitute_function_body_with_sema, substitute_function_signature,
};
use crate::sema::*;

pub(crate) fn format_canonical_args(
    template_params: &[TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
) -> String {
    let mut pieces = Vec::new();
    for p in template_params {
        match mapping.get(&p.name) {
            Some(TemplateArg::Type(t)) => pieces.push(t.to_c_type()),
            Some(TemplateArg::Template(name, _)) => pieces.push(name.clone()),
            Some(arg @ (TemplateArg::NonType(_) | TemplateArg::TypedNonType(..))) => {
                pieces.push(
                    crate::sema::templates::deduction::argument_match::format_template_arg(arg),
                );
            }
            Some(TemplateArg::NonTypeAddress(addr)) => pieces.push(format!("&{addr}")),
            Some(TemplateArg::NonTypeReference(name)) => pieces.push(name.clone()),
            Some(TemplateArg::NonTypeNull(_)) => pieces.push("nullptr".to_string()),
            Some(TemplateArg::TypePack(types)) => {
                // Packs need arity in their identity. Flattening their elements
                // made an empty pack collide with a single `int` argument and
                // let a later `f<int>` call bind to `f<>`'s cached signature.
                let inner = types
                    .iter()
                    .map(|t| t.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ");
                pieces.push(format!("pack[{inner}]"));
            }
            Some(TemplateArg::NonTypePack(vals)) => {
                let inner = vals
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                pieces.push(format!("npack[{inner}]"));
            }
            None if p.is_pack => pieces.push("pack[]".to_string()),
            None => pieces.push("int".to_string()),
        }
    }
    pieces.join(", ")
}

struct CandidateInfo<'a> {
    decl: &'a FunctionDecl,
    template_params: &'a [TemplateParam],
    mapping: HashMap<String, TemplateArg>,
    prepared: FunctionDecl,
    active_mapping: HashMap<String, TemplateArg>,
}

struct ViableCandidate {
    decl: FunctionDecl,
    template_params: Vec<TemplateParam>,
    mapping: HashMap<String, TemplateArg>,
    prepared: FunctionDecl,
    active_mapping: HashMap<String, TemplateArg>,
    score: usize,
}

fn select_best_template_candidate(
    viable: &[ViableCandidate],
    num_args: usize,
    sema: &Sema,
) -> Option<usize> {
    let mut best_idx = None;
    for (i, v_i) in viable.iter().enumerate() {
        let cand_i = FunctionTemplateCand::new(&v_i.decl, &v_i.template_params);
        let strictly_better = viable.iter().enumerate().all(|(j, v_j)| {
            if i == j {
                return true;
            }
            let cand_j = FunctionTemplateCand::new(&v_j.decl, &v_j.template_params);
            compare_function_templates(&cand_i, &cand_j, num_args, sema)
                == Some(std::cmp::Ordering::Less)
        });
        if strictly_better {
            if best_idx.is_some() {
                return None;
            }
            best_idx = Some(i);
        }
    }
    best_idx
}

impl Sema {
    pub fn try_resolve_function_template_call(
        &mut self,
        name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        if name.contains("::")
            && let Some(sig) =
                self.try_resolve_static_member_template_call(name, arg_types, args, pos)?
        {
            return Ok(Some(sig));
        }
        let dependent = self.expression_is_dependent(pos);
        self.try_resolve_free_function_template_call(name, arg_types, args, pos, dependent)
    }

    pub(in crate::sema) fn try_resolve_free_function_template_call(
        &mut self,
        name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
        dependent: bool,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let (tmpl_name, explicit_args) =
            if let Some((base, args_str)) = split_template_call_name(name) {
                let known: Vec<String> = self.class_templates.keys().cloned().collect();
                let explicit_args = parse_types_list(args_str, &known)?;
                (base, explicit_args)
            } else {
                (name, Vec::new())
            };

        let mut candidates = self.ordinary_function_templates(tmpl_name);
        if let Some(visible) = self.active_visible_functions() {
            candidates.retain(|(decl, _)| self.is_function_template_visible(decl, visible));
        }
        // Hidden friend templates are reached through ADL on the argument
        // types, never through the ordinary lookup set above.
        self.extend_adl_templates(&mut candidates, tmpl_name, arg_types, dependent);
        if !candidates.is_empty() {
            let mut viable = self.collect_viable_template_candidates(
                &candidates,
                &explicit_args,
                (arg_types, args),
                pos,
            )?;
            if viable.is_empty() {
                return Ok(None);
            }

            let num_args = if args.is_empty() {
                arg_types.len()
            } else {
                args.len()
            };

            let min_score = viable.iter().map(|v| v.score).min().unwrap_or(usize::MAX);
            viable.retain(|v| v.score == min_score);

            if viable.len() == 1 {
                let v = viable.remove(0);
                let sig = self.instantiate_function_template(&v, pos)?;
                return Ok(Some(sig));
            }

            if let Some(idx) = select_best_template_candidate(&viable, num_args, self) {
                let v = viable.remove(idx);
                let sig = self.instantiate_function_template(&v, pos)?;
                return Ok(Some(sig));
            }
            return Err(self.ambiguous_call(tmpl_name, arg_types, pos));
        }
        Ok(None)
    }

    fn collect_viable_template_candidates(
        &mut self,
        candidates: &[(FunctionDecl, Vec<TemplateParam>)],
        explicit_args: &[Type],
        call_args: (&[Type], &[Expr]),
        pos: ExprPos,
    ) -> Result<Vec<ViableCandidate>, CompileError> {
        let (arg_types, args) = call_args;
        let mut rejections = super::rejections::Rejections::default();
        let mut viable = Vec::new();
        for (template_decl, template_params) in candidates {
            let num_args = if args.is_empty() {
                arg_types.len()
            } else {
                args.len()
            };
            if !Self::candidate_arity_ok(template_decl, template_params, num_args) {
                continue;
            }
            match self.deduce_with_explicit_args(
                template_params,
                template_decl,
                explicit_args,
                (arg_types, args),
                pos,
            ) {
                Ok(mut mapping) => {
                    let formed = self.form_template_candidate(
                        template_decl,
                        template_params,
                        &mut mapping,
                        pos,
                    );
                    let (sig, prepared, active_mapping) = match formed {
                        Ok(formed) => formed,
                        Err(TemplateFailure::Substitution(failure)) => {
                            let failure = failure.at_call(pos.line, pos.col);
                            rejections
                                .messages
                                .push(format!("substitution failure: {}", failure.message));
                            rejections.last_substitution = Some(failure);
                            continue;
                        }
                        Err(TemplateFailure::Hard(error)) => return Err(error),
                    };
                    match self.score_call_candidate(&sig, arg_types, Some(args)) {
                        Ok(score) => {
                            viable.push(Self::make_candidate(
                                CandidateInfo {
                                    decl: template_decl,
                                    template_params,
                                    mapping,
                                    prepared,
                                    active_mapping,
                                },
                                score,
                            ));
                        }
                        Err(failure) => {
                            let error =
                                self.no_matching_conversion(&template_decl.name, &failure, pos);
                            rejections.messages.push(error.message.clone());
                            rejections.last_err = Some(error);
                        }
                    }
                }
                Err(e) => {
                    rejections.messages.push(e.message.clone());
                    rejections.last_err = Some(e);
                }
            }
        }
        if viable.is_empty() {
            rejections.into_error(candidates, pos)?;
        }
        Ok(viable)
    }

    fn form_template_candidate(
        &mut self,
        decl: &FunctionDecl,
        params: &[TemplateParam],
        mapping: &mut HashMap<String, TemplateArg>,
        pos: ExprPos,
    ) -> Result<(FunctionSig, FunctionDecl, HashMap<String, TemplateArg>), TemplateFailure> {
        self.fill_deduced_defaults(&decl.name, params, mapping, pos)?;
        self.substitute_template_function_sig(mapping, params, decl, pos)
    }

    fn make_candidate(info: CandidateInfo<'_>, score: usize) -> ViableCandidate {
        ViableCandidate {
            decl: info.decl.clone(),
            template_params: info.template_params.to_vec(),
            mapping: info.mapping,
            prepared: info.prepared,
            active_mapping: info.active_mapping,
            score,
        }
    }

    fn candidate_arity_ok(
        template_decl: &FunctionDecl,
        template_params: &[TemplateParam],
        num_args: usize,
    ) -> bool {
        let has_pack = template_decl.params.last().is_some_and(|p| p.is_pack)
            || template_params.last().is_some_and(|p| p.is_pack);
        let min_args = template_decl
            .params
            .iter()
            .filter(|p| !p.is_pack && p.default_val.is_none())
            .count();
        let allow_extra = has_pack || template_decl.qualifiers.is_variadic;
        !(num_args < min_args || (!allow_extra && num_args > template_decl.params.len()))
    }

    pub fn substitute_template_function_sig(
        &mut self,
        mapping: &HashMap<String, TemplateArg>,
        template_params: &[TemplateParam],
        template_decl: &FunctionDecl,
        pos: ExprPos,
    ) -> Result<(FunctionSig, FunctionDecl, HashMap<String, TemplateArg>), TemplateFailure> {
        let canonical_args = format_canonical_args(template_params, mapping);
        let inst_name = format!("{}<{}>", template_decl.name, canonical_args);
        let (mut func_decl, active_mapping) =
            substitute_function_signature(template_decl, mapping, Some(inst_name), Some(self))?;

        // Calls inside a signature's `decltype` also belong to the template
        // definition's lookup context.
        let identity = super::registry::function_template_identity(
            &template_decl.name,
            template_decl.line,
            template_decl.col,
        );
        let sig_result = self.with_template_identity(identity, |sema| {
            sema.resolve_signature_types(&mut func_decl, pos.line, pos.col)
        });
        sig_result?;

        let mangled = self.mangle_func_decl(&func_decl);
        let sig = FunctionSig {
            qualifiers: func_decl.qualifiers,
            name: func_decl.name.clone(),
            mangled_name: mangled,
            return_type: func_decl.return_type.clone(),
            param_types: func_decl.params.iter().map(|p| p.ty.clone()).collect(),
            default_args: func_decl
                .params
                .iter()
                .map(|p| p.default_val.clone())
                .collect(),
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        };
        Ok((sig, func_decl, active_mapping))
    }

    /// Attaches an out-of-line definition body to the matching bodyless
    /// declaration in `methods`, or appends the definition as a new method.
    fn attach_body_to_methods(
        methods: &mut Vec<FunctionDecl>,
        func: &FunctionDecl,
        short_method: &str,
    ) {
        if let Some(existing) = methods.iter_mut().find(|m| {
            m.name == short_method
                && m.params.len() == func.params.len()
                && m.is_const == func.is_const
                && m.body.is_none()
                && m.params
                    .iter()
                    .zip(&func.params)
                    .all(|(p1, p2)| p1.ty == p2.ty)
        }) {
            existing.body = func.body.clone();
            crate::sema::declarations::records::merge_definition_parameter_names(
                &mut existing.params,
                &func.params,
            );
            if !func.ctor_initializers.is_empty() {
                existing.ctor_initializers = func.ctor_initializers.clone();
            }
        } else {
            let mut m = func.clone();
            m.name = short_method.to_string();
            methods.push(m);
        }
    }

    pub fn attach_out_of_class_template_method(
        &mut self,
        func: FunctionDecl,
        params: &[TemplateParam],
    ) -> Result<(), CompileError> {
        let Some((class_part, method_name)) = func.name.rsplit_once("::") else {
            return self.register_function_template(func, params.to_vec());
        };
        let short_method = method_name.to_string();

        // A written class part carrying template arguments names a
        // specialization: it matches the primary template only when every
        // argument is one of the primary's own parameters, and a partial
        // specialization only on an exact (namespace-insensitive) match.
        let written_args: Vec<String> = match class_part.split_once('<') {
            Some((_, rest)) => rest
                .trim_end_matches('>')
                .split(',')
                .map(|a| a.trim().to_string())
                .collect(),
            None => Vec::new(),
        };
        let class_matches = |declared: &str, declared_params: &[TemplateParam]| -> bool {
            if declared.contains('<') {
                QualifiedName::new(class_part).plain() == QualifiedName::new(declared).plain()
            } else if class_part.contains('<') {
                crate::name::class_part_matches(class_part, declared)
                    && written_args
                        .iter()
                        .all(|a| declared_params.iter().any(|p| &p.name == a))
            } else {
                crate::name::class_part_matches(class_part, declared)
            }
        };

        let mut matched = false;
        for (key, (template_class, class_params)) in self.class_templates.iter_mut() {
            if class_matches(key, class_params) {
                matched = true;
                Self::attach_body_to_methods(&mut template_class.methods, &func, &short_method);
            }
        }
        // Partial specializations keep their own TemplateClass copy, so an
        // out-of-line definition of one of their members attaches there too.
        for specs in self.partial_specializations.values_mut() {
            for spec in specs.iter_mut() {
                if class_matches(&spec.template_class.name, &spec.params) {
                    matched = true;
                    Self::attach_body_to_methods(
                        &mut spec.template_class.methods,
                        &func,
                        &short_method,
                    );
                }
            }
        }
        // The class was registered with a bodyless declaration, so the
        // attached body is scanned for dependent calls here.
        self.record_attached_method_dependence(&func, class_part, params);
        if !matched {
            self.register_function_template(func, params.to_vec())?;
        }
        Ok(())
    }

    /// The instantiation marker stays visible to recursive calls and is
    /// removed if analysis fails so a later call can retry.
    fn analyze_specialization_body(
        &mut self,
        func: &mut crate::ast::decl::FunctionDecl,
        identity: String,
        mangled: &str,
    ) -> Result<(), CompileError> {
        self.instantiated_functions.insert(mangled.to_string());
        self.instantiation_depth += 1;
        let result = self.with_template_identity(identity, |sema| {
            sema.analyze_function_with_key(
                func,
                Some(format!("{mangled}@{}:{}", func.line, func.col)),
            )
        });
        self.instantiation_depth -= 1;
        if let Err(error) = result {
            if self.speculating {
                self.speculative_hard = true;
            }
            self.instantiated_functions.remove(mangled);
            return Err(error);
        }
        Ok(())
    }

    /// Synthesized declarations are appended after the registry pass, so a
    /// constexpr specialization must be registered here to fold in constants.
    fn register_constexpr_specialization(
        &mut self,
        inst_name: &str,
        func: &crate::ast::decl::FunctionDecl,
    ) {
        if func.qualifiers.is_constexpr && func.body.is_some() {
            self.constexpr_functions
                .entry(inst_name.to_string())
                .or_default()
                .push(func.clone());
        }
    }

    fn instantiate_function_template(
        &mut self,
        cand: &ViableCandidate,
        pos: ExprPos,
    ) -> Result<FunctionSig, CompileError> {
        if self.instantiation_depth >= 500 {
            return Err(CompileError::new(
                "template instantiation depth exceeded (limit: 500)",
                pos.line,
                pos.col,
            ));
        }

        let canonical_args = format_canonical_args(&cand.template_params, &cand.mapping);
        let inst_name = format!("{}<{}>", cand.decl.name, canonical_args);
        let identity = super::registry::function_template_identity(
            &cand.decl.name,
            cand.decl.line,
            cand.decl.col,
        );
        let mut func_decl = cand.prepared.clone();
        substitute_function_body_with_sema(&mut func_decl, &cand.active_mapping, None, Some(self))
            .map_err(|mut error| {
                if error.line == 0 && error.col == 0 {
                    error.line = pos.line;
                    error.col = pos.col;
                }
                error
            })?;

        let mangled = self.mangle_func_decl(&func_decl);
        let sig = FunctionSig {
            qualifiers: func_decl.qualifiers,
            name: func_decl.name.clone(),
            mangled_name: mangled.clone(),
            return_type: func_decl.return_type.clone(),
            param_types: func_decl.params.iter().map(|p| p.ty.clone()).collect(),
            default_args: func_decl
                .params
                .iter()
                .map(|p| p.default_val.clone())
                .collect(),
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            declaring_class: None,
        };

        if !self.instantiated_functions.contains(&mangled) {
            self.analyze_specialization_body(&mut func_decl, identity, &mangled)?;
            self.record_noexcept_expr(&mangled, &func_decl);
            self.register_constexpr_specialization(&inst_name, &func_decl);
            self.synthesized_decls.push(Decl::Function(func_decl));
            self.register_function(sig.clone());
            let insts = self.functions.entry(inst_name).or_default();
            insts.push(sig.clone());
            self.functions
                .entry(cand.decl.name.clone())
                .or_default()
                .push(sig.clone());
            self.register_function_template_aliases(&cand.decl.name, &sig);
        }

        Ok(sig)
    }

    fn register_function_template_aliases(&mut self, name: &str, sig: &FunctionSig) {
        if let Some(alias) = QualifiedName::new(name).implicit_alias() {
            self.functions
                .entry(alias.into_owned())
                .or_default()
                .push(sig.clone());
        }
    }
}
