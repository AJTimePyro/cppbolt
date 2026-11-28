//! Class template argument deduction from constructors and deduction guides.

use super::template_deduce::deduce_template_arguments;
use super::template_partial_order::{FunctionTemplateCand, compare_function_templates};
use super::template_subst::substitute_type;
use super::*;
use crate::ast::RefQualifier;
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::ExprPos;
use crate::ast::template::TemplateParam;
use crate::ast::types::{FunctionQualifiers, Type};

/// One viable deduction candidate and the specialization it produces.
#[derive(Clone)]
struct CtadCandidate {
    decl: FunctionDecl,
    params: Vec<TemplateParam>,
    args: Vec<Type>,
    score: usize,
    /// Copy candidates outrank other candidates on an otherwise tied score.
    is_copy: bool,
    is_guide: bool,
}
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
    fn ctad_element_type(&mut self, elements: &mut [Expr], _pos: ExprPos) -> Option<Type> {
        let mut element = None;
        for expr in elements.iter_mut() {
            let ty = self.analyze_expr(expr).ok()?;
            let ty = ty.strip_reference().strip_const().decay_array();
            if let Some(previous) = &element
                && previous != &ty
            {
                return None;
            }
            element = Some(ty);
        }
        element
    }
    fn ctad_arguments(
        &mut self,
        name: &str,
        init: &mut Expr,
    ) -> Option<(Vec<Type>, Vec<Expr>, bool)> {
        match init {
            Expr::InitializerList { elements, pos } | Expr::TypedInitList { elements, pos, .. } => {
                let p = *pos;
                let elem = self.ctad_element_type(elements, p)?;
                let il_ty = Type::TemplateInstance {
                    name: "std::initializer_list".to_string(),
                    args: vec![elem],
                };
                let expr = Expr::TypedInitList {
                    ty: il_ty.clone(),
                    elements: elements.clone(),
                    pos: p,
                };
                let copy_list = matches!(init, Expr::InitializerList { .. });
                Some((vec![il_ty], vec![expr], copy_list))
            }
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n)
                    if QualifiedName::new(n).plain() == QualifiedName::new(name).plain()) =>
            {
                let mut types = Vec::new();
                let mut values = Vec::new();
                for a in args.iter_mut() {
                    types.push(self.analyze_expr_keeping_reference(a).ok()?);
                    values.push(a.clone());
                }
                Some((types, values, false))
            }
            _ => None,
        }
    }

    pub(super) fn register_deduction_guide(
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
    fn ctad_class_type(plain: &str, params: &[TemplateParam]) -> Type {
        Type::TemplateInstance {
            name: plain.to_string(),
            args: params
                .iter()
                .map(|p| Type::TypeParam(p.name.clone()))
                .collect(),
        }
    }
    /// Constructor signatures spell their own class without template
    /// arguments. Guides deduce from the injected-class-name, so use the
    /// dependent specialization spelling while forming implicit guides.
    fn ctad_inject_self(ty: &mut Type, plain: &str, params: &[TemplateParam]) {
        match ty {
            Type::Struct(name)
                if QualifiedName::new(name).plain() == plain && !name.contains('<') =>
            {
                *ty = Self::ctad_class_type(plain, params);
            }
            Type::Const(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner)
            | Type::Pointer(inner)
            | Type::Array(inner, _)
            | Type::PackExpansion(inner) => {
                Self::ctad_inject_self(inner, plain, params);
            }
            Type::TemplateInstance { args, .. } => {
                for a in args {
                    Self::ctad_inject_self(a, plain, params);
                }
            }
            _ => {}
        }
    }

    fn ctad_copy_candidate(plain: &str, params: &[TemplateParam]) -> CtadCandidate {
        let result = Self::ctad_class_type(plain, params);
        let decl = FunctionDecl {
            name: plain.to_string(),
            return_type: result.clone(),
            params: vec![Param {
                name: "__x".to_string(),
                ty: result,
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
        };
        CtadCandidate {
            decl,
            params: params.to_vec(),
            args: params
                .iter()
                .map(|p| Type::TypeParam(p.name.clone()))
                .collect(),
            score: usize::MAX,
            is_copy: true,
            is_guide: false,
        }
    }

    /// Deduces and scores one candidate; unresolved substitutions reject it.
    fn ctad_make_candidate(
        &mut self,
        source: CtadSource,
        site: CtadSite<'_>,
    ) -> Option<CtadCandidate> {
        let CtadSource {
            decl,
            params,
            result,
            is_copy,
            is_guide,
        } = source;
        let mut deduced = deduce_template_arguments(
            (&params, self),
            &decl,
            &[],
            (site.arg_types, site.exprs),
            site.pos,
        )
        .ok()?;
        if self
            .fill_deduced_defaults(&decl.name, &params, &mut deduced, site.pos)
            .is_err()
        {
            return None;
        }
        let mut param_types = Vec::new();
        for p in &decl.params {
            param_types.push(substitute_type(&p.ty, &deduced, None).ok()?);
        }
        let normalized: Vec<Type> = param_types
            .iter()
            .map(|t| match t {
                Type::TemplateInstance { .. } => Type::Struct(t.to_c_type()),
                _ => t.clone(),
            })
            .collect();
        let score = self
            .score_arguments(&normalized, site.arg_types, Some(site.exprs))
            .ok()?;
        let args = result
            .iter()
            .map(|t| substitute_type(t, &deduced, None))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some(CtadCandidate {
            decl,
            params,
            args,
            score,
            is_copy,
            is_guide,
        })
    }

    fn ctad_guides(
        &mut self,
        template_name: &str,
        copy_list: bool,
        site: CtadSite<'_>,
    ) -> Vec<CtadCandidate> {
        let plain = QualifiedName::new(template_name).plain().to_string();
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
                    if QualifiedName::new(name).plain() == plain =>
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
            ) {
                candidates.push(c);
            }
        }
        candidates
    }

    fn ctad_constructors(&mut self, input: &CtadClassInput<'_>) -> Vec<CtadCandidate> {
        let CtadClassInput {
            class,
            template_name,
            params,
            copy_list,
            site,
        } = *input;
        let plain = QualifiedName::new(template_name).plain().to_string();
        let class_args: Vec<Type> = params
            .iter()
            .map(|p| Type::TypeParam(p.name.clone()))
            .collect();
        let mut candidates = Vec::new();
        for ctor in &class.methods {
            if ctor.name != plain && ctor.name != template_name {
                continue;
            }
            if copy_list && ctor.is_explicit {
                continue;
            }
            let mut guide = ctor.clone();
            guide.name = plain.clone();
            for p in &mut guide.params {
                Self::ctad_inject_self(&mut p.ty, &plain, params);
            }
            let mut guide_params = params.to_vec();
            guide_params.extend(ctor.template_params.iter().cloned());
            if let Some(c) = self.ctad_make_candidate(
                CtadSource {
                    decl: guide,
                    params: guide_params,
                    result: class_args.clone(),
                    is_copy: false,
                    is_guide: false,
                },
                site,
            ) {
                candidates.push(c);
            }
        }
        let copy = Self::ctad_copy_candidate(&plain, params);
        if let Some(c) = self.ctad_make_candidate(
            CtadSource {
                decl: copy.decl.clone(),
                params: copy.params.clone(),
                result: copy.args.clone(),
                is_copy: true,
                is_guide: false,
            },
            site,
        ) {
            candidates.push(c);
        }
        candidates
    }

    /// Ranks viable candidates by conversion cost, template partial ordering
    /// and the deduction-specific tie-breakers.
    fn ctad_best(&self, candidates: Vec<CtadCandidate>, arg_count: usize) -> Option<CtadCandidate> {
        if candidates.is_empty() {
            return None;
        }
        let best_score = candidates.iter().map(|c| c.score).min()?;
        let mut best: Vec<CtadCandidate> = candidates
            .into_iter()
            .filter(|c| c.score == best_score)
            .collect();
        best.sort_by(|a, b| {
            let spelling =
                |c: &CtadCandidate| c.args.iter().map(Type::to_c_type).collect::<Vec<_>>();
            spelling(a)
                .cmp(&spelling(b))
                .then((b.is_copy, b.is_guide).cmp(&(a.is_copy, a.is_guide)))
        });
        best.dedup_by(|a, b| a.args == b.args);
        if best.len() == 1 {
            return best.into_iter().next();
        }
        let ordered: Vec<&CtadCandidate> = best
            .iter()
            .filter(|cand| {
                best.iter().all(|other| {
                    std::ptr::eq(*cand, other)
                        || compare_function_templates(
                            &FunctionTemplateCand::new(&cand.decl, &cand.params),
                            &FunctionTemplateCand::new(&other.decl, &other.params),
                            arg_count,
                            self,
                        ) == Some(std::cmp::Ordering::Less)
                })
            })
            .collect();
        if ordered.len() == 1 {
            return Some((**ordered.first()?).clone());
        }
        let priority = |c: &CtadCandidate| (c.is_copy, c.is_guide);
        let rank = best.iter().map(priority).max()?;
        let mut tied = best.into_iter().filter(|c| priority(c) == rank);
        let first = tied.next()?;
        if tied.next().is_some() {
            return None;
        }
        Some(first)
    }

    /// Deduces a class template specialization from a variable initializer.
    /// Returns the instantiated class name, or `None` when the type was fully
    /// written or no candidate deduces successfully.
    pub(super) fn deduce_class_template_from_init(
        &mut self,
        written: &Type,
        init: &mut Expr,
        pos: ExprPos,
    ) -> Option<String> {
        let Type::Struct(name) = written else {
            return None;
        };
        let name = name.clone();
        let (template_name, (class, params)) = self.ctad_template(&name)?;
        let (arg_types, exprs, copy_list) = self.ctad_arguments(&name, init)?;
        let site = CtadSite {
            arg_types: &arg_types,
            exprs: &exprs,
            pos,
        };
        let guides = self.ctad_guides(&template_name, copy_list, site);
        let ctors = self.ctad_constructors(&CtadClassInput {
            class: &class,
            template_name: &template_name,
            params: &params,
            copy_list,
            site,
        });
        let mut candidates = guides;
        candidates.extend(ctors);
        let best = self.ctad_best(candidates, arg_types.len())?;
        self.instantiate_class_template(&template_name, &best.args, pos.line, pos.col)
            .ok()
    }
    /// Deduces from brace elements using the existing variable-initializer path.
    pub(super) fn deduce_from_elements(
        &mut self,
        name: &str,
        elements: &[Expr],
        pos: ExprPos,
    ) -> Option<String> {
        let (template_name, (class, _)) = self.ctad_template(name)?;
        let plain = QualifiedName::new(&template_name).plain();
        let has_list_ctor = class.methods.iter().any(|ctor| {
            (ctor.name == plain || ctor.name == template_name)
                && ctor
                    .params
                    .iter()
                    .any(|p| p.ty.to_c_type().contains("initializer_list"))
        });
        let target = Type::Struct(name.to_string());
        if has_list_ctor {
            let init = Expr::InitializerList {
                elements: elements.to_vec(),
                pos,
            };
            return self.deduce_class_template_from_init(&target, &mut init.clone(), pos);
        }
        let init = Expr::Call {
            callee: Box::new(Expr::Identifier(name.to_string())),
            args: elements.to_vec(),
            pos,
            dependent: false,
        };
        self.deduce_class_template_from_init(&target, &mut init.clone(), pos)
    }

    /// Deduces from a functional-style call expression.
    pub(super) fn deduce_class_template_from_call(
        &mut self,
        name: &str,
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Option<String> {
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
        self.deduce_class_template_from_init(
            &Type::Struct(name.to_string()),
            &mut init.clone(),
            pos,
        )
    }
}
