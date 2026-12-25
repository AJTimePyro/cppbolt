//! Injected-class-name detection for template argument substitution.

use crate::ast::types::Type;

/// Checks whether injected-class substitution needs to visit `ty`.
/// Treat `decltype` as a possible match because this check does not
/// walk its operand.
pub(super) fn mentions_injected_class(ty: &Type, name: &str) -> bool {
    let named = |n: &str| {
        if crate::name::QualifiedName::new(n).has_root_qualifier() {
            return false;
        }
        n.split("::")
            .any(|part| part == name || part.strip_prefix(name).is_some_and(|r| r.starts_with('<')))
    };
    match ty {
        Type::Struct(n) | Type::DependentNested(n) => named(n),
        Type::Enum(e) => named(&e.name),
        Type::DependentNonType(expr) => expr.contains(name),
        Type::TemplateInstance { name: n, args } => {
            named(n) || args.iter().any(|a| mentions_injected_class(a, name))
        }
        Type::Const(t)
        | Type::Pointer(t)
        | Type::Reference(t)
        | Type::RvalueReference(t)
        | Type::Array(t, _)
        | Type::DependentArray(t, _)
        | Type::PackExpansion(t)
        | Type::Aligned(t, _)
        | Type::DependentAlignas(t, _)
        | Type::TypedNonType(_, t) => mentions_injected_class(t, name),
        Type::AlignedToType(t, align_ty) => {
            mentions_injected_class(t, name) || mentions_injected_class(align_ty, name)
        }
        Type::MemberPointer {
            class_name,
            member_type,
        }
        | Type::BoundMemberFunction {
            class_name,
            member_type,
        } => named(class_name) || mentions_injected_class(member_type, name),
        Type::Function {
            return_type,
            param_types,
            ..
        } => {
            mentions_injected_class(return_type, name)
                || param_types.iter().any(|p| mentions_injected_class(p, name))
        }
        Type::Decltype { .. } => true,
        _ => false,
    }
}
