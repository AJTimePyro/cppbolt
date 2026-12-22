//! Enumeration representation: underlying type and integral promotion.

use super::Type;

/// An enumeration type. Identity is the declared name, so `PartialEq` and
/// `Debug` ignore the representation: the declaration determines the
/// underlying type.
#[derive(Clone)]
pub struct EnumType {
    pub name: String,
    /// The underlying integral type ([dcl.enum]/5).
    pub underlying: Box<Type>,
    /// The type the enumeration promotes to ([conv.prom]/3-4).
    pub promotion: Box<Type>,
}

impl EnumType {
    pub fn new(name: impl Into<String>, underlying: Type, promotion: Type) -> Self {
        Self {
            name: name.into(),
            underlying: Box::new(underlying),
            promotion: Box::new(promotion),
        }
    }

    /// An enumeration with a fixed underlying type. [conv.prom]/4: it converts
    /// to the underlying type, and to that type's promotion if it has one.
    pub fn fixed(name: impl Into<String>, underlying: Type) -> Self {
        let promotion = underlying.integer_promotion();
        Self::new(name, underlying, promotion)
    }
}

impl PartialEq for EnumType {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for EnumType {}

impl std::fmt::Debug for EnumType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.name, f)
    }
}

impl Type {
    pub fn enum_fixed(name: impl Into<String>, underlying: Type) -> Type {
        Type::Enum(EnumType::fixed(name, underlying))
    }

    /// True when values of this type occupy a 64-bit Wasm slot. An enumeration
    /// follows its underlying type.
    pub fn is_i64(&self) -> bool {
        match self.strip_const() {
            Type::LongLong | Type::UnsignedLongLong => true,
            Type::Enum(e) => e.underlying.is_i64(),
            _ => false,
        }
    }
}

/// Range of values an integral type represents on the ILP32 target.
pub fn integer_range(ty: &Type) -> Option<(i128, i128)> {
    Some(match ty.strip_const() {
        Type::Bool => (0, 1),
        Type::Char | Type::SignedChar => (-128, 127),
        Type::UnsignedChar => (0, 255),
        Type::Short => (-32768, 32767),
        Type::UnsignedShort => (0, 65535),
        Type::Int => (i32::MIN as i128, i32::MAX as i128),
        Type::UnsignedInt => (0, u32::MAX as i128),
        Type::Long => (i32::MIN as i128, i32::MAX as i128),
        Type::UnsignedLong => (0, u32::MAX as i128),
        Type::LongLong => (i64::MIN as i128, i64::MAX as i128),
        Type::UnsignedLongLong => (0, u64::MAX as i128),
        _ => return None,
    })
}

/// [dcl.enum]/8: the value range of an enumeration without a fixed underlying
/// type, computed for a two's complement representation.
pub fn enum_value_range(variants: &[(String, i64)]) -> (i128, i128) {
    let emin = variants.iter().map(|(_, v)| *v as i128).min().unwrap_or(0);
    let emax = variants.iter().map(|(_, v)| *v as i128).max().unwrap_or(0);
    let mut bmax = 0i128;
    let target = if emin >= 0 {
        emax
    } else {
        (emin.abs() - 1).max(emax.abs())
    };
    while bmax < target {
        bmax = (bmax << 1) | 1;
    }
    if emin >= 0 {
        (0, bmax)
    } else {
        (-(bmax + 1), bmax)
    }
}

/// [conv.prom]/3: the first of `int`, `unsigned int`, `long`, `unsigned long`,
/// `long long`, `unsigned long long` that represents the whole range.
pub fn promotion_for_range(min: i128, max: i128) -> Type {
    for ty in [
        Type::Int,
        Type::UnsignedInt,
        Type::Long,
        Type::UnsignedLong,
        Type::LongLong,
        Type::UnsignedLongLong,
    ] {
        let (lo, hi) = integer_range(&ty).unwrap_or((i128::MIN, i128::MAX));
        if min >= lo && max <= hi {
            return ty;
        }
    }
    Type::UnsignedLongLong
}

/// [dcl.enum]/7: the implementation-defined underlying type of an unscoped
/// enumeration without an enum-base. It represents every enumerator and is no
/// larger than `int` unless a value does not fit in `int` or `unsigned int`.
pub fn default_enum_underlying(variants: &[(String, i64)]) -> Type {
    let fits = |ty: &Type| {
        let (lo, hi) = integer_range(ty).unwrap_or((i128::MIN, i128::MAX));
        variants
            .iter()
            .all(|(_, v)| (*v as i128) >= lo && (*v as i128) <= hi)
    };
    for ty in [
        Type::Int,
        Type::UnsignedInt,
        Type::LongLong,
        Type::UnsignedLongLong,
    ] {
        if fits(&ty) {
            return ty;
        }
    }
    Type::UnsignedLongLong
}
