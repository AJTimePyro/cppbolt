//! Pointer-to-member deduction helper for function templates.
use super::template_deduce_type::{DeductionSite, deduce_type};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::pack_expansion::TemplateArg;
use std::collections::HashMap;

pub(super) fn deduce_member_pointer(
    class_name: &str,
    member_type: &Type,
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    let stripped = arg_ty.strip_reference().strip_const();
    if let Type::MemberPointer {
        class_name: arg_class,
        member_type: arg_member,
    } = stripped
    {
        if deduced.contains_key(class_name) || !class_name.contains("::") {
            let _ = deduce_type(
                &Type::TypeParam(class_name.to_string()),
                &Type::Struct(arg_class.clone()),
                deduced,
                true,
                site,
            );
        }
        deduce_type(member_type, arg_member, deduced, true, site)
    } else {
        Err(CompileError::new(
            "type mismatch in deduction: expected pointer-to-member".to_string(),
            pos.line,
            pos.col,
        ))
    }
}
