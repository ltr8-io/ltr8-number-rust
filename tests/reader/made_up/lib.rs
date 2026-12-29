//! A made-up library of no formats, for the reader's own tests: functions alone, each a question
//! of a text or of octets, as a port of a library of functions is. Its refusals are those of a
//! library of the family, and one of them counts its index in UTF-16 units. One reason's name
//! holds digits, one refusal carries a figure of the value, one function hands a value function
//! the text it read, one writes a text, and one answers a type of its own with public methods.

use std::error::Error;
use std::fmt;

/// Why a text is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// An octet that begins no sequence of UTF-8.
    /// The hub spells it `NOT_UTF8_START`, its digit run joined to the letters before it, as
    /// `ABOVE_255` is not.
    NotUtf8Start,
    /// Octets that end inside a sequence.
    Truncated,
    /// A digit, where the text is to hold none.
    Digit,
    /// A character that is no ASCII digit, where an octet's digits are.
    NotDigit,
    /// Digits of a number above 255, where an octet's are.
    Above255,
}

/// A refusal: a reason and an index, and nothing of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextError {
    /// The text is not of the form asked, at `index`: an octet's of octets, and a UTF-16 unit's
    /// of a text.
    Syntax { reason: Reason, index: usize },
    /// A digit, where the text is to hold none, at `index`, a UTF-16 unit's: `digit` is its
    /// value, from 0 to 9, a figure of the value read.
    Digit { index: usize, digit: u8 },
    /// Digits of a number above 255, at `index`: a variant of its own, whose name the hub
    /// spells `ABOVE_255`.
    Over255 { index: usize },
    /// A text longer than `bound` code points, which holds `count`: a constraint, which no case
    /// of the made-up hub states, so that a refusal of another kind is of the crate.
    Length { bound: usize, count: usize },
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextError::Syntax { reason, index } => {
                write!(f, "the text is refused for {reason:?} at {index}")
            }
            TextError::Digit { index, digit } => {
                write!(f, "the text holds the digit {digit} at {index}")
            }
            TextError::Over255 { index } => write!(f, "the number is too large at {index}"),
            TextError::Length { bound, count } => {
                write!(f, "the text holds {count} code points, more than {bound}")
            }
        }
    }
}

impl Error for TextError {}

/// How many ASCII letters a text holds.
pub fn letters(text: &str) -> u64 {
    text.bytes().filter(u8::is_ascii_alphabetic).count() as u64
}

/// Whether a text holds more than `max` ASCII letters.
pub fn letters_more_than(text: &str, max: i64) -> bool {
    i64::try_from(letters(text)).map_or(true, |n| n > max)
}

/// The text octets encode, where they are UTF-8.
pub fn utf8_text(octets: &[u8]) -> Result<&str, TextError> {
    std::str::from_utf8(octets).map_err(|e| {
        let index = e.valid_up_to();
        let reason = match e.error_len() {
            None => Reason::Truncated,
            Some(_) => Reason::NotUtf8Start,
        };
        TextError::Syntax { reason, index }
    })
}

/// The text octets encode, where they are UTF-8, and none where they are not: a quiet read.
pub fn try_utf8_text(octets: &[u8]) -> Option<&str> {
    utf8_text(octets).ok()
}

/// Whether octets are UTF-8: a check.
pub fn valid_utf8(octets: &[u8]) -> bool {
    utf8_text(octets).is_ok()
}

/// The text, where it holds no ASCII digit; or refused at the first, by its UTF-16 index.
pub fn digit_free(text: &str) -> Result<&str, TextError> {
    let mut units = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            return Err(TextError::Digit {
                index: units,
                digit: c as u8 - b'0',
            });
        }
        units += c.len_utf16();
    }
    Ok(text)
}

/// The text written to `out`, where it holds no ASCII digit; or refused as `digit_free` refuses
/// it, with nothing written.
pub fn write_digit_free(text: &str, out: &mut String) -> Result<(), TextError> {
    out.push_str(digit_free(text)?);
    Ok(())
}

/// How many ASCII letters a text holds, as `make` makes it of the text read and the count.
pub fn letters_with<R>(text: &str, make: impl FnOnce(&str, u64) -> R) -> R {
    make(text, letters(text))
}

/// An octet's value, from 0 to 255, read from its decimal digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Octet(u8);

impl Octet {
    /// The octet's value.
    pub fn value(self) -> u8 {
        self.0
    }

    /// Whether the octet is 0.
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The octet the digits give, as `octet` reads it: a read of the value type's own.
    pub fn parse(text: &str) -> Result<Octet, TextError> {
        octet(text)
    }
}

/// The octet a text's decimal digits give; refused at the first character that is no digit, or
/// at 0 where the digits give more than 255.
pub fn octet(text: &str) -> Result<Octet, TextError> {
    let mut value: u32 = 0;
    for (index, c) in text.char_indices() {
        let Some(digit) = c.to_digit(10) else {
            return Err(TextError::Syntax {
                reason: Reason::NotDigit,
                index,
            });
        };
        value = (value * 10 + digit).min(1000);
    }
    if text.is_empty() {
        return Err(TextError::Syntax {
            reason: Reason::NotDigit,
            index: 0,
        });
    }
    u8::try_from(value)
        .map(Octet)
        .map_err(|_| TextError::Over255 { index: 0 })
}

/// A reader of an octet's decimal digits, of a text or of its UTF-8: one method that takes both.
/// It is `Clone` and not `Copy`, as a format that holds a list is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OctetReader {
    /// What it holds, which no read reads.
    pub held: Vec<u8>,
}

impl OctetReader {
    /// The reader of no option: a `const`, as a format's standard is.
    pub const STANDARD: OctetReader = OctetReader { held: Vec::new() };

    /// The octet the digits give, as `octet` reads it; octets that are no UTF-8 are refused at
    /// the first octet out of place.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Octet, TextError> {
        match std::str::from_utf8(text.as_ref()) {
            Ok(text) => octet(text),
            Err(e) => Err(TextError::Syntax {
                reason: Reason::NotDigit,
                index: e.valid_up_to(),
            }),
        }
    }

    /// The name of the octet format: an accessor that answers a `&str` and reads no text.
    pub fn name(&self) -> &str {
        "octet"
    }

    /// Whether a judge of a text, given the format's name, holds it: a closure's `&str`, which is
    /// no text the function reads.
    pub fn judged(&self, judge: impl Fn(&str) -> bool) -> bool {
        judge(self.name())
    }
}
