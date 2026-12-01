//! Instantiation of member function templates: static and non-static members
//! of plain classes and of class-template specializations.

use super::analyze::this_param;
use super::template_deduce::{parse_types_list, split_template_call_name};
use super::template_subst_func::{substitute_function_body, substitute_function_signature};
use super::*;
use crate::ast::decl::RefQualifier;
use crate::diagnostics::TemplateFailure;

struct MemberTemplateQuery<'a> {
    class_name: &'a str,
    method_name: Option<&'a str>,
    short: &'a str,
    explicit_args: &'a [Type],
    static_only: bool,
    /// (receiver is const, receiver is an lvalue) for member-access calls.
    receiver: (bool, bool),
    arg_types: &'a [Type],
    args: &'a [Expr],
    pos: ExprPos,
    allow_explicit: bool,
}

struct ViableMemberTemplate {
    decl: crate::ast::decl::FunctionDecl,
    params: Vec<crate::ast::template::TemplateParam>,
    func: crate::ast::decl::FunctionDecl,
    active_mapping: HashMap<String, crate::sema::pack_expansion::TemplateArg>,
    sig: FunctionSig,
    mangled: String,
    score: usize,
    has_pack: bool,
}

pub(super) struct MemberTemplateCall<'a> {
    pub(super) class_name: &'a str,
    pub(super) method_name: Option<&'a str>,
    pub(super) explicit_args: &'a [Type],
    /// Only consider `static` member templates (qualified `C::f` calls).
    pub(super) static_only: bool,
    pub(super) receiver: (bool, bool),
    pub(super) arg_types: &'a [Type],
    pub(super) args: &'a [Expr],
    pub(super) pos: ExprPos,
    pub(super) report_rejection: bool,
    pub(super) allow_explicit: bool,
}

impl Sema {
    /// Registers only the member templates of an instantiated class. Full
    /// method setup happens later; a static const initializer may need to
    /// call one of these templates before that point.
    pub(super) fn register_instantiated_member_templates(
        &mut self,
        inst_name: &str,
        methods: &[FunctionDecl],
    ) {
        let plain = QualifiedName::new(inst_name).plain().to_string();
        let mut names = vec![inst_name.to_string()];
        if plain != inst_name {
            names.push(plain);
        }
        for method in methods.iter().filter(|m| !m.template_params.is_empty()) {
            for name in &names {
                let list = self.member_templates.entry(name.clone()).or_default();
                let duplicate = list.iter().any(|existing| {
                    existing.name == method.name
                        && existing.line == method.line
                        && existing.col == method.col
                });
                if !duplicate {
                    list.push(method.clone());
                }
            }
        }
    }

    /// Resolves a qualified call such as `Traits::f(x)` or
    /// `Traits::template f<int>(x)` against the enclosing class's static
    /// member templates. Member templates live in `member_templates`, not in
    /// the free-function template table, so ordinary named lookup cannot see
    /// them.
    pub(super) fn try_resolve_static_member_template_call(
        &mut self,
        name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let Some((class_part, method)) = Self::split_static_member_name(name) else {
            return Ok(None);
        };
        let (method_name, explicit_args) = if let Some((base, args_str)) =
            super::template_deduce::split_template_call_name(method)
        {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            let parsed = super::template_deduce::parse_types_list(args_str, &known)?;
            (base.to_string(), parsed)
        } else {
            (method.to_string(), Vec::new())
        };
        let plain = QualifiedName::new(class_part).plain().to_string();
        let erased = class_part
            .split("::")
            .map(|part| part.split('<').next().unwrap_or(part))
            .collect::<Vec<_>>()
            .join("::");
        let mut classes = vec![class_part.to_string()];
        for candidate in [plain, erased] {
            if !classes.contains(&candidate) {
                classes.push(candidate);
            }
        }
        for class in &classes {
            if let Some(sig) = self.try_instantiate_member_template(MemberTemplateCall {
                class_name: class,
                method_name: Some(&method_name),
                explicit_args: &explicit_args,
                static_only: true,
                receiver: (false, true),
                arg_types,
                args,
                pos,
                report_rejection: false,
                allow_explicit: true,
            })? {
                return Ok(Some(sig));
            }
        }
        Ok(None)
    }

    /// Finds member templates on a class or any of its bases. The owner is
    /// returned so that the specialization is mangled and given a receiver
    /// parameter belonging to the class that actually declares it.
    fn resolve_member_template_target(
        &self,
        class_name: &str,
        method_name: Option<&str>,
    ) -> Option<(Vec<FunctionDecl>, String)> {
        let mut queue = vec![class_name.to_string()];
        let mut seen = std::collections::HashSet::new();
        while let Some(owner) = queue.pop() {
            if !seen.insert(owner.clone()) {
                continue;
            }
            let plain = QualifiedName::new(&owner).plain();
            if let Some(templates) = self
                .member_templates
                .get(&owner)
                .or_else(|| self.member_templates.get(plain))
            {
                let base = method_name.map(|m| {
                    crate::sema::template_deduce::split_template_call_name(m)
                        .map_or(m, |(base, _)| base)
                });
                let matching: Vec<FunctionDecl> = templates
                    .iter()
                    .filter(|m| match base {
                        Some(name) => m.name == name,
                        // Constructors are not inherited.
                        None => owner == class_name,
                    })
                    .cloned()
                    .collect();
                if !matching.is_empty() {
                    return Some((matching, owner));
                }
            }
            if let Some(layout) = self.struct_layouts.get(&owner) {
                queue.extend(layout.base_classes.iter().cloned());
            } else if let Some((class, _)) = self.class_templates.get(plain) {
                queue.extend(class.base_classes.iter().cloned());
            }
        }
        None
    }

    pub(super) fn try_instantiate_member_template(
        &mut self,
        call: MemberTemplateCall<'_>,
    ) -> Result<Option<FunctionSig>, CompileError> {
        let MemberTemplateCall {
            class_name,
            method_name,
            explicit_args,
            static_only,
            receiver,
            arg_types,
            args,
            pos,
            report_rejection,
            allow_explicit,
        } = call;
        let Some((templates, owner)) = self.resolve_member_template_target(class_name, method_name)
        else {
            return Ok(None);
        };
        let class_name = owner.as_str();
        let short = QualifiedName::new(class_name).class_short_name();
        let query = MemberTemplateQuery {
            class_name,
            method_name,
            short,
            explicit_args,
            static_only,
            receiver,
            arg_types,
            args,
            pos,
            allow_explicit,
        };
        let mut viable = Vec::new();
        let mut last_rejection = None;
        for cand in templates {
            match self.member_template_candidate(&cand, &query)? {
                Ok(Some(entry)) => viable.push(entry),
                Err(error) => last_rejection = Some(error),
                Ok(None) => {}
            }
        }
        if viable.is_empty() {
            if report_rejection && let Some(error) = last_rejection {
                return Err(error);
            }
            return Ok(None);
        }
        let best = self.select_member_template(&viable, arg_types.len());
        let mut chosen = viable.swap_remove(best);
        // Only the selected candidate has its body instantiated; errors there
        // are genuine semantic errors, not substitution failures.
        substitute_function_body(&mut chosen.func, &chosen.active_mapping, None)?;
        self.register_struct_method(class_name, &chosen.func);
        let priv_key = format!("__ctor@{}:{}", chosen.decl.line, chosen.decl.col);
        if self
            .struct_layouts
            .get(class_name)
            .is_some_and(|l| l.private_members.contains(&priv_key))
            && let Some(layout) = self.struct_layouts.get_mut(class_name)
        {
            layout.private_members.insert(chosen.mangled.clone());
        }
        self.pending_template_methods
            .insert(chosen.mangled, (class_name.to_string(), chosen.func));
        Ok(Some(chosen.sig))
    }

    /// Splits `f<int, double>` into `f` and its parsed template arguments.
    fn member_call_name<'a>(&self, name: &'a str) -> (&'a str, Vec<Type>) {
        let Some((base, args_str)) = split_template_call_name(name) else {
            return (name, Vec::new());
        };
        let known: Vec<String> = self.class_templates.keys().cloned().collect();
        (base, parse_types_list(args_str, &known).unwrap_or_default())
    }

    /// Forms one viable member-template specialization, or reports why the
    /// candidate was rejected.
    fn member_template_candidate(
        &mut self,
        cand: &crate::ast::decl::FunctionDecl,
        query: &MemberTemplateQuery<'_>,
    ) -> Result<Result<Option<ViableMemberTemplate>, CompileError>, CompileError> {
        let (base_name, spelled_args) = match query.method_name {
            Some(m) => self.member_call_name(m),
            None => (cand.name.as_str(), Vec::new()),
        };
        let matches_name = match query.method_name {
            Some(_) => cand.name == base_name,
            None => {
                cand.name == query.short
                    || cand.name == query.class_name
                    || cand.name == QualifiedName::new(query.class_name).plain()
            }
        };
        if !matches_name
            || cand.template_params.is_empty()
            || (query.static_only && !cand.is_static)
            || (!query.allow_explicit && cand.is_explicit)
        {
            return Ok(Ok(None));
        }
        let (receiver_const, receiver_is_lvalue) = query.receiver;
        if receiver_const && !cand.is_const {
            return Ok(Ok(None));
        }
        if (receiver_is_lvalue && cand.ref_qualifier == RefQualifier::RValue)
            || (!receiver_is_lvalue && cand.ref_qualifier == RefQualifier::LValue && !cand.is_const)
        {
            return Ok(Ok(None));
        }
        let mut combined_args = spelled_args;
        combined_args.extend_from_slice(query.explicit_args);
        let Ok(mut mapping) = self.deduce_with_explicit_args(
            &cand.template_params,
            cand,
            &combined_args,
            (query.arg_types, query.args),
            query.pos,
        ) else {
            return Ok(Ok(None));
        };
        match self.fill_deduced_defaults(&cand.name, &cand.template_params, &mut mapping, query.pos)
        {
            Ok(()) => {}
            Err(TemplateFailure::Substitution(_)) => return Ok(Ok(None)),
            Err(TemplateFailure::Hard(error)) => return Err(error),
        }
        Ok(self
            .form_member_template_candidate(cand, query, &mapping)
            .map(Some))
    }

    fn form_member_template_candidate(
        &mut self,
        cand: &crate::ast::decl::FunctionDecl,
        query: &MemberTemplateQuery<'_>,
        mapping: &HashMap<String, crate::sema::pack_expansion::TemplateArg>,
    ) -> Result<ViableMemberTemplate, CompileError> {
        // Template arguments distinguish specializations with identical function parameter types.
        let new_name = if query.method_name.is_none() {
            Some(query.short.to_string())
        } else {
            let mut identity =
                super::template_func::format_canonical_args(&cand.template_params, mapping);
            // const and ref-qualified overloads are distinct functions even
            // when their template arguments and parameter types match.
            if cand.is_const {
                identity.push_str("_C");
            }
            match cand.ref_qualifier {
                RefQualifier::LValue => identity.push_str("_L"),
                RefQualifier::RValue => identity.push_str("_R"),
                RefQualifier::None => {}
            }
            Some(format!("{}<{}>", cand.name, identity))
        };
        let formed = self.form_member_template_signature(cand, mapping, new_name, query.pos);
        let (func, active_mapping) = match formed {
            Ok(formed) => formed,
            Err(TemplateFailure::Substitution(failure)) => {
                let failure = failure.at_call(query.pos.line, query.pos.col);
                return Err(CompileError::new(
                    format!("substitution failure: {}", failure.message),
                    failure.line,
                    failure.col,
                ));
            }
            Err(TemplateFailure::Hard(error)) => return Err(error),
        };
        let (sig, mangled) = self.member_template_sig(query.class_name, &func);
        let call_params = if func.is_static {
            &sig.param_types[..]
        } else {
            &sig.param_types[1..]
        };
        let base_score = self
            .score_arguments_with_variadic(
                call_params,
                sig.qualifiers.is_variadic,
                query.arg_types,
                Some(query.args),
            )
            .map_err(|failure| self.no_matching_conversion(&cand.name, &failure, query.pos))?;
        let score = base_score + usize::from(!query.receiver.0 && cand.is_const);
        Ok(ViableMemberTemplate {
            decl: cand.clone(),
            params: cand.template_params.clone(),
            func,
            active_mapping,
            sig,
            mangled,
            score,
            has_pack: cand.template_params.iter().any(|p| p.is_pack)
                || cand.params.iter().any(|p| p.is_pack),
        })
    }

    /// Ranks viable specializations by conversions, then by function-template
    /// partial ordering, then by preferring a non-variadic template.
    fn select_member_template(&self, viable: &[ViableMemberTemplate], arg_count: usize) -> usize {
        let min_score = viable.iter().map(|v| v.score).min().unwrap_or(0);
        for (i, v) in viable.iter().enumerate() {
            if v.score != min_score {
                continue;
            }
            let cand_i =
                super::template_partial_order::FunctionTemplateCand::new(&v.decl, &v.params);
            let better = viable.iter().enumerate().all(|(j, other)| {
                if i == j || other.score != min_score {
                    return true;
                }
                let cand_j = super::template_partial_order::FunctionTemplateCand::new(
                    &other.decl,
                    &other.params,
                );
                super::template_partial_order::compare_function_templates(
                    &cand_i, &cand_j, arg_count, self,
                ) == Some(std::cmp::Ordering::Less)
            });
            if better {
                return i;
            }
        }
        viable
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| (v.score, usize::from(v.has_pack)))
            .map(|(idx, _)| idx)
            .unwrap_or(0)
    }

    fn form_member_template_signature(
        &mut self,
        cand: &FunctionDecl,
        mapping: &std::collections::HashMap<String, crate::sema::pack_expansion::TemplateArg>,
        new_name: Option<String>,
        pos: ExprPos,
    ) -> Result<
        (
            FunctionDecl,
            std::collections::HashMap<String, crate::sema::pack_expansion::TemplateArg>,
        ),
        TemplateFailure,
    > {
        substitute_function_signature(cand, mapping, new_name, Some(self))
            .map_err(TemplateFailure::from)
            .and_then(|(mut func, active_mapping)| {
                let saved_identity = self.current_template_identity.take();
                self.current_template_identity =
                    Some(crate::sema::template_registry::function_template_identity(
                        &cand.name, cand.line, cand.col,
                    ));
                let result = self.resolve_signature_types(&mut func, pos.line, pos.col);
                self.current_template_identity = saved_identity;
                result?;
                Ok((func, active_mapping))
            })
    }

    fn member_template_sig(
        &self,
        class_name: &str,
        func: &crate::ast::decl::FunctionDecl,
    ) -> (FunctionSig, String) {
        let qual_name = format!("{}::{}", class_name, func.name);
        let mut params = func.params.clone();
        if !func.is_static {
            params.insert(0, this_param(class_name, func.is_const));
        }
        let mut mangled = self.mangle_decl_name(&qual_name, &params, func.qualifiers.is_variadic);
        if func.ref_qualifier == RefQualifier::LValue {
            mangled.push_str("_R");
        } else if func.ref_qualifier == RefQualifier::RValue {
            mangled.push_str("_O");
        }
        let sig = FunctionSig {
            qualifiers: FunctionQualifiers::default(),
            name: func.name.clone(),
            mangled_name: mangled.clone(),
            return_type: func.return_type.clone(),
            param_types: params.iter().map(|p| p.ty.clone()).collect(),
            default_args: params.into_iter().map(|p| p.default_val).collect(),
            is_static: func.is_static,
            is_explicit: func.is_explicit,
            ref_qualifier: func.ref_qualifier,
            declaring_class: Some(class_name.to_string()),
        };
        (sig, mangled)
    }

    pub(super) fn try_instantiate_member_template_constructor(
        &mut self,
        class_name: &str,
        arg_types: &[Type],
        args: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        self.try_instantiate_member_template(MemberTemplateCall {
            class_name,
            method_name: None,
            explicit_args: &[],
            static_only: false,
            receiver: (false, true),
            arg_types,
            args,
            pos,
            report_rejection: false,
            allow_explicit: true,
        })
    }
}
