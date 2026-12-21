//! Conversion checks for non-type template arguments.

use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::constexpr::eval::convert_integral_constant;

pub(in crate::sema) fn validate_nontype_narrowing(
    param_ty: &Type,
    arg: &Type,
    struct_sizes: &HashMap<String, usize>,
    pos: (usize, usize),
) -> Result<(), CompileError> {
    let (Type::NonType(value) | Type::TypedNonType(value, _)) = arg else {
        return Ok(());
    };
    let target = param_ty.strip_const();
    // A converted constant expression cannot convert an integer to a pointer,
    // member pointer, or nullptr_t; only an address or a null pointer value of
    // pointer type is a valid template argument.
    if target.is_pointer() || matches!(target, Type::Nullptr | Type::MemberPointer { .. }) {
        return Err(CompileError::new(
            format!(
                "conversion from integer to '{}' is not allowed in a converted constant expression",
                target.to_c_type()
            ),
            pos.0,
            pos.1,
        )
        .with_kind(crate::diagnostics::ErrorKind::Substitution));
    }
    if target.is_integer()
        && (if matches!(target, Type::Enum(_)) {
            !matches!(arg, Type::TypedNonType(_, source) if source.strip_const() == target)
        } else {
            convert_integral_constant(*value, target, struct_sizes) != *value
        })
    {
        return Err(CompileError::new(
            format!(
                "non-type template argument {value} cannot be represented as '{}'",
                target.to_c_type()
            ),
            pos.0,
            pos.1,
        )
        .with_kind(crate::diagnostics::ErrorKind::Substitution));
    }
    Ok(())
}
