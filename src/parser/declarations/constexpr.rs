//! constexpr marker for global variable declarations.

use crate::ast::decl::Decl;
use crate::ast::types::Type;

/// Wraps a constexpr global's type in `Const`. Functions keep their own
/// constexpr qualifier, so they are returned unchanged here.
pub(in crate::parser) fn mark_constexpr(decl: Decl, is_constexpr: bool) -> Decl {
    if !is_constexpr {
        return decl;
    }
    match decl {
        Decl::GlobalVar {
            name,
            ty,
            init,
            line,
            col,
        } => Decl::GlobalVar {
            name,
            ty: Type::Const(Box::new(ty)),
            init,
            line,
            col,
        },
        other => other,
    }
}
