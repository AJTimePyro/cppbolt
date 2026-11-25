//! constexpr marker for member functions.

use super::structs::StructBody;

pub(super) fn mark_constexpr_method(body: &mut StructBody, before: usize, is_constexpr: bool) {
    if is_constexpr
        && body.methods.len() > before
        && let Some(method) = body.methods.last_mut()
    {
        method.qualifiers.is_constexpr = true;
    }
}
