//! Directional deduction for ordering template partial specializations.

use super::arguments::{equivalent_template_params, match_pattern_args};
use super::deduce::MatchContext;
use super::select::pattern_needs_confirmation;
use crate::sema::templates::variables::instantiate::VariableSpecialization;
use crate::sema::*;

fn pattern_accepts(pattern: &[Type], other: &[Type], ctx: &MatchContext<'_>) -> bool {
    let pattern_pack = matches!(pattern.last(), Some(Type::PackExpansion(_)));
    let other_pack = matches!(other.last(), Some(Type::PackExpansion(_)));
    if other_pack && (!pattern_pack || pattern.len() > other.len()) {
        return false;
    }
    let mut other = other.to_vec();
    if let Some(last) = other.last_mut()
        && let Type::PackExpansion(inner) = last
    {
        *last = *inner.clone();
    }
    let mut bindings = HashMap::default();
    match_pattern_args(pattern, &other, &mut bindings, ctx)
        && ctx.params.iter().all(|p| bindings.contains_key(&p.name))
}

impl Sema {
    pub(in crate::sema) fn validate_variable_partial(
        &self,
        pattern: &[Type],
        params: &[TemplateParam],
        primary: &[TemplateParam],
        written_len: usize,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if params.iter().any(|p| p.default_type.is_some()) {
            return Err(CompileError::new(
                "default argument in variable template partial specialization",
                pos.0,
                pos.1,
            ));
        }
        if pattern
            .iter()
            .take(pattern.len().saturating_sub(1))
            .any(|p| matches!(p, Type::PackExpansion(_)))
        {
            return Err(CompileError::new(
                "pack expansion must be the last specialization argument",
                pos.0,
                pos.1,
            ));
        }
        let packs = params
            .iter()
            .filter(|p| p.is_pack)
            .map(|p| p.name.clone())
            .collect();
        for arg in pattern {
            if let Some(pack) =
                crate::sema::templates::packs::expand::find_unexpanded_packs_in_type(arg, &packs)
                    .first()
            {
                return Err(CompileError::new(
                    format!("unexpanded pack '{pack}' in variable template partial specialization"),
                    pos.0,
                    pos.1,
                ));
            }
        }
        self.validate_deducible_pattern(&pattern[..written_len], params, pos)?;
        let mut primary = primary.to_vec();
        for (index, param) in primary.iter_mut().enumerate() {
            if param.name.is_empty() {
                param.name = format!("<unnamed {index}>");
            }
        }
        let primary_pattern = primary
            .iter()
            .map(|p| {
                let arg = if p.param_type.is_some() && !p.is_pack {
                    Type::DependentNonType(p.name.clone())
                } else {
                    Type::TypeParam(p.name.clone())
                };
                if p.is_pack {
                    Type::PackExpansion(Box::new(arg))
                } else {
                    arg
                }
            })
            .collect::<Vec<_>>();
        if self.partial_pattern_accepts(pattern, params, &primary_pattern, &primary) {
            return Err(CompileError::new(
                "variable template partial specialization is not more specialized than its primary",
                pos.0,
                pos.1,
            ));
        }
        Ok(())
    }

    fn partial_pattern_accepts(
        &self,
        pattern: &[Type],
        params: &[TemplateParam],
        other: &[Type],
        argument_params: &[TemplateParam],
    ) -> bool {
        let context = MatchContext {
            sema: self,
            params,
            argument_params,
        };
        pattern_accepts(pattern, other, &context)
    }

    pub(in crate::sema) fn pattern_is_more_specialized(
        &self,
        candidate: (&[Type], &[TemplateParam]),
        other: (&[Type], &[TemplateParam]),
    ) -> bool {
        self.partial_pattern_accepts(other.0, other.1, candidate.0, candidate.1)
            && !self.partial_pattern_accepts(candidate.0, candidate.1, other.0, other.1)
    }

    pub(in crate::sema) fn equivalent_variable_patterns(
        &self,
        left: &VariableSpecialization,
        right: &VariableSpecialization,
    ) -> bool {
        let left_params = &left.definition.0;
        let right_params = &right.definition.0;
        if !equivalent_template_params(left_params, right_params) {
            return false;
        }
        if left.pattern == right.pattern {
            return true;
        }
        // Alias expansion can erase dependent arguments that still participate in SFINAE.
        if left_params.is_empty()
            || left
                .pattern
                .iter()
                .chain(&right.pattern)
                .any(|arg| pattern_needs_confirmation(arg, &self.alias_templates))
        {
            return false;
        }
        self.partial_pattern_accepts(&left.pattern, left_params, &right.pattern, right_params)
            && self.partial_pattern_accepts(
                &right.pattern,
                right_params,
                &left.pattern,
                left_params,
            )
    }
}

pub(in crate::sema) fn validate_variable_pattern_kinds(
    primary: &[TemplateParam],
    args: &[Type],
    pos: (usize, usize),
) -> Result<(), CompileError> {
    for (i, arg) in args.iter().enumerate() {
        let Some(param) = primary.get(i).or_else(|| primary.last()) else {
            break;
        };
        let arg = match arg {
            Type::PackExpansion(inner) => inner.as_ref(),
            arg => arg,
        };
        // The parser represents named constants as types until semantic resolution.
        if param.param_type.is_some()
            && matches!(
                arg,
                Type::Struct(_) | Type::TemplateInstance { .. } | Type::DependentNonType(_)
            )
        {
            continue;
        }
        crate::sema::templates::deduction::arguments::validate_template_arg_kinds(
            std::slice::from_ref(param),
            std::slice::from_ref(arg),
            pos,
        )?;
    }
    Ok(())
}
