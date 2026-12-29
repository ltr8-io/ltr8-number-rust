//! The writer of an exact decimal as plain text to a number of places.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::error::Error;
use core::fmt;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::Sign as BigSign;

use crate::error::{BuildError, NumberParserError};
use crate::format::append;
use crate::sink::Sink;

/// The most digits a writer's bound on places or on integer digits may be.
const MOST_DIGITS: u64 = 1024;

/// How a [`DecimalWriter`] rounds a value at a tie, halfway between two values of the last place
/// it keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Rounding {
    /// To the one whose last digit is even.
    #[default]
    HalfEven,
    /// To the one further from zero.
    HalfAwayFromZero,
}

/// Writes an exact decimal as plain text to a number of places, never with an exponent.
///
/// The text is an optional `-`, the integer digits with no leading zero (`0` for none), and, where
/// there is a fraction digit to write, a `.` and the fraction. A value of more places than
/// `max_fraction_digits` is rounded to it by the [`Rounding`]. Trailing zeros are dropped down to
/// `min_fraction_digits`, and zeros are added up to it, so the number is written and not its
/// scale: 150 and -2 is `1.5`. A zero, and any value that rounds to one, has no sign. The text is
/// a `number` of RFC 8259, which [`NumberGrammar::JSON`](crate::NumberGrammar::JSON) reads back
/// to the number written, once rounded.
///
/// It takes no binary float: a caller with an `f64` converts it through its shortest text first,
/// as [`DecimalFormat::read`](crate::DecimalFormat::read) of a
/// [`FloatFormat::write`](crate::FloatFormat::write).
///
/// A value of more integer digits, once rounded, than `max_integer_digits` is refused as
/// [`NumberParserError::MaxIntegerDigits`]. It is judged first from its exponent and the count of
/// its bits, before any digit is written out, and that settles it but where its integer digits are
/// within two of the bound: there its digits are written out and then judged. A text longer than
/// [`LONGEST`](Self::LONGEST) code points is refused as [`DecimalWriterError::TooLong`], before
/// any of it is built: a limit of the writer's own, and no refusal of the library's.
///
/// ```
/// use ltr8_number::{DecimalFormat, DecimalWriter, Rounding};
///
/// let writer = DecimalWriter::builder()
///     .max_fraction_digits(3)
///     .min_fraction_digits(1)
///     .rounding(Rounding::HalfEven)
///     .max_integer_digits(12)
///     .build()?;
/// let mut text = String::new();
/// writer.write(&mut text, &DecimalFormat::STANDARD.read("2.0005")?)?;
/// assert_eq!(text, "2.0");
/// text.clear();
/// writer.write(&mut text, &DecimalFormat::STANDARD.read("-0.0004")?)?;
/// assert_eq!(text, "0.0");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecimalWriter {
    max_fraction_digits: Option<u64>,
    min_fraction_digits: u64,
    rounding: Rounding,
    max_integer_digits: Option<u64>,
}

impl Default for DecimalWriter {
    /// [`DecimalWriter::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Why a [`DecimalWriter`] wrote no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecimalWriterError {
    /// The writer's options refuse the value: its integer digits are more than
    /// `max_integer_digits`.
    Refused(NumberParserError),
    /// The text would be longer than [`DecimalWriter::LONGEST`] code points. No option moves this,
    /// and it is no refusal of the library's.
    #[non_exhaustive]
    TooLong {
        /// The length of the text, in code points.
        length: u64,
    },
}

impl fmt::Display for DecimalWriterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(error) => error.fmt(f),
            Self::TooLong { length } => write!(
                f,
                "the text would be {length} code points, longer than the writer's {}",
                DecimalWriter::LONGEST
            ),
        }
    }
}

impl Error for DecimalWriterError {}

impl DecimalWriter {
    /// The longest text the writer builds, in code points: 2^29 - 24, 536,870,888. A longer text
    /// is refused as [`DecimalWriterError::TooLong`] before any of it is built. The limit is this
    /// port's own, chosen to be the figure that the hub's `docs/surface.md` gives where it gives
    /// one.
    pub const LONGEST: u64 = (1 << 29) - 24;

    /// The writer of no option: no rounding, and no places added.
    pub const STANDARD: Self = Self {
        max_fraction_digits: None,
        min_fraction_digits: 0,
        rounding: Rounding::HalfEven,
        max_integer_digits: None,
    };

    /// A builder of no option set.
    pub const fn builder() -> DecimalWriterBuilder {
        DecimalWriterBuilder(Self::STANDARD)
    }

    /// The most places written, where the writer rounds.
    pub const fn max_fraction_digits(&self) -> Option<u64> {
        self.max_fraction_digits
    }

    /// The least places written, 0 where it is not set.
    pub const fn min_fraction_digits(&self) -> u64 {
        self.min_fraction_digits
    }

    /// The rule at a tie.
    pub const fn rounding(&self) -> Rounding {
        self.rounding
    }

    /// The most integer digits of a value written, once rounded, where it is set.
    pub const fn max_integer_digits(&self) -> Option<u64> {
        self.max_integer_digits
    }

    /// Appends a decimal's text, or refuses it; the sink is then as it was.
    pub fn write<S: Sink>(
        &self,
        sink: &mut S,
        value: &BigDecimal,
    ) -> Result<(), DecimalWriterError> {
        let (unscaled, scale) = value.as_bigint_and_scale();
        let negative = unscaled.sign() == BigSign::Minus;
        let mut exponent = -i128::from(scale);
        if let Some(most) = self.max_integer_digits {
            // A value of n bits has more than (n - 1) log10 2 digits, and its integer digits
            // once rounded are as many as its digits and its exponent at least, where that is 1
            // or more: so where these are past the bound, it is refused unwritten.
            let bits = unscaled.bits();
            if bits > 0 {
                // The factor is below log10 2, 0.301029995663981..., so that `least` is never above
                // the count of digits: a factor above it refuses values whose integer digits are
                // within the bound (`an_early_refusal_refuses_no_value_within_the_bound`).
                let least = u128::from(bits - 1) * 30_102_999_566 / 100_000_000_000 + 1;
                if least as i128 + exponent > i128::from(most) {
                    return Err(DecimalWriterError::Refused(
                        NumberParserError::MaxIntegerDigits { bound: most },
                    ));
                }
            }
        }
        let written = unscaled.magnitude().to_string().into_bytes();
        let mut digits: Vec<u8> = written;
        if let Some(places) = self.max_fraction_digits {
            let places = i128::from(places);
            if exponent < -places {
                let dropped = (-exponent - places) as u128;
                digits = self.rounded(&digits, dropped);
                exponent = -places;
            }
        }
        let start = digits
            .iter()
            .position(|&digit| digit != b'0')
            .unwrap_or(digits.len());
        let digits = &digits[start..];
        let zero = digits.is_empty();
        let count = digits.len() as i128;
        // The integer digits, and the fraction: its leading zeros, and the digits after them.
        let (integer, fraction, leading) = if zero {
            (&b"0"[..], &[][..], 0)
        } else if exponent >= 0 {
            (digits, &[][..], 0)
        } else if count > -exponent {
            let point = (count + exponent) as usize;
            (&digits[..point], &digits[point..], 0)
        } else {
            (&b"0"[..], digits, (-exponent - count) as u128)
        };
        let added = if !zero && exponent > 0 {
            exponent as u128
        } else {
            0
        };
        let integer_digits = integer.len() as u128 + added;
        if let Some(most) = self.max_integer_digits {
            if !zero && integer_digits > u128::from(most) {
                return Err(DecimalWriterError::Refused(
                    NumberParserError::MaxIntegerDigits { bound: most },
                ));
            }
        }
        let end = fraction
            .iter()
            .rposition(|&digit| digit != b'0')
            .map_or(0, |last| last + 1);
        let fraction = &fraction[..end];
        let written = if fraction.is_empty() {
            0
        } else {
            leading + fraction.len() as u128
        };
        let places = written.max(u128::from(self.min_fraction_digits));
        let length = u128::from(negative && !zero)
            + integer_digits
            + if places > 0 { 1 + places } else { 0 };
        if length > u128::from(Self::LONGEST) {
            return Err(DecimalWriterError::TooLong {
                length: u64::try_from(length).unwrap_or(u64::MAX),
            });
        }
        let mut text = String::with_capacity(length as usize);
        if negative && !zero {
            text.push('-');
        }
        push(&mut text, integer);
        zeros(&mut text, added);
        if places > 0 {
            text.push('.');
            if !fraction.is_empty() {
                zeros(&mut text, leading);
                push(&mut text, fraction);
            }
            zeros(&mut text, places - written);
        }
        append(sink, &text);
        Ok(())
    }

    /// The digits kept of these, with this many of the last dropped and the rest rounded.
    fn rounded(&self, digits: &[u8], dropped: u128) -> Vec<u8> {
        let count = digits.len() as u128;
        if dropped > count {
            // Every digit is more than one place below the last kept: less than half of it.
            return Vec::new();
        }
        let split = (count - dropped) as usize;
        let mut kept = digits[..split].to_vec();
        let first = digits[split];
        let rest = digits[split + 1..].iter().any(|&digit| digit != b'0');
        let up = first > b'5'
            || first == b'5'
                && (rest
                    || match self.rounding {
                        Rounding::HalfAwayFromZero => true,
                        Rounding::HalfEven => {
                            kept.last().is_some_and(|&last| (last - b'0') % 2 == 1)
                        }
                    });
        if up {
            let mut at = kept.len();
            loop {
                if at == 0 {
                    kept.insert(0, b'1');
                    break;
                }
                at -= 1;
                if kept[at] == b'9' {
                    kept[at] = b'0';
                } else {
                    kept[at] += 1;
                    break;
                }
            }
        }
        kept
    }
}

fn push(text: &mut String, digits: &[u8]) {
    text.extend(digits.iter().map(|&digit| char::from(digit)));
}

fn zeros(text: &mut String, count: u128) {
    for _ in 0..count {
        text.push('0');
    }
}

/// The options of a [`DecimalWriter`]. An option set twice holds what it was last set to.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct DecimalWriterBuilder(DecimalWriter);

impl DecimalWriterBuilder {
    /// Rounds a value to at most this many places, 0 to 1,024.
    pub const fn max_fraction_digits(mut self, places: u64) -> Self {
        self.0.max_fraction_digits = Some(places);
        self
    }

    /// Writes at least this many places, with zeros: 0 to `max_fraction_digits`, or to 1,024
    /// where that is not set.
    pub const fn min_fraction_digits(mut self, places: u64) -> Self {
        self.0.min_fraction_digits = places;
        self
    }

    /// The rule at a tie: [`Rounding::HalfEven`] unless it is set.
    pub const fn rounding(mut self, rounding: Rounding) -> Self {
        self.0.rounding = rounding;
        self
    }

    /// Refuses a value of more integer digits than this, once rounded: 1 to 1,024.
    pub const fn max_integer_digits(mut self, digits: u64) -> Self {
        self.0.max_integer_digits = Some(digits);
        self
    }

    /// Makes the writer, or refuses a figure outside its range.
    pub const fn build(self) -> Result<DecimalWriter, BuildError> {
        let writer = self.0;
        let most = match writer.max_fraction_digits {
            Some(places) if places > MOST_DIGITS => {
                return Err(BuildError("max_fraction_digits is not 0 to 1024"));
            }
            Some(places) => places,
            None => MOST_DIGITS,
        };
        if writer.min_fraction_digits > most {
            return Err(BuildError(
                "min_fraction_digits is above max_fraction_digits, or above 1024",
            ));
        }
        if let Some(digits) = writer.max_integer_digits {
            if digits == 0 || digits > MOST_DIGITS {
                return Err(BuildError("max_integer_digits is not 1 to 1024"));
            }
        }
        Ok(writer)
    }
}
