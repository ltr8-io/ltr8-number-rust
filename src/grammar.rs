use crate::error::{BuildError, Constraint, Limit, NumberError};
use crate::forms::{ComplexForm, NumberForm, RationalForm};
use crate::scanner::Scanner;

const DEFAULT_MAX_LENGTH: usize = 128;
const GREATEST_MAX_LENGTH: usize = 1024;

/// Which texts are numbers, and how long one may be.
///
/// Every switch is off until it is set, and each only adds texts. A text longer than `max_length`,
/// 128 UTF-8 bytes unless it is set and 1,024 at most, is refused before any of it is read, as is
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
    /// The `number` of RFC 8259, JSON's, of at most 128 bytes: every switch off.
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
    ) -> Result<NumberForm<'t>, NumberError> {
        self.parse_bytes(text.as_ref())
    }

    pub(crate) fn parse_bytes<'t>(&self, text: &'t [u8]) -> Result<NumberForm<'t>, NumberError> {
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::number)
    }

    /// Reads a rational, as `3/4`, to its form.
    pub fn parse_rational<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<RationalForm<'t>, NumberError> {
        let text = text.as_ref();
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::rational)
    }

    /// Reads a complex number, as `1.5-2i` or `3j`, to its form.
    pub fn parse_complex<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<ComplexForm<'t>, NumberError> {
        let text = text.as_ref();
        self.check_length(text)?;
        Scanner::new(self, text).whole(Scanner::complex)
    }

    /// Reads a hexadecimal float, as `0x1.8p3`, to the nearest `f64`.
    ///
    /// It is rounded once, ties to even. A value too large is an infinity and one too small is a
    /// zero, each with the sign written.
    pub fn parse_hex_float<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<f64, NumberError> {
        let text = text.as_ref();
        self.check_length(text)?;
        Ok(Scanner::new(self, text).whole(Scanner::hex_float)?.to_f64())
    }

    /// Reads a number or a hexadecimal float to the nearest `f32`.
    ///
    /// It is rounded once, from the exact value, where a read to an `f64` and then to an `f32`
    /// rounds twice. A value too large is an infinity and one too small is a zero.
    pub fn parse_binary32<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<f32, NumberError> {
        let text = text.as_ref();
        self.check_length(text)?;
        let number = match Scanner::new(self, text).whole(Scanner::number) {
            Ok(form) => return Ok(form.to_f32(text)),
            Err(refusal) => refusal,
        };
        match Scanner::new(self, text).whole(Scanner::hex_float) {
            Ok(form) => Ok(form.to_f32()),
            Err(hex) => Err(later(number, hex)),
        }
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
    pub fn scan<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<usize, NumberError> {
        Scanner::new(self, text.as_ref()).end_of_number()
    }

    fn check_length(&self, text: &[u8]) -> Result<(), NumberError> {
        if text.len() < self.min_length {
            let limit = Limit::Bytes(self.min_length);
            return Err(NumberError::length(Constraint::MinLength, limit));
        }
        if text.len() > self.max_length {
            let limit = Limit::Bytes(self.max_length);
            return Err(NumberError::length(Constraint::MaxLength, limit));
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

/// The refusal of a text that two forms refuse: the one that read the further.
fn later(a: NumberError, b: NumberError) -> NumberError {
    match (&a, &b) {
        (NumberError::Syntax { index: i, .. }, NumberError::Syntax { index: j, .. }) if j > i => b,
        _ => a,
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

    /// Refuses a text shorter than this, in UTF-8 bytes.
    pub const fn min_length(mut self, bytes: usize) -> Self {
        self.0.min_length = bytes;
        self
    }

    /// Refuses a text longer than this, in UTF-8 bytes: 1 to 1,024, and 128 unless it is set.
    ///
    /// A [`NumberParser`](crate::NumberParser) holds the digits of a `BigInt` to it too.
    pub const fn max_length(mut self, bytes: usize) -> Self {
        self.0.max_length = bytes;
        self
    }

    /// Makes the grammar, or refuses lengths that admit no text or too long a one.
    pub const fn build(self) -> Result<NumberGrammar, BuildError> {
        if self.0.max_length == 0 || self.0.max_length > GREATEST_MAX_LENGTH {
            return Err(BuildError("max_length is not 1 to 1024 UTF-8 bytes"));
        }
        if self.0.min_length > self.0.max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        Ok(self.0)
    }
}
