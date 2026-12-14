use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;

use crate::error::{NumberError, Reason};
use crate::forms::NumberForm;

/// What a form is read with, beside the form.
#[derive(Default)]
pub struct With<'t> {
    /// The text the form is the whole of, where it is at hand.
    pub(crate) text: Option<&'t [u8]>,
    /// The digits that an integer read from a decimal may have, where one may be.
    pub(crate) integral_digits: Option<usize>,
}

pub trait Read: Sized {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberError>;
}

/// A type that a number is read to: `i64`, `f64`, `BigInt` and `BigDecimal`.
///
/// [`NumberParser::parse`](crate::NumberParser::parse) reads a text to one, and
/// [`NumberForm::to`] a form. It cannot be implemented elsewhere.
#[diagnostic::on_unimplemented(
    message = "a number is not read to `{Self}`",
    note = "it is read to `i64`, `f64`, and the `BigInt` and `BigDecimal` of `ltr8_number::bigdecimal`",
    note = "for an `f32`, `NumberGrammar::parse_binary32` rounds once from the exact value"
)]
pub trait FromNumber: Read {}

const SPECIAL_VALUE: NumberError = NumberError::syntax(Reason::SpecialValue, 0);
const RANGE: NumberError = NumberError::syntax(Reason::Range, 0);

impl FromNumber for i64 {}

impl Read for i64 {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberError> {
        match form {
            NumberForm::Integer(form) => form.to_i64().ok_or(RANGE),
            NumberForm::BasedInteger(form) => form.to_i64().ok_or(RANGE),
            NumberForm::Float(form) if with.integral_digits.is_some() => form.to_i64(),
            NumberForm::Float(form) => Err(form.no_integer()),
            NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for BigInt {}

impl Read for BigInt {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberError> {
        match (form, with.integral_digits) {
            (NumberForm::Integer(form), _) => Ok(form.to_bigint()),
            (NumberForm::BasedInteger(form), _) => Ok(form.to_bigint()),
            (NumberForm::Float(form), Some(digits)) => form.to_bigint(digits),
            (NumberForm::Float(form), None) => Err(form.no_integer()),
            (NumberForm::SpecialValue(_), _) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for BigDecimal {}

impl Read for BigDecimal {
    fn read(form: &NumberForm<'_>, _: With<'_>) -> Result<Self, NumberError> {
        match form {
            NumberForm::Integer(form) => Ok(form.to_bigint().into()),
            NumberForm::BasedInteger(form) => Ok(form.to_bigint().into()),
            NumberForm::Float(form) => form.to_decimal(),
            NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for f64 {}

impl Read for f64 {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberError> {
        let value = match with.text {
            Some(text) => form.to_f64(text),
            None => form.to_f64(form.written().as_bytes()),
        };
        if value.is_infinite() && !matches!(form, NumberForm::SpecialValue(_)) {
            return Err(RANGE);
        }
        Ok(value)
    }
}
