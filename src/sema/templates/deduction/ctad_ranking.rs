//! Ranking of CTAD candidates ([over.match.class.deduct], [over.ics.rank]).

use crate::ast::decl::FunctionDecl;
use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use crate::sema::overloads::ics::{IcsConversion, ics_dominates};
use crate::sema::templates::functions::ordering::{
    FunctionTemplateCand, compare_function_templates,
};
use crate::sema::*;

/// One viable deduction candidate and the specialization it produces.
#[derive(Clone)]
pub(super) struct CtadCandidate {
    pub(super) decl: FunctionDecl,
    pub(super) params: Vec<TemplateParam>,
    pub(super) args: Vec<Type>,
    pub(super) conversions: Vec<IcsConversion>,
    /// Trailing parameters filled by defaults; fewer is a better match.
    pub(super) defaults_used: usize,
    /// Copy candidates outrank other candidates on an otherwise tied match.
    pub(super) is_copy: bool,
    pub(super) is_guide: bool,
}

impl Sema {
    /// Ranks viable candidates by conversion sequence, template partial
    /// ordering and the deduction-specific tie-breakers.
    pub(super) fn ctad_best(
        &self,
        candidates: Vec<CtadCandidate>,
        arg_count: usize,
    ) -> Option<CtadCandidate> {
        if candidates.is_empty() {
            return None;
        }
        // [over.ics.rank]: drop candidates dominated on every argument. Full
        // ties stay so partial ordering can separate `T` from `const T&`.
        let mut best: Vec<CtadCandidate> = candidates
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                !candidates
                    .iter()
                    .enumerate()
                    .any(|(j, other)| j != *i && ics_dominates(&other.conversions, &c.conversions))
            })
            .map(|(_, c)| c.clone())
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
        if let Some(unique) = Self::ctad_most_specialized(&best, arg_count, self) {
            return Some(unique);
        }
        // Overlapping guides such as `(It, It, Comp = Comp(), C = C())` and
        // `(It, It, Alloc)` are otherwise indistinguishable; the guide that
        // needs no defaulted parameters is the closer match.
        let fewest_defaults = best.iter().map(|c| c.defaults_used).min()?;
        best.retain(|c| c.defaults_used == fewest_defaults);
        if best.len() == 1 {
            return best.into_iter().next();
        }
        // Dropping the defaulted candidates can make partial ordering decisive.
        if let Some(unique) = Self::ctad_most_specialized(&best, arg_count, self) {
            return Some(unique);
        }
        // A guide with fewer template parameters is the tighter match; for
        // example `(It, It, Alloc)` beats `(It, It, Compare = ..., C = ...)`
        // when the latter's constraints cannot be evaluated.
        let fewest_params = best.iter().map(|c| c.params.len()).min()?;
        best.retain(|c| c.params.len() == fewest_params);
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

    /// Returns the candidate that is more specialized than every other one,
    /// or `None` when the ordering is ambiguous.
    fn ctad_most_specialized(
        best: &[CtadCandidate],
        arg_count: usize,
        sema: &Sema,
    ) -> Option<CtadCandidate> {
        let mut unique = None;
        for cand in best {
            if best.iter().all(|other| {
                std::ptr::eq(cand, other)
                    || compare_function_templates(
                        &FunctionTemplateCand::new(&cand.decl, &cand.params),
                        &FunctionTemplateCand::new(&other.decl, &other.params),
                        arg_count,
                        sema,
                    ) == Some(std::cmp::Ordering::Less)
            }) {
                if unique.is_some() {
                    return None;
                }
                unique = Some(cand.clone());
            }
        }
        unique
    }
}
