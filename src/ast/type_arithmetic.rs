use super::types::Type;

impl Type {
    pub fn integer_promotion(&self) -> Type {
        match self.strip_const() {
            Type::Bool
            | Type::Char
            | Type::SignedChar
            | Type::UnsignedChar
            | Type::Short
            | Type::UnsignedShort
            | Type::Enum(_) => Type::Int,
            other => other.clone(),
        }
    }

    pub fn usual_arithmetic_conversion(&self, other: &Type) -> Type {
        let left = self.strip_reference().integer_promotion();
        let right = other.strip_reference().integer_promotion();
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

fn integer_rank(ty: &Type) -> (u8, bool) {
    let rank = match ty {
        Type::LongLong | Type::UnsignedLongLong => 2,
        Type::Long | Type::UnsignedLong => 1,
        _ => 0,
    };
    (rank, !ty.is_signed())
}
