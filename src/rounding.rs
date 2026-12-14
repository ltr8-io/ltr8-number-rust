use core::ops::Neg;
use core::str::FromStr;

/// A binary format of IEEE 754, whose bits are a sign, an exponent and a fraction, in that order.
pub(crate) struct Format {
    /// The bits of a significand, the one that is not stored among them.
    digits: u32,
    /// The power of two that the last bit of the least value stands for.
    least: i64,
    /// The power of two that the first bit of the greatest value stands for.
    greatest: i64,
}

/// A type of the platform's that a text is rounded to.
pub(crate) trait Float: Copy + FromStr + Neg<Output = Self> {
    const FORMAT: Format;

    /// The value above zero of these bits.
    fn of_magnitude(bits: u64) -> Self;

    /// The same special value as this.
    fn of_special(value: f64) -> Self;

    fn is_infinite(self) -> bool;
}

impl Float for f32 {
    const FORMAT: Format = Format {
        digits: 24,
        least: -149,
        greatest: 127,
    };

    fn of_magnitude(bits: u64) -> Self {
        Self::from_bits(bits as u32)
    }

    fn of_special(value: f64) -> Self {
        value as Self
    }

    fn is_infinite(self) -> bool {
        self.is_infinite()
    }
}

impl Float for f64 {
    const FORMAT: Format = Format {
        digits: 53,
        least: -1074,
        greatest: 1023,
    };

    fn of_magnitude(bits: u64) -> Self {
        Self::from_bits(bits)
    }

    fn of_special(value: f64) -> Self {
        value
    }

    fn is_infinite(self) -> bool {
        self.is_infinite()
    }
}

/// A value of `significand` times two to the power of `exponent`, and a little more where `more`.
#[derive(Clone, Copy)]
pub(crate) struct Binary {
    pub(crate) significand: u64,
    pub(crate) exponent: i64,
    pub(crate) more: bool,
}

impl Binary {
    /// Reads digits of a radix that is a power of two. An integer may be of more bits than any
    /// format holds, so the bits past the first 64 are kept as whether one is set.
    pub(crate) fn of_digits(digits: impl Iterator<Item = u8>, radix: u32) -> Self {
        let bits = radix.trailing_zeros();
        let mut value = Self {
            significand: 0,
            exponent: 0,
            more: false,
        };
        for digit in digits {
            let digit = char::from(digit).to_digit(radix).unwrap_or(0);
            if value.significand >> (64 - bits) == 0 {
                value.significand = (value.significand << bits) | u64::from(digit);
            } else {
                value.exponent += i64::from(bits);
                value.more |= digit != 0;
            }
        }
        value
    }

    /// The bits, but for the sign, of the nearest value of a format, ties to even. It is an
    /// infinity where the value is too large.
    pub(crate) fn nearest(self, format: &Format) -> u64 {
        if self.significand == 0 {
            return 0;
        }
        let zeros = self.significand.leading_zeros();
        let significand = u128::from(self.significand << zeros);
        let lowest = self.exponent - i64::from(zeros);
        if lowest + 63 > format.greatest {
            // The stored exponent after the greatest value's.
            let exponent = format.greatest - format.least - i64::from(format.digits) + 3;
            return (exponent as u64) << (format.digits - 1);
        }
        let unit = (lowest + 64 - i64::from(format.digits)).max(format.least);
        let dropped = unit - lowest;
        if dropped > 64 {
            return 0;
        }
        let kept = (significand >> dropped) as u64;
        let rest = significand & ((1 << dropped) - 1);
        let half = 1 << (dropped - 1);
        let up = rest > half || rest == half && (self.more || kept & 1 == 1);
        // The stored exponent is one more than the units past the least where the first bit is set,
        // and that bit is what adds the one. A carry out of the significand adds one the same way.
        (((unit - format.least) as u64) << (format.digits - 1)) + kept + u64::from(up)
    }
}

/// The nearest value of a type, rounded once.
pub(crate) fn nearest<F: Float>(negative: bool, value: Binary) -> F {
    let magnitude = F::of_magnitude(value.nearest(&F::FORMAT));
    if negative { -magnitude } else { magnitude }
}
