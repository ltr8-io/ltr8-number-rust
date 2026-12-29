//! The formats of a rational and of a complex number, and the values they read.

use alloc::string::ToString;
use core::fmt;
use core::hash::{Hash, Hasher};

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::{BigInt, BigUint, Sign as BigSign};

use crate::error::{Fault, NumberParserError};
use crate::format::{append, as_str, decimal_exponent};
use crate::forms::{ComplexForm, NumberForm, Sign};
use crate::grammar::NumberGrammar;
use crate::sink::Sink;
use crate::spell::{self, Digits, Out, Text, spelled, too_long};

/// An exact fraction: a numerator and a denominator above zero, the terms as given.
///
/// Two are equal where their values are, so `6/4` equals `3/2`; each keeps its own terms, which
/// a [`RationalFormat`] writes as they are.
#[derive(Debug, Clone)]
pub struct Rational {
    numerator: BigInt,
    denominator: BigInt,
}

impl Rational {
    /// A fraction of these terms, or `None` where the denominator is not above zero.
    pub fn new(numerator: BigInt, denominator: BigInt) -> Option<Self> {
        (denominator.sign() == BigSign::Plus).then_some(Self {
            numerator,
            denominator,
        })
    }

    /// The numerator, which holds the sign.
    pub fn numerator(&self) -> &BigInt {
        &self.numerator
    }

    /// The denominator, above zero.
    pub fn denominator(&self) -> &BigInt {
        &self.denominator
    }

    /// The terms.
    pub fn into_terms(self) -> (BigInt, BigInt) {
        (self.numerator, self.denominator)
    }
}

impl PartialEq for Rational {
    fn eq(&self, other: &Self) -> bool {
        &self.numerator * &other.denominator == &other.numerator * &self.denominator
    }
}

impl Eq for Rational {}

impl Hash for Rational {
    /// The hash of the terms in their lowest, so that equal fractions hash alike.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let mut a: BigUint = self.numerator.magnitude().clone();
        let mut b: BigUint = self.denominator.magnitude().clone();
        while b != BigUint::default() {
            let rest = &a % &b;
            a = b;
            b = rest;
        }
        (&self.numerator / BigInt::from(a.clone())).hash(state);
        (&self.denominator / BigInt::from(a)).hash(state);
    }
}

impl fmt::Display for Rational {
    /// The terms as they are: `-6/4`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

/// A complex number: a real part and an imaginary part, each an exact decimal.
///
/// Two are equal where their parts' values are, so `42` and `42+0i` read alike.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Complex {
    /// The real part.
    pub real: BigDecimal,
    /// The imaginary part.
    pub imaginary: BigDecimal,
}

/// Reads a `rational` of its grammar, as `3/4`, to its terms as written, and writes a fraction's
/// terms as given.
///
/// A read refuses the text's length, and then its form. It holds no special value: one whole is
/// refused [`Reason::Nan`](crate::Reason::Nan) or [`Reason::Infinity`](crate::Reason::Infinity)
/// at its start, or [`Reason::SpecialValue`](crate::Reason::SpecialValue) with
/// `allow_special_values`. A denominator of zeros alone is refused
/// [`Reason::Character`](crate::Reason::Character) just after the `/`. The bounds on digits do not
/// hold it.
///
/// A write appends the numerator, `-` before a negative one, then `/` and the denominator, with
/// no switch: 1 and 2 is `1/2`, and -6 and 4 `-6/4`. It is judged by its length, and terms whose
/// denominator is not above zero are refused as the read of the text they spell: `1/0` and `1/-2`
/// are each [`Reason::Character`](crate::Reason::Character) at 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RationalFormat {
    grammar: NumberGrammar,
}

impl Default for RationalFormat {
    /// [`RationalFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl RationalFormat {
    /// The format of every switch off.
    pub const STANDARD: Self = Self::new(NumberGrammar::JSON);

    /// The format of a grammar, which is its one option.
    pub const fn new(grammar: NumberGrammar) -> Self {
        Self { grammar }
    }

    /// The grammar of the texts the format reads.
    pub const fn grammar(&self) -> NumberGrammar {
        self.grammar
    }

    /// Reads a text to its terms, as written.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Rational, NumberParserError> {
        self.read_value(text, |numerator, denominator| Rational {
            numerator,
            denominator,
        })
    }

    /// Reads a text as [`read`](Self::read) does, answering `None` where it refuses.
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<Rational> {
        self.try_read_value(text, |numerator, denominator| Rational {
            numerator,
            denominator,
        })
    }

    /// Reads a text and hands its terms, the numerator signed and the denominator above zero, to
    /// a function, which is called once and never for a text refused.
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, NumberParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(BigInt, BigInt) -> V,
    {
        let text = text.as_ref();
        let form = self
            .grammar
            .rational(text)
            .map_err(|fault| fault.error(text))?;
        let (numerator, denominator) = form.terms();
        Ok(value(numerator, denominator))
    }

    /// Reads a text as [`read_value`](Self::read_value) does, answering `None` where it refuses.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(BigInt, BigInt) -> V,
    {
        let (numerator, denominator) = self.grammar.rational(text.as_ref()).ok()?.terms();
        Some(value(numerator, denominator))
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given.
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, NumberParserError> {
        let text = text.as_ref();
        self.grammar
            .rational(text)
            .map_err(|fault| fault.error(text))?;
        Ok(as_str(text))
    }

    /// Judges a text as [`read`](Self::read) does, and answers it as given, or `None`.
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.grammar.rational(text).ok()?;
        Some(as_str(text))
    }

    /// Whether [`read`](Self::read) reads a text. It makes no value and no error.
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.grammar.rational(text.as_ref()).is_ok()
    }

    fn spelled(
        &self,
        numerator: &BigInt,
        denominator: &BigInt,
        check: bool,
    ) -> Result<Option<Text>, NumberParserError> {
        let negative = |term: &BigInt| term.sign() == BigSign::Minus;
        let spell = |out: &mut dyn Out, upper: &[u8], lower: &[u8]| {
            spell::integer(out, negative(numerator), upper);
            out.byte(b'/');
            spell::integer(out, negative(denominator), lower);
        };
        let text = match (
            Digits::of(numerator.magnitude()),
            Digits::of(denominator.magnitude()),
        ) {
            (Some(upper), Some(lower)) => spelled(&self.grammar, |out| {
                spell(out, upper.as_bytes(), lower.as_bytes());
            })?,
            _ if check => return Ok(None),
            _ => {
                let (upper, lower) = (
                    numerator.magnitude().to_string(),
                    denominator.magnitude().to_string(),
                );
                return Err(too_long(&self.grammar, |out| {
                    spell(out, upper.as_bytes(), lower.as_bytes());
                }));
            }
        };
        self.grammar
            .rational(text.as_bytes())
            .map_err(|fault| fault.error(text.as_bytes()))?;
        Ok(Some(text))
    }

    /// Appends a fraction's text, its terms as they are.
    pub fn write<S: Sink>(&self, sink: &mut S, value: &Rational) -> Result<(), NumberParserError> {
        self.write_parts(sink, &value.numerator, &value.denominator)
    }

    /// Appends the text of two terms, as they are, or refuses it as the read of that text would:
    /// a denominator not above zero among them.
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        numerator: &BigInt,
        denominator: &BigInt,
    ) -> Result<(), NumberParserError> {
        if let Some(text) = self.spelled(numerator, denominator, false)? {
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
    pub fn is_writable(&self, value: &Rational) -> bool {
        self.is_writable_parts(&value.numerator, &value.denominator)
    }

    /// Whether [`write_parts`](Self::write_parts) writes two terms.
    pub fn is_writable_parts(&self, numerator: &BigInt, denominator: &BigInt) -> bool {
        matches!(self.spelled(numerator, denominator, true), Ok(Some(_)))
    }

    /// Whether [`write_str`](Self::write_str) writes a text.
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }
}

/// Reads a `complex` of its grammar, as `1.5-2i`, `3j` or `42`, to its two parts, and writes a
/// complex number's two parts.
///
/// A read refuses the text's length, and then its form; it holds no special value, as a
/// [`RationalFormat`] holds none. Each part is read as a [`DecimalFormat`](crate::DecimalFormat)
/// reads it, its sign applied, and a part not written is 0: so `-2.5j` is 0 and -2.5. Where
/// either part's leading digit is past decimal128's power of ten, the whole is refused
/// [`Limit::Exponent`](crate::Limit::Exponent). The bounds on digits do not hold it.
///
/// A write appends both parts: the real part as a [`DecimalFormat`](crate::DecimalFormat) writes
/// it, `+` or `-`, the imaginary part's magnitude so written, and `i`. So 42 is `42+0i`, and a
/// part's zero has no sign. It is judged by its length, and refused as the read of its text
/// would refuse it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ComplexFormat {
    grammar: NumberGrammar,
}

impl Default for ComplexFormat {
    /// [`ComplexFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl ComplexFormat {
    /// The format of every switch off.
    pub const STANDARD: Self = Self::new(NumberGrammar::JSON);

    /// The format of a grammar, which is its one option.
    pub const fn new(grammar: NumberGrammar) -> Self {
        Self { grammar }
    }

    /// The grammar of the texts the format reads.
    pub const fn grammar(&self) -> NumberGrammar {
        self.grammar
    }

    /// The grammar a part is read under: the same switches, and no bound but the text's.
    fn part_grammar(&self) -> NumberGrammar {
        NumberGrammar {
            radix_prefixes: false,
            special_values: false,
            max_integer_digits: None,
            max_decimal_integer_digits: None,
            max_fraction_digits: None,
            min_length: 0,
            max_length: 1024,
            ..self.grammar
        }
    }

    /// Reads a text to its form, each part held to decimal128's power of ten.
    fn judged<'t>(&self, text: &'t [u8]) -> Result<ComplexForm<'t>, Fault> {
        let form = self.grammar.complex(text)?;
        let grammar = self.part_grammar();
        for part in [form.real(), form.imaginary()].into_iter().flatten() {
            if let Ok(NumberForm::Float(part)) = grammar.number(part.as_bytes()) {
                part.check_exponent()?;
            }
        }
        Ok(form)
    }

    fn parts(&self, form: &ComplexForm<'_>) -> Result<(BigDecimal, BigDecimal), NumberParserError> {
        let grammar = self.part_grammar();
        let part = |sign: Option<Sign>, magnitude: Option<&str>| {
            let Some(magnitude) = magnitude else {
                return Ok(BigDecimal::new(BigInt::default(), 0));
            };
            let value = match grammar.number(magnitude.as_bytes()) {
                Ok(NumberForm::Float(form)) => form.to_decimal()?,
                Ok(NumberForm::Integer(form)) => form.to_bigint().into(),
                _ => BigDecimal::new(BigInt::default(), 0),
            };
            Ok(if sign == Some(Sign::Minus) {
                -value
            } else {
                value
            })
        };
        Ok((
            part(form.real_sign(), form.real())?,
            part(form.imaginary_sign(), form.imaginary())?,
        ))
    }

    /// Reads a text to its two parts.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Complex, NumberParserError> {
        self.read_value(text, |real, imaginary| Complex { real, imaginary })
    }

    /// Reads a text as [`read`](Self::read) does, answering `None` where it refuses.
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<Complex> {
        self.try_read_value(text, |real, imaginary| Complex { real, imaginary })
    }

    /// Reads a text and hands its two parts, the real and the imaginary, to a function, which is
    /// called once and never for a text refused.
    pub fn read_value<T, V, F>(&self, text: &T, value: F) -> Result<V, NumberParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(BigDecimal, BigDecimal) -> V,
    {
        let text = text.as_ref();
        let form = self.judged(text).map_err(|fault| fault.error(text))?;
        let (real, imaginary) = self.parts(&form)?;
        Ok(value(real, imaginary))
    }

    /// Reads a text as [`read_value`](Self::read_value) does, answering `None` where it refuses.
    pub fn try_read_value<T, V, F>(&self, text: &T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(BigDecimal, BigDecimal) -> V,
    {
        let form = self.judged(text.as_ref()).ok()?;
        let (real, imaginary) = self.parts(&form).ok()?;
        Some(value(real, imaginary))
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

    fn spelled(
        &self,
        real: &BigDecimal,
        imaginary: &BigDecimal,
        check: bool,
    ) -> Result<Option<Text>, NumberParserError> {
        let (real_digits, real_scale) = real.as_bigint_and_scale();
        let (imaginary_digits, imaginary_scale) = imaginary.as_bigint_and_scale();
        let real_exponent = decimal_exponent(real_digits.sign() == BigSign::NoSign, real_scale);
        let imaginary_exponent =
            decimal_exponent(imaginary_digits.sign() == BigSign::NoSign, imaginary_scale);
        let plain = self.grammar.refuse_exponent;
        let spell = |out: &mut dyn Out, upper: &[u8], lower: &[u8]| {
            spell::decimal(
                out,
                real_digits.sign() == BigSign::Minus,
                upper,
                real_exponent,
                plain,
            );
            out.byte(if imaginary_digits.sign() == BigSign::Minus {
                b'-'
            } else {
                b'+'
            });
            spell::decimal(out, false, lower, imaginary_exponent, plain);
            out.byte(b'i');
        };
        let text = match (
            Digits::of(real_digits.magnitude()),
            Digits::of(imaginary_digits.magnitude()),
        ) {
            (Some(upper), Some(lower)) => spelled(&self.grammar, |out| {
                spell(out, upper.as_bytes(), lower.as_bytes());
            })?,
            _ if check => return Ok(None),
            _ => {
                let (upper, lower) = (
                    real_digits.magnitude().to_string(),
                    imaginary_digits.magnitude().to_string(),
                );
                return Err(too_long(&self.grammar, |out| {
                    spell(out, upper.as_bytes(), lower.as_bytes());
                }));
            }
        };
        self.judged(text.as_bytes())
            .map_err(|fault| fault.error(text.as_bytes()))?;
        Ok(Some(text))
    }

    /// Appends a complex number's text, both parts always.
    pub fn write<S: Sink>(&self, sink: &mut S, value: &Complex) -> Result<(), NumberParserError> {
        self.write_parts(sink, &value.real, &value.imaginary)
    }

    /// Appends the text of two parts, the real and the imaginary.
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        real: &BigDecimal,
        imaginary: &BigDecimal,
    ) -> Result<(), NumberParserError> {
        if let Some(text) = self.spelled(real, imaginary, false)? {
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
    pub fn is_writable(&self, value: &Complex) -> bool {
        self.is_writable_parts(&value.real, &value.imaginary)
    }

    /// Whether [`write_parts`](Self::write_parts) writes two parts.
    pub fn is_writable_parts(&self, real: &BigDecimal, imaginary: &BigDecimal) -> bool {
        matches!(self.spelled(real, imaginary, true), Ok(Some(_)))
    }

    /// Whether [`write_str`](Self::write_str) writes a text.
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }
}
