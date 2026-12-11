//! Function-type deduction for function template parameters.
use super::types::{DeductionSite, deduce_function_pack, deduce_type};
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::collections::HashMap;

pub(super) fn deduce_function(
    param_ret: &Type,
    param_params: &[Type],
    arg_ty: &Type,
    deduced: &mut HashMap<String, TemplateArg>,
    site: DeductionSite<'_>,
) -> Result<(), CompileError> {
    let pos = site.0;
    let stripped = arg_ty.strip_reference().strip_const();
    let (arg_ret, arg_params) = match stripped {
        Type::Function {
            return_type,
            param_types,
            ..
        } => (&**return_type, param_types.as_slice()),
        Type::Pointer(inner) => match &**inner {
            Type::Function {
                return_type,
                param_types,
                ..
            } => (&**return_type, param_types.as_slice()),
            _ => {
                return Err(CompileError::new(
                    "type mismatch in deduction: expected function".to_string(),
                    pos.line,
                    pos.col,
                ));
            }
        },
        _ => {
            return Err(CompileError::new(
                "type mismatch in deduction: expected function".to_string(),
                pos.line,
                pos.col,
            ));
        }
    };
    deduce_type(param_ret, arg_ret, deduced, false, site)?;
    let has_pack = param_params
        .last()
        .is_some_and(|p| matches!(p, Type::PackExpansion(_)));
    let non_pack_count = if has_pack {
        param_params.len().saturating_sub(1)
    } else {
        param_params.len()
    };
    if (!has_pack && arg_params.len() != non_pack_count)
        || (has_pack && arg_params.len() < non_pack_count)
    {
        return Err(CompileError::new(
            "function parameter count mismatch in deduction".to_string(),
            pos.line,
            pos.col,
        ));
    }
    for i in 0..non_pack_count {
        deduce_type(&param_params[i], &arg_params[i], deduced, false, site)?;
    }
    if has_pack && let Some(Type::PackExpansion(inner)) = param_params.last() {
        deduce_function_pack(inner, &arg_params[non_pack_count..], deduced, site)?;
    }
    Ok(())
}
