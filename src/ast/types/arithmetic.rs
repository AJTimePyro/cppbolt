use super::Type;
use crate::ast::expr::BinaryOp;

impl Type {
    pub fn integer_promotion(&self) -> Type {
        match self.strip_const() {
            Type::Bool
            | Type::Char
            | Type::SignedChar
            | Type::UnsignedChar
            | Type::Short
            | Type::UnsignedShort
            | Type::Char16 => Type::Int,
            Type::Enum(e) => (*e.promotion).clone(),
            other => other.clone(),
        }
    }

    pub fn usual_arithmetic_conversion(&self, other: &Type) -> Type {
        let left = self.strip_reference().integer_promotion();
        let right = other.strip_reference().integer_promotion();
        if left == Type::LongDouble || right == Type::LongDouble {
            return Type::LongDouble;
        }
        if left == Type::Double || right == Type::Double {
            return Type::Double;
        }
        if left == Type::Float || right == Type::Float {
            return Type::Float;
        }
        let (left_rank, left_unsigned) = integer_rank(&left);
        let (right_rank, right_unsigned) = integer_rank(&right);
        let rank = left_rank.max(right_rank);
        // On ILP32, long has higher rank than int but the same range.
        let unsigned = (left_unsigned || right_unsigned)
            && (rank < 2
                || (left_rank == rank && left_unsigned)
                || (right_rank == rank && right_unsigned));
        match (rank, unsigned) {
            (2, true) => Type::UnsignedLongLong,
            (2, false) => Type::LongLong,
            (1, true) => Type::UnsignedLong,
            (1, false) => Type::Long,
            (_, true) => Type::UnsignedInt,
            (_, false) => Type::Int,
        }
    }
}

pub(crate) fn builtin_binary_result_type(op: &BinaryOp, lty: &Type, rty: &Type) -> Type {
    match op {
        BinaryOp::LogicalAnd
        | BinaryOp::LogicalOr
        | BinaryOp::Eq
        | BinaryOp::Ne
        | BinaryOp::Lt
        | BinaryOp::Le
        | BinaryOp::Gt
        | BinaryOp::Ge => Type::Bool,
        BinaryOp::Shl | BinaryOp::Shr => lty.strip_reference().integer_promotion(),
        _ => {
            let lty_d = lty.decay_array();
            let rty_d = rty.decay_array();
            if lty_d.is_pointer() && rty.is_integer() {
                lty_d
            } else if rty_d.is_pointer() && lty.is_integer() && *op == BinaryOp::Add {
                rty_d
            } else if lty_d.is_pointer() && rty_d.is_pointer() && *op == BinaryOp::Sub {
                Type::Int
            } else {
                lty.strip_reference()
                    .usual_arithmetic_conversion(rty.strip_reference())
            }
        }
    }
}

fn integer_rank(ty: &Type) -> (u8, bool) {
    let rank = match ty {
        Type::LongLong | Type::UnsignedLongLong => 2,
        Type::Long | Type::UnsignedLong => 1,
        _ => 0,
    };
    (rank, !ty.is_signed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::FunctionQualifiers;

    #[test]
    fn ilp32_integer_promotions_and_common_type() {
        assert_eq!(Type::UnsignedShort.integer_promotion(), Type::Int);
        assert_eq!(Type::UnsignedInt.integer_promotion(), Type::UnsignedInt);
        for (left, right, expected) in [
            (Type::UnsignedShort, Type::Short, Type::Int),
            (Type::Long, Type::UnsignedInt, Type::UnsignedLong),
            (Type::LongLong, Type::UnsignedLong, Type::LongLong),
            (
                Type::UnsignedLongLong,
                Type::LongLong,
                Type::UnsignedLongLong,
            ),
            (Type::Float, Type::Double, Type::Double),
            (Type::Double, Type::LongDouble, Type::LongDouble),
            (Type::Float, Type::LongDouble, Type::LongDouble),
            (Type::Int, Type::LongDouble, Type::LongDouble),
        ] {
            assert_eq!(left.usual_arithmetic_conversion(&right), expected);
            assert_eq!(right.usual_arithmetic_conversion(&left), expected);
        }
    }

    #[test]
    fn long_double_has_a_distinct_type_identity() {
        assert_ne!(Type::LongDouble, Type::Double);
        assert!(Type::LongDouble.is_floating());
        assert_eq!(Type::LongDouble.to_c_type(), "long double");
        assert_eq!(
            Type::from_scalar_name("long double"),
            Some(Type::LongDouble)
        );
        let empty = crate::collections::HashMap::default();
        assert_eq!(Type::LongDouble.size_of(&empty), 8);
        assert_eq!(Type::LongDouble.align_of(&empty), 8);
        assert_eq!(
            Type::Struct("Missing".to_string()).checked_size_of(&empty),
            None
        );
        assert_eq!(
            Type::LongDouble.to_wasm_type(),
            Some(crate::ast::types::WasmType::F64)
        );
    }

    #[test]
    fn function_reference_decays_to_pointer_to_function() {
        let function = Type::Function {
            return_type: Box::new(Type::Int),
            param_types: vec![Type::Int],
            qualifiers: FunctionQualifiers {
                is_variadic: true,
                ..Default::default()
            },
        };
        let pointer = Type::Pointer(Box::new(function.clone()));
        assert_eq!(function.decay_function(), pointer);
        assert_eq!(
            Type::Reference(Box::new(function)).decay_function(),
            pointer
        );
        assert!(pointer.to_c_type().contains("int, ..."));
        assert_eq!(pointer.decay_function(), pointer);
    }
}
