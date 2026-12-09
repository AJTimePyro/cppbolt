//! Const-receiver checks for functions.

use crate::sema::*;

/// Returns true when a type refers to a const-qualified object, looking
/// through references and pointers.
pub(crate) fn receiver_is_const_type(ty: &Type) -> bool {
    match ty {
        // A const pointer (`T* const`) does not make the pointee const.
        Type::Const(inner) => !matches!(
            &**inner,
            Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_)
        ),
        Type::Reference(inner) | Type::RvalueReference(inner) | Type::Pointer(inner) => {
            receiver_is_const_type(inner)
        }
        _ => false,
    }
}

/// Returns true when a non-static method's implicit `this` is `const`.
pub(crate) fn sig_receiver_is_const(sig: &FunctionSig) -> bool {
    !sig.is_static
        && sig
            .param_types
            .first()
            .map(receiver_is_const_type)
            .unwrap_or(false)
}
