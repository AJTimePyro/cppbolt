//! C++ spelling of AST types.

use super::{FunctionQualifiers, Type, UNBOUNDED_ARRAY};

/// C++ spells array bounds outermost first (`int[2][3]` is an array of two
/// `int[3]`), while `Type::Array` nests the element type. Render the whole
/// declarator so a stringified type reparses to the same type.
fn collect_array_bounds(ty: &Type, bounds: &mut Vec<String>) -> String {
    match ty {
        Type::Array(inner, n) => {
            let bound = if *n == UNBOUNDED_ARRAY {
                "[]".to_string()
            } else {
                format!("[{n}]")
            };
            let base = collect_array_bounds(inner, bounds);
            bounds.insert(0, bound);
            base
        }
        Type::DependentArray(inner, param) => {
            let base = collect_array_bounds(inner, bounds);
            bounds.insert(0, format!("[{param}]"));
            base
        }
        other => other.to_c_type(),
    }
}

fn array_type_spelling(ty: &Type) -> String {
    let mut bounds = Vec::new();
    let base = collect_array_bounds(ty, &mut bounds);
    format!("{base}{}", bounds.concat())
}

/// Uses a parenthesized declarator for array references, as in `T (&)[N]`.
fn reference_type_spelling(inner: &Type, token: &str) -> String {
    if matches!(
        inner.strip_const(),
        Type::Array(_, _) | Type::DependentArray(_, _)
    ) {
        let mut bounds = Vec::new();
        let base = collect_array_bounds(inner, &mut bounds);
        return format!("{base} ({token}){}", bounds.concat());
    }
    format!("{} {token}", inner.to_c_type())
}

fn function_type(
    return_type: &Type,
    params: &[Type],
    class: Option<&str>,
    quals: FunctionQualifiers,
) -> String {
    let mut params: Vec<_> = params.iter().map(Type::to_c_type).collect();
    if quals.is_variadic {
        params.push("...".to_string());
    }
    let p = params.join(", ");
    let mut suffix = String::new();
    if quals.is_const {
        suffix.push_str(" const");
    }
    if quals.is_volatile {
        suffix.push_str(" volatile");
    }
    match quals.ref_qualifier {
        crate::ast::RefQualifier::LValue => suffix.push_str(" &"),
        crate::ast::RefQualifier::RValue => suffix.push_str(" &&"),
        crate::ast::RefQualifier::None => {}
    }
    if quals.is_noexcept {
        suffix.push_str(" noexcept");
    }
    match class {
        Some(class) => format!(
            "{} ({}::*)({}){}",
            return_type.to_c_type(),
            class,
            p,
            suffix
        ),
        None => format!("{} (*)({}){}", return_type.to_c_type(), p, suffix),
    }
}

/// `const` binds to the pointer itself (`T* const`), not to the pointee, when
/// the qualified type is a pointer.
fn const_type_spelling(inner: &Type) -> String {
    match inner {
        Type::Pointer(_) | Type::MemberPointer { .. } | Type::BoundMemberFunction { .. } => {
            format!("{} const", inner.to_c_type())
        }
        _ => format!("const {}", inner.to_c_type()),
    }
}

impl Type {
    /// Spells a template instance `head<args>`. `head` is used verbatim, so
    /// each caller keeps its own qualification rule.
    pub fn spell_template_instance(head: &str, args: &[Type]) -> String {
        format!(
            "{}<{}>",
            head,
            args.iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    pub fn to_c_type(&self) -> String {
        let scalar = match self {
            Type::Void => Some("void"),
            Type::Nullptr => Some("decltype(nullptr)"),
            Type::Auto => Some("auto"),
            Type::DecltypeAuto => Some("decltype(auto)"),
            Type::Bool => Some("bool"),
            Type::Char => Some("char"),
            Type::SignedChar => Some("signed char"),
            Type::UnsignedChar => Some("unsigned char"),
            Type::Short => Some("short"),
            Type::UnsignedShort => Some("unsigned short"),
            Type::Int => Some("int"),
            Type::UnsignedInt => Some("unsigned int"),
            Type::Long => Some("long"),
            Type::UnsignedLong => Some("unsigned long"),
            Type::LongLong => Some("long long"),
            Type::UnsignedLongLong => Some("unsigned long long"),
            Type::Float => Some("float"),
            Type::Double => Some("double"),
            Type::LongDouble => Some("long double"),
            Type::WideChar => Some("wchar_t"),
            Type::Char16 => Some("char16_t"),
            Type::Char32 => Some("char32_t"),
            _ => None,
        };
        if let Some(name) = scalar {
            return name.to_string();
        }
        match self {
            Type::Const(inner) => const_type_spelling(inner),
            Type::Pointer(inner) if matches!(inner.as_ref(), Type::Function { .. }) => {
                inner.to_c_type()
            }
            Type::Pointer(inner) => format!("{} *", inner.to_c_type()),
            Type::Reference(inner) => reference_type_spelling(inner, "&"),
            Type::RvalueReference(inner) => reference_type_spelling(inner, "&&"),
            Type::Array(_, _) | Type::DependentArray(_, _) => array_type_spelling(self),
            Type::NonType(n) => n.to_string(),
            Type::TypedNonType(n, ty) if matches!(ty.strip_const(), Type::Bool) => {
                if *n != 0 { "true" } else { "false" }.to_string()
            }
            Type::TypedNonType(n, ty) => format!("static_cast<{}>({n})", ty.to_c_type()),
            Type::DependentNonType(s) => dependent_nontype_spelling(s),
            Type::TypeParam(name) | Type::DependentNested(name) => name.clone(),
            Type::TemplateInstance { name, args } => Self::spell_template_instance(name, args),
            Type::Decltype { expr, .. } => format!("decltype({})", expr.to_source()),
            Type::Struct(name) => match name.as_str() {
                "istream" | "ostream" | "ios_base" | "string" => format!("std::{name}"),
                _ => name.clone(),
            },
            Type::Enum(e) => e.name.clone(),
            Type::MemberPointer {
                class_name,
                member_type,
            }
            | Type::BoundMemberFunction {
                class_name,
                member_type,
            } => match member_type.as_ref() {
                Type::Function {
                    return_type,
                    param_types,
                    qualifiers,
                } => function_type(return_type, param_types, Some(class_name), *qualifiers),
                other => format!("{} {}::*", other.to_c_type(), class_name),
            },
            Type::Function {
                return_type,
                param_types,
                qualifiers,
            } => function_type(return_type, param_types, None, *qualifiers),
            Type::PackExpansion(inner) => format!("{}...", inner.to_c_type()),
            Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.to_c_type(),
            _ => unreachable!(),
        }
    }
}

fn dependent_nontype_spelling(s: &str) -> String {
    if let Some(addr) = s.strip_prefix("@addr:") {
        format!("&{addr}")
    } else if let Some(name) = s.strip_prefix("@ref:") {
        name.to_string()
    } else if s == "@null:" {
        "nullptr".to_string()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_reference_uses_parenthesized_declarator() {
        let array = || Type::Array(Box::new(Type::Int), 4);
        assert_eq!(Type::Reference(Box::new(array())).to_c_type(), "int (&)[4]");
        assert_eq!(
            Type::RvalueReference(Box::new(array())).to_c_type(),
            "int (&&)[4]"
        );
    }

    #[test]
    fn qualified_member_function_pointer_spelling() {
        let ty = Type::MemberPointer {
            class_name: "S".to_string(),
            member_type: Box::new(Type::Function {
                return_type: Box::new(Type::Int),
                param_types: vec![Type::Double],
                qualifiers: FunctionQualifiers {
                    is_const: true,
                    is_volatile: true,
                    is_noexcept: true,
                    ref_qualifier: crate::ast::RefQualifier::LValue,
                    is_override: false,
                    is_final: false,
                    is_constexpr: false,
                    is_variadic: false,
                    is_deleted: false,
                    is_defaulted: false,
                    is_implicit: false,
                },
            }),
        };
        assert_eq!(
            ty.to_c_type(),
            "int (S::*)(double) const volatile & noexcept"
        );
    }
}
