//! Template candidate rejection diagnostics.

use crate::diagnostics::SubstitutionFailure;
use crate::sema::*;

pub(in crate::sema) fn no_viable_template_error(
    candidates: &[(FunctionDecl, Vec<TemplateParam>)],
    rejections: &[String],
    last_err: Option<CompileError>,
    last_substitution: Option<SubstitutionFailure>,
    pos: ExprPos,
) -> Result<(), CompileError> {
    if rejections.len() > 1 {
        let name = candidates
            .first()
            .map(|(decl, _)| decl.name.as_str())
            .unwrap_or("template function");
        return Err(CompileError::new(
            format!(
                "no matching function for call to '{name}': {} candidates rejected: {}",
                rejections.len(),
                rejections.join("; ")
            ),
            pos.line,
            pos.col,
        )
        .with_kind(crate::diagnostics::ErrorKind::Substitution));
    }
    if let Some(mut e) = last_err {
        e.kind = crate::diagnostics::ErrorKind::Substitution;
        return Err(e);
    }
    if let Some(failure) = last_substitution {
        let name = candidates
            .first()
            .map(|(decl, _)| decl.name.as_str())
            .unwrap_or("template function");
        return Err(CompileError::new(
            format!(
                "no matching function for call to '{name}': substitution failure: {}",
                failure.message
            ),
            failure.line,
            failure.col,
        )
        .with_kind(crate::diagnostics::ErrorKind::Substitution));
    }
    Ok(())
}

#[derive(Default)]
pub(in crate::sema) struct Rejections {
    pub(in crate::sema) messages: Vec<String>,
    pub(in crate::sema) last_err: Option<CompileError>,
    pub(in crate::sema) last_substitution: Option<SubstitutionFailure>,
}

impl Rejections {
    pub(in crate::sema) fn into_error(
        self,
        candidates: &[(FunctionDecl, Vec<TemplateParam>)],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        no_viable_template_error(
            candidates,
            &self.messages,
            self.last_err,
            self.last_substitution,
            pos,
        )
    }
}
