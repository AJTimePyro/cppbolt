//! Class template argument deduction from constructors and deduction guides.

use super::arguments::deduce_template_arguments;
use super::ctad_member_aliases::expand_member_aliases_in_param;
use super::ctad_ranking::CtadCandidate;
use crate::ast::RefQualifier;
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::ExprPos;
use crate::ast::template::TemplateParam;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::sema::templates::substitution::substitute_type;
use crate::sema::*;
/// The initializer being deduced, shared by every candidate.
#[derive(Clone, Copy)]
struct CtadSite<'a> {
    arg_types: &'a [Type],
    exprs: &'a [Expr],
    pos: ExprPos,
}
/// A guide function plus the class arguments it must produce.
struct CtadSource {
    decl: FunctionDecl,
    params: Vec<TemplateParam>,
    result: Vec<Type>,
    is_copy: bool,
    is_guide: bool,
}
/// The class template and initializer used to form implicit guides.
struct CtadClassInput<'a> {
    class: &'a TemplateClass,
    template_name: &'a str,
    params: &'a [TemplateParam],
    copy_list: bool,
    site: CtadSite<'a>,
}
impl Sema {
    /// Finds a class template by its written name, including the implicit `std`
    /// namespace and a qualified spelling.
    fn ctad_template(&self, name: &str) -> Option<(String, (TemplateClass, Vec<TemplateParam>))> {
        let plain = QualifiedName::new(name).plain().to_string();
        for candidate in [name.to_string(), plain.clone(), format!("std::{plain}")] {
            if let Some(t) = self.class_templates.get(&candidate) {
                return Some((candidate, t.clone()));
            }
        }
        None
    }
    pub(in crate::sema) fn register_deduction_guide(
        &mut self,
        decl: FunctionDecl,
        params: Vec<TemplateParam>,
    ) {
        let plain = QualifiedName::new(&decl.name).plain().to_string();
        for key in [decl.name.clone(), plain] {
            self.deduction_guides
                .entry(key)
                .or_default()
                .push((decl.clone(), params.clone()));
        }
    }
    /// The dependent spelling of the class specialization produced by a guide.
    pub(in crate::sema) fn ctad_class_type(plain: &str, params: &[TemplateParam]) -> Type {
        Type::TemplateInstance {
            name: plain.to_string(),
            args: params
                .iter()
                .map(|p| Type::TypeParam(p.name.clone()))
                .collect(),
        }
    }
    fn ctad_copy_source(plain: &str, params: &[TemplateParam], result: Vec<Type>) -> CtadSource {
        let class_type = Self::ctad_class_type(plain, params);
        CtadSource {
            decl: FunctionDecl {
                name: plain.to_string(),
                return_type: class_type.clone(),
                params: vec![Param {
                    name: "__x".to_string(),
                    ty: class_type,
                    default_val: None,
                    is_pack: false,
                }],
                body: None,
                is_virtual: false,
                is_pure_virtual: false,
                is_const: false,
                is_explicit: false,
                ref_qualifier: RefQualifier::None,
                is_static: false,
                ctor_initializers: Vec::new(),
                template_params: params.to_vec(),
                qualifiers: FunctionQualifiers::default(),
                noexcept_expr: None,
                substituted_noexcept_expr: None,
                line: 0,
                col: 0,
            },
            params: params.to_vec(),
            result,
            is_copy: true,
            is_guide: false,
        }
    }

    /// Deduces and scores one candidate; substitution failures discard it,
    /// while hard instantiation errors propagate.
    fn ctad_make_candidate(
        &mut self,
        source: CtadSource,
        site: CtadSite<'_>,
    ) -> Result<Option<CtadCandidate>, CompileError> {
        let CtadSource {
            decl,
            params,
            result,
            is_copy,
            is_guide,
        } = source;
        let Ok(mut deduced) = deduce_template_arguments(
            (&params, self),
            &decl,
            &[],
            (site.arg_types, site.exprs),
            site.pos,
        ) else {
            return Ok(None);
        };
        if self
            .fill_deduced_defaults(&decl.name, &params, &mut deduced, site.pos)
            .is_err()
        {
            return Ok(None);
        }
        let mut param_types = Vec::new();
        for p in &decl.params {
            let Ok(mut ty) = substitute_type(&p.ty, &deduced, None) else {
                return Ok(None);
            };
            // A guide parameter such as `typename allocator_traits<A>::size_type`
            // is only a dependent name until it is resolved.
            match self.resolve_signature_type(&mut ty, site.pos.line, site.pos.col) {
                Ok(()) => {}
                Err(crate::diagnostics::TemplateFailure::Substitution(_)) => return Ok(None),
                Err(crate::diagnostics::TemplateFailure::Hard(err)) => return Err(err),
            }
            param_types.push(ty);
        }
        let defaults_used = decl.params.len().saturating_sub(site.arg_types.len());
        let mut conversions = Vec::with_capacity(site.arg_types.len());
        for (i, arg_ty) in site.arg_types.iter().enumerate() {
            let Some(p) = param_types.get(i) else {
                return Ok(None);
            };
            let Some(ics) = self.ctad_ics(i, p, arg_ty, site.exprs.get(i)) else {
                return Ok(None);
            };
            conversions.push(ics);
        }
        let Ok(mut args) = result
            .iter()
            .map(|t| substitute_type(t, &deduced, None))
            .collect::<Result<Vec<_>, _>>()
        else {
            return Ok(None);
        };
        for arg in &mut args {
            match self.resolve_signature_type(arg, site.pos.line, site.pos.col) {
                Ok(()) => {}
                Err(crate::diagnostics::TemplateFailure::Substitution(_)) => return Ok(None),
                Err(crate::diagnostics::TemplateFailure::Hard(err)) => return Err(err),
            }
        }
        Ok(Some(CtadCandidate {
            decl,
            params,
            args,
            conversions,
            defaults_used,
            is_copy,
            is_guide,
        }))
    }

    fn ctad_guides(
        &mut self,
        template_name: &str,
        copy_list: bool,
        site: CtadSite<'_>,
    ) -> Result<Vec<CtadCandidate>, CompileError> {
        let plain = QualifiedName::new(template_name).plain().to_string();
        let short = plain.rsplit("::").next().unwrap_or(&plain);
        let mut guides = Vec::new();
        for key in [template_name, plain.as_str()] {
            if let Some(found) = self.deduction_guides.get(key) {
                guides.extend(found.iter().cloned());
            }
        }
        guides.sort_by(|a, b| a.0.line.cmp(&b.0.line).then(a.0.col.cmp(&b.0.col)));
        guides.dedup_by(|a, b| a.0.line == b.0.line && a.0.col == b.0.col);
        let mut candidates = Vec::new();
        for (func, guide_params) in guides {
            if copy_list && func.is_explicit {
                continue;
            }
            let result = match &func.return_type {
                Type::TemplateInstance { name, args }
                    if {
                        let q = QualifiedName::new(name);
                        let ret_plain = q.plain();
                        ret_plain == plain || (!q.has_root_qualifier() && ret_plain == short)
                    } =>
                {
                    Some(args.clone())
                }
                _ => None,
            };
            let Some(result) = result else { continue };
            if let Some(c) = self.ctad_make_candidate(
                CtadSource {
                    decl: func,
                    params: guide_params,
                    result,
                    is_copy: false,
                    is_guide: true,
                },
                site,
            )? {
                candidates.push(c);
            }
        }
        Ok(candidates)
    }

    fn ctad_constructors(
        &mut self,
        input: &CtadClassInput<'_>,
    ) -> Result<Vec<CtadCandidate>, CompileError> {
        let CtadClassInput {
            class,
            template_name,
            params,
            copy_list,
            site,
        } = *input;
        let plain = QualifiedName::new(template_name).plain().to_string();
        let short = plain.rsplit("::").next().unwrap_or(&plain);
        let class_args: Vec<Type> = params
            .iter()
            .map(|p| Type::TypeParam(p.name.clone()))
            .collect();
        let mut candidates = Vec::new();
        let aliases = self.ctad_member_aliases(template_name, class);
        for ctor in &class.methods {
            if ctor.name != plain && ctor.name != template_name && ctor.name != short {
                continue;
            }
            if copy_list && ctor.is_explicit {
                continue;
            }
            let mut guide = ctor.clone();
            guide.name = plain.clone();
            for p in &mut guide.params {
                Sema::ctad_inject_self(&mut p.ty, &plain, params);
            }
            let mut guide_params = params.to_vec();
            let mut ctor_params = ctor.template_params.clone();
            for p in &mut ctor_params {
                expand_member_aliases_in_param(p, &aliases);
            }
            guide_params.extend(ctor_params);
            if let Some(c) = self.ctad_make_candidate(
                CtadSource {
                    decl: guide,
                    params: guide_params,
                    result: class_args.clone(),
                    is_copy: false,
                    is_guide: false,
                },
                site,
            )? {
                candidates.push(c);
            }
        }
        let copy = Self::ctad_copy_source(&plain, params, class_args);
        if let Some(c) = self.ctad_make_candidate(copy, site)? {
            candidates.push(c);
        }
        Ok(candidates)
    }

    /// Deduces a class template specialization from a variable initializer.
    /// Returns the instantiated class name, or `Ok(None)` when the type was
    /// fully written or no candidate deduces successfully.
    pub(in crate::sema) fn deduce_class_template_from_init(
        &mut self,
        written: &Type,
        init: &Expr,
        pos: ExprPos,
    ) -> Result<Option<String>, CompileError> {
        let Type::Struct(name) = written else {
            return Ok(None);
        };
        let Some((template_name, (class, params))) = self.ctad_template(name) else {
            return Ok(None);
        };
        let (args, copy_list) = match init {
            Expr::InitializerList { elements, .. } => (elements, true),
            Expr::TypedInitList { elements, .. } => (elements, false),
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n)
                    if QualifiedName::new(n).matches(QualifiedName::new(name))) =>
            {
                (args, false)
            }
            _ => return Ok(None),
        };
        let mut exprs = args.clone();
        let Some(arg_types) = exprs
            .iter_mut()
            .map(|arg| self.analyze_expr_keeping_reference(arg).ok())
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        let input = CtadClassInput {
            class: &class,
            template_name: &template_name,
            params: &params,
            copy_list,
            site: CtadSite {
                arg_types: &arg_types,
                exprs: &exprs,
                pos,
            },
        };

        if matches!(
            init,
            Expr::InitializerList { .. } | Expr::TypedInitList { .. }
        ) && let Some(elem) = list_deduction_element(&input)
        {
            let list = Type::TemplateInstance {
                name: "std::initializer_list".to_string(),
                args: vec![elem],
            };
            let expr = Expr::TypedInitList {
                ty: list.clone(),
                elements: exprs.clone(),
                pos,
            };
            let site = CtadSite {
                arg_types: std::slice::from_ref(&list),
                exprs: std::slice::from_ref(&expr),
                pos,
            };
            if let Some(best) = self.ctad_select(&CtadClassInput { site, ..input })? {
                return self
                    .instantiate_class_template(&template_name, &best.args, pos.line, pos.col)
                    .map(Some);
            }
        }

        let Some(best) = self.ctad_select(&input)? else {
            return Ok(None);
        };
        self.instantiate_class_template(&template_name, &best.args, pos.line, pos.col)
            .map(Some)
    }

    fn ctad_select(
        &mut self,
        input: &CtadClassInput<'_>,
    ) -> Result<Option<CtadCandidate>, CompileError> {
        let mut candidates = self.ctad_guides(input.template_name, input.copy_list, input.site)?;
        candidates.extend(self.ctad_constructors(input)?);
        Ok(self.ctad_best(candidates, input.site.arg_types.len()))
    }

    pub(in crate::sema) fn deduce_from_elements(
        &mut self,
        name: &str,
        elements: &[Expr],
        pos: ExprPos,
    ) -> Result<Option<String>, CompileError> {
        let target = Type::Struct(name.to_string());
        let init = Expr::TypedInitList {
            ty: target.clone(),
            elements: elements.to_vec(),
            pos,
        };
        self.deduce_class_template_from_init(&target, &init, pos)
    }

    /// [dcl.type.class.deduct]: replaces a bare class template name in a typed
    /// init list with the specialization deduced from its elements.
    pub(in crate::sema) fn deduce_typed_init_list(
        &mut self,
        ty: &mut Type,
        elements: &[Expr],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        if let Type::Struct(name) = ty.clone()
            && let Some(inst) = self.deduce_from_elements(&name, elements, pos)?
        {
            *ty = Type::Struct(inst);
        }
        Ok(())
    }

    /// Deduces from a functional-style call expression.
    pub(in crate::sema) fn deduce_class_template_from_call(
        &mut self,
        name: &str,
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Result<Option<String>, CompileError> {
        if let [only] = args
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                only
        {
            return self.deduce_from_elements(name, elements, pos);
        }
        let init = Expr::Call {
            callee: Box::new(Expr::Identifier(name.to_string())),
            args: args.to_vec(),
            pos,
            dependent: false,
        };
        self.deduce_class_template_from_init(&Type::Struct(name.to_string()), &init, pos)
    }
}

fn list_deduction_element(input: &CtadClassInput<'_>) -> Option<Type> {
    let name = QualifiedName::new(input.template_name);
    let plain = name.plain();
    let short = plain.rsplit("::").next().unwrap_or(plain);
    if !input.class.methods.iter().any(|ctor| {
        (ctor.name == plain || ctor.name == name.as_str() || ctor.name == short)
            && ctor
                .params
                .iter()
                .any(|param| param.ty.to_c_type().contains("initializer_list"))
    }) {
        return None;
    }
    let decay = |ty: &Type| ty.strip_reference().strip_const().decay_array();
    let (first, rest) = input.site.arg_types.split_first()?;
    let elem = decay(first);
    rest.iter().all(|ty| decay(ty) == elem).then_some(elem)
}
