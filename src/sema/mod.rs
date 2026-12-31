//! Semantic analysis: symbols, overloads, record layout, and type checks.
//! See `docs/book/internals/semantic-analysis.md`.
mod classes;
pub(crate) mod constexpr;
mod declarations;
pub(crate) mod exceptions;
mod expressions;
mod initialization;
mod overloads;
mod state;
mod statements;
mod symbols;
pub(crate) mod templates;
#[cfg(test)]
mod tests;

pub(super) use classes::member_lookup::MemberPointerBaseConversion;
pub(crate) use classes::virtual_signature::{
    VirtualKey, find_sig, noexcept_compatible, return_adjustment, return_compatible,
};

pub(crate) use classes::deleted_members::default_ctor_blocked;
pub(crate) use classes::implicit_lifecycle::{type_copy_blocked, type_move_blocked};
pub(crate) use classes::layout_types::{RecordLayout, VTableInfo};
pub(crate) use expressions::expected_type::is_member_pointer_address;
pub use initialization::analyze::InitContext;
pub(crate) use initialization::assignment::{PointerConversionRank, decompose_pointer};
pub(crate) use overloads::ranking::type_matches;
pub(crate) use statements::variables::VarDecl;
#[cfg(test)]
pub use templates::packs::expand::TemplateArg;

pub use self::state::{AliasVisibility, Sema};
use crate::ast::types::Type;
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;
pub(crate) use classes::layout_types::VTableSlotInfo;
pub use classes::layout_types::{StructField, StructLayout};
pub(crate) use classes::receiver::{receiver_is_const_type, sig_receiver_is_const};
pub(crate) use symbols::function_signature::FunctionSig;
pub(crate) use symbols::scope::{ConversionFailure, DeferredMethod, DeferredStaticInit};
pub use symbols::scope::{Scope, VarSymbol};

impl Sema {
    pub fn new() -> Self {
        let mut sema = Self {
            current_line: 1,
            current_col: 1,
            ..Self::default()
        };
        sema.register_builtins();
        sema
    }
}
