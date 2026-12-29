use ltr8_unicode_units::{is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes};

use crate::error::{BuildError, Constraint, Fault, NumberParserError, Reason};
use crate::forms::{ComplexForm, HexFloatForm, NumberForm, RationalForm};
use crate::scanner::Scanner;

const DEFAULT_MAX_LENGTH: u64 = 128;
const GREATEST_MAX_LENGTH: u64 = 1024;
/// The greatest bound on digits.
const GREATEST_DIGITS: u64 = 1024;

/// Which texts are numbers, and how long one may be.
///
/// Every switch is off until it is set, and off is RFC 8259's reading: `allow_x` admits what it
/// refuses, and `refuse_exponent` refuses what it admits. A text longer than `max_length`, 128
/// code points unless it is set and 1,024 at most, is refused before any of it is read, as is one
/// shorter than `min_length`. [`scan`](Self::scan) alone is held to neither.
///
/// The three bounds on digits are unset unless given, each 1 to 1,024: a count of the digits of
/// one run as written, leading and trailing zeros among them. A text past one is refused
/// [`Reason::Character`] at the first character past it. They hold [`parse`](Self::parse),
/// [`scan`](Self::scan) and every typed read of a number, and no rational, complex number,
/// hexadecimal float, based integer or special value.
///
/// A grammar may be a constant:
///
/// ```
/// use ltr8_number::NumberGrammar;
///
/// const GRAMMAR: NumberGrammar = match NumberGrammar::builder().max_length(256).build() {
///     Ok(grammar) => grammar,
///     Err(_) => panic!("no such grammar"),
/// };
/// assert!(GRAMMAR.parse(&"9".repeat(200)).is_ok());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NumberGrammar {
    pub(crate) plus_sign: bool,
    pub(crate) leading_point: bool,
    pub(crate) separators: bool,
    pub(crate) radix_prefixes: bool,
    pub(crate) special_values: bool,
    pub(crate) leading_zeros: bool,
    pub(crate) refuse_exponent: bool,
    pub(crate) max_integer_digits: Option<u64>,
    pub(crate) max_decimal_integer_digits: Option<u64>,
    pub(crate) max_fraction_digits: Option<u64>,
    pub(crate) min_length: u64,
    pub(crate) max_length: u64,
}

impl NumberGrammar {
    /// The `number` of RFC 8259, JSON's, of at most 128 code points: every switch off.
    pub const JSON: Self = Self {
        plus_sign: false,
        leading_point: false,
        separators: false,
        radix_prefixes: false,
        special_values: false,
        leading_zeros: false,
        refuse_exponent: false,
        max_integer_digits: None,
        max_decimal_integer_digits: None,
        max_fraction_digits: None,
        min_length: 0,
        max_length: DEFAULT_MAX_LENGTH,
    };

    /// A builder with every switch off and the default lengths.
    pub const fn builder() -> NumberGrammarBuilder {
        NumberGrammarBuilder(Self::JSON)
    }

    /// Whether a leading `+` is read.
    pub const fn allow_plus_sign(&self) -> bool {
        self.plus_sign
    }

    /// Whether a decimal with no digit before its point is read.
    pub const fn allow_leading_point(&self) -> bool {
        self.leading_point
    }

    /// Whether a `_` between two digits is read.
    pub const fn allow_separators(&self) -> bool {
        self.separators
    }

    /// Whether an integer in base 16, 8 or 2 is read.
    pub const fn allow_radix_prefixes(&self) -> bool {
        self.radix_prefixes
    }

    /// Whether `.nan`, `.inf` and `.infinity` are read.
    pub const fn allow_special_values(&self) -> bool {
        self.special_values
    }

    /// Whether leading zeros are read.
    pub const fn allow_leading_zeros(&self) -> bool {
        self.leading_zeros
    }

    /// Whether an exponent is refused.
    pub const fn refuse_exponent(&self) -> bool {
        self.refuse_exponent
    }

    /// The most digits before the point of a number with no point and no exponent, and of one
    /// with either where [`max_decimal_integer_digits`](Self::max_decimal_integer_digits) is
    /// unset.
    pub const fn max_integer_digits(&self) -> Option<u64> {
        self.max_integer_digits
    }

    /// The most digits before the point of a number with a point or an exponent.
    pub const fn max_decimal_integer_digits(&self) -> Option<u64> {
        self.max_decimal_integer_digits
    }

    /// The most digits after the point.
    pub const fn max_fraction_digits(&self) -> Option<u64> {
        self.max_fraction_digits
    }

    /// The least length of a text, in code points: 0 where it is not set.
    pub const fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The greatest length of a text, in code points: 128 where it is not set.
    pub const fn max_length(&self) -> u64 {
        self.max_length
    }

    /// The bound on the digits before the point of a decimal, a number with a point or an
    /// exponent.
    pub(crate) const fn decimal_integer_digits(&self) -> Option<u64> {
        match self.max_decimal_integer_digits {
            Some(digits) => Some(digits),
            None => self.max_integer_digits,
        }
    }

    /// Reads a number to its form.
    pub fn parse<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<NumberForm<'t>, NumberParserError> {
        let text = text.as_ref();
        self.number(text).map_err(|fault| fault.error(text))
    }

    pub(crate) fn number<'t>(&self, text: &'t [u8]) -> Result<NumberForm<'t>, Fault> {
        self.check_length(text)?;
        Ok(Scanner::new(self, text).whole(Scanner::number)?)
    }

    /// Reads a rational, as `3/4`, to its form.
    ///
    /// It holds no special value: one whole is refused [`Reason::Nan`] or [`Reason::Infinity`] at
    /// its start, or [`Reason::SpecialValue`] with `allow_special_values`.
    pub fn parse_rational<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<RationalForm<'t>, NumberParserError> {
        let text = text.as_ref();
        self.rational(text).map_err(|fault| fault.error(text))
    }

    pub(crate) fn rational<'t>(&self, text: &'t [u8]) -> Result<RationalForm<'t>, Fault> {
        self.check_length(text)?;
        self.refuse_special(text)?;
        Ok(Scanner::new(self, text).whole(Scanner::rational)?)
    }

    /// Reads a complex number, as `1.5-2i`, `3j` or `42`, to its form.
    ///
    /// It holds no special value, as [`parse_rational`](Self::parse_rational) holds none.
    pub fn parse_complex<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<ComplexForm<'t>, NumberParserError> {
        let text = text.as_ref();
        self.complex(text).map_err(|fault| fault.error(text))
    }

    pub(crate) fn complex<'t>(&self, text: &'t [u8]) -> Result<ComplexForm<'t>, Fault> {
        self.check_length(text)?;
        self.refuse_special(text)?;
        Ok(Scanner::new(self, text).whole(Scanner::complex)?)
    }

    /// Reads a hexadecimal float to its form, which a [`FloatFormat`](crate::FloatFormat) rounds.
    pub(crate) fn hex_float<'t>(&self, text: &'t [u8]) -> Result<HexFloatForm<'t>, Fault> {
        self.check_length(text)?;
        self.refuse_special(text)?;
        Ok(Scanner::new(self, text).whole(Scanner::hex_float)?)
    }

    /// Finds where the number that opens a text ends, whatever follows it.
    ///
    /// It takes the longest run of bytes that some number begins with, and gives none back: `12,`
    /// ends at 2, and `1.x` is refused at 2. A bound on digits does not end it early: where the
    /// grammar with no bound would read on, the scan is refused at the first character past the
    /// bound. A special value that the switches leave out is refused at its start. It is held to
    /// no length, builds no value, and takes time in line with the number it finds.
    ///
    /// ```
    /// use ltr8_number::NumberGrammar;
    ///
    /// let document = "[12,3]";
    /// assert_eq!(NumberGrammar::JSON.scan(&document[1..]), Ok(2));
    /// ```
    pub fn scan<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<usize, NumberParserError> {
        Scanner::new(self, text.as_ref()).end_of_number()
    }

    /// Refuses a text that is, whole, a special value that `number` would read with the switch on.
    fn refuse_special(&self, text: &[u8]) -> Result<(), NumberParserError> {
        match Scanner::new(self, text).special_whole() {
            Some(_) if self.special_values => {
                Err(NumberParserError::syntax(Reason::SpecialValue, 0))
            }
            Some(reason) => Err(NumberParserError::syntax(reason, 0)),
            None => Ok(()),
        }
    }

    pub(crate) fn check_length(&self, text: &[u8]) -> Result<(), Fault> {
        // A text that is no UTF-8 counts one code point for each maximal subpart of its ill-formed
        // octets, as ltr8-unicode-units counts, and a bound reads no more than the limit of them.
        // Both bounds are 1,024 at most, which every `usize` holds.
        if is_shorter_than_code_points_bytes(text, self.min_length as usize) {
            return Err(Fault::Length {
                constraint: Constraint::MinLength,
                bound: self.min_length,
            });
        }
        if is_longer_than_code_points_bytes(text, self.max_length as usize) {
            return Err(Fault::Length {
                constraint: Constraint::MaxLength,
                bound: self.max_length,
            });
        }
        Ok(())
    }

    /// The refusal of a text of this many code points, written, where its length is refused.
    pub(crate) const fn check_count(&self, count: u64) -> Result<(), NumberParserError> {
        let (constraint, bound) = if count < self.min_length {
            (Constraint::MinLength, self.min_length)
        } else if count > self.max_length {
            (Constraint::MaxLength, self.max_length)
        } else {
            return Ok(());
        };
        Err(NumberParserError::Length {
            constraint,
            count: Some(count),
            bound,
        })
    }
}

impl Default for NumberGrammar {
    /// [`NumberGrammar::JSON`].
    fn default() -> Self {
        Self::JSON
    }
}

/// The options of a [`NumberGrammar`]. An option set twice holds what it was last set to.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct NumberGrammarBuilder(NumberGrammar);

impl NumberGrammarBuilder {
    /// Admits a leading `+`, as in `+1`.
    pub const fn allow_plus_sign(mut self, allow: bool) -> Self {
        self.0.plus_sign = allow;
        self
    }

    /// Admits a decimal with no digit before its point, as `.5`.
    pub const fn allow_leading_point(mut self, allow: bool) -> Self {
        self.0.leading_point = allow;
        self
    }

    /// Admits a `_` between two digits, as in `1_000`.
    pub const fn allow_separators(mut self, allow: bool) -> Self {
        self.0.separators = allow;
        self
    }

    /// Admits an integer in base 16, 8 or 2, as `0xFF`, `0o17` and `0b101`.
    pub const fn allow_radix_prefixes(mut self, allow: bool) -> Self {
        self.0.radix_prefixes = allow;
        self
    }

    /// Admits `.nan`, and `.inf` and `.infinity` with a sign or none. Without it, a special value
    /// is refused [`Reason::Nan`] or [`Reason::Infinity`] at its start.
    pub const fn allow_special_values(mut self, allow: bool) -> Self {
        self.0.special_values = allow;
        self
    }

    /// Admits leading zeros, as in `042`, read in decimal: in a number, the numerator and the
    /// denominator of a rational, and each part of a complex number. A denominator stays above
    /// zero.
    pub const fn allow_leading_zeros(mut self, allow: bool) -> Self {
        self.0.leading_zeros = allow;
        self
    }

    /// Refuses an exponent of `e` or `E`, at its letter. A hexadecimal float's `p` is no such
    /// exponent.
    pub const fn refuse_exponent(mut self, refuse: bool) -> Self {
        self.0.refuse_exponent = refuse;
        self
    }

    /// Refuses more digits than this before the point of a number with no point and no exponent,
    /// and of one with either where `max_decimal_integer_digits` is not set: 1 to 1,024.
    pub const fn max_integer_digits(mut self, digits: u64) -> Self {
        self.0.max_integer_digits = Some(digits);
        self
    }

    /// Refuses more digits than this before the point of a number with a point or an exponent: 1
    /// to 1,024, and no more than `max_integer_digits`.
    pub const fn max_decimal_integer_digits(mut self, digits: u64) -> Self {
        self.0.max_decimal_integer_digits = Some(digits);
        self
    }

    /// Refuses more digits than this after the point: 1 to 1,024.
    pub const fn max_fraction_digits(mut self, digits: u64) -> Self {
        self.0.max_fraction_digits = Some(digits);
        self
    }

    /// Refuses a text shorter than this, in code points.
    pub const fn min_length(mut self, code_points: u64) -> Self {
        self.0.min_length = code_points;
        self
    }

    /// Refuses a text longer than this, in code points: 1 to 1,024, and 128 unless it is set.
    ///
    /// An [`IntegerFormat`](crate::IntegerFormat) holds the digits of its integer to it too.
    pub const fn max_length(mut self, code_points: u64) -> Self {
        self.0.max_length = code_points;
        self
    }

    /// Makes the grammar, or refuses options that admit no text or too long a one.
    pub const fn build(self) -> Result<NumberGrammar, BuildError> {
        let grammar = self.0;
        if grammar.max_length == 0 || grammar.max_length > GREATEST_MAX_LENGTH {
            return Err(BuildError("max_length is not 1 to 1024 code points"));
        }
        if grammar.min_length > grammar.max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        let bounds = [
            grammar.max_integer_digits,
            grammar.max_decimal_integer_digits,
            grammar.max_fraction_digits,
        ];
        let mut at = 0;
        while at < bounds.len() {
            if let Some(digits) = bounds[at] {
                if digits == 0 || digits > GREATEST_DIGITS {
                    return Err(BuildError("a bound on digits is not 1 to 1024"));
                }
            }
            at += 1;
        }
        if let (Some(integer), Some(decimal)) = (
            grammar.max_integer_digits,
            grammar.max_decimal_integer_digits,
        ) {
            if decimal > integer {
                return Err(BuildError(
                    "max_decimal_integer_digits is above max_integer_digits",
                ));
            }
        }
        Ok(grammar)
    }
}
