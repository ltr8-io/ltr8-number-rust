use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;

use crate::error::{Constraint, NumberParserError, Reason};
use crate::forms::{NumberForm, Sign};
use crate::rounding::Float;

/// What a form is read with, beside the form.
#[derive(Default)]
pub struct With<'t> {
    /// The text the form is the whole of, where it is at hand.
    pub(crate) text: Option<&'t [u8]>,
    /// Whether a decimal whose value is an integer reads as one.
    pub(crate) integral_decimals: bool,
    /// Whether a finite text that rounds to an infinity is refused.
    pub(crate) refuse_overflow: bool,
}

pub trait Read: Sized {
    /// Reads a form to this type, as a typed read of the grammar that made it does, with no bound.
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError>;
}

/// A type that a number's form is read to: `i64`, `u64`, `f64`, `f32`, `BigInt` and `BigDecimal`.
///
/// [`NumberForm::to`] reads a form to one. It cannot be implemented elsewhere.
#[diagnostic::on_unimplemented(
    message = "a number is not read to `{Self}`",
    note = "it is read to `i64`, `u64`, `f64`, `f32`, `BigInt` and `BigDecimal`",
    note = "the last two are those of `ltr8_number::bigdecimal`"
)]
pub trait FromNumber: Read {}

const SPECIAL_VALUE: NumberParserError = NumberParserError::syntax(Reason::SpecialValue, 0);

impl FromNumber for i64 {}

impl Read for i64 {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError> {
        match form {
            NumberForm::Integer(form) => form
                .to_i64()
                .ok_or_else(|| NumberParserError::range(form.sign() == Some(Sign::Minus))),
            NumberForm::BasedInteger(form) => form
                .to_i64()
                .ok_or_else(|| NumberParserError::range(form.is_negative())),
            NumberForm::Float(form) if with.integral_decimals => form.to_i64(),
            NumberForm::Float(form) => Err(form.no_integer()),
            NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for u64 {}

impl Read for u64 {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError> {
        match form {
            NumberForm::Integer(form) => form.to_u64(),
            NumberForm::BasedInteger(form) => form.to_u64(),
            NumberForm::Float(form) if with.integral_decimals => form.to_u64(),
            NumberForm::Float(form) => Err(form.no_integer()),
            NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for BigInt {}

impl Read for BigInt {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError> {
        match form {
            NumberForm::Integer(form) => Ok(form.to_bigint()),
            NumberForm::BasedInteger(form) => Ok(form.to_bigint()),
            NumberForm::Float(form) if with.integral_decimals => form.to_bigint(),
            NumberForm::Float(form) => Err(form.no_integer()),
            NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
        }
    }
}

impl FromNumber for BigDecimal {}

impl Read for BigDecimal {
    fn read(form: &NumberForm<'_>, _: With<'_>) -> Result<Self, NumberParserError> {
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
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError> {
        read_float(form, with)
    }
}

impl FromNumber for f32 {}

impl Read for f32 {
    fn read(form: &NumberForm<'_>, with: With<'_>) -> Result<Self, NumberParserError> {
        read_float(form, with)
    }
}

fn read_float<F: Float>(form: &NumberForm<'_>, with: With<'_>) -> Result<F, NumberParserError> {
    let value = form.to_float(with.text);
    match form {
        NumberForm::SpecialValue(_) => Ok(value),
        _ => check_overflow(value, with.refuse_overflow),
    }
}

/// Refuses an infinity that a finite text rounds to, where the option says to.
pub(crate) fn check_overflow<F: Float>(value: F, refuse: bool) -> Result<F, NumberParserError> {
    if refuse && value.is_infinite() {
        Err(NumberParserError::value(Constraint::RefuseOverflow))
    } else {
        Ok(value)
    }
}
