//! `intmax_t`/`uintmax_t` arithmetic for `#if` expressions.
//!
//! C++17 [cpp.cond]/4 evaluates every `#if` expression in `intmax_t` or
//! `uintmax_t`; `PpInt` carries which one applies plus the bit pattern.

use super::Op;

/// A value in a `#if` expression. C++17 [cpp.cond]/4 evaluates the expression
/// in `intmax_t`/`uintmax_t`: `unsigned` tracks which one applies, `value`
/// holds the bit pattern either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PpInt {
    pub(super) value: u64,
    pub(super) unsigned: bool,
}

impl PpInt {
    pub(super) fn signed(value: i64) -> Self {
        Self {
            value: value as u64,
            unsigned: false,
        }
    }

    pub(super) fn unsigned(value: u64) -> Self {
        Self {
            value,
            unsigned: true,
        }
    }

    pub(super) fn is_zero(self) -> bool {
        self.value == 0
    }

    pub(super) fn as_i64(self) -> i64 {
        self.value as i64
    }
}

/// Usual arithmetic conversions: if either operand is unsigned, both become
/// `uintmax_t`; otherwise both stay `intmax_t`.
fn usual_conversions(left: PpInt, right: PpInt) -> (PpInt, PpInt) {
    if left.unsigned || right.unsigned {
        (PpInt::unsigned(left.value), PpInt::unsigned(right.value))
    } else {
        (left, right)
    }
}

pub(super) fn reduce(values: &mut Vec<PpInt>, op: Op) -> Result<(), &'static str> {
    match op {
        Op::Unary("!") => {
            let value = values.pop().ok_or("missing operand")?;
            values.push(PpInt::signed(i64::from(value.is_zero())));
        }
        Op::Unary("~") => {
            let value = values.pop().ok_or("missing operand")?;
            values.push(if value.unsigned {
                PpInt::unsigned(!value.value)
            } else {
                PpInt::signed(!value.as_i64())
            });
        }
        Op::Unary("-") => {
            let value = values.pop().ok_or("missing operand")?;
            values.push(if value.unsigned {
                PpInt::unsigned(value.value.wrapping_neg())
            } else {
                PpInt::signed(value.as_i64().wrapping_neg())
            });
        }
        Op::Unary("+") => {}
        Op::Binary("||") => {
            let right = values.pop().ok_or("missing operand")?;
            let left = values.pop().ok_or("missing operand")?;
            values.push(PpInt::signed(i64::from(!left.is_zero() || !right.is_zero())));
        }
        Op::Binary("&&") => {
            let right = values.pop().ok_or("missing operand")?;
            let left = values.pop().ok_or("missing operand")?;
            values.push(PpInt::signed(i64::from(!left.is_zero() && !right.is_zero())));
        }
        Op::Binary("|") => binary(values, |a, b| bitwise(a, b, |a, b| a | b))?,
        Op::Binary("^") => binary(values, |a, b| bitwise(a, b, |a, b| a ^ b))?,
        Op::Binary("&") => binary(values, |a, b| bitwise(a, b, |a, b| a & b))?,
        Op::Binary("==") => binary(values, |a, b| {
            PpInt::signed(i64::from(a.value == b.value))
        })?,
        Op::Binary("!=") => binary(values, |a, b| {
            PpInt::signed(i64::from(a.value != b.value))
        })?,
        Op::Binary("<") => binary(values, |a, b| compare(a, b, |a, b| a < b, |a, b| a < b))?,
        Op::Binary("<=") => binary(values, |a, b| compare(a, b, |a, b| a <= b, |a, b| a <= b))?,
        Op::Binary(">") => binary(values, |a, b| compare(a, b, |a, b| a > b, |a, b| a > b))?,
        Op::Binary(">=") => binary(values, |a, b| compare(a, b, |a, b| a >= b, |a, b| a >= b))?,
        Op::Binary("<<") => binary(values, |a, b| shift(a, b, |v, n| v.wrapping_shl(n), |v, n| v.wrapping_shl(n)))?,
        Op::Binary(">>") => binary(values, |a, b| shift(a, b, |v, n| v.wrapping_shr(n), |v, n| v.wrapping_shr(n)))?,
        Op::Binary("+") => binary(values, |a, b| arithmetic(a, b, i64::wrapping_add, u64::wrapping_add))?,
        Op::Binary("-") => binary(values, |a, b| arithmetic(a, b, i64::wrapping_sub, u64::wrapping_sub))?,
        Op::Binary("*") => binary(values, |a, b| arithmetic(a, b, i64::wrapping_mul, u64::wrapping_mul))?,
        Op::Binary("/") => divide(values, false)?,
        Op::Binary("%") => divide(values, true)?,
        Op::Colon => conditional(values)?,
        Op::LParen | Op::Question | Op::Binary(_) | Op::Unary(_) => {
            return Err("invalid #if expression");
        }
    }
    Ok(())
}

/// `/` and `%` after the usual arithmetic conversions. Signed overflow wraps
/// instead of trapping (`LLONG_MIN / -1` stays `LLONG_MIN`).
fn divide(values: &mut Vec<PpInt>, remainder: bool) -> Result<(), &'static str> {
    let right = values.pop().ok_or("missing operand")?;
    let left = values.pop().ok_or("missing operand")?;
    if right.is_zero() {
        return Err("division by zero in #if expression");
    }
    let (left, right) = usual_conversions(left, right);
    values.push(if left.unsigned {
        PpInt::unsigned(if remainder {
            left.value % right.value
        } else {
            left.value / right.value
        })
    } else {
        PpInt::signed(if remainder {
            left.as_i64().wrapping_rem(right.as_i64())
        } else {
            left.as_i64().wrapping_div(right.as_i64())
        })
    });
    Ok(())
}

/// `cond ? then : else`. The second and third operands undergo the usual
/// arithmetic conversions, so `1 ? -1 : 0ULL` is `uintmax_t`.
fn conditional(values: &mut Vec<PpInt>) -> Result<(), &'static str> {
    let else_value = values.pop().ok_or("missing operand")?;
    let then_value = values.pop().ok_or("missing operand")?;
    let condition = values.pop().ok_or("missing operand")?;
    let (then_value, else_value) = usual_conversions(then_value, else_value);
    values.push(if condition.is_zero() {
        else_value
    } else {
        then_value
    });
    Ok(())
}

fn binary(values: &mut Vec<PpInt>, operation: fn(PpInt, PpInt) -> PpInt) -> Result<(), &'static str> {
    let right = values.pop().ok_or("missing operand")?;
    let left = values.pop().ok_or("missing operand")?;
    values.push(operation(left, right));
    Ok(())
}

fn bitwise(left: PpInt, right: PpInt, operation: fn(u64, u64) -> u64) -> PpInt {
    let (left, right) = usual_conversions(left, right);
    let value = operation(left.value, right.value);
    if left.unsigned {
        PpInt::unsigned(value)
    } else {
        PpInt::signed(value as i64)
    }
}

fn compare(
    left: PpInt,
    right: PpInt,
    signed_compare: fn(i64, i64) -> bool,
    unsigned_compare: fn(u64, u64) -> bool,
) -> PpInt {
    let (left, right) = usual_conversions(left, right);
    let result = if left.unsigned {
        unsigned_compare(left.value, right.value)
    } else {
        signed_compare(left.as_i64(), right.as_i64())
    };
    PpInt::signed(i64::from(result))
}

/// The result of a shift has the left operand's type; the right operand is
/// not converted.
fn shift(
    left: PpInt,
    right: PpInt,
    signed_shift: fn(i64, u32) -> i64,
    unsigned_shift: fn(u64, u32) -> u64,
) -> PpInt {
    let amount = right.value as u32;
    if left.unsigned {
        PpInt::unsigned(unsigned_shift(left.value, amount))
    } else {
        PpInt::signed(signed_shift(left.as_i64(), amount))
    }
}

fn arithmetic(
    left: PpInt,
    right: PpInt,
    signed_op: fn(i64, i64) -> i64,
    unsigned_op: fn(u64, u64) -> u64,
) -> PpInt {
    let (left, right) = usual_conversions(left, right);
    if left.unsigned {
        PpInt::unsigned(unsigned_op(left.value, right.value))
    } else {
        PpInt::signed(signed_op(left.as_i64(), right.as_i64()))
    }
}
