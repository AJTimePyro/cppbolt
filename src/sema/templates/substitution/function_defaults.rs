//! Small helpers shared by function-template substitution.

use crate::ast::decl::FunctionDecl;
use crate::ast::expr::Expr;
use crate::ast::template::TemplateParam;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::collections::HashMap;

pub(in crate::sema) fn defaults(
    params: &mut [TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
        params,
        mapping,
        injected_class,
    )
}

pub(in crate::sema) fn noexcept_for_signature(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&crate::sema::Sema>,
) -> (FunctionQualifiers, Option<Expr>) {
    super::expressions::substitute_noexcept_qualifiers(func, mapping, injected_class, sema)
}
