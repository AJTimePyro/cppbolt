//! Small helpers shared by function-template substitution.

use super::pack_expansion::TemplateArg;
use crate::ast::decl::FunctionDecl;
use crate::ast::expr::Expr;
use crate::ast::template::TemplateParam;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::diagnostics::CompileError;
use std::collections::HashMap;

pub(super) fn defaults(
    params: &mut [TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    super::template_defaults::substitute_template_param_defaults(params, mapping, injected_class)
}

pub(super) fn noexcept_for_signature(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&crate::sema::Sema>,
) -> (FunctionQualifiers, Option<Expr>) {
    super::template_subst_expr_helpers::substitute_noexcept_qualifiers(
        func,
        mapping,
        injected_class,
        sema,
    )
}
