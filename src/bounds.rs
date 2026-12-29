//! The size, the bounds and the step of a format: what they hold, whether they admit a value at
//! all, and the judgement of a value by them.

use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cmp::Ordering;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{BigInt, BigUint, Sign as BigSign};

use crate::error::{BuildError, Constraint, NumberParserError};
use crate::exact::{BOUND_DIGITS, BOUND_EXPONENT, Exact};

/// The most bits of a size: 2^3401 has 1,024 digits, a bound's most, and 2^3402 has 1,025.
const MOST_BITS: u64 = 3_401;

/// The size of an integer, in bits and signedness.
///
/// With `bits` of N, a signed size holds two's complement's range, -2^(N-1) to 2^(N-1) - 1, and an
/// unsigned one the raw bits', 0 to 2^N - 1. It judges the value read, and nothing in the text is
/// a bit pattern: `-1` is outside every unsigned size, and `0xff` is 255. `bits` is 1 to 3,401,
/// judged where a format is made.
///
/// An [`IntegerFormat`](crate::IntegerFormat) refuses a value outside it as
/// [`NumberParserError::Size`]. A [`DecimalFormat`](crate::DecimalFormat) and a
/// [`FloatFormat`](crate::FloatFormat) take one and read as with none, but that no format is made
/// where a bound lies outside it, or where it and the bounds leave no value between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntegerSize {
    /// How many bits.
    pub bits: u64,
    /// Whether the size is signed.
    pub signed: bool,
}

impl IntegerSize {
    /// A signed size of this many bits.
    pub const fn signed(bits: u64) -> Self {
        Self { bits, signed: true }
    }

    /// An unsigned size of this many bits.
    pub const fn unsigned(bits: u64) -> Self {
        Self {
            bits,
            signed: false,
        }
    }

    /// The least and the greatest integer the size holds.
    fn ends(self) -> (BigInt, BigInt) {
        let one = BigInt::from(1u8);
        if self.signed {
            let half = &one << (self.bits - 1);
            (-half.clone(), half - one)
        } else {
            (BigInt::default(), (&one << self.bits) - one)
        }
    }
}

/// A bound or a step of a format: an integer of Rust's, a `BigInt` or a `BigDecimal`.
///
/// No `f64` makes one, since `0.3` is not three tenths. A bound of three tenths is a `BigDecimal`,
/// read from its text. A bound has at most 1,024 digits, and a power of ten of -8,192 to 8,192,
/// judged where a format is made. Two are equal where their digits and their scales are, as they
/// were given: `1` and `1.0` are of the same value, and are not equal.
#[derive(Debug, Clone)]
pub struct NumberBound(BigDecimal);

impl PartialEq for NumberBound {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_bigint_and_scale() == other.0.as_bigint_and_scale()
    }
}

impl Eq for NumberBound {}

impl core::hash::Hash for NumberBound {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        let (digits, scale) = self.0.as_bigint_and_scale();
        digits.hash(state);
        scale.hash(state);
    }
}

macro_rules! bound_from {
    ($($type:ty)*) => {
        $(
            impl From<$type> for NumberBound {
                fn from(value: $type) -> Self {
                    Self(value.into())
                }
            }
        )*
    };
}

bound_from!(i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 BigInt BigDecimal);

impl NumberBound {
    /// The bound, as the exact decimal it was given as.
    pub fn as_decimal(&self) -> &BigDecimal {
        &self.0
    }

    /// The bound as it is judged, or a refusal where it is past the greatest size.
    fn prepare(&self, constraint: Constraint) -> Result<Bound, BuildError> {
        let (digits, scale) = self.0.as_bigint_and_scale();
        if !(-BOUND_EXPONENT..=BOUND_EXPONENT).contains(&scale) {
            return Err(BuildError(
                "the power of ten of a bound is not -8192 to 8192",
            ));
        }
        let too_long = Err(BuildError("a bound has more than 1024 digits"));
        // An integer of four bits a digit is past the greatest, and is refused unwritten.
        if digits.bits() > 4 * BOUND_DIGITS as u64 {
            return too_long;
        }
        let written = digits.magnitude().to_string().into_bytes();
        if written.len() > BOUND_DIGITS {
            return too_long;
        }
        Ok(Bound {
            negative: digits.sign() == BigSign::Minus,
            digits: written,
            power: -scale,
            constraint,
        })
    }
}

/// The width of a float that a format's bounds are rounded to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Binary {
    B64,
    B32,
}

impl Binary {
    /// The nearest value of the width to a decimal, ties to even, rounded once.
    fn nearest(self, negative: bool, digits: &[u8], power: i64) -> f64 {
        let text = format!(
            "{}{}e{power}",
            if negative { "-" } else { "" },
            core::str::from_utf8(digits).unwrap_or("0")
        );
        match self {
            Self::B64 => text.parse::<f64>().unwrap_or(f64::NAN),
            Self::B32 => text.parse::<f32>().map_or(f64::NAN, f64::from),
        }
    }

    /// The next value of the width above this finite one.
    fn next_up(self, value: f64) -> f64 {
        match self {
            Self::B64 => next_up_64(value),
            Self::B32 => f64::from(next_up_32(value as f32)),
        }
    }

    fn next_down(self, value: f64) -> f64 {
        -self.next_up(-value)
    }

    /// The least magnitude that rounds to an infinity of the width, of the sign: the greatest
    /// finite float and half its unit in the last place, 2^1024 - 2^970 or 2^128 - 2^103.
    fn overflow(self, negative: bool) -> Fraction {
        let (top, half): (usize, usize) = match self {
            Self::B64 => (1024, 970),
            Self::B32 => (128, 103),
        };
        let one = BigInt::from(1u8);
        let magnitude: BigInt = (one.clone() << top) - (one.clone() << half);
        Fraction {
            numerator: if negative { -magnitude } else { magnitude },
            denominator: one,
        }
    }

    /// Whether the significand of this value of the width is even.
    fn is_even(self, value: f64) -> bool {
        match self {
            Self::B64 => value.abs().to_bits() & 1 == 0,
            Self::B32 => (value as f32).abs().to_bits() & 1 == 0,
        }
    }
}

fn next_up_64(value: f64) -> f64 {
    if value.is_nan() || value == f64::INFINITY {
        return value;
    }
    if value == 0.0 {
        return f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits + 1 } else { bits - 1 })
}

fn next_up_32(value: f32) -> f32 {
    if value.is_nan() || value == f32::INFINITY {
        return value;
    }
    if value == 0.0 {
        return f32::from_bits(1);
    }
    let bits = value.to_bits();
    f32::from_bits(if value > 0.0 { bits + 1 } else { bits - 1 })
}

/// A bound or a step as it is judged: digits, the first of them not zero unless all are, and a
/// power of ten.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Bound {
    negative: bool,
    digits: Vec<u8>,
    power: i64,
    /// The constraint the bound is, which says whether it is exclusive.
    constraint: Constraint,
}

impl Bound {
    fn of_integer(value: &BigInt, constraint: Constraint) -> Self {
        Self {
            negative: value.sign() == BigSign::Minus,
            digits: value.magnitude().to_string().into_bytes(),
            power: 0,
            constraint,
        }
    }

    pub(crate) fn exact(&self) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'_>> {
        Exact::new(self.negative, self.digits.iter().copied(), self.power)
    }

    fn exclusive(&self) -> bool {
        matches!(
            self.constraint,
            Constraint::ExclusiveMin | Constraint::ExclusiveMax
        )
    }

    fn magnitude(&self) -> BigUint {
        BigUint::parse_bytes(&self.digits, 10).unwrap_or_default()
    }

    fn fraction(&self) -> Fraction {
        let sign = if self.negative {
            BigSign::Minus
        } else {
            BigSign::Plus
        };
        let magnitude = BigInt::from_biguint(sign, self.magnitude());
        let ten = BigInt::from(10u8);
        if self.power >= 0 {
            Fraction {
                numerator: magnitude * ten.pow(self.power as u32),
                denominator: BigInt::from(1u8),
            }
        } else {
            Fraction {
                numerator: magnitude,
                denominator: ten.pow(self.power.unsigned_abs() as u32),
            }
        }
    }
}

/// An exact fraction whose denominator is above zero.
struct Fraction {
    numerator: BigInt,
    denominator: BigInt,
}

impl Fraction {
    /// The exact value of a finite float.
    fn of_float(value: f64) -> Self {
        let bits = value.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i64;
        let fraction = bits & ((1 << 52) - 1);
        let (significand, power) = if exponent == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1 << 52), exponent - 1075)
        };
        let mut numerator = BigInt::from(significand);
        if value.is_sign_negative() {
            numerator = -numerator;
        }
        let one = BigInt::from(1u8);
        if power >= 0 {
            Self {
                numerator: numerator << power as usize,
                denominator: one,
            }
        } else {
            Self {
                numerator,
                denominator: one << power.unsigned_abs() as usize,
            }
        }
    }

    fn halfway(low: f64, high: f64) -> Self {
        let (low, high) = (Self::of_float(low), Self::of_float(high));
        Self {
            numerator: low.numerator * &high.denominator + high.numerator * &low.denominator,
            denominator: low.denominator * high.denominator * BigInt::from(2u8),
        }
    }
}

/// The integer at or below a fraction, and above it where it is not one.
fn floor_and_whole(numerator: &BigInt, denominator: &BigInt) -> (BigInt, bool) {
    let quotient = numerator / denominator;
    let rest = numerator % denominator;
    let zero = BigInt::default();
    if rest == zero {
        (quotient, true)
    } else if (rest < zero) != (*denominator < zero) {
        (quotient - 1, false)
    } else {
        (quotient, false)
    }
}

/// Whether a multiple of the step lies from `low` to `high`, each end held or not.
fn holds_multiple(
    low: &Fraction,
    low_exclusive: bool,
    high: &Fraction,
    high_exclusive: bool,
    step: &Fraction,
) -> bool {
    let quotient = |of: &Fraction| {
        floor_and_whole(
            &(&of.numerator * &step.denominator),
            &(&of.denominator * &step.numerator),
        )
    };
    let (floor, whole) = quotient(low);
    let least = if whole && !low_exclusive {
        floor
    } else {
        floor + 1
    };
    let (floor, whole) = quotient(high);
    let greatest = if whole && high_exclusive {
        floor - 1
    } else {
        floor
    };
    least <= greatest
}

/// The bounds and the step that a format was given, before they are judged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Given {
    pub(crate) min: Option<NumberBound>,
    pub(crate) exclusive_min: Option<NumberBound>,
    pub(crate) max: Option<NumberBound>,
    pub(crate) exclusive_max: Option<NumberBound>,
    pub(crate) multiple_of: Option<NumberBound>,
}

/// One end of the range a format's options leave, for the judgement of whether it holds a value.
struct Side<'b> {
    bound: Option<&'b Bound>,
    exact: Fraction,
    exclusive: bool,
    rounded: Option<f64>,
}

/// A format's size, bounds and step, judged to admit a value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Bounds {
    given: Given,
    size: Option<IntegerSize>,
    /// The size's least and greatest integer.
    ends: Option<(Bound, Bound)>,
    lower: Option<Bound>,
    upper: Option<Bound>,
    step: Option<Bound>,
    /// The step's digits, with no power of ten, for the judgement of a multiple.
    step_digits: Option<BigUint>,
    /// Of a float, the bits of the bounds rounded to its width.
    rounded: (Option<u64>, Option<u64>),
}

impl Bounds {
    /// No size, no bound and no step.
    pub(crate) const NONE: Self = Self {
        given: Given {
            min: None,
            exclusive_min: None,
            max: None,
            exclusive_max: None,
            multiple_of: None,
        },
        size: None,
        ends: None,
        lower: None,
        upper: None,
        step: None,
        step_digits: None,
        rounded: (None, None),
    };

    /// Judges the options, rounding the bounds to a float's width where the format reads one.
    pub(crate) fn new(
        given: Given,
        size: Option<IntegerSize>,
        binary: Option<Binary>,
    ) -> Result<Self, BuildError> {
        if let Some(size) = size {
            if size.bits == 0 || size.bits > MOST_BITS {
                return Err(BuildError("the bits of a size are not 1 to 3401"));
            }
        }
        let prepare = |bound: &Option<NumberBound>, constraint| match bound {
            Some(bound) => bound.prepare(constraint).map(Some),
            None => Ok(None),
        };
        let min = prepare(&given.min, Constraint::Min)?;
        let exclusive_min = prepare(&given.exclusive_min, Constraint::ExclusiveMin)?;
        let max = prepare(&given.max, Constraint::Max)?;
        let exclusive_max = prepare(&given.exclusive_max, Constraint::ExclusiveMax)?;
        let step = prepare(&given.multiple_of, Constraint::MultipleOf)?;
        if min.is_some() && exclusive_min.is_some() {
            return Err(BuildError("min and exclusive_min are both set"));
        }
        if max.is_some() && exclusive_max.is_some() {
            return Err(BuildError("max and exclusive_max are both set"));
        }
        if step
            .as_ref()
            .is_some_and(|step| step.negative || step.exact().is_zero())
        {
            return Err(BuildError("multiple_of is not above zero"));
        }
        let lower = min.or(exclusive_min);
        let upper = max.or(exclusive_max);
        let mut rounded = (None, None);
        if let Some(binary) = binary {
            let round = |bound: &Option<Bound>| -> Result<Option<f64>, BuildError> {
                let Some(bound) = bound else {
                    return Ok(None);
                };
                let value = binary.nearest(bound.negative, &bound.digits, bound.power);
                if value.is_infinite() {
                    return Err(BuildError(
                        "a bound rounds to an infinity of the width, and a bound is finite",
                    ));
                }
                Ok(Some(value))
            };
            rounded = (round(&lower)?, round(&upper)?);
        }
        let ends = size.map(|size| {
            let (least, greatest) = size.ends();
            (
                Bound::of_integer(&least, Constraint::Size),
                Bound::of_integer(&greatest, Constraint::Size),
            )
        });
        if let Some((least, greatest)) = &ends {
            for bound in [&lower, &upper].into_iter().flatten() {
                if bound.exact().compare(&least.exact()).is_lt()
                    || bound.exact().compare(&greatest.exact()).is_gt()
                {
                    return Err(BuildError("a bound is outside the size"));
                }
            }
        }
        let bounds = Self {
            given,
            size,
            step_digits: step.as_ref().map(Bound::magnitude),
            ends,
            lower,
            upper,
            step,
            rounded: (rounded.0.map(f64::to_bits), rounded.1.map(f64::to_bits)),
        };
        bounds.check_range(binary)?;
        Ok(bounds)
    }

    fn side<'b>(
        &self,
        bound: Option<&'b Bound>,
        rounded: Option<u64>,
        end: Option<&'b Bound>,
        binary: Option<Binary>,
    ) -> Option<Side<'b>> {
        if let Some(bound) = bound {
            let rounded = rounded.map(f64::from_bits);
            return Some(Side {
                bound: Some(bound),
                exact: match rounded {
                    Some(value) => Fraction::of_float(value),
                    None => bound.fraction(),
                },
                exclusive: bound.exclusive(),
                rounded,
            });
        }
        let end = end?;
        match binary {
            None => Some(Side {
                bound: None,
                exact: end.fraction(),
                exclusive: false,
                rounded: None,
            }),
            Some(binary) => {
                let value = binary.nearest(end.negative, &end.digits, end.power);
                (!value.is_infinite()).then(|| Side {
                    bound: None,
                    exact: Fraction::of_float(value),
                    exclusive: false,
                    rounded: Some(value),
                })
            }
        }
    }

    /// Refuses bounds, and a size where a bound is not given, that leave no value, or no multiple
    /// of the step, between them.
    fn check_range(&self, binary: Option<Binary>) -> Result<(), BuildError> {
        let ends = self.ends.as_ref();
        let lower = self.side(
            self.lower.as_ref(),
            self.rounded.0,
            ends.map(|ends| &ends.0),
            binary,
        );
        let upper = self.side(
            self.upper.as_ref(),
            self.rounded.1,
            ends.map(|ends| &ends.1),
            binary,
        );
        let (Some(lower), Some(upper)) = (lower, upper) else {
            return Ok(());
        };
        let order = match (lower.rounded, upper.rounded) {
            (Some(low), Some(high)) => low.partial_cmp(&high).unwrap_or(Ordering::Equal),
            _ => match (lower.bound, upper.bound) {
                (Some(low), Some(high)) => low.exact().compare(&high.exact()),
                _ => compare_fractions(&lower.exact, &upper.exact),
            },
        };
        if order.is_gt() || order.is_eq() && (lower.exclusive || upper.exclusive) {
            return Err(BuildError("no value lies between the bounds"));
        }
        if let (Some(binary), Some(low), Some(high)) = (binary, lower.rounded, upper.rounded) {
            let least = if lower.exclusive {
                binary.next_up(low)
            } else {
                low
            };
            let greatest = if upper.exclusive {
                binary.next_down(high)
            } else {
                high
            };
            if least > greatest {
                return Err(BuildError("no float of the width lies between the bounds"));
            }
            if let Some(step) = &self.step {
                if !float_holds_multiple(least, greatest, binary, &step.fraction()) {
                    return Err(BuildError(
                        "no float that a multiple of multiple_of rounds to lies between the bounds",
                    ));
                }
            }
            return Ok(());
        }
        if let Some(step) = &self.step {
            let step = step.fraction();
            if !holds_multiple(
                &lower.exact,
                lower.exclusive,
                &upper.exact,
                upper.exclusive,
                &step,
            ) {
                return Err(BuildError(
                    "no multiple of multiple_of lies between the bounds",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn given(&self) -> &Given {
        &self.given
    }

    pub(crate) fn size(&self) -> Option<IntegerSize> {
        self.size
    }

    /// The bounds rounded to a float's width, the lower and the upper.
    pub(crate) fn rounded(&self) -> (Option<f64>, Option<f64>) {
        (
            self.rounded.0.map(f64::from_bits),
            self.rounded.1.map(f64::from_bits),
        )
    }

    /// Whether any bound or the step is set: a NaN is refused under one.
    pub(crate) fn any(&self) -> bool {
        self.lower.is_some() || self.upper.is_some() || self.step.is_some()
    }

    /// Refuses an integer outside the size.
    pub(crate) fn judge_size<D>(&self, value: &Exact<D>) -> Result<(), NumberParserError>
    where
        D: DoubleEndedIterator<Item = u8> + Clone,
    {
        let (Some(size), Some((least, greatest))) = (self.size, &self.ends) else {
            return Ok(());
        };
        if value.compare(&least.exact()).is_lt() || value.compare(&greatest.exact()).is_gt() {
            return Err(NumberParserError::Size {
                bits: size.bits,
                signed: size.signed,
            });
        }
        Ok(())
    }

    /// Refuses an exact value outside the bounds, the lower first, or off the step.
    pub(crate) fn judge<D>(&self, value: &Exact<D>) -> Result<(), NumberParserError>
    where
        D: DoubleEndedIterator<Item = u8> + Clone,
    {
        if let Some(bound) = &self.lower {
            let order = value.compare(&bound.exact());
            if order.is_lt() || bound.exclusive() && order.is_eq() {
                return Err(NumberParserError::value(bound.constraint));
            }
        }
        if let Some(bound) = &self.upper {
            let order = value.compare(&bound.exact());
            if order.is_gt() || bound.exclusive() && order.is_eq() {
                return Err(NumberParserError::value(bound.constraint));
            }
        }
        self.judge_step(|step, power| value.is_multiple_of(step, power))
    }

    /// Refuses a float outside the bounds rounded to its width, the lower first. A NaN is judged
    /// before.
    pub(crate) fn judge_float(&self, value: f64) -> Result<(), NumberParserError> {
        let (lower, upper) = self.rounded();
        if let (Some(bound), Some(rounded)) = (&self.lower, lower) {
            if value < rounded || bound.exclusive() && value == rounded {
                return Err(NumberParserError::value(bound.constraint));
            }
        }
        if let (Some(bound), Some(rounded)) = (&self.upper, upper) {
            if value > rounded || bound.exclusive() && value == rounded {
                return Err(NumberParserError::value(bound.constraint));
            }
        }
        Ok(())
    }

    /// Refuses a value that the test says is no multiple of the step, given as its digits and its
    /// power of ten.
    pub(crate) fn judge_step(
        &self,
        multiple: impl FnOnce(&BigUint, i64) -> bool,
    ) -> Result<(), NumberParserError> {
        match (&self.step, &self.step_digits) {
            (Some(step), Some(digits)) if !multiple(digits, step.power) => {
                Err(NumberParserError::value(Constraint::MultipleOf))
            }
            _ => Ok(()),
        }
    }

    /// Whether a step is set.
    pub(crate) fn has_step(&self) -> bool {
        self.step.is_some()
    }
}

fn compare_fractions(low: &Fraction, high: &Fraction) -> Ordering {
    (&low.numerator * &high.denominator).cmp(&(&high.numerator * &low.denominator))
}

/// Whether a multiple of the step has a float of the width from `least` to `greatest`: whether
/// one lies among the exact values that round into them, from halfway below the least to halfway
/// above the greatest, each end held where a value at it rounds into them, ties going to the even
/// float. Past the greatest finite float of either sign, the values that round to it end halfway
/// to the next power of two, which rounds to the infinity, and so is not held.
fn float_holds_multiple(least: f64, greatest: f64, binary: Binary, step: &Fraction) -> bool {
    let below = binary.next_down(least);
    let above = binary.next_up(greatest);
    let (low, low_exclusive) = if below.is_infinite() {
        (binary.overflow(true), true)
    } else {
        (Fraction::halfway(below, least), !binary.is_even(least))
    };
    let (high, high_exclusive) = if above.is_infinite() {
        (binary.overflow(false), true)
    } else {
        (
            Fraction::halfway(greatest, above),
            !binary.is_even(greatest),
        )
    };
    holds_multiple(&low, low_exclusive, &high, high_exclusive, step)
}
