use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::str::{self, FromStr};

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{self, BigInt, BigUint};

use crate::error::{Constraint, Limit, NumberError, Reason};
use crate::exact::Exact;
use crate::read::{FromNumber, With};
use crate::rounding::{self, Binary};

/// Further than any exponent that changes an answer, and near enough that no sum of two passes an
/// `i64`: a text has at most 1,024 digits to set against it.
const FAR_EXPONENT: i64 = 1 << 60;

/// The decimal exponents that an exact decimal is read with.
const LEAST_EXPONENT: i64 = -(i32::MAX as i64);
const GREATEST_EXPONENT: i64 = 1 << 31;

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
    pub(crate) imaginary: &'t str,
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
fn nearest<F: FromStr>(text: &[u8]) -> F {
    let parsed = if text.contains(&b'_') {
        let text: String = text
            .iter()
            .filter(|&&byte| byte != b'_')
            .map(|&byte| char::from(byte))
            .collect();
        text.parse().ok()
    } else {
        str::from_utf8(text).ok().and_then(|text| text.parse().ok())
    };
    parsed.expect("every decimal of the grammar is one the platform reads")
}

impl NumberForm<'_> {
    /// Reads this to an `i64`, an `f64`, a `BigInt` or a `BigDecimal`.
    ///
    /// It reads what [`NumberParser::new`](crate::NumberParser::new) does, and refuses the same: a
    /// decimal is no integer, and a special value is an `f64` alone. An integer is always a
    /// `BigInt`.
    ///
    /// ```
    /// use ltr8_number::NumberGrammar;
    /// use ltr8_number::bigdecimal::{BigDecimal, num_bigint::BigInt};
    ///
    /// let form = NumberGrammar::JSON.parse("1.50")?;
    /// assert_eq!(form.to::<f64>()?, 1.5);
    /// assert_eq!(form.to::<BigDecimal>()?.fractional_digit_count(), 2);
    /// assert!(form.to::<BigInt>().is_err());
    /// # Ok::<(), ltr8_number::NumberError>(())
    /// ```
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberError> {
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

    /// The nearest `f32` to this form, which is the whole of the text.
    pub(crate) fn to_f32(self, text: &[u8]) -> f32 {
        match self {
            Self::Integer(_) | Self::Float(_) => nearest(text),
            Self::BasedInteger(form) => rounding::to_f32(is_minus(form.sign), form.to_binary()),
            Self::SpecialValue(form) => form.to_f64() as f32,
        }
    }

    /// The nearest `f64` to this form, which is the whole of the text.
    pub(crate) fn to_f64(self, text: &[u8]) -> f64 {
        match self {
            Self::Integer(_) | Self::Float(_) => nearest(text),
            Self::BasedInteger(form) => rounding::to_f64(is_minus(form.sign), form.to_binary()),
            Self::SpecialValue(form) => form.to_f64(),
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
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberError> {
        NumberForm::Integer(*self).to()
    }

    pub(crate) fn to_bigint(self) -> BigInt {
        signed(self.sign, integer(self.digits, 10))
    }

    pub(crate) fn to_i64(self) -> Option<i64> {
        to_i64(self.sign, without_separators(self.digits), 10)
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
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberError> {
        NumberForm::BasedInteger(*self).to()
    }

    pub(crate) fn to_bigint(self) -> BigInt {
        signed(self.sign, integer(self.digits, self.radix))
    }

    pub(crate) fn to_i64(self) -> Option<i64> {
        to_i64(self.sign, without_separators(self.digits), self.radix)
    }

    pub(crate) fn is_negative(self) -> bool {
        is_minus(self.sign)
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

    /// Reads this as [`NumberForm::to`] does. A decimal has its digits as written, so `1.50` has a
    /// scale of 2.
    ///
    /// A decimal is refused, as [`Reason::Range`], where its power of ten is below -(2^31 - 1) or
    /// above 2^31.
    pub fn to<T: FromNumber>(&self) -> Result<T, NumberError> {
        NumberForm::Float(*self).to()
    }

    pub(crate) fn to_decimal(self) -> Result<BigDecimal, NumberError> {
        self.decimal.to_decimal(self.sign)
    }

    /// The integer this is, where it is one that an `i64` holds.
    pub(crate) fn to_i64(self) -> Result<i64, NumberError> {
        let exact = self.to_integral()?;
        let range = NumberError::syntax(Reason::Range, 0);
        // An `i64` has 19 digits at most.
        if exact.integer_digits() > 19 {
            return Err(range);
        }
        to_i64(self.sign, exact.integer(), 10).ok_or(range)
    }

    /// The integer this is, where it is one of at most `max_length` digits.
    pub(crate) fn to_bigint(self, max_length: usize) -> Result<BigInt, NumberError> {
        let exact = self.to_integral()?;
        if exact.integer_digits() > max_length as i64 {
            let limit = Limit::Digits(max_length);
            return Err(NumberError::length(Constraint::MaxLength, limit));
        }
        let digits: Vec<u8> = exact.integer().collect();
        let magnitude = BigUint::parse_bytes(&digits, 10).unwrap_or_default();
        Ok(signed(self.sign, magnitude))
    }

    /// The exact value, where it is an integer.
    fn to_integral(
        self,
    ) -> Result<Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'t>>, NumberError> {
        let exact = self.exact();
        if exact.is_integer() {
            Ok(exact)
        } else {
            Err(self.no_integer())
        }
    }

    /// The refusal of this where an integer is read: at the point, or at the exponent's letter
    /// where there is none. Either stands straight after the digits before it.
    pub(crate) fn no_integer(&self) -> NumberError {
        let sign = usize::from(self.sign.is_some());
        let digits = self.decimal.integer.map_or(0, str::len);
        NumberError::syntax(Reason::Decimal, sign + digits)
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

    fn to_decimal(self, sign: Option<Sign>) -> Result<BigDecimal, NumberError> {
        let power = self.power();
        if !(LEAST_EXPONENT..=GREATEST_EXPONENT).contains(&power) {
            return Err(NumberError::syntax(Reason::Range, 0));
        }
        let digits: Vec<u8> = self.digits().collect();
        let digits = BigUint::parse_bytes(&digits, 10).expect("a decimal has one digit or more");
        Ok(BigDecimal::new(signed(sign, digits), -power))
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

    /// The imaginary part as written, without its sign or its unit.
    pub fn imaginary(&self) -> &'t str {
        self.imaginary
    }
}

impl HexFloatForm<'_> {
    pub(crate) fn to_f32(&self) -> f32 {
        rounding::to_f32(is_minus(self.sign), self.to_binary())
    }

    pub(crate) fn to_f64(&self) -> f64 {
        rounding::to_f64(is_minus(self.sign), self.to_binary())
    }

    fn to_binary(&self) -> Binary {
        let fraction = without_separators(self.fraction);
        let digits = without_separators(self.integer).chain(fraction.clone());
        let mut binary = Binary::of_digits(digits, 16);
        binary.exponent += exponent(Some(self.exponent)) - 4 * fraction.count() as i64;
        binary
    }
}
