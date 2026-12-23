//! Compiler intrinsic for an enumeration's underlying type.

use crate::ast::types::Type;
use crate::name::QualifiedName;
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::*;

impl Sema {
    /// Integer-valued compiler intrinsics (currently the enum underlying tag).
    pub(crate) fn type_trait_builtin_int_value(&self, name: &str) -> Option<i64> {
        let (base, args) = split_template_call_name(name)?;
        if QualifiedName::new(base).plain() != "__cppbolt_underlying_type_tag" {
            return None;
        }
        let types = self.parse_query_types(args);
        let ty = self.resolve_query_type(types.first()?);
        let underlying = self.enum_underlying_type(&ty)?;
        Some(underlying_type_tag(&underlying))
    }

    fn enum_underlying_type(&self, ty: &Type) -> Option<Type> {
        match ty.strip_const().strip_reference() {
            Type::Enum(e) => Some((*e.underlying).clone()),
            Type::Struct(name) => {
                let enum_name = self.enum_types.get(name)?;
                self.enum_reprs
                    .get(enum_name)
                    .map(|repr| repr.underlying.clone())
            }
            _ => None,
        }
    }
}

/// Wire tags shared with `stdlib/type_traits`.
fn underlying_type_tag(ty: &Type) -> i64 {
    match ty.strip_const() {
        Type::Bool => 1,
        Type::Char => 2,
        Type::SignedChar => 3,
        Type::UnsignedChar => 4,
        Type::Short => 5,
        Type::UnsignedShort => 6,
        Type::Int => 7,
        Type::UnsignedInt => 8,
        Type::Long => 9,
        Type::UnsignedLong => 10,
        Type::LongLong => 11,
        Type::UnsignedLongLong => 12,
        _ => 7,
    }
}
