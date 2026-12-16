use ltr8_unicode_units::{is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes};

use crate::error::{BuildError, Constraint, NumberParserError};
use crate::forms::{ComplexForm, HexFloatForm, NumberForm, RationalForm};
use crate::scanner::Scanner;

const DEFAULT_MAX_LENGTH: usize = 128;
const GREATEST_MAX_LENGTH: usize = 1024;

/// Which texts are numbers, and how long one may be.
///
/// Every switch is off until it is set, and each only adds texts. A text longer than `max_length`,
/// 128 code points unless it is set and 1,024 at most, is refused before any of it is read, as is
/// one shorter than `min_length`. [`scan`](Self::scan) alone is held to neither.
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
    pub(crate) min_length: usize,
    pub(crate) max_length: usize,
}

impl NumberGrammar {
    /// The `number` of RFC 8259, JSON's, of at most 128 code points: every switch off.
    pub const JSON: Self = Self {
        plus_sign: false,
        leading_point: false,
        separators: false,
        radix_prefixes: false,
        special_values: false,
        min_length: 0,
        max_length: DEFAULT_MAX_LENGTH,
    };

    /// A builder with every switch off and the default lengths.
    pub const fn builder() -> NumberGrammarBuilder {
        NumberGrammarBuilder(Self::JSON)
    }

    /// Reads a number to its form.
    pub fn parse<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<NumberForm<'t>, NumberParserError> {
        self.parse_bytes(text.as_ref())
    }

    pub(crate) fn parse_bytes<'t>(
        &self,
        text: &'t [u8],
    ) -> Result<NumberForm<'t>, NumberParserError> {
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::number)
    }

    /// Reads a rational, as `3/4`, to its form.
    pub fn parse_rational<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<RationalForm<'t>, NumberParserError> {
        let text = text.as_ref();
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::rational)
    }

    /// Reads a complex number, as `1.5-2i` or `3j`, to its form.
    pub fn parse_complex<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<ComplexForm<'t>, NumberParserError> {
        let text = text.as_ref();
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::complex)
    }

    /// Reads a hexadecimal float to its form, which a [`NumberParser`](crate::NumberParser) rounds.
    pub(crate) fn parse_hex_float<'t>(
        &self,
        text: &'t [u8],
    ) -> Result<HexFloatForm<'t>, NumberParserError> {
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::hex_float)
    }

    /// Finds where the number that opens a text ends, whatever follows it.
    ///
    /// It takes the longest run of bytes that some number begins with, and gives none back: `12,`
    /// ends at 2, and `1.x` is refused at 2. It is held to no length, builds no value, and takes
    /// time in line with the number it finds.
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

    fn check_length(&self, text: &[u8]) -> Result<(), NumberParserError> {
        // A text that is no UTF-8 counts one code point for each maximal subpart of its ill-formed
        // octets, as ltr8-unicode-units counts, and a bound reads no more than the limit of them.
        if is_shorter_than_code_points_bytes(text, self.min_length) {
            return Err(NumberParserError::length(
                Constraint::MinLength,
                self.min_length,
                false,
            ));
        }
        if is_longer_than_code_points_bytes(text, self.max_length) {
            return Err(NumberParserError::length(
                Constraint::MaxLength,
                self.max_length,
                false,
            ));
        }
        Ok(())
    }
}

impl Default for NumberGrammar {
    /// [`NumberGrammar::JSON`].
    fn default() -> Self {
        Self::JSON
    }
}

/// The options of a [`NumberGrammar`].
#[derive(Debug, Clone)]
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

    /// Admits `.nan`, and `.inf` and `.infinity` with a sign or none.
    pub const fn allow_special_values(mut self, allow: bool) -> Self {
        self.0.special_values = allow;
        self
    }

    /// Refuses a text shorter than this, in code points.
    pub const fn min_length(mut self, code_points: usize) -> Self {
        self.0.min_length = code_points;
        self
    }

    /// Refuses a text longer than this, in code points: 1 to 1,024, and 128 unless it is set.
    ///
    /// A [`NumberParser`](crate::NumberParser) holds the digits of a `BigInt` to it too.
    pub const fn max_length(mut self, code_points: usize) -> Self {
        self.0.max_length = code_points;
        self
    }

    /// Makes the grammar, or refuses lengths that admit no text or too long a one.
    pub const fn build(self) -> Result<NumberGrammar, BuildError> {
        if self.0.max_length == 0 || self.0.max_length > GREATEST_MAX_LENGTH {
            return Err(BuildError("max_length is not 1 to 1024 code points"));
        }
        if self.0.min_length > self.0.max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        Ok(self.0)
    }
}
