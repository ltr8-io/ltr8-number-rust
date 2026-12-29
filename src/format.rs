//! The formats of an integer, a decimal and a float: each reads a `number` of its grammar to a
//! value, holds it to the format's options, and writes a value back.

use alloc::string::ToString;
use core::str;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{BigInt, Sign as BigSign};

use crate::bounds::{Binary, Bounds, Given, IntegerSize, NumberBound};
use crate::error::{
    BuildError, Constraint, Fault, Limit, NumberParserError, Reason, UnwritableReason,
};
use crate::exact::Exact;
use crate::forms::{NumberForm, SpecialValue};
use crate::grammar::NumberGrammar;
use crate::sink::Sink;
use crate::spell::{self, Digits, Shortest, Text, spelled, too_long};

const SPECIAL_VALUE: NumberParserError = NumberParserError::syntax(Reason::SpecialValue, 0);

/// Appends a text judged, which cannot fail. Each sink's append reserves its length once.
pub(crate) fn append<S: Sink>(sink: &mut S, text: &str) {
    sink.append(text);
}

/// The text of a read judged, which every number is: ASCII.
pub(crate) fn as_str(text: &[u8]) -> &str {
    str::from_utf8(text).expect("a text that a grammar reads is ASCII")
}

/// What of a value's options is judged.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Judge {
    Size,
    Bounds,
    Step,
}

/// Holds a value to the size, to the bounds and the step, or to the step alone, by its exact
/// value.
fn judge_value(
    bounds: &Bounds,
    form: &NumberForm<'_>,
    judge: Judge,
) -> Result<(), NumberParserError> {
    fn check<D: DoubleEndedIterator<Item = u8> + Clone>(
        bounds: &Bounds,
        exact: &Exact<D>,
        judge: Judge,
    ) -> Result<(), NumberParserError> {
        match judge {
            Judge::Size => bounds.judge_size(exact),
            Judge::Bounds => bounds.judge(exact),
            Judge::Step => bounds.judge_step(|digits, power| exact.is_multiple_of(digits, power)),
        }
    }
    match form {
        NumberForm::Integer(form) => check(bounds, &form.exact(), judge),
        NumberForm::Float(form) => check(bounds, &form.exact(), judge),
        NumberForm::BasedInteger(form) => {
            let unjudged = match judge {
                Judge::Size => bounds.size().is_none(),
                Judge::Bounds => !bounds.any(),
                Judge::Step => !bounds.has_step(),
            };
            if unjudged {
                return Ok(());
            }
            // Of a magnitude of 128 bits or fewer, the digits are found on the stack.
            if let Some(magnitude) = form.magnitude() {
                let digits = Digits::of_u128(magnitude);
                let exact = Exact::new(form.is_negative(), digits.as_bytes().iter().copied(), 0);
                return check(bounds, &exact, judge);
            }
            let digits = form.to_bigint().magnitude().to_string().into_bytes();
            let exact = Exact::new(form.is_negative(), digits.iter().copied(), 0);
            check(bounds, &exact, judge)
        }
        NumberForm::SpecialValue(_) => Ok(()),
    }
}

macro_rules! bounds_accessors {
    () => {
        /// The size the format was given, where it was given one.
        pub fn size(&self) -> Option<IntegerSize> {
            self.bounds.size()
        }

        /// The value below which the format refuses one, where it has such a bound.
        pub fn min(&self) -> Option<&NumberBound> {
            self.bounds.given().min.as_ref()
        }

        /// The value at or below which the format refuses one, where it has such a bound.
        pub fn exclusive_min(&self) -> Option<&NumberBound> {
            self.bounds.given().exclusive_min.as_ref()
        }

        /// The value above which the format refuses one, where it has such a bound.
        pub fn max(&self) -> Option<&NumberBound> {
            self.bounds.given().max.as_ref()
        }

        /// The value at or above which the format refuses one, where it has such a bound.
        pub fn exclusive_max(&self) -> Option<&NumberBound> {
            self.bounds.given().exclusive_max.as_ref()
        }

        /// The step whose multiples alone the format reads, where it has one.
        pub fn multiple_of(&self) -> Option<&NumberBound> {
            self.bounds.given().multiple_of.as_ref()
        }
    };
}

macro_rules! bounds_setters {
    () => {
        /// The grammar of the texts the format reads: its switches, its bounds on digits and its
        /// lengths. [`NumberGrammar::JSON`] unless it is set.
        pub const fn grammar(mut self, grammar: NumberGrammar) -> Self {
            self.grammar = grammar;
            self
        }

        /// A size of an integer, judged where the format is made.
        pub const fn size(mut self, size: IntegerSize) -> Self {
            self.size = Some(size);
            self
        }

        /// Refuses a value below this.
        pub fn min(mut self, bound: impl Into<NumberBound>) -> Self {
            self.given.min = Some(bound.into());
            self
        }

        /// Refuses a value at or below this.
        pub fn exclusive_min(mut self, bound: impl Into<NumberBound>) -> Self {
            self.given.exclusive_min = Some(bound.into());
            self
        }

        /// Refuses a value above this.
        pub fn max(mut self, bound: impl Into<NumberBound>) -> Self {
            self.given.max = Some(bound.into());
            self
        }

        /// Refuses a value at or above this.
        pub fn exclusive_max(mut self, bound: impl Into<NumberBound>) -> Self {
            self.given.exclusive_max = Some(bound.into());
            self
        }

        /// Refuses a value that is no whole multiple of this.
        pub fn multiple_of(mut self, step: impl Into<NumberBound>) -> Self {
            self.given.multiple_of = Some(step.into());
            self
        }
    };
}

/// The integer types an [`IntegerFormat`] reads to, each judged in its own order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Big,
    I64,
    U64,
}

/// Reads a number's text to an integer, and writes an integer as RFC 8259's `int`.
///
/// A read takes every spelling its [`NumberGrammar`] admits, and refuses, in this order: the
/// text's length; its form, the bounds on digits among it; a special value
/// ([`Reason::SpecialValue`]); a decimal ([`Reason::Decimal`], at its point, or at its
/// exponent's letter where it has none), unless
/// [`allow_integral_decimals`](IntegerFormatBuilder::allow_integral_decimals) is set and its value
/// is an integer; a value outside the [`IntegerSize`]; of [`read`](Self::read), a value of more
/// digits written out than `max_length`, which holds no count; of
/// [`read_i64`](Self::read_i64) and [`read_u64`](Self::read_u64), a value past the type,
/// [`Limit::Range`]; and then the bounds, the lower first, and the step, each judging the exact
/// value.
///
/// A write appends the integer's text: a `-` before a negative one, its digits with no leading
/// zero, and `0` for zero, under no switch. It refuses where the read of that text would refuse
/// it, with the read's error, and the sink is then as it was.
///
/// ```
/// use ltr8_number::IntegerFormat;
///
/// let percent = IntegerFormat::builder().min(0).max(100).build()?;
/// assert_eq!(percent.read_i64("42"), Ok(42));
/// assert!(percent.read_i64("101").is_err());
/// let mut text = String::new();
/// percent.write_i64(&mut text, 7)?;
/// assert_eq!(text, "7");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Two formats are equal where their options are, as the accessors answer them, and not where
/// they read the same texts: a bound of `1` and one of `1.0` differ, and so do a size that narrows
/// nothing and none. A format built again from its accessors equals the first. A format is `Clone`
/// and not `Copy`, since a bound is an exact number of up to 1,024 digits, on the heap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IntegerFormat {
    grammar: NumberGrammar,
    integral_decimals: bool,
    bounds: Bounds,
}

impl Default for IntegerFormat {
    /// [`IntegerFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl IntegerFormat {
    /// The format of no option: RFC 8259's `number`, read to an integer of any size.
    pub const STANDARD: Self = Self {
        grammar: NumberGrammar::JSON,
        integral_decimals: false,
        bounds: Bounds::NONE,
    };

    /// A builder of no option set.
    pub const fn builder() -> IntegerFormatBuilder {
        IntegerFormatBuilder {
            grammar: NumberGrammar::JSON,
            integral_decimals: false,
            size: None,
            given: Given {
                min: None,
                exclusive_min: None,
                max: None,
                exclusive_max: None,
                multiple_of: None,
            },
        }
    }

    /// The grammar of the texts the format reads.
    pub const fn grammar(&self) -> NumberGrammar {
        self.grammar
    }

    /// Whether a decimal whose value is an integer is read as that integer.
    pub const fn allow_integral_decimals(&self) -> bool {
        self.integral_decimals
    }

    bounds_accessors!();

    fn judged<'t>(&self, text: &'t [u8], target: Target) -> Result<NumberForm<'t>, Fault> {
        let form = self.grammar.number(text)?;
        match &form {
            NumberForm::SpecialValue(_) => return Err(SPECIAL_VALUE.into()),
            NumberForm::Float(float) if !self.integral_decimals || !float.exact().is_integer() => {
                return Err(float.no_integer().into());
            }
            _ => {}
        }
        judge_value(&self.bounds, &form, Judge::Size)?;
        match (target, &form) {
            (Target::Big, NumberForm::Float(float)) => {
                float.hold(float.exact().integer_digits())?;
            }
            (Target::I64, form) => {
                read_i64(form)?;
            }
            (Target::U64, form) => {
                read_u64(form)?;
            }
            _ => {}
        }
        judge_value(&self.bounds, &form, Judge::Bounds)?;
        Ok(form)
    }

    /// Reads a text to an integer of any size.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<BigInt, NumberParserError> {
        let text = text.as_ref();
        let form = self
            .judged(text, Target::Big)
            .map_err(|fault| fault.error(text))?;
        read_big(&form)
    }

    /// Reads a text as [`read`](Self::read) does, answering `None` where it refuses, with no
    /// error made.
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<BigInt> {
        let form = self.judged(text.as_ref(), Target::Big).ok()?;
        read_big(&form).ok()
    }

    /// Reads a text to an `i64`, refusing a value past it as [`Limit::Range`], whose bound is
    /// `i64::MIN` or `i64::MAX`.
    pub fn read_i64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<i64, NumberParserError> {
        let text = text.as_ref();
        let form = self
            .judged(text, Target::I64)
            .map_err(|fault| fault.error(text))?;
        read_i64(&form)
    }

    /// Reads a text as [`read_i64`](Self::read_i64) does, answering `None` where it refuses.
    pub fn try_read_i64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<i64> {
        read_i64(&self.judged(text.as_ref(), Target::I64).ok()?).ok()
    }

    /// Reads a text to a `u64`, refusing a value past it as [`Limit::Range`], whose bound is 0, or
    /// -1, the raw bits of `u64::MAX`. `-0` is 0.
    pub fn read_u64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<u64, NumberParserError> {
        let text = text.as_ref();
        let form = self
            .judged(text, Target::U64)
            .map_err(|fault| fault.error(text))?;
        read_u64(&form)
    }

    /// Reads a text as [`read_u64`](Self::read_u64) does, answering `None` where it refuses.
    pub fn try_read_u64<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<u64> {
        read_u64(&self.judged(text.as_ref(), Target::U64).ok()?).ok()
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given.
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, NumberParserError> {
        let text = text.as_ref();
        self.judged(text, Target::Big)
            .map_err(|fault| fault.error(text))?;
        Ok(as_str(text))
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given, or `None`.
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judged(text, Target::Big).ok()?;
        Some(as_str(text))
    }

    /// Whether [`read`](Self::read) reads a text. It makes no value and no error.
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judged(text.as_ref(), Target::Big).is_ok()
    }

    fn spelled(&self, negative: bool, digits: &[u8]) -> Result<Text, NumberParserError> {
        let text = spelled(&self.grammar, |out| spell::integer(out, negative, digits))?;
        self.judged(text.as_bytes(), Target::Big)
            .map_err(|fault| fault.error(text.as_bytes()))?;
        Ok(text)
    }

    fn spelled_big(&self, value: &BigInt) -> Result<Text, NumberParserError> {
        let negative = value.sign() == BigSign::Minus;
        match Digits::of(value.magnitude()) {
            Some(digits) => self.spelled(negative, digits.as_bytes()),
            None => {
                let digits = value.magnitude().to_string();
                Err(too_long(&self.grammar, |out| {
                    spell::integer(out, negative, digits.as_bytes());
                }))
            }
        }
    }

    /// Appends an integer's text, or refuses it as the read of that text would.
    pub fn write<S: Sink>(&self, sink: &mut S, value: &BigInt) -> Result<(), NumberParserError> {
        let text = self.spelled_big(value)?;
        append(sink, text.as_str());
        Ok(())
    }

    /// Appends an `i64`'s text, as [`write`](Self::write) does.
    pub fn write_i64<S: Sink>(&self, sink: &mut S, value: i64) -> Result<(), NumberParserError> {
        let digits = Digits::of_u64(value.unsigned_abs());
        let text = self.spelled(value < 0, digits.as_bytes())?;
        append(sink, text.as_str());
        Ok(())
    }

    /// Appends a `u64`'s text, the number it holds, as [`write`](Self::write) does.
    pub fn write_u64<S: Sink>(&self, sink: &mut S, value: u64) -> Result<(), NumberParserError> {
        let digits = Digits::of_u64(value);
        let text = self.spelled(false, digits.as_bytes())?;
        append(sink, text.as_str());
        Ok(())
    }

    /// Appends a text as given, where [`read`](Self::read) reads it: the one write that may write
    /// a spelling the switches admit beyond RFC 8259's.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), NumberParserError> {
        let text = self.read_str(text)?;
        append(sink, text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes a value.
    pub fn is_writable(&self, value: &BigInt) -> bool {
        let negative = value.sign() == BigSign::Minus;
        Digits::of(value.magnitude())
            .is_some_and(|digits| self.spelled(negative, digits.as_bytes()).is_ok())
    }

    /// Whether [`write_i64`](Self::write_i64) writes a value.
    pub fn is_writable_i64(&self, value: i64) -> bool {
        let digits = Digits::of_u64(value.unsigned_abs());
        self.spelled(value < 0, digits.as_bytes()).is_ok()
    }

    /// Whether [`write_u64`](Self::write_u64) writes a value.
    pub fn is_writable_u64(&self, value: u64) -> bool {
        self.spelled(false, Digits::of_u64(value).as_bytes())
            .is_ok()
    }

    /// Whether [`write_str`](Self::write_str) writes a text.
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }
}

fn read_big(form: &NumberForm<'_>) -> Result<BigInt, NumberParserError> {
    match form {
        NumberForm::Integer(form) => Ok(form.to_bigint()),
        NumberForm::BasedInteger(form) => Ok(form.to_bigint()),
        NumberForm::Float(form) => form.to_bigint(),
        NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
    }
}

fn read_i64(form: &NumberForm<'_>) -> Result<i64, NumberParserError> {
    match form {
        NumberForm::Integer(form) => form
            .to_i64()
            .ok_or_else(|| NumberParserError::range(form.sign() == Some(crate::Sign::Minus))),
        NumberForm::BasedInteger(form) => form
            .to_i64()
            .ok_or_else(|| NumberParserError::range(form.is_negative())),
        NumberForm::Float(form) => form.to_i64(),
        NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
    }
}

fn read_u64(form: &NumberForm<'_>) -> Result<u64, NumberParserError> {
    match form {
        NumberForm::Integer(form) => form.to_u64(),
        NumberForm::BasedInteger(form) => form.to_u64(),
        NumberForm::Float(form) => form.to_u64(),
        NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
    }
}

/// The options of an [`IntegerFormat`]. An option set twice holds what it was last set to.
#[derive(Debug, Clone)]
#[must_use]
pub struct IntegerFormatBuilder {
    grammar: NumberGrammar,
    integral_decimals: bool,
    size: Option<IntegerSize>,
    given: Given,
}

impl IntegerFormatBuilder {
    /// Reads a decimal whose value is an integer, as `1.0` and `1e3`, as that integer.
    pub const fn allow_integral_decimals(mut self, allow: bool) -> Self {
        self.integral_decimals = allow;
        self
    }

    bounds_setters!();

    /// Makes the format, or refuses options that no value meets: a size of no bits or more than
    /// 3,401, a bound or a step of more than 1,024 digits or a power of ten past -8,192 to 8,192,
    /// both bounds of a side, a step not above zero, a bound outside the size, or bounds and a
    /// size that leave no value, or no multiple of the step, between them.
    pub fn build(self) -> Result<IntegerFormat, BuildError> {
        Ok(IntegerFormat {
            grammar: self.grammar,
            integral_decimals: self.integral_decimals,
            bounds: Bounds::new(self.given, self.size, None)?,
        })
    }
}

/// Reads a number's text to its exact decimal, its digits as written, and writes a decimal with
/// its scale kept.
///
/// A read refuses, in this order: the text's length; its form, the bounds on digits among it; a
/// special value ([`Reason::SpecialValue`]); a value whose leading digit's power of ten is outside
/// decimal128's, -6,176 to 6,144, [`Limit::Exponent`]; and then the bounds and the step, each
/// judging the exact value. A zero keeps no power of ten above 0, and its places after the point
/// are clamped at 6,176. A size is taken and reads as with none, but that it is judged where the
/// format is made.
///
/// A write appends the General Decimal Arithmetic's scientific string, as Java's
/// `BigDecimal.toString` writes it, with a lowercase `e` and a sign on its exponent: plain where
/// the exponent is 0 or below and that of the first digit is -6 or above, so `100.00`, and
/// otherwise `1e+3` and `1.23e-7`. Under `refuse_exponent` every value is plain, so 1 and 3 is
/// `1000`. A zero of a power of ten above 0 is `0`, and one below the clamp is written at it. It
/// refuses where the read of that text would refuse it.
///
/// Two formats are equal where their options are, as the accessors answer them, and not where
/// they read the same texts: a bound of `1` and one of `1.0` differ, and so do a size that narrows
/// nothing and none. A format built again from its accessors equals the first. A format is `Clone`
/// and not `Copy`, since a bound is an exact number of up to 1,024 digits, on the heap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DecimalFormat {
    grammar: NumberGrammar,
    bounds: Bounds,
}

impl Default for DecimalFormat {
    /// [`DecimalFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl DecimalFormat {
    /// The format of no option: RFC 8259's `number`, read to its exact decimal.
    pub const STANDARD: Self = Self {
        grammar: NumberGrammar::JSON,
        bounds: Bounds::NONE,
    };

    /// A builder of no option set.
    pub const fn builder() -> DecimalFormatBuilder {
        DecimalFormatBuilder {
            grammar: NumberGrammar::JSON,
            size: None,
            given: Given {
                min: None,
                exclusive_min: None,
                max: None,
                exclusive_max: None,
                multiple_of: None,
            },
        }
    }

    /// The grammar of the texts the format reads.
    pub const fn grammar(&self) -> NumberGrammar {
        self.grammar
    }

    bounds_accessors!();

    fn judged<'t>(&self, text: &'t [u8]) -> Result<NumberForm<'t>, Fault> {
        let form = self.grammar.number(text)?;
        match &form {
            NumberForm::SpecialValue(_) => return Err(SPECIAL_VALUE.into()),
            NumberForm::Float(float) => float.check_exponent()?,
            _ => {}
        }
        judge_value(&self.bounds, &form, Judge::Bounds)?;
        Ok(form)
    }

    /// Reads a text to its exact decimal.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<BigDecimal, NumberParserError> {
        let text = text.as_ref();
        let form = self.judged(text).map_err(|fault| fault.error(text))?;
        read_decimal(&form)
    }

    /// Reads a text as [`read`](Self::read) does, answering `None` where it refuses.
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<BigDecimal> {
        read_decimal(&self.judged(text.as_ref()).ok()?).ok()
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given.
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, NumberParserError> {
        let text = text.as_ref();
        self.judged(text).map_err(|fault| fault.error(text))?;
        Ok(as_str(text))
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given, or `None`.
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judged(text).ok()?;
        Some(as_str(text))
    }

    /// Whether [`read`](Self::read) reads a text. It makes no value and no error.
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judged(text.as_ref()).is_ok()
    }

    fn spelled(&self, value: &BigDecimal, check: bool) -> Result<Option<Text>, NumberParserError> {
        let (unscaled, scale) = value.as_bigint_and_scale();
        let negative = unscaled.sign() == BigSign::Minus;
        let exponent = decimal_exponent(unscaled.sign() == BigSign::NoSign, scale);
        let plain = self.grammar.refuse_exponent;
        let text = match Digits::of(unscaled.magnitude()) {
            Some(digits) => spelled(&self.grammar, |out| {
                spell::decimal(out, negative, digits.as_bytes(), exponent, plain);
            })?,
            None if check => return Ok(None),
            None => {
                let digits = unscaled.magnitude().to_string();
                return Err(too_long(&self.grammar, |out| {
                    spell::decimal(out, negative, digits.as_bytes(), exponent, plain);
                }));
            }
        };
        self.judged(text.as_bytes())
            .map_err(|fault| fault.error(text.as_bytes()))?;
        Ok(Some(text))
    }

    /// Appends a decimal's text, or refuses it as the read of that text would.
    pub fn write<S: Sink>(
        &self,
        sink: &mut S,
        value: &BigDecimal,
    ) -> Result<(), NumberParserError> {
        if let Some(text) = self.spelled(value, false)? {
            append(sink, text.as_str());
        }
        Ok(())
    }

    /// Appends a text as given, where [`read`](Self::read) reads it.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), NumberParserError> {
        let text = self.read_str(text)?;
        append(sink, text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes a value.
    pub fn is_writable(&self, value: &BigDecimal) -> bool {
        matches!(self.spelled(value, true), Ok(Some(_)))
    }

    /// Whether [`write_str`](Self::write_str) writes a text.
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }
}

/// The power of ten a decimal is written with: of a zero, none above 0 and none below the clamp
/// of a read, 6,176 places.
pub(crate) fn decimal_exponent(zero: bool, scale: i64) -> i128 {
    let exponent = -i128::from(scale);
    if zero {
        exponent.clamp(-6_176, 0)
    } else {
        exponent
    }
}

fn read_decimal(form: &NumberForm<'_>) -> Result<BigDecimal, NumberParserError> {
    match form {
        NumberForm::Integer(form) => Ok(form.to_bigint().into()),
        NumberForm::BasedInteger(form) => Ok(form.to_bigint().into()),
        NumberForm::Float(form) => form.to_decimal(),
        NumberForm::SpecialValue(_) => Err(SPECIAL_VALUE),
    }
}

/// The options of a [`DecimalFormat`]. An option set twice holds what it was last set to.
#[derive(Debug, Clone)]
#[must_use]
pub struct DecimalFormatBuilder {
    grammar: NumberGrammar,
    size: Option<IntegerSize>,
    given: Given,
}

impl DecimalFormatBuilder {
    bounds_setters!();

    /// Makes the format, or refuses options that no value meets, as
    /// [`IntegerFormatBuilder::build`] does.
    pub fn build(self) -> Result<DecimalFormat, BuildError> {
        Ok(DecimalFormat {
            grammar: self.grammar,
            bounds: Bounds::new(self.given, self.size, None)?,
        })
    }
}

/// The IEEE 754 type of a [`FloatFormat`]'s values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Width {
    /// binary64, an `f64`.
    #[default]
    Binary64,
    /// binary32, an `f32`.
    Binary32,
}

impl Width {
    const fn binary(self) -> Binary {
        match self {
            Self::Binary64 => Binary::B64,
            Self::Binary32 => Binary::B32,
        }
    }
}

/// Reads a number's text to the nearest value of one IEEE 754 type, its [`Width`], and writes that
/// value back in the fewest digits that read back to it.
///
/// A read rounds once from the text's exact value to the nearest value of the width, ties to
/// even, a binary32 never through an `f64`. It refuses, in this order: the text's length; its
/// form, the bounds on digits among it, and a special value without `allow_special_values`
/// ([`Reason::Nan`], [`Reason::Infinity`]); `.nan` where any bound or the step is set,
/// [`Reason::Nan`] at its start; a finite text that rounds to an infinity
/// ([`Constraint::RefuseOverflow`]), where `allow_special_values` is off, since a format that reads
/// no infinity answers none, or where [`refuse_overflow`](FloatFormatBuilder::refuse_overflow) is
/// set; of [`read_f32`](Self::read_f32) of a format of binary64, a value no `f32` holds,
/// [`Limit::Width`]; then the bounds, each rounded once to the width where the format is made, and
/// judging the float; and the step, judging the text's exact value. An infinity breaks the bound
/// on its side, and is no multiple.
///
/// The hexadecimal float, as `0x1.8p3`, is read by [`read_hex_float`](Self::read_hex_float) alone,
/// under the same options, and refuses every overflow.
///
/// A write appends a float in ECMAScript's layout, as `JSON.stringify` writes one, but that `-0` is
/// kept: plain where the power of ten of its first digit is -6 to 20, so `0.000001` and
/// `100000000000000000000`, and otherwise `1e+21`, `1.23e-7`. Under `refuse_exponent` every value
/// is plain. NaN is `.nan`, of any sign or payload, and the infinities `.inf` and `-.inf`. No
/// hexadecimal float is written. It refuses where the read of that text would refuse it, and an
/// `f64` that no `f32` holds, given to a format of binary32, as
/// [`UnwritableReason::Width`].
///
/// Two formats are equal where their options are, as the accessors answer them, and not where
/// they read the same texts: a bound of `1` and one of `1.0` differ, and so do a size that narrows
/// nothing and none. A format built again from its accessors equals the first. A format is `Clone`
/// and not `Copy`, since a bound is an exact number of up to 1,024 digits, on the heap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FloatFormat {
    grammar: NumberGrammar,
    width: Width,
    refuse_overflow: bool,
    bounds: Bounds,
}

impl Default for FloatFormat {
    /// [`FloatFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl FloatFormat {
    /// The format of no option: RFC 8259's `number`, read to the nearest binary64.
    pub const STANDARD: Self = Self {
        grammar: NumberGrammar::JSON,
        width: Width::Binary64,
        refuse_overflow: false,
        bounds: Bounds::NONE,
    };

    /// A builder of no option set.
    pub const fn builder() -> FloatFormatBuilder {
        FloatFormatBuilder {
            grammar: NumberGrammar::JSON,
            width: Width::Binary64,
            refuse_overflow: false,
            size: None,
            given: Given {
                min: None,
                exclusive_min: None,
                max: None,
                exclusive_max: None,
                multiple_of: None,
            },
        }
    }

    /// The grammar of the texts the format reads.
    pub const fn grammar(&self) -> NumberGrammar {
        self.grammar
    }

    /// The IEEE 754 type of the format's values.
    pub const fn width(&self) -> Width {
        self.width
    }

    /// Whether a finite text that rounds to an infinity is refused where the grammar reads one.
    pub const fn refuse_overflow(&self) -> bool {
        self.refuse_overflow
    }

    bounds_accessors!();

    /// The lower bound rounded to the width, as the format judges a value by it.
    pub fn rounded_min(&self) -> Option<f64> {
        self.bounds.rounded().0
    }

    /// The upper bound rounded to the width, as the format judges a value by it.
    pub fn rounded_max(&self) -> Option<f64> {
        self.bounds.rounded().1
    }

    /// The nearest value of the width, widened to an `f64`.
    fn rounded(&self, form: &NumberForm<'_>, text: &[u8]) -> f64 {
        match self.width {
            Width::Binary64 => form.to_float::<f64>(Some(text)),
            Width::Binary32 => f64::from(form.to_float::<f32>(Some(text))),
        }
    }

    fn judged(&self, text: &[u8], narrow: bool) -> Result<f64, Fault> {
        let form = self.grammar.number(text)?;
        let value = self.rounded(&form, text);
        match &form {
            NumberForm::SpecialValue(special) => {
                if special.value() == SpecialValue::Nan && self.bounds.any() {
                    return Err(NumberParserError::syntax(Reason::Nan, 0).into());
                }
            }
            _ if value.is_infinite() && (!self.grammar.special_values || self.refuse_overflow) => {
                return Err(NumberParserError::value(Constraint::RefuseOverflow).into());
            }
            _ => {}
        }
        self.held(value, narrow)?;
        self.bounds.judge_float(value)?;
        if self.bounds.has_step() {
            match &form {
                NumberForm::SpecialValue(_) => {
                    return Err(NumberParserError::value(Constraint::MultipleOf).into());
                }
                form => judge_value(&self.bounds, form, Judge::Step)?,
            }
        }
        Ok(value)
    }

    /// Refuses a value of a format of binary64 read to an `f32` that holds it not.
    fn held(&self, value: f64, narrow: bool) -> Result<(), NumberParserError> {
        if narrow && self.width == Width::Binary64 && !holds_32(value) {
            return Err(NumberParserError::Limit {
                limit: Limit::Width,
                bound: 32,
                index: Some(0),
            });
        }
        Ok(())
    }

    fn judged_hex(&self, text: &[u8], narrow: bool) -> Result<f64, Fault> {
        let form = self.grammar.hex_float(text)?;
        let value = match self.width {
            Width::Binary64 => form.to_float::<f64>(),
            Width::Binary32 => f64::from(form.to_float::<f32>()),
        };
        if value.is_infinite() {
            return Err(NumberParserError::value(Constraint::RefuseOverflow).into());
        }
        self.held(value, narrow)?;
        self.bounds.judge_float(value)?;
        if self.bounds.has_step() {
            let exact = form.exact();
            self.bounds
                .judge_step(|digits, power| exact.is_multiple_of(digits, power))?;
        }
        Ok(value)
    }

    /// Reads a text to the nearest value of the width, widened to an `f64`.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<f64, NumberParserError> {
        let text = text.as_ref();
        self.judged(text, false).map_err(|fault| fault.error(text))
    }

    /// Reads a text as [`read`](Self::read) does, answering `None` where it refuses.
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<f64> {
        self.judged(text.as_ref(), false).ok()
    }

    /// Reads a text to an `f32`: of a format of binary32, its value, and of one of binary64, its
    /// value where an `f32` holds it exactly, and otherwise [`Limit::Width`].
    pub fn read_f32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<f32, NumberParserError> {
        let text = text.as_ref();
        let value = self.judged(text, true).map_err(|fault| fault.error(text))?;
        Ok(value as f32)
    }

    /// Reads a text as [`read_f32`](Self::read_f32) does, answering `None` where it refuses.
    pub fn try_read_f32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<f32> {
        Some(self.judged(text.as_ref(), true).ok()? as f32)
    }

    /// Reads a hexadecimal float, as `0x1.8p3`, to the nearest value of the width, widened to an
    /// `f64`.
    ///
    /// It holds no special value: one whole is refused [`Reason::Nan`] or [`Reason::Infinity`],
    /// or [`Reason::SpecialValue`] with `allow_special_values`. A text that rounds to an infinity
    /// is refused [`Constraint::RefuseOverflow`] whatever the options.
    pub fn read_hex_float<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<f64, NumberParserError> {
        let text = text.as_ref();
        self.judged_hex(text, false)
            .map_err(|fault| fault.error(text))
    }

    /// Reads a hexadecimal float as [`read_hex_float`](Self::read_hex_float) does, answering
    /// `None` where it refuses.
    pub fn try_read_hex_float<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<f64> {
        self.judged_hex(text.as_ref(), false).ok()
    }

    /// Reads a hexadecimal float to an `f32`, as [`read_f32`](Self::read_f32) reads a number.
    pub fn read_hex_float32<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<f32, NumberParserError> {
        let text = text.as_ref();
        let value = self
            .judged_hex(text, true)
            .map_err(|fault| fault.error(text))?;
        Ok(value as f32)
    }

    /// Reads a hexadecimal float as [`read_hex_float32`](Self::read_hex_float32) does, answering
    /// `None` where it refuses.
    pub fn try_read_hex_float32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<f32> {
        Some(self.judged_hex(text.as_ref(), true).ok()? as f32)
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given.
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, NumberParserError> {
        let text = text.as_ref();
        self.judged(text, false)
            .map_err(|fault| fault.error(text))?;
        Ok(as_str(text))
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given, or `None`.
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judged(text, false).ok()?;
        Some(as_str(text))
    }

    /// Whether [`read`](Self::read) reads a text. It makes no error.
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judged(text.as_ref(), false).is_ok()
    }

    fn spelled(&self, value: f64) -> Result<Text, NumberParserError> {
        if self.width == Width::Binary32 && !holds_32(value) {
            return Err(NumberParserError::Unwritable {
                reason: UnwritableReason::Width,
            });
        }
        let text = if value.is_nan() {
            spelled(&self.grammar, |out| out.bytes(b".nan"))?
        } else if value.is_infinite() {
            let text: &[u8] = if value < 0.0 { b"-.inf" } else { b".inf" };
            spelled(&self.grammar, |out| out.bytes(text))?
        } else {
            let shortest = match self.width {
                Width::Binary64 => Shortest::of(value),
                Width::Binary32 => Shortest::of(value as f32),
            };
            let negative = value.is_sign_negative();
            let plain = self.grammar.refuse_exponent;
            spelled(&self.grammar, |out| {
                spell::float(out, negative, &shortest, plain);
            })?
        };
        self.judged(text.as_bytes(), false)
            .map_err(|fault| fault.error(text.as_bytes()))?;
        Ok(text)
    }

    /// Appends a float's text, or refuses it as the read of that text would.
    pub fn write<S: Sink>(&self, sink: &mut S, value: f64) -> Result<(), NumberParserError> {
        let text = self.spelled(value)?;
        append(sink, text.as_str());
        Ok(())
    }

    /// Appends an `f32`'s text: of a format of binary64, the `f64` it widens to, so `0.1f32` is
    /// `0.10000000149011612`.
    pub fn write_f32<S: Sink>(&self, sink: &mut S, value: f32) -> Result<(), NumberParserError> {
        self.write(sink, f64::from(value))
    }

    /// Appends a text as given, where [`read`](Self::read) reads it.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), NumberParserError> {
        let text = self.read_str(text)?;
        append(sink, text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes a value.
    pub fn is_writable(&self, value: f64) -> bool {
        self.spelled(value).is_ok()
    }

    /// Whether [`write_f32`](Self::write_f32) writes a value.
    pub fn is_writable_f32(&self, value: f32) -> bool {
        self.spelled(f64::from(value)).is_ok()
    }

    /// Whether [`write_str`](Self::write_str) writes a text.
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }
}

/// Whether an `f32` holds a value exactly: NaN and the infinities among them.
fn holds_32(value: f64) -> bool {
    value.is_nan() || f64::from(value as f32) == value
}

/// The options of a [`FloatFormat`]. An option set twice holds what it was last set to.
#[derive(Debug, Clone)]
#[must_use]
pub struct FloatFormatBuilder {
    grammar: NumberGrammar,
    width: Width,
    refuse_overflow: bool,
    size: Option<IntegerSize>,
    given: Given,
}

impl FloatFormatBuilder {
    /// The IEEE 754 type of the format's values: binary64 unless it is set.
    pub const fn width(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// Refuses a finite text that rounds to an infinity, where `allow_special_values` reads one.
    /// Without that switch, and to [`FloatFormat::read_hex_float`], such a text is refused
    /// whatever this is.
    pub const fn refuse_overflow(mut self, refuse: bool) -> Self {
        self.refuse_overflow = refuse;
        self
    }

    bounds_setters!();

    /// Makes the format, or refuses options that no value meets, as
    /// [`IntegerFormatBuilder::build`] does, judged on the bounds rounded to the width: a bound
    /// that rounds to an infinity, bounds that leave no float between them, or a step with two
    /// bounds of which no multiple has a float within them, make none.
    pub fn build(self) -> Result<FloatFormat, BuildError> {
        Ok(FloatFormat {
            grammar: self.grammar,
            width: self.width,
            refuse_overflow: self.refuse_overflow,
            bounds: Bounds::new(self.given, self.size, Some(self.width.binary()))?,
        })
    }
}
