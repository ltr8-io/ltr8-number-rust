use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::hash::{Hash, Hasher};
use core::str;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{self, BigInt, BigUint};

use crate::error::{Constraint, NumberParserError, Reason};
use crate::exact::{Exact, ExactBinary};
use crate::read::{FromNumber, With};
use crate::rounding::{self, Binary, Float};

/// Further than any exponent that changes an answer, and near enough that no sum of two passes an
/// `i64`: a text has at most 1,024 digits to set against it.
const FAR_EXPONENT: i64 = 1 << 60;

/// The least and the greatest power of ten of a non-zero decimal's leading digit that a
/// `BigDecimal` read takes: IEEE 754 decimal128's, its subnormals among them, so that every finite
/// decimal128 is read.
const LEAST_EXPONENT: i64 = -6_176;
const GREATEST_EXPONENT: i64 = 6_144;

/// A sign written before a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    /// `+`
    Plus,
    /// `-`
    Minus,
}

/// A number's parts as they are written, borrowed from its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NumberForm<'t> {
    /// Decimal digits alone, as `1_000`.
    Integer(IntegerForm<'t>),
    /// An integer in base 16, 8 or 2, as `0xFF`.
    BasedInteger(BasedIntegerForm<'t>),
    /// A decimal with a point or an exponent, as `1.50e3`.
    Float(FloatForm<'t>),
    /// `.nan` or an infinity.
    SpecialValue(SpecialValueForm),
}

/// Decimal digits alone, as `1_000`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntegerForm<'t> {
    pub(crate) sign: Option<Sign>,
    pub(crate) digits: &'t str,
}

/// An integer in base 16, 8 or 2, as `0xFF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BasedIntegerForm<'t> {
    pub(crate) sign: Option<Sign>,
    pub(crate) radix: u32,
    pub(crate) digits: &'t str,
}

/// A decimal with a point or an exponent, as `1.50e3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FloatForm<'t> {
    pub(crate) sign: Option<Sign>,
    pub(crate) decimal: Decimal<'t>,
    pub(crate) max_length: MaxLength,
}

/// The `max_length` of the grammar that read a form, which the form's exact integer is held to.
///
/// It is no part of what is written, so forms of the same parts are equal whatever theirs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MaxLength(pub(crate) u16);

impl PartialEq for MaxLength {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for MaxLength {}

impl Hash for MaxLength {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// `.nan` or an infinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpecialValueForm {
    pub(crate) sign: Option<Sign>,
    pub(crate) value: SpecialValue,
}

/// Which special value a form is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpecialValue {
    /// `.nan`
    Nan,
    /// `.inf` or `.infinity`
    Infinity,
}

/// A rational's parts as they are written, borrowed from its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RationalForm<'t> {
    pub(crate) sign: Option<Sign>,
    pub(crate) numerator: &'t str,
    pub(crate) denominator: &'t str,
}

/// A complex number's parts as they are written, borrowed from its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ComplexForm<'t> {
    pub(crate) real: Option<(Option<Sign>, &'t str)>,
    pub(crate) imaginary_sign: Option<Sign>,
    pub(crate) imaginary: Option<&'t str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Decimal<'t> {
    pub(crate) integer: Option<&'t str>,
    pub(crate) fraction: Option<&'t str>,
    pub(crate) exponent: Option<(Option<Sign>, &'t str)>,
}

pub(crate) struct HexFloatForm<'t> {
    pub(crate) sign: Option<Sign>,
    pub(crate) integer: &'t str,
    pub(crate) fraction: &'t str,
    pub(crate) exponent: (Option<Sign>, &'t str),
}

fn is_minus(sign: Option<Sign>) -> bool {
    sign == Some(Sign::Minus)
}

fn without_separators(digits: &str) -> impl DoubleEndedIterator<Item = u8> + Clone {
    digits.bytes().filter(|&byte| byte != b'_')
}

/// An integer of digits that a rule has read in this radix.
fn integer(digits: &str, radix: u32) -> BigUint {
    let digits: Vec<u8> = without_separators(digits).collect();
    BigUint::parse_bytes(&digits, radix).expect("a rule reads one digit or more")
}

fn signed(sign: Option<Sign>, magnitude: BigUint) -> BigInt {
    let sign = if is_minus(sign) {
        num_bigint::Sign::Minus
    } else {
        num_bigint::Sign::Plus
    };
    BigInt::from_biguint(sign, magnitude)
}

/// An exponent as it is written, held to [`FAR_EXPONENT`].
fn exponent(written: Option<(Option<Sign>, &str)>) -> i64 {
    let Some((sign, digits)) = written else {
        return 0;
    };
    let far = without_separators(digits).fold(0, |value: i64, digit| {
        (value.min(FAR_EXPONENT / 10 - 1)) * 10 + i64::from(digit - b'0')
    });
    if is_minus(sign) { -far } else { far }
}

/// The nearest value of a platform's type to a decimal, which its parser rounds once from the exact
/// value. The grammar has read the text, so all its parser meets is a number it knows.
fn nearest<F: Float>(text: &[u8]) -> F {
    // A form's text is of 1,024 bytes at most, and its spelling for the platform's parser of a few
    // more, so its separators are taken out on the stack.
    let mut plain = [0u8; 1100];
    let mut length = 0;
    for &byte in text.iter().filter(|&&byte| byte != b'_') {
        plain[length] = byte;
        length += 1;
    }
    str::from_utf8(&plain[..length])
        .ok()
        .and_then(|text| text.parse().ok())
        .expect("every decimal of the grammar is one the platform reads")
}

impl NumberForm<'_> {
    /// Reads this to an `i64`, a `u64`, an `f64`, an `f32`, a `BigInt` or a `BigDecimal`.
    ///
    /// It reads what the format of the type of no option reads under the same grammar, and refuses
    /// the same, but that a float is the nearest one, which is an infinity past the greatest: a
    /// [`FloatFormat`](crate::FloatFormat) whose grammar reads no special value refuses that. A
    /// decimal is no integer, and is a `BigDecimal` where the power of ten of its leading digit is
    /// from -6,176 to 6,144, decimal128's. A special value is an `f64` or an `f32` alone.
    ///
    /// ```
    /// use ltr8_number::NumberGrammar;
    /// use ltr8_number::bigdecimal::{BigDecimal, num_bigint::BigInt};
    ///
    /// let form = NumberGrammar::JSON.parse("1.50")?;
    /// assert_eq!(form.to::<f64>()?, 1.5);
    /// assert_eq!(form.to::<BigDecimal>()?.fractional_digit_count(), 2);
    /// assert!(form.to::<BigInt>().is_err());
    /// # Ok::<(), ltr8_number::NumberParserError>(())
    /// ```
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberParserError> {
        T::read(self, With::default())
    }

    /// A text of this form's value, for the platform's parser. Only a decimal's is asked for.
    pub(crate) fn written(&self) -> String {
        let (sign, decimal) = match self {
            Self::Float(form) => (form.sign, form.decimal),
            Self::Integer(form) => {
                let integer = Some(form.digits);
                (
                    form.sign,
                    Decimal {
                        integer,
                        fraction: None,
                        exponent: None,
                    },
                )
            }
            Self::BasedInteger(_) | Self::SpecialValue(_) => return String::new(),
        };
        let (exponent_sign, exponent) = decimal.exponent.unwrap_or((None, "0"));
        let minus = |sign| if is_minus(sign) { "-" } else { "" };
        format!(
            "{}{}.{}e{}{exponent}",
            minus(sign),
            decimal.integer.unwrap_or("0"),
            decimal.fraction.unwrap_or("0"),
            minus(exponent_sign),
        )
    }

    /// The nearest value of a type to this form, which is the whole of the text where that is at
    /// hand.
    pub(crate) fn to_float<F: Float>(self, text: Option<&[u8]>) -> F {
        match (self, text) {
            (Self::Integer(_) | Self::Float(_), Some(text)) => nearest(text),
            (Self::Integer(_) | Self::Float(_), None) => nearest(self.written().as_bytes()),
            (Self::BasedInteger(form), _) => {
                rounding::nearest(is_minus(form.sign), form.to_binary())
            }
            (Self::SpecialValue(form), _) => F::of_special(form.to_f64()),
        }
    }
}

impl<'t> IntegerForm<'t> {
    /// The sign, where one is written.
    pub fn sign(&self) -> Option<Sign> {
        self.sign
    }

    /// The digits as written, separators among them.
    pub fn digits(&self) -> &'t str {
        self.digits
    }

    /// Reads this as [`NumberForm::to`] does.
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberParserError> {
        NumberForm::Integer(*self).to()
    }

    pub(crate) fn to_bigint(self) -> BigInt {
        signed(self.sign, integer(self.digits, 10))
    }

    pub(crate) fn to_i64(self) -> Option<i64> {
        to_i64(self.sign, without_separators(self.digits), 10)
    }

    pub(crate) fn to_u64(self) -> Result<u64, NumberParserError> {
        to_u64(self.sign, without_separators(self.digits), 10)
    }

    pub(crate) fn exact(&self) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'t>> {
        Exact::new(is_minus(self.sign), without_separators(self.digits), 0)
    }
}

impl<'t> BasedIntegerForm<'t> {
    /// The sign, where one is written.
    pub fn sign(&self) -> Option<Sign> {
        self.sign
    }

    /// The base: 16, 8 or 2.
    pub fn radix(&self) -> u32 {
        self.radix
    }

    /// The digits after the prefix as written, separators among them.
    pub fn digits(&self) -> &'t str {
        self.digits
    }

    /// Reads this as [`NumberForm::to`] does.
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberParserError> {
        NumberForm::BasedInteger(*self).to()
    }

    pub(crate) fn to_bigint(self) -> BigInt {
        signed(self.sign, integer(self.digits, self.radix))
    }

    pub(crate) fn to_i64(self) -> Option<i64> {
        to_i64(self.sign, without_separators(self.digits), self.radix)
    }

    pub(crate) fn to_u64(self) -> Result<u64, NumberParserError> {
        to_u64(self.sign, without_separators(self.digits), self.radix)
    }

    pub(crate) fn is_negative(self) -> bool {
        is_minus(self.sign)
    }

    /// The magnitude, where a `u128` holds it.
    pub(crate) fn magnitude(self) -> Option<u128> {
        without_separators(self.digits).try_fold(0u128, |value, digit| {
            let digit = char::from(digit).to_digit(self.radix)?;
            value
                .checked_mul(self.radix.into())?
                .checked_add(digit.into())
        })
    }

    fn to_binary(self) -> Binary {
        Binary::of_digits(without_separators(self.digits), self.radix)
    }
}

/// The integer of these digits, where an `i64` holds it.
fn to_i64(sign: Option<Sign>, mut digits: impl Iterator<Item = u8>, radix: u32) -> Option<i64> {
    let magnitude = digits.try_fold(0u64, |value, digit| {
        let digit = char::from(digit).to_digit(radix)?;
        value.checked_mul(radix.into())?.checked_add(digit.into())
    })?;
    if is_minus(sign) {
        0i64.checked_sub_unsigned(magnitude)
    } else {
        i64::try_from(magnitude).ok()
    }
}

/// The integer of these digits, where a `u64` holds it: `-0` is 0.
fn to_u64(
    sign: Option<Sign>,
    mut digits: impl Iterator<Item = u8>,
    radix: u32,
) -> Result<u64, NumberParserError> {
    let negative = is_minus(sign);
    let magnitude = digits.try_fold(0u64, |value, digit| {
        let digit = char::from(digit).to_digit(radix)?;
        value.checked_mul(radix.into())?.checked_add(digit.into())
    });
    match magnitude {
        Some(0) => Ok(0),
        Some(_) if negative => Err(NumberParserError::unsigned_range(true)),
        Some(magnitude) => Ok(magnitude),
        None => Err(NumberParserError::unsigned_range(negative)),
    }
}

impl<'t> FloatForm<'t> {
    /// The sign, where one is written.
    pub fn sign(&self) -> Option<Sign> {
        self.sign
    }

    /// The digits before the point, or before the exponent, where any are written.
    pub fn integer(&self) -> Option<&'t str> {
        self.decimal.integer
    }

    /// The digits after the point, where there is one.
    pub fn fraction(&self) -> Option<&'t str> {
        self.decimal.fraction
    }

    /// The sign of the exponent, where one is written.
    pub fn exponent_sign(&self) -> Option<Sign> {
        self.decimal.exponent.and_then(|(sign, _)| sign)
    }

    /// The digits of the exponent, where there is one.
    pub fn exponent(&self) -> Option<&'t str> {
        self.decimal.exponent.map(|(_, digits)| digits)
    }

    /// Reads this as [`NumberForm::to`] does.
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberParserError> {
        NumberForm::Float(*self).to()
    }

    /// The decimal this is, its digits as written, where the power of ten of its leading digit is
    /// decimal128's.
    ///
    /// It is judged from the digits and the exponent, before any value is made. A zero is read
    /// whatever its exponent, with a scale of 0 to 6,176: `bigdecimal` writes out the zeros even of
    /// a zero, so none is read with a scale it could not hold.
    pub(crate) fn to_decimal(self) -> Result<BigDecimal, NumberParserError> {
        self.check_exponent()?;
        let exact = self.exact();
        let power = self.decimal.power();
        let power = if exact.is_zero() {
            power.clamp(LEAST_EXPONENT, 0)
        } else {
            power
        };
        let digits: Vec<u8> = self.decimal.digits().collect();
        let digits = BigUint::parse_bytes(&digits, 10).expect("a decimal has one digit or more");
        Ok(BigDecimal::new(signed(self.sign, digits), -power))
    }

    /// Refuses a decimal whose leading digit's power of ten is outside decimal128's, from its
    /// digits and its exponent. A zero is never refused.
    pub(crate) fn check_exponent(&self) -> Result<(), NumberParserError> {
        let exact = self.exact();
        if exact.is_zero()
            || (LEAST_EXPONENT..=GREATEST_EXPONENT).contains(&exact.leading_exponent())
        {
            Ok(())
        } else {
            Err(NumberParserError::exponent(
                exact.leading_exponent() < LEAST_EXPONENT,
            ))
        }
    }

    /// Holds the digits of an integer to the limit of the grammar, before it is made.
    pub(crate) fn hold(self, digits: i64) -> Result<(), NumberParserError> {
        let most = self.max_length.0;
        if digits > i64::from(most) {
            return Err(NumberParserError::Length {
                constraint: Constraint::MaxLength,
                count: None,
                bound: most.into(),
            });
        }
        Ok(())
    }

    /// The integer this is, where it is one that an `i64` holds.
    pub(crate) fn to_i64(self) -> Result<i64, NumberParserError> {
        let exact = self.to_integral()?;
        let range = NumberParserError::range(is_minus(self.sign));
        // An `i64` has 19 digits at most.
        if exact.integer_digits() > 19 {
            return Err(range);
        }
        to_i64(self.sign, exact.integer(), 10).ok_or(range)
    }

    /// The integer this is, where it is one that a `u64` holds.
    pub(crate) fn to_u64(self) -> Result<u64, NumberParserError> {
        let exact = self.to_integral()?;
        let range = NumberParserError::unsigned_range(is_minus(self.sign));
        // A `u64` has 20 digits at most.
        if exact.integer_digits() > 20 {
            return Err(range);
        }
        to_u64(self.sign, exact.integer(), 10)
    }

    /// The integer this is, where it is one and has few enough digits.
    pub(crate) fn to_bigint(self) -> Result<BigInt, NumberParserError> {
        let exact = self.to_integral()?;
        self.hold(exact.integer_digits())?;
        let digits: Vec<u8> = exact.integer().collect();
        let magnitude = BigUint::parse_bytes(&digits, 10).unwrap_or_default();
        Ok(signed(self.sign, magnitude))
    }

    /// The exact value, where it is an integer.
    pub(crate) fn to_integral(
        self,
    ) -> Result<Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'t>>, NumberParserError>
    {
        let exact = self.exact();
        if exact.is_integer() {
            Ok(exact)
        } else {
            Err(self.no_integer())
        }
    }

    /// The refusal of this where an integer is read: at the point, or at the exponent's letter
    /// where there is none. Either stands straight after the digits before it.
    pub(crate) fn no_integer(&self) -> NumberParserError {
        let sign = usize::from(self.sign.is_some());
        let digits = self.decimal.integer.map_or(0, str::len);
        NumberParserError::syntax(Reason::Decimal, sign + digits)
    }

    pub(crate) fn exact(&self) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'t>> {
        let decimal = self.decimal;
        Exact::new(is_minus(self.sign), decimal.digits(), decimal.power())
    }
}

impl<'t> Decimal<'t> {
    /// The digits of the integer and of the fraction together.
    fn digits(self) -> impl DoubleEndedIterator<Item = u8> + Clone + use<'t> {
        without_separators(self.integer.unwrap_or(""))
            .chain(without_separators(self.fraction.unwrap_or("")))
    }

    /// The power of ten beside those digits.
    fn power(self) -> i64 {
        let fraction = without_separators(self.fraction.unwrap_or("")).count();
        exponent(self.exponent) - fraction as i64
    }
}

impl SpecialValueForm {
    /// The sign, where one is written. `.nan` has none.
    pub fn sign(&self) -> Option<Sign> {
        self.sign
    }

    /// Which special value this is.
    pub fn value(&self) -> SpecialValue {
        self.value
    }

    /// The `f64` this is.
    pub fn to_f64(&self) -> f64 {
        match (self.value, self.sign) {
            (SpecialValue::Nan, _) => f64::NAN,
            (SpecialValue::Infinity, Some(Sign::Minus)) => f64::NEG_INFINITY,
            (SpecialValue::Infinity, _) => f64::INFINITY,
        }
    }
}

impl<'t> RationalForm<'t> {
    /// The terms as written: the numerator, signed, and the denominator.
    pub(crate) fn terms(&self) -> (BigInt, BigInt) {
        (
            signed(self.sign, integer(self.numerator, 10)),
            integer(self.denominator, 10).into(),
        )
    }

    /// The sign, where one is written.
    pub fn sign(&self) -> Option<Sign> {
        self.sign
    }

    /// The digits before the `/` as written, separators among them.
    pub fn numerator(&self) -> &'t str {
        self.numerator
    }

    /// The digits after the `/` as written, separators among them.
    pub fn denominator(&self) -> &'t str {
        self.denominator
    }
}

impl<'t> ComplexForm<'t> {
    /// The sign before the real part, where there is that part and one is written.
    pub fn real_sign(&self) -> Option<Sign> {
        self.real.and_then(|(sign, _)| sign)
    }

    /// The real part as written, without its sign, where there is one.
    pub fn real(&self) -> Option<&'t str> {
        self.real.map(|(_, magnitude)| magnitude)
    }

    /// The sign before the imaginary part, where one is written.
    pub fn imaginary_sign(&self) -> Option<Sign> {
        self.imaginary_sign
    }

    /// The imaginary part as written, without its sign or its unit, where there is one: a real
    /// alone, as `42`, has none.
    pub fn imaginary(&self) -> Option<&'t str> {
        self.imaginary
    }
}

impl HexFloatForm<'_> {
    pub(crate) fn to_float<F: Float>(&self) -> F {
        let mut binary = Binary::of_digits(self.digits(), 16);
        binary.exponent += self.power();
        rounding::nearest(is_minus(self.sign), binary)
    }

    pub(crate) fn exact(&self) -> ExactBinary {
        let digits: Vec<u8> = self.digits().collect();
        ExactBinary {
            significand: BigUint::parse_bytes(&digits, 16).expect("a rule reads one digit or more"),
            power: self.power(),
        }
    }

    /// The digits of the integer and of the fraction together.
    fn digits(&self) -> impl Iterator<Item = u8> {
        without_separators(self.integer).chain(without_separators(self.fraction))
    }

    /// The power of two beside those digits.
    fn power(&self) -> i64 {
        let fraction = without_separators(self.fraction).count();
        exponent(Some(self.exponent)) - 4 * fraction as i64
    }
}
