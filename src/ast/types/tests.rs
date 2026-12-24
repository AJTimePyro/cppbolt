use super::{
    EnumType, Type, WasmType, default_enum_underlying, enum_value_range, promotion_for_range,
};

#[test]
fn test_pack_expansion_type() {
    let ty = Type::PackExpansion(Box::new(Type::TypeParam("T".to_string())));
    assert_eq!(ty.to_c_type(), "T...");
    assert_eq!(ty.strip_all_const(), ty);
}

#[test]
fn enum_is_i64_follows_the_underlying_type() {
    assert!(Type::enum_fixed("E", Type::LongLong).is_i64());
    assert!(Type::enum_fixed("E", Type::UnsignedLongLong).is_i64());
    assert!(!Type::enum_fixed("E", Type::Int).is_i64());
    assert!(!Type::enum_fixed("E", Type::UnsignedChar).is_i64());
    assert!(Type::LongLong.is_i64());
    assert!(!Type::Int.is_i64());
}

#[test]
fn enum_size_alignment_and_wasm_type_follow_the_underlying_type() {
    let empty = crate::collections::HashMap::default();
    // ILP32: long is 4 bytes, long long is 8.
    let cases = [
        (Type::Bool, 1),
        (Type::Char, 1),
        (Type::SignedChar, 1),
        (Type::UnsignedChar, 1),
        (Type::Short, 2),
        (Type::UnsignedShort, 2),
        (Type::Int, 4),
        (Type::UnsignedInt, 4),
        (Type::Long, 4),
        (Type::UnsignedLong, 4),
        (Type::LongLong, 8),
        (Type::UnsignedLongLong, 8),
    ];
    for (underlying, size) in cases {
        let ty = Type::enum_fixed("E", underlying.clone());
        assert_eq!(ty.checked_size_of(&empty), Some(size), "{underlying:?}");
        assert_eq!(ty.align_of(&empty), size, "{underlying:?}");
        let wasm = if size == 8 {
            WasmType::I64
        } else {
            WasmType::I32
        };
        assert_eq!(ty.to_wasm_type(), Some(wasm), "{underlying:?}");
    }
}

#[test]
fn enum_identity_is_the_name_not_the_representation() {
    let wide = Type::Enum(EnumType::new("E", Type::LongLong, Type::LongLong));
    let narrow = Type::Enum(EnumType::new("E", Type::UnsignedChar, Type::Int));
    assert_eq!(wide, narrow);
    assert_eq!(format!("{:?}", wide), "Enum(\"E\")");
    assert_ne!(wide, Type::enum_fixed("F", Type::LongLong));
}

#[test]
fn enum_value_range_and_promotion() {
    let variants = |values: &[i128]| -> Vec<(String, i128)> {
        values.iter().map(|v| ("V".to_string(), *v)).collect()
    };
    // [dcl.enum]/8: the range is a power-of-two-minus-one bound around the
    // enumerators, not the enumerators themselves.
    assert_eq!(enum_value_range(&variants(&[1])), (0, 1));
    assert_eq!(enum_value_range(&variants(&[2])), (0, 3));
    assert_eq!(enum_value_range(&variants(&[-1, 1])), (-2, 1));
    assert_eq!(
        enum_value_range(&variants(&[0x8000_0000])),
        (0, 0xffff_ffff)
    );
    // [conv.prom]/3: int first, then unsigned int, then the wider types.
    assert_eq!(promotion_for_range(0, 1), Type::Int);
    assert_eq!(promotion_for_range(-2, 1), Type::Int);
    assert_eq!(promotion_for_range(0, 0xffff_ffff), Type::UnsignedInt);
    assert_eq!(promotion_for_range(-1, 0xffff_ffff), Type::LongLong);
    assert_eq!(
        promotion_for_range(i64::MIN as i128, i64::MAX as i128),
        Type::LongLong
    );
}

#[test]
fn default_underlying_type_represents_every_enumerator() {
    let variants = |values: &[i128]| -> Vec<(String, i128)> {
        values.iter().map(|v| ("V".to_string(), *v)).collect()
    };
    assert_eq!(default_enum_underlying(&variants(&[1])), Type::Int);
    assert_eq!(
        default_enum_underlying(&variants(&[0x8000_0000])),
        Type::UnsignedInt
    );
    assert_eq!(
        default_enum_underlying(&variants(&[5_000_000_000])),
        Type::LongLong
    );
    assert_eq!(
        default_enum_underlying(&variants(&[-5_000_000_000])),
        Type::LongLong
    );
}
