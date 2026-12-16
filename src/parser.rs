use alloc::string::ToString;
use alloc::vec::Vec;
use core::cmp::Ordering;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{BigInt, BigUint, Sign as BigSign};

use crate::error::{BuildError, Constraint, NumberParserError};
use crate::exact::{BOUND_DIGITS, BOUND_EXPONENT, Exact, ExactBinary};
use crate::forms::{BasedIntegerForm, NumberForm, SpecialValue, SpecialValueForm};
use crate::grammar::NumberGrammar;
use crate::read::{self, FromNumber, With};
use crate::rounding::Float;

/// Reads a text to a value, and holds the value to bounds and a step.
///
/// A bound judges the exact value that the text writes, and not the value read:
/// `0.30000000000000004` is above a `max` of three tenths, though an `f64` holds the two alike.
///
/// ```
/// use ltr8_number::{Constraint, NumberGrammar, NumberParser, NumberParserError, Reason};
///
/// let percent = NumberParser::builder(NumberGrammar::JSON).min(0).max(100).build()?;
/// assert_eq!(percent.parse::<i64>("42"), Ok(42));
/// match percent.parse::<i64>("101") {
///     Err(NumberParserError::Constraint { constraint, .. }) => {
///         assert_eq!(constraint, Constraint::Max)
///     }
///     other => panic!("{other:?}"),
/// }
/// match percent.parse::<i64>("4x") {
///     Err(NumberParserError::Syntax { reason, index, .. }) => {
///         assert_eq!((reason, index), (Reason::Character, 1));
///     }
///     other => panic!("{other:?}"),
/// }
/// # Ok::<(), ltr8_number::BuildError>(())
/// ```
#[derive(Debug, Clone)]
pub struct NumberParser {
    grammar: NumberGrammar,
    integral_decimals: bool,
    refuse_overflow: bool,
    lower: Option<Bound>,
    upper: Option<Bound>,
    step: Option<Step>,
}

impl NumberParser {
    /// A parser of the numbers of a grammar, with no other option. It may be a constant.
    pub const fn new(grammar: NumberGrammar) -> Self {
        Self {
            grammar,
            integral_decimals: false,
            refuse_overflow: false,
            lower: None,
            upper: None,
            step: None,
        }
    }

    /// A builder of a parser of the numbers of a grammar.
    pub const fn builder(grammar: NumberGrammar) -> NumberParserBuilder {
        NumberParserBuilder {
            grammar,
            integral_decimals: false,
            refuse_overflow: false,
            min: None,
            exclusive_min: None,
            max: None,
            exclusive_max: None,
            multiple_of: None,
        }
    }

    /// Reads a text to an `i64`, an `f64`, an `f32`, a `BigInt` or a `BigDecimal`.
    ///
    /// What an integer or a `BigDecimal` cannot hold is refused. An `f64` and an `f32` are the
    /// nearest to the exact value, ties to even, rounded once. The nearest is an infinity for a
    /// text too large, as `1e999`, and a zero for one too small.
    /// [`refuse_overflow`](NumberParserBuilder::refuse_overflow) refuses the first.
    ///
    /// A `BigDecimal` is refused where the power of ten of its leading digit is outside IEEE 754
    /// decimal128's, subnormals included: it is read from -6,176 to 6,144, so `1e6144` and
    /// `1e-6176` are read and `1e6145` and `1e-6177` are refused as
    /// [`Limit::Exponent`](crate::Limit::Exponent). A zero is read whatever its exponent,
    /// with a scale of 0 to 6,176: `0e9` is read as 0, and `0e-9999` has a scale of 6,176.
    pub fn parse<T: FromNumber>(
        &self,
        text: &(impl AsRef<[u8]> + ?Sized),
    ) -> Result<T, NumberParserError> {
        let text = text.as_ref();
        let form = self.grammar.parse_bytes(text)?;
        let with = With {
            text: Some(text),
            integral_decimals: self.integral_decimals,
            refuse_overflow: self.refuse_overflow,
        };
        let value = T::read(&form, with)?;
        self.judge(|| match &form {
            NumberForm::Integer(form) => self.broken(&form.exact()),
            NumberForm::Float(form) => self.broken(&form.exact()),
            NumberForm::BasedInteger(form) => self.broken(&based(form)),
            NumberForm::SpecialValue(form) => self.broken_by_special(form),
        })?;
        Ok(value)
    }

    /// Reads a hexadecimal float, as `0x1.8p3`, to the nearest `f64`.
    ///
    /// It is no number, so [`parse`](Self::parse) refuses one. It is rounded as `parse` rounds, and
    /// held to the same options.
    pub fn parse_hex_float(
        &self,
        text: &(impl AsRef<[u8]> + ?Sized),
    ) -> Result<f64, NumberParserError> {
        self.hex_float(text.as_ref())
    }

    /// Reads a hexadecimal float to the nearest `f32`, rounded once from the exact value.
    ///
    /// See [`parse_hex_float`](Self::parse_hex_float).
    pub fn parse_hex_float32(
        &self,
        text: &(impl AsRef<[u8]> + ?Sized),
    ) -> Result<f32, NumberParserError> {
        self.hex_float(text.as_ref())
    }

    fn hex_float<F: Float>(&self, text: &[u8]) -> Result<F, NumberParserError> {
        let form = self.grammar.parse_hex_float(text)?;
        let value = read::check_overflow(form.to_float(), self.refuse_overflow)?;
        self.judge(|| self.broken(&form.exact()))?;
        Ok(value)
    }

    /// Holds a value to the bounds and the step, once its type has taken it.
    fn judge(&self, broken: impl FnOnce() -> Option<Constraint>) -> Result<(), NumberParserError> {
        if self.lower.is_none() && self.upper.is_none() && self.step.is_none() {
            return Ok(());
        }
        match broken() {
            Some(constraint) => Err(NumberParserError::value(constraint)),
            None => Ok(()),
        }
    }

    fn broken(&self, value: &impl Judged) -> Option<Constraint> {
        if let Some(bound) = &self.lower {
            let order = value.compare(bound);
            if order.is_lt() || bound.exclusive && order.is_eq() {
                return Some(bound.lower());
            }
        }
        if let Some(bound) = &self.upper {
            let order = value.compare(bound);
            if order.is_gt() || bound.exclusive && order.is_eq() {
                return Some(bound.upper());
            }
        }
        match &self.step {
            Some(step) if !value.is_multiple_of(step) => Some(Constraint::MultipleOf),
            _ => None,
        }
    }

    /// NaN is within no bound, an infinity is within the bound on its other side, and neither is a
    /// multiple.
    fn broken_by_special(&self, form: &SpecialValueForm) -> Option<Constraint> {
        let nan = form.value() == SpecialValue::Nan;
        let negative = form.to_f64() < 0.0;
        let lower = self.lower.as_ref().filter(|_| nan || negative);
        let upper = self.upper.as_ref().filter(|_| nan || !negative);
        let step = self.step.as_ref().map(|_| Constraint::MultipleOf);
        lower.map(Bound::lower).or(upper.map(Bound::upper)).or(step)
    }
}

/// An exact value that a bound and a step judge.
trait Judged {
    fn compare(&self, bound: &Bound) -> Ordering;
    fn is_multiple_of(&self, step: &Step) -> bool;
}

impl<D: DoubleEndedIterator<Item = u8> + Clone> Judged for Exact<D> {
    fn compare(&self, bound: &Bound) -> Ordering {
        self.compare(&bound.exact())
    }

    fn is_multiple_of(&self, step: &Step) -> bool {
        self.is_multiple_of(&step.digits, step.power)
    }
}

impl Judged for ExactBinary {
    fn compare(&self, bound: &Bound) -> Ordering {
        self.compare(bound.negative, &bound.magnitude(), bound.power)
    }

    fn is_multiple_of(&self, step: &Step) -> bool {
        self.is_multiple_of(&step.digits, step.power)
    }
}

fn based(
    form: &BasedIntegerForm<'_>,
) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<>> {
    let digits = form.to_bigint().magnitude().to_string().into_bytes();
    Exact::new(form.is_negative(), digits.into_iter(), 0)
}

#[derive(Debug, Clone)]
struct Bound {
    negative: bool,
    digits: Vec<u8>,
    power: i64,
    exclusive: bool,
}

impl Bound {
    fn exact(&self) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<'_>> {
        Exact::new(self.negative, self.digits.iter().copied(), self.power)
    }

    fn lower(&self) -> Constraint {
        if self.exclusive {
            Constraint::ExclusiveMin
        } else {
            Constraint::Min
        }
    }

    fn upper(&self) -> Constraint {
        if self.exclusive {
            Constraint::ExclusiveMax
        } else {
            Constraint::Max
        }
    }

    fn magnitude(&self) -> BigUint {
        BigUint::parse_bytes(&self.digits, 10).expect("a bound is written in digits")
    }

    /// The integer this is in units of ten to the power of `unit`, which is at or below its own.
    fn in_units(&self, unit: i64) -> BigInt {
        let sign = if self.negative {
            BigSign::Minus
        } else {
            BigSign::Plus
        };
        BigInt::from_biguint(sign, self.magnitude() * power_of_ten(self.power - unit))
    }
}

#[derive(Debug, Clone)]
struct Step {
    digits: BigUint,
    power: i64,
}

fn power_of_ten(power: i64) -> BigUint {
    BigUint::from(10u8).pow(power as u32)
}

/// A bound or a step of a [`NumberParser`]: an integer of Rust's, a `BigInt` or a `BigDecimal`.
///
/// No `f64` makes one, since `0.3` is not three tenths. A bound of three tenths is a `BigDecimal`,
/// read from its text.
#[derive(Debug, Clone)]
pub struct NumberBound(BigDecimal);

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
    /// The bound as it is judged, or a refusal where it is past the greatest size.
    fn prepare(self, exclusive: bool) -> Result<Bound, BuildError> {
        let (digits, scale) = self.0.into_bigint_and_scale();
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
            exclusive,
        })
    }
}

/// The options of a [`NumberParser`].
///
/// An option set twice holds what it was last set to.
#[derive(Debug, Clone)]
#[must_use]
pub struct NumberParserBuilder {
    grammar: NumberGrammar,
    integral_decimals: bool,
    refuse_overflow: bool,
    min: Option<NumberBound>,
    exclusive_min: Option<NumberBound>,
    max: Option<NumberBound>,
    exclusive_max: Option<NumberBound>,
    multiple_of: Option<NumberBound>,
}

impl NumberParserBuilder {
    /// Reads a decimal whose value is an integer, as `1.0` and `1e3`, to an integer type.
    ///
    /// A `BigInt` so read has at most the grammar's `max_length` digits, written out.
    pub const fn allow_integral_decimals(mut self, allow: bool) -> Self {
        self.integral_decimals = allow;
        self
    }

    /// Refuses a finite text that rounds to an infinity, as `1e999` does to an `f64`.
    ///
    /// Without it such a text reads as the infinity. It changes the reads of an `f64` and an `f32`
    /// alone, and refuses no text that says `.inf`, and none that rounds to a zero. A bound does
    /// not take its place: a bound judges the exact value of the text, and one past the greatest
    /// `f64` admits a text that rounds to an infinity.
    pub const fn refuse_overflow(mut self, refuse: bool) -> Self {
        self.refuse_overflow = refuse;
        self
    }

    /// Refuses a value below this.
    pub fn min(mut self, bound: impl Into<NumberBound>) -> Self {
        self.min = Some(bound.into());
        self
    }

    /// Refuses a value at or below this.
    pub fn exclusive_min(mut self, bound: impl Into<NumberBound>) -> Self {
        self.exclusive_min = Some(bound.into());
        self
    }

    /// Refuses a value above this.
    pub fn max(mut self, bound: impl Into<NumberBound>) -> Self {
        self.max = Some(bound.into());
        self
    }

    /// Refuses a value at or above this.
    pub fn exclusive_max(mut self, bound: impl Into<NumberBound>) -> Self {
        self.exclusive_max = Some(bound.into());
        self
    }

    /// Refuses a value that is no whole multiple of this.
    pub fn multiple_of(mut self, step: impl Into<NumberBound>) -> Self {
        self.multiple_of = Some(step.into());
        self
    }

    /// Makes the parser, or refuses options that no value meets.
    ///
    /// A bound and a step have at most 1,024 digits, and a power of ten of -8,192 to 8,192.
    pub fn build(self) -> Result<NumberParser, BuildError> {
        let both = "min and exclusive_min are both set";
        let lower = one_of(self.min, self.exclusive_min, both)?;
        let both = "max and exclusive_max are both set";
        let upper = one_of(self.max, self.exclusive_max, both)?;
        let step = match self.multiple_of {
            Some(step) => Some(step.prepare(false)?),
            None => None,
        };
        if step
            .as_ref()
            .is_some_and(|step| step.negative || step.exact().is_zero())
        {
            return Err(BuildError("multiple_of is not above zero"));
        }
        if let (Some(lower), Some(upper)) = (&lower, &upper) {
            let exclusive = lower.exclusive || upper.exclusive;
            match lower.exact().compare(&upper.exact()) {
                Ordering::Less => {}
                Ordering::Equal if !exclusive => {}
                _ => return Err(BuildError("no value lies between the bounds")),
            }
            if step
                .as_ref()
                .is_some_and(|step| !has_multiple(lower, upper, step))
            {
                return Err(BuildError(
                    "no multiple of multiple_of lies between the bounds",
                ));
            }
        }
        Ok(NumberParser {
            grammar: self.grammar,
            integral_decimals: self.integral_decimals,
            refuse_overflow: self.refuse_overflow,
            lower,
            upper,
            step: step.map(|step| Step {
                digits: step.in_units(step.power).magnitude().clone(),
                power: step.power,
            }),
        })
    }
}

fn one_of(
    inclusive: Option<NumberBound>,
    exclusive: Option<NumberBound>,
    both: &'static str,
) -> Result<Option<Bound>, BuildError> {
    match (inclusive, exclusive) {
        (Some(_), Some(_)) => Err(BuildError(both)),
        (Some(bound), None) => bound.prepare(false).map(Some),
        (None, Some(bound)) => bound.prepare(true).map(Some),
        (None, None) => Ok(None),
    }
}

/// Whether the first multiple of the step at the lower bound or past it is within the upper.
fn has_multiple(lower: &Bound, upper: &Bound, step: &Bound) -> bool {
    let unit = lower.power.min(upper.power).min(step.power);
    let [low, high, step] = [lower, upper, step].map(|bound| bound.in_units(unit));
    // The division drops the remainder, so it gives the multiple nearer to zero.
    let mut first = &low / &step * &step;
    if first < low || lower.exclusive && first == low {
        first += step;
    }
    first < high || !upper.exclusive && first == high
}
