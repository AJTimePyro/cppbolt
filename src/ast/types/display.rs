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
        match self {
            Type::Const(inner) => const_type_spelling(inner),
            Type::Void => "void".to_string(),
            Type::Nullptr => "decltype(nullptr)".to_string(),
            Type::Auto => "auto".to_string(),
            Type::DecltypeAuto => "decltype(auto)".to_string(),
            Type::Bool => "bool".to_string(),
            Type::Char => "char".to_string(),
            Type::SignedChar => "signed char".to_string(),
            Type::UnsignedChar => "unsigned char".to_string(),
            Type::Short => "short".to_string(),
            Type::UnsignedShort => "unsigned short".to_string(),
            Type::Int => "int".to_string(),
            Type::UnsignedInt => "unsigned int".to_string(),
            Type::Long => "long".to_string(),
            Type::UnsignedLong => "unsigned long".to_string(),
            Type::LongLong => "long long".to_string(),
            Type::UnsignedLongLong => "unsigned long long".to_string(),
            Type::Float => "float".to_string(),
            Type::Double => "double".to_string(),
            Type::LongDouble => "long double".to_string(),
            Type::WideChar => "wchar_t".to_string(),
            Type::Char16 => "char16_t".to_string(),
            Type::Char32 => "char32_t".to_string(),
            Type::Pointer(inner) => match inner.as_ref() {
                // `Type::Function` already renders in function-pointer form (`R (*)(Args)`).
                Type::Function { .. } => inner.to_c_type(),
                _ => format!("{} *", inner.to_c_type()),
            },
            Type::Reference(inner) => reference_type_spelling(inner, "&"),
            Type::RvalueReference(inner) => reference_type_spelling(inner, "&&"),
            Type::Array(_, _) | Type::DependentArray(_, _) => array_type_spelling(self),
            Type::NonType(n) => n.to_string(),
            Type::TypedNonType(n, ty) if matches!(ty.strip_const(), Type::Bool) => {
                if *n != 0 {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Type::TypedNonType(n, ty) => format!("static_cast<{}>({n})", ty.to_c_type()),
            Type::DependentNonType(s) => {
                if let Some(addr) = s.strip_prefix("@addr:") {
                    format!("&{addr}")
                } else if let Some(name) = s.strip_prefix("@ref:") {
                    name.to_string()
                } else if s == "@null:" {
                    "nullptr".to_string()
                } else {
                    s.clone()
                }
            }
            Type::TypeParam(name) => name.clone(),
            Type::TemplateInstance { name, args } => Self::spell_template_instance(name, args),
            Type::DependentNested(name) => name.clone(),
            Type::Decltype { expr, .. } => format!("decltype({})", expr.to_source()),
            Type::Struct(name) => match name.as_str() {
                "istream" | "ostream" | "ios_base" | "string" => format!("std::{}", name),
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
        }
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
