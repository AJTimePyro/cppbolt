//! Pointer-to-member deduction helper for function templates.
use super::types::{DeductionSite, deduce_type};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::collections::HashMap;

pub(in crate::sema) fn deduce_member_pointer(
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
        if site
            .1
            .is_some_and(|ctx| ctx.params.iter().any(|p| p.name == class_name))
        {
            deduce_type(
                &Type::TypeParam(class_name.to_string()),
                &Type::Struct(arg_class.clone()),
                deduced,
                true,
                site,
            )?;
        } else if !crate::name::QualifiedName::new(class_name)
            .matches(crate::name::QualifiedName::new(arg_class))
        {
            return Err(CompileError::new(
                "pointer-to-member class mismatch",
                pos.line,
                pos.col,
            ));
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
