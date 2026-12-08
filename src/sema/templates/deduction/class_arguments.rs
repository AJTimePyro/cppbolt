//! Class template argument deduction from constructors and deduction guides.

use super::arguments::deduce_template_arguments;
use crate::ast::RefQualifier;
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::ExprPos;
use crate::ast::template::TemplateParam;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::sema::templates::functions::ordering::{
    FunctionTemplateCand, compare_function_templates,
};
use crate::sema::templates::substitution::substitute_type;
use crate::sema::*;

/// One viable deduction candidate and the specialization it produces.
#[derive(Clone)]
struct CtadCandidate {
    decl: FunctionDecl,
    params: Vec<TemplateParam>,
    args: Vec<Type>,
    score: usize,
    /// Trailing parameters filled by defaults; fewer is a better match.
    defaults_used: usize,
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
            defaults_used: 0,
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
        let defaults_used = decl.params.len().saturating_sub(site.arg_types.len());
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
            defaults_used,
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
        let priority = |c: &CtadCandidate| (c.is_guide, c.is_copy);
        best.sort_by_cached_key(|c| {
            let spelling = c.args.iter().map(Type::to_c_type).collect::<Vec<_>>();
            (spelling, std::cmp::Reverse(priority(c)))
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
        // Overlapping guides such as `(It, It, Comp = Comp(), C = C())` and
        // `(It, It, Alloc)` are otherwise indistinguishable; the guide that
        // needs no defaulted parameters is the closer match.
        let fewest_defaults = best.iter().map(|c| c.defaults_used).min()?;
        best.retain(|c| c.defaults_used == fewest_defaults);
        if best.len() == 1 {
            return best.into_iter().next();
        }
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
    pub(in crate::sema) fn deduce_class_template_from_init(
        &mut self,
        written: &Type,
        init: &Expr,
        pos: ExprPos,
    ) -> Option<String> {
        let Type::Struct(name) = written else {
            return None;
        };
        let (template_name, (class, params)) = self.ctad_template(name)?;
        let (args, copy_list) = match init {
            Expr::InitializerList { elements, .. } => (elements, true),
            Expr::TypedInitList { elements, .. } => (elements, false),
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n)
                    if QualifiedName::new(n).matches(QualifiedName::new(name))) =>
            {
                (args, false)
            }
            _ => return None,
        };
        let mut exprs = args.clone();
        let arg_types: Vec<_> = exprs
            .iter_mut()
            .map(|arg| self.analyze_expr_keeping_reference(arg).ok())
            .collect::<Option<_>>()?;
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
            if let Some(best) = self.ctad_select(&CtadClassInput { site, ..input }) {
                return self
                    .instantiate_class_template(&template_name, &best.args, pos.line, pos.col)
                    .ok();
            }
        }

        let best = self.ctad_select(&input)?;
        self.instantiate_class_template(&template_name, &best.args, pos.line, pos.col)
            .ok()
    }

    fn ctad_select(&mut self, input: &CtadClassInput<'_>) -> Option<CtadCandidate> {
        let mut candidates = self.ctad_guides(input.template_name, input.copy_list, input.site);
        candidates.extend(self.ctad_constructors(input));
        self.ctad_best(candidates, input.site.arg_types.len())
    }

    pub(in crate::sema) fn deduce_from_elements(
        &mut self,
        name: &str,
        elements: &[Expr],
        pos: ExprPos,
    ) -> Option<String> {
        let target = Type::Struct(name.to_string());
        let init = Expr::TypedInitList {
            ty: target.clone(),
            elements: elements.to_vec(),
            pos,
        };
        self.deduce_class_template_from_init(&target, &init, pos)
    }

    /// Deduces from a functional-style call expression.
    pub(in crate::sema) fn deduce_class_template_from_call(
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
        self.deduce_class_template_from_init(&Type::Struct(name.to_string()), &init, pos)
    }
}

fn list_deduction_element(input: &CtadClassInput<'_>) -> Option<Type> {
    let name = QualifiedName::new(input.template_name);
    if !input.class.methods.iter().any(|ctor| {
        (ctor.name == name.plain() || ctor.name == name.as_str())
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
