//! Injected-class-name detection for template argument substitution.

use crate::ast::types::Type;

/// True when the injected class name appears anywhere in `ty`, so the
/// injected-class substitution has work to do. A `decltype` operand is not
/// walked and counts as a mention. A name is matched by component
/// (`base`, `ns::base`, `base<T>`), a dependent expression by substring;
/// both can only over-substitute (a false positive costs time), never miss.
pub(super) fn mentions_injected_class(ty: &Type, name: &str) -> bool {
    let named = |n: &str| {
        n.split("::")
            .any(|part| part == name || part.strip_prefix(name).is_some_and(|r| r.starts_with('<')))
    };
    match ty {
        Type::Struct(n) | Type::Enum(n) | Type::DependentNested(n) => named(n),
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
