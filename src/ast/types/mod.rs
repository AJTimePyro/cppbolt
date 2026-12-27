pub(crate) mod arithmetic;
mod display;
mod enums;
#[cfg(test)]
mod tests;

pub(crate) use enums::{
    EnumType, default_enum_underlying, enum_value_range, integer_range, promotion_for_range,
};

use super::expr::Expr;
use crate::collections::HashMap;
use crate::name::QualifiedName;

/// Bound stored for an unbounded array declarator (`T[]`). A real bound cannot
/// reach this value in the ILP32 target. It is deliberately not `usize::MAX`,
/// which template instantiation uses as an unresolved bound marker.
pub const UNBOUNDED_ARRAY: usize = usize::MAX - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmType {
    I32,
    I64,
    F32,
    F64,
}
/// cv/ref/noexcept qualifiers attached to a function type. These are part of
/// the type of a pointer to member function in C++17.
///
/// `is_override` and `is_final` describe a declaration, not the function
/// type, so equality deliberately ignores them.
#[derive(Debug, Clone, Copy, Eq, Default)]
pub struct FunctionQualifiers {
    pub is_const: bool,
    pub is_volatile: bool,
    pub is_noexcept: bool,
    pub ref_qualifier: crate::ast::RefQualifier,
    pub is_override: bool,
    pub is_final: bool,
    /// Not part of the function type; recorded for constant evaluation of
    /// calls in constant expressions.
    pub is_constexpr: bool,
    pub is_variadic: bool,
    pub is_deleted: bool,
    pub is_defaulted: bool,
    /// Synthesized lifecycle member. This flag does not affect the function type.
    pub is_implicit: bool,
}

impl PartialEq for FunctionQualifiers {
    fn eq(&self, other: &Self) -> bool {
        self.is_const == other.is_const
            && self.is_volatile == other.is_volatile
            && self.is_noexcept == other.is_noexcept
            && self.ref_qualifier == other.ref_qualifier
            && self.is_variadic == other.is_variadic
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Void,
    Nullptr,
    Bool,
    Char,
    SignedChar,
    UnsignedChar,
    Short,
    UnsignedShort,
    Int,
    UnsignedInt,
    Long,
    UnsignedLong,
    LongLong,
    UnsignedLongLong,
    Float,
    Double,
    LongDouble,
    WideChar,
    Char16,
    Char32,
    Auto,
    /// `decltype(auto)`: a placeholder whose deduction keeps the exact
    /// value category of the initializer or return expression.
    DecltypeAuto,
    Const(Box<Type>),
    Pointer(Box<Type>),
    Reference(Box<Type>),
    RvalueReference(Box<Type>),
    Array(Box<Type>, usize),
    DependentArray(Box<Type>, String),
    NonType(i128),
    TypedNonType(i128, Box<Type>),
    DependentNonType(String),
    Struct(String),
    Enum(EnumType),
    /// A dependent qualified type such as `T::type` or `Traits<T>::type`
    /// whose base was substituted. It must resolve to a concrete type; an
    /// unresolved name is a substitution failure in the immediate context.
    DependentNested(String),
    /// A `decltype(expr)` type. The operand is kept in the AST and resolved
    /// after substitution, when the concrete types of names are known.
    /// `parenthesized` records the C++17 rule for the operand form.
    Decltype {
        expr: Box<Expr>,
        parenthesized: bool,
        alias: Option<String>,
    },
    TypeParam(String),
    TemplateInstance {
        name: String,
        args: Vec<Type>,
    },
    Function {
        return_type: Box<Type>,
        param_types: Vec<Type>,
        qualifiers: FunctionQualifiers,
    },
    MemberPointer {
        class_name: String,
        member_type: Box<Type>,
    },
    /// The result of `obj.*pmf` when the member is a function: a bound member
    /// function, which is only valid as the callee of a call expression.
    BoundMemberFunction {
        class_name: String,
        member_type: Box<Type>,
    },
    PackExpansion(Box<Type>),
    Aligned(Box<Type>, usize),
    AlignedToType(Box<Type>, Box<Type>),
    DependentAlignas(Box<Type>, String),
}

impl Type {
    pub fn is_const(&self) -> bool {
        matches!(self, Type::Const(_))
    }

    /// True when the type carries top-level `const` directly or underneath
    /// `alignas` wrappers.
    pub fn is_const_ignoring_align(&self) -> bool {
        match self {
            Type::Const(_) => true,
            Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.is_const_ignoring_align(),
            _ => false,
        }
    }
    pub fn set_decltype_alias(&mut self, alias_name: String) {
        if let Type::Decltype { alias, .. } = self {
            *alias = Some(alias_name);
        }
    }
    pub fn is_scalar(&self) -> bool {
        self.is_integer()
            || self.is_floating()
            || matches!(
                self.strip_const(),
                Type::Nullptr | Type::Pointer(_) | Type::MemberPointer { .. }
            )
    }

    pub fn from_scalar_name(name: &str) -> Option<Type> {
        match name {
            "bool" => Some(Type::Bool),
            "char" => Some(Type::Char),
            "signed char" => Some(Type::SignedChar),
            "unsigned char" => Some(Type::UnsignedChar),
            "short" => Some(Type::Short),
            "unsigned short" => Some(Type::UnsignedShort),
            "int" => Some(Type::Int),
            "unsigned int" | "unsigned" => Some(Type::UnsignedInt),
            "long" => Some(Type::Long),
            "unsigned long" => Some(Type::UnsignedLong),
            "long long" => Some(Type::LongLong),
            "unsigned long long" => Some(Type::UnsignedLongLong),
            "float" => Some(Type::Float),
            "double" => Some(Type::Double),
            "long double" => Some(Type::LongDouble),
            "wchar_t" | "std::wchar_t" => Some(Type::WideChar),
            "char16_t" | "std::char16_t" => Some(Type::Char16),
            "char32_t" | "std::char32_t" => Some(Type::Char32),
            "size_t" | "std::size_t" => Some(Type::UnsignedInt),
            "ptrdiff_t" | "std::ptrdiff_t" => Some(Type::Int),
            "nullptr_t" | "std::nullptr_t" => Some(Type::Nullptr),
            _ => None,
        }
    }

    pub fn strip_const(&self) -> &Type {
        match self {
            Type::Const(inner) => inner.strip_const(),
            Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.strip_const(),
            _ => self,
        }
    }

    pub fn strip_all_const(&self) -> Type {
        match self {
            Type::Const(inner) => inner.strip_all_const(),
            Type::Pointer(inner) => Type::Pointer(Box::new(inner.strip_all_const())),
            Type::Reference(inner) => Type::Reference(Box::new(inner.strip_all_const())),
            Type::RvalueReference(inner) => {
                Type::RvalueReference(Box::new(inner.strip_all_const()))
            }
            Type::Array(inner, size) => Type::Array(Box::new(inner.strip_all_const()), *size),
            Type::DependentArray(inner, param) => {
                Type::DependentArray(Box::new(inner.strip_all_const()), param.clone())
            }
            Type::Aligned(inner, align) => Type::Aligned(Box::new(inner.strip_all_const()), *align),
            Type::AlignedToType(inner, align_ty) => Type::AlignedToType(
                Box::new(inner.strip_all_const()),
                Box::new(align_ty.strip_all_const()),
            ),
            Type::DependentAlignas(inner, param) => {
                Type::DependentAlignas(Box::new(inner.strip_all_const()), param.clone())
            }
            Type::TemplateInstance { name, args } => Type::TemplateInstance {
                name: name.clone(),
                args: args.iter().map(|a| a.strip_all_const()).collect(),
            },
            Type::MemberPointer {
                class_name,
                member_type,
            } => Type::MemberPointer {
                class_name: class_name.clone(),
                member_type: Box::new(member_type.strip_all_const()),
            },
            Type::PackExpansion(inner) => Type::PackExpansion(Box::new(inner.strip_all_const())),
            other => other.clone(),
        }
    }

    pub fn strip_reference(&self) -> &Type {
        match self {
            Type::Reference(inner) | Type::RvalueReference(inner) => inner.strip_reference(),
            _ => self,
        }
    }

    pub fn clean_type(&self) -> &Type {
        let mut curr = self;
        loop {
            match curr {
                Type::Const(inner)
                | Type::Reference(inner)
                | Type::RvalueReference(inner)
                | Type::Aligned(inner, _)
                | Type::AlignedToType(inner, _)
                | Type::DependentAlignas(inner, _) => curr = inner,
                _ => return curr,
            }
        }
    }

    /// Returns the common type of a conditional expression whose branches
    /// have the supplied types. Identical arithmetic branches keep their
    /// cv-unqualified type; differing arithmetic branches use the usual
    /// arithmetic conversions; other branches retain the first branch's type.
    pub fn conditional_result_type(&self, other: &Type) -> Type {
        let left = self.strip_reference();
        let right = other.strip_reference();
        if matches!(left, Type::Void) {
            return right.clone();
        }
        if matches!(right, Type::Void) {
            return left.clone();
        }
        let left_arithmetic = left.is_integer() || left.is_floating();
        let right_arithmetic = right.is_integer() || right.is_floating();
        if left_arithmetic && right_arithmetic {
            let left_unqualified = left.strip_const();
            if left_unqualified == right.strip_const() {
                return left_unqualified.clone();
            }
            left.usual_arithmetic_conversion(right)
        } else {
            left.clone()
        }
    }

    pub fn is_integer(&self) -> bool {
        matches!(
            self.strip_const(),
            Type::Bool
                | Type::Char
                | Type::SignedChar
                | Type::UnsignedChar
                | Type::Short
                | Type::UnsignedShort
                | Type::Int
                | Type::UnsignedInt
                | Type::Long
                | Type::UnsignedLong
                | Type::LongLong
                | Type::UnsignedLongLong
                | Type::WideChar
                | Type::Char16
                | Type::Char32
                | Type::Enum(_)
        )
    }

    pub fn is_signed(&self) -> bool {
        match self.strip_const() {
            Type::Char
            | Type::SignedChar
            | Type::Short
            | Type::Int
            | Type::Long
            | Type::LongLong => true,
            Type::Enum(e) => e.underlying.is_signed(),
            _ => false,
        }
    }

    pub fn is_floating(&self) -> bool {
        matches!(
            self.strip_const(),
            Type::Float | Type::Double | Type::LongDouble
        )
    }

    pub fn is_pointer(&self) -> bool {
        matches!(self.strip_const(), Type::Pointer(_))
    }

    pub fn is_reference(&self) -> bool {
        matches!(
            self.strip_const(),
            Type::Reference(_) | Type::RvalueReference(_)
        )
    }

    pub fn is_lvalue_reference(&self) -> bool {
        matches!(self.strip_const(), Type::Reference(_))
    }

    pub fn is_rvalue_reference(&self) -> bool {
        matches!(self.strip_const(), Type::RvalueReference(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self.strip_const(), Type::Array(_, _))
    }

    pub fn decay_array(&self) -> Type {
        match self.strip_reference().strip_const() {
            Type::Array(inner, _) => Type::Pointer(inner.clone()),
            _ => self.clone(),
        }
    }

    /// Function-to-pointer decay for argument conversion scoring.
    pub fn decay_function(&self) -> Type {
        match self.strip_reference().strip_const() {
            function @ Type::Function { .. } => Type::Pointer(Box::new(function.clone())),
            _ => self.clone(),
        }
    }

    pub fn deref_type(&self) -> Option<&Type> {
        match self.strip_const() {
            Type::Pointer(inner)
            | Type::Reference(inner)
            | Type::RvalueReference(inner)
            | Type::Array(inner, _) => Some(inner),
            _ => None,
        }
    }

    /// Returns the source-level size of this type on the compiler's 32-bit
    /// WebAssembly target if complete, or `None` for an unknown record.
    pub fn checked_size_of(&self, struct_sizes: &HashMap<String, usize>) -> Option<usize> {
        match self.strip_const() {
            Type::Void | Type::Auto | Type::DecltypeAuto => Some(0),
            Type::Nullptr => Some(4),
            Type::Bool | Type::Char | Type::SignedChar | Type::UnsignedChar => Some(1),
            Type::WideChar | Type::Char32 => Some(4),
            Type::Char16 => Some(2),
            Type::Short | Type::UnsignedShort => Some(2),
            Type::Int | Type::UnsignedInt | Type::Long | Type::UnsignedLong => Some(4),
            Type::Enum(e) => e.underlying.checked_size_of(struct_sizes),
            Type::LongLong | Type::UnsignedLongLong => Some(8),
            Type::Float => Some(4),
            Type::Double | Type::LongDouble => Some(8),
            Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_) => Some(4), // 32-bit WASM pointers
            Type::Array(elem, len) => elem
                .checked_size_of(struct_sizes)
                .map(|size| size.saturating_mul(*len)),
            Type::Struct(name) => {
                let q = QualifiedName::new(name);
                let stripped = q.strip_root();
                struct_sizes
                    .get(name)
                    .or_else(|| struct_sizes.get(stripped))
                    .or_else(|| struct_sizes.get(QualifiedName::new(stripped).plain()))
                    .or_else(|| {
                        (!q.has_root_qualifier())
                            .then(|| struct_sizes.get(q.std_name().as_ref()))
                            .flatten()
                    })
                    .copied()
            }
            Type::TemplateInstance { name, .. } => {
                let stripped = QualifiedName::new(name).strip_root();
                struct_sizes
                    .get(name)
                    .or_else(|| struct_sizes.get(stripped))
                    .or_else(|| struct_sizes.get(QualifiedName::new(stripped).plain()))
                    .copied()
            }
            Type::TypeParam(_)
            | Type::DependentNested(_)
            | Type::Decltype { .. }
            | Type::NonType(_)
            | Type::TypedNonType(..)
            | Type::DependentNonType(_)
            | Type::DependentArray(_, _) => Some(4),
            Type::MemberPointer { member_type, .. } => {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    Some(8)
                } else {
                    Some(4)
                }
            }
            Type::Function { .. } | Type::BoundMemberFunction { .. } => Some(4),
            Type::PackExpansion(_) => Some(0),
            Type::Const(_) => unreachable!(),
            Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.checked_size_of(struct_sizes),
        }
    }

    /// Returns the source-level size of this type on the compiler's 32-bit
    /// WebAssembly target. Record sizes come from semantic analysis.
    ///
    /// Semantic analysis must complete record types before lowering. Debug builds
    /// assert this invariant. Release builds retain the four-byte record fallback.
    pub fn size_of(&self, struct_sizes: &HashMap<String, usize>) -> usize {
        self.checked_size_of(struct_sizes).unwrap_or_else(|| {
            debug_assert!(
                false,
                "incomplete type '{}' has no recorded layout size",
                self.to_c_type()
            );
            4
        })
    }

    /// Returns alignment when it does not depend on `struct_aligns`, aliases,
    /// or template substitution.
    pub(crate) fn fixed_align(&self) -> Option<usize> {
        self.alignment(None)
    }

    pub fn align_of(&self, struct_aligns: &HashMap<String, usize>) -> usize {
        self.alignment(Some(struct_aligns)).unwrap_or(4)
    }

    fn alignment(&self, struct_aligns: Option<&HashMap<String, usize>>) -> Option<usize> {
        let align = |ty: &Type| ty.alignment(struct_aligns);
        match self {
            Type::Bool | Type::Char | Type::SignedChar | Type::UnsignedChar => Some(1),
            Type::Short | Type::UnsignedShort => Some(2),
            Type::Int
            | Type::UnsignedInt
            | Type::Long
            | Type::UnsignedLong
            | Type::Float
            | Type::Nullptr
            | Type::Pointer(_)
            | Type::Reference(_)
            | Type::RvalueReference(_)
            | Type::Function { .. }
            | Type::BoundMemberFunction { .. } => Some(4),
            Type::LongLong | Type::UnsignedLongLong | Type::Double | Type::LongDouble => Some(8),
            Type::WideChar | Type::Char32 => Some(4),
            Type::Char16 => Some(2),
            Type::Enum(e) => align(&e.underlying),
            Type::Const(inner) | Type::Array(inner, _) => align(inner),
            Type::Aligned(inner, minimum) => Some(align(inner)?.max(*minimum)),
            Type::AlignedToType(inner, align_ty) => Some(align(inner)?.max(align(align_ty)?)),
            Type::DependentAlignas(inner, _) => struct_aligns.and_then(|_| align(inner)),
            Type::Struct(name) | Type::TemplateInstance { name, .. } => {
                struct_aligns.map(|aligns| Self::lookup_align(name, aligns))
            }
            Type::Void | Type::Auto | Type::DecltypeAuto | Type::PackExpansion(_) => {
                struct_aligns.map(|_| 1)
            }
            Type::MemberPointer { member_type, .. } => struct_aligns.map(|_| {
                if matches!(member_type.strip_const(), Type::Function { .. }) {
                    8
                } else {
                    4
                }
            }),
            Type::TypeParam(_)
            | Type::DependentNested(_)
            | Type::Decltype { .. }
            | Type::NonType(_)
            | Type::TypedNonType(..)
            | Type::DependentNonType(_)
            | Type::DependentArray(_, _) => struct_aligns.map(|_| 4),
        }
    }

    /// Returns the underlying record name after stripping cv, array, and
    /// alignment wrappers.
    pub(crate) fn base_record_name(&self) -> Option<&str> {
        match self {
            Type::Struct(name) => Some(name.as_str()),
            Type::Const(inner)
            | Type::Array(inner, _)
            | Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.base_record_name(),
            _ => None,
        }
    }

    fn lookup_align(name: &str, struct_aligns: &HashMap<String, usize>) -> usize {
        let q = QualifiedName::new(name);
        let stripped = q.strip_root();
        *struct_aligns
            .get(name)
            .or_else(|| struct_aligns.get(stripped))
            .or_else(|| struct_aligns.get(QualifiedName::new(stripped).plain()))
            .or_else(|| {
                (!q.has_root_qualifier())
                    .then(|| struct_aligns.get(q.std_name().as_ref()))
                    .flatten()
            })
            .unwrap_or(&4)
    }

    pub fn to_wasm_type(&self) -> Option<WasmType> {
        match self.strip_const() {
            Type::Void | Type::Auto | Type::DecltypeAuto => None,
            Type::Nullptr => Some(WasmType::I32),
            Type::Bool
            | Type::Char
            | Type::SignedChar
            | Type::UnsignedChar
            | Type::Short
            | Type::UnsignedShort
            | Type::Int
            | Type::UnsignedInt
            | Type::Long
            | Type::UnsignedLong
            | Type::Pointer(_)
            | Type::Reference(_)
            | Type::RvalueReference(_)
            | Type::WideChar
            | Type::Char16
            | Type::Char32 => Some(WasmType::I32),
            Type::Enum(e) => e.underlying.to_wasm_type(),
            Type::LongLong | Type::UnsignedLongLong => Some(WasmType::I64),
            Type::Float => Some(WasmType::F32),
            Type::Double | Type::LongDouble => Some(WasmType::F64),
            Type::MemberPointer { member_type, .. } => match member_type.strip_const() {
                Type::Function { .. } => Some(WasmType::I64),
                _ => Some(WasmType::I32),
            },
            Type::Array(_, _)
            | Type::Struct(_)
            | Type::TemplateInstance { .. }
            | Type::TypeParam(_)
            | Type::DependentNested(_)
            | Type::Decltype { .. }
            | Type::NonType(_)
            | Type::TypedNonType(..)
            | Type::DependentNonType(_)
            | Type::DependentArray(_, _)
            | Type::Function { .. }
            | Type::BoundMemberFunction { .. } => Some(WasmType::I32),
            Type::PackExpansion(_) => None,
            Type::Const(_) => unreachable!(),
            Type::Aligned(inner, _)
            | Type::AlignedToType(inner, _)
            | Type::DependentAlignas(inner, _) => inner.to_wasm_type(),
        }
    }
}
