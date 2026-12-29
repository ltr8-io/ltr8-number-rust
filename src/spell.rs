//! The texts that the formats write, spelled on the stack: counted first, and written out only
//! where the count is within a length that a grammar admits, 1,024 code points at most.

use core::fmt::{self, Write};
use core::str;

use bigdecimal::num_bigint::BigUint;

use crate::error::{Constraint, NumberParserError};
use crate::grammar::NumberGrammar;

/// The most bytes of a text spelled out: a grammar's `max_length` is 1,024 at most, and every
/// byte written is ASCII.
pub(crate) const MOST: usize = 1024;

/// The most bits of a magnitude whose digits are found on the stack: 54 words of 64 bits, of at
/// most 1,041 digits. A magnitude of more has more digits than any text a grammar admits.
const MOST_BITS: u64 = 54 * 64;

/// Where a speller puts its text: a count, or a text on the stack.
pub(crate) trait Out {
    fn bytes(&mut self, bytes: &[u8]);

    fn byte(&mut self, byte: u8) {
        self.bytes(&[byte]);
    }

    /// This many zeros, which may be more than any text holds where they are counted.
    fn zeros(&mut self, count: u64);
}

/// The code points of a text, every one of which is ASCII.
#[derive(Default)]
pub(crate) struct Count(pub(crate) u64);

impl Out for Count {
    fn bytes(&mut self, bytes: &[u8]) {
        self.0 = self.0.saturating_add(bytes.len() as u64);
    }

    fn zeros(&mut self, count: u64) {
        self.0 = self.0.saturating_add(count);
    }
}

/// A text of at most [`MOST`] bytes, on the stack.
pub(crate) struct Text {
    bytes: [u8; MOST],
    length: usize,
}

impl Text {
    pub(crate) const fn new() -> Self {
        Self {
            bytes: [0; MOST],
            length: 0,
        }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub(crate) fn as_str(&self) -> &str {
        str::from_utf8(self.as_bytes()).expect("a text spelled is ASCII")
    }
}

impl Out for Text {
    fn bytes(&mut self, bytes: &[u8]) {
        // A caller spells a text here only where its count is within the room.
        let end = self.length + bytes.len();
        self.bytes[self.length..end].copy_from_slice(bytes);
        self.length = end;
    }

    fn zeros(&mut self, count: u64) {
        for _ in 0..count {
            self.byte(b'0');
        }
    }
}

/// The decimal digits of a magnitude, found on the stack.
pub(crate) struct Digits {
    bytes: [u8; 1100],
    start: usize,
}

impl Digits {
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.bytes[self.start..]
    }

    /// The digits with their trailing zeros dropped, and the count dropped.
    pub(crate) fn trimmed(&self) -> (&[u8], usize) {
        let bytes = self.as_bytes();
        let end = bytes
            .iter()
            .rposition(|&digit| digit != b'0')
            .map_or(1, |last| last + 1);
        (&bytes[..end], bytes.len() - end)
    }

    pub(crate) fn of_u64(value: u64) -> Self {
        Self::of_u128(value.into())
    }

    pub(crate) fn of_u128(mut value: u128) -> Self {
        let mut digits = Self {
            bytes: [0; 1100],
            start: 1100,
        };
        loop {
            digits.start -= 1;
            digits.bytes[digits.start] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                return digits;
            }
        }
    }

    /// The digits of a magnitude, or `None` where it is of more bits than the stack holds, and so
    /// has more digits than any text that a grammar admits.
    pub(crate) fn of(magnitude: &BigUint) -> Option<Self> {
        if magnitude.bits() > MOST_BITS {
            return None;
        }
        let mut words = [0u64; 54];
        let mut count = 0;
        for word in magnitude.iter_u64_digits() {
            words[count] = word;
            count += 1;
        }
        let mut digits = Self {
            bytes: [0; 1100],
            start: 1100,
        };
        const CHUNK: u128 = 10_000_000_000_000_000_000;
        while count > 0 {
            let mut rest: u128 = 0;
            for word in words[..count].iter_mut().rev() {
                let value = (rest << 64) | u128::from(*word);
                *word = (value / CHUNK) as u64;
                rest = value % CHUNK;
            }
            while count > 0 && words[count - 1] == 0 {
                count -= 1;
            }
            let mut place = 0;
            while place < 19 && (count > 0 || rest > 0) {
                digits.start -= 1;
                digits.bytes[digits.start] = b'0' + (rest % 10) as u8;
                rest /= 10;
                place += 1;
            }
        }
        if digits.start == 1100 {
            digits.start -= 1;
            digits.bytes[digits.start] = b'0';
        }
        Some(digits)
    }
}

/// An integer: `-` before a negative one, and its digits.
pub(crate) fn integer(out: &mut (impl Out + ?Sized), negative: bool, digits: &[u8]) {
    if negative {
        out.byte(b'-');
    }
    out.bytes(digits);
}

/// The fewest digits that read back to a float of its width, and the power n such that the value
/// is 0.d1...dk times 10^n.
pub(crate) struct Shortest {
    bytes: [u8; 40],
    length: usize,
    pub(crate) power: i64,
}

impl Shortest {
    pub(crate) fn digits(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    /// Of a finite value, its fewest digits that read back to it at its width: of several as
    /// few, the nearest its exact value, and of two as near, the even one. `{:e}` writes the
    /// fewest and the nearest, as `d.ddde-7`, and a zero as `0e0`; where it writes the odd of two
    /// as near, the even one is taken in its place.
    pub(crate) fn of<F: Binary>(value: F) -> Self {
        struct Buffer([u8; 64], usize);
        impl Write for Buffer {
            fn write_str(&mut self, text: &str) -> fmt::Result {
                let end = self.1 + text.len();
                self.0
                    .get_mut(self.1..end)
                    .ok_or(fmt::Error)?
                    .copy_from_slice(text.as_bytes());
                self.1 = end;
                Ok(())
            }
        }
        let mut buffer = Buffer([0; 64], 0);
        write!(buffer, "{value:e}").expect("a float's text is short");
        let text = &buffer.0[..buffer.1];
        let mut shortest = Self {
            bytes: [0; 40],
            length: 0,
            power: 0,
        };
        let mut at = usize::from(text.first() == Some(&b'-'));
        while let Some(&byte) = text.get(at) {
            at += 1;
            match byte {
                b'0'..=b'9' => {
                    shortest.bytes[shortest.length] = byte;
                    shortest.length += 1;
                }
                b'e' => break,
                _ => {}
            }
        }
        let exponent = str::from_utf8(&text[at..])
            .ok()
            .and_then(|exponent| exponent.parse::<i64>().ok())
            .unwrap_or(0);
        shortest.power = exponent + 1;
        shortest.even(value);
        shortest
    }

    /// Takes the even of two candidates as near the value: where the digits are odd, the value
    /// lies exactly halfway between them and a neighbour one unit of their last place away, and
    /// that neighbour reads back to the value.
    fn even<F: Binary>(&mut self, value: F) {
        // At most 17 digits, of a u64.
        let digits = self
            .digits()
            .iter()
            .fold(0u64, |sum, &digit| sum * 10 + u64::from(digit - b'0'));
        if digits % 2 == 0 {
            return;
        }
        let unit = self.power - self.length as i64;
        let (significand, power) = value.parts();
        for neighbour in [digits - 1, digits + 1] {
            let halfway = 2 * u128::from(digits.min(neighbour)) + 1;
            if neighbour == 0 || !is_half(significand, power, halfway, unit) {
                continue;
            }
            let mut text = Buffer::new();
            let written = Digits::of_u64(neighbour);
            let (spelled, from) = written.trimmed();
            text.push(spelled);
            text.push(b"e");
            let unit_of = unit + from as i64;
            if unit_of < 0 {
                text.push(b"-");
            }
            text.push(Digits::of_u64(unit_of.unsigned_abs()).as_bytes());
            let back = str::from_utf8(text.as_bytes())
                .ok()
                .and_then(|text| text.parse::<F>().ok());
            if back == Some(value.magnitude()) {
                self.length = spelled.len();
                self.bytes[..self.length].copy_from_slice(spelled);
                self.power = unit_of + self.length as i64;
            }
            return;
        }
    }
}

/// Whether significand x 2^power is exactly odd x 10^unit / 2, judged in integers: the odd parts
/// and the powers of two of each side agree.
fn is_half(significand: u64, power: i32, odd: u128, unit: i64) -> bool {
    if significand == 0 {
        return false;
    }
    let twos = significand.trailing_zeros();
    let odd_part = u128::from(significand >> twos);
    // significand x 2^power x 2 against odd x 5^unit x 2^unit.
    let left = i64::from(power) + 1 + i64::from(twos);
    let Some(fives) = u32::try_from(unit.unsigned_abs())
        .ok()
        .and_then(|count| 5u128.checked_pow(count))
    else {
        return false;
    };
    if unit >= 0 {
        left == unit && odd.checked_mul(fives) == Some(odd_part)
    } else {
        left == unit && odd_part.checked_mul(fives) == Some(odd)
    }
}

/// A short text on the stack.
struct Buffer {
    bytes: [u8; 48],
    length: usize,
}

impl Buffer {
    const fn new() -> Self {
        Self {
            bytes: [0; 48],
            length: 0,
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        self.bytes[self.length..self.length + bytes.len()].copy_from_slice(bytes);
        self.length += bytes.len();
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// A float of a width: its text, its read, and its exact value.
pub(crate) trait Binary: fmt::LowerExp + Copy + PartialEq + str::FromStr {
    /// The magnitude as a significand and a power of two, of a finite value.
    fn parts(self) -> (u64, i32);

    /// The value with no sign.
    fn magnitude(self) -> Self;
}

impl Binary for f64 {
    fn parts(self) -> (u64, i32) {
        let bits = self.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i32;
        let fraction = bits & ((1 << 52) - 1);
        if exponent == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1 << 52), exponent - 1075)
        }
    }

    fn magnitude(self) -> Self {
        Self::from_bits(self.to_bits() & !(1 << 63))
    }
}

impl Binary for f32 {
    fn parts(self) -> (u64, i32) {
        let bits = self.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32;
        let fraction = u64::from(bits & ((1 << 23) - 1));
        if exponent == 0 {
            (fraction, -149)
        } else {
            (fraction | (1 << 23), exponent - 150)
        }
    }

    fn magnitude(self) -> Self {
        Self::from_bits(self.to_bits() & !(1 << 31))
    }
}

/// A float in ECMAScript's layout, or in the plain layout at every power where `plain`.
pub(crate) fn float(out: &mut (impl Out + ?Sized), negative: bool, value: &Shortest, plain: bool) {
    if negative {
        out.byte(b'-');
    }
    let digits = value.digits();
    let k = digits.len() as i64;
    let n = value.power;
    if plain || (-6 < n && n <= 21) {
        if n >= k {
            out.bytes(digits);
            out.zeros((n - k) as u64);
        } else if n > 0 {
            out.bytes(&digits[..n as usize]);
            out.byte(b'.');
            out.bytes(&digits[n as usize..]);
        } else {
            out.bytes(b"0.");
            out.zeros(n.unsigned_abs());
            out.bytes(digits);
        }
        return;
    }
    out.byte(digits[0]);
    if k > 1 {
        out.byte(b'.');
        out.bytes(&digits[1..]);
    }
    out.byte(b'e');
    out.byte(if n - 1 < 0 { b'-' } else { b'+' });
    out.bytes(Digits::of_u64((n - 1).unsigned_abs()).as_bytes());
}

/// A decimal in the General Decimal Arithmetic's scientific string, with a lowercase `e` and a
/// sign on its exponent, or in the plain layout at every exponent where `plain`. The digits are
/// of the unscaled value, and a zero is its one digit.
pub(crate) fn decimal(
    out: &mut (impl Out + ?Sized),
    negative: bool,
    digits: &[u8],
    exponent: i128,
    plain: bool,
) {
    if negative {
        out.byte(b'-');
    }
    let count = digits.len() as i128;
    let adjusted = exponent + count - 1;
    if plain || (exponent <= 0 && adjusted >= -6) {
        if exponent >= 0 {
            // A zero's exponent is 0 here: a format writes none of a zero above it.
            out.bytes(digits);
            out.zeros(exponent as u64);
        } else if count > -exponent {
            let point = (count + exponent) as usize;
            out.bytes(&digits[..point]);
            out.byte(b'.');
            out.bytes(&digits[point..]);
        } else {
            out.bytes(b"0.");
            out.zeros((-exponent - count) as u64);
            out.bytes(digits);
        }
        return;
    }
    out.byte(digits[0]);
    if count > 1 {
        out.byte(b'.');
        out.bytes(&digits[1..]);
    }
    out.byte(b'e');
    out.byte(if adjusted < 0 { b'-' } else { b'+' });
    out.bytes(Digits::of_u128(adjusted.unsigned_abs()).as_bytes());
}

/// Spells a text, counted first and written out where its count is within the grammar's lengths.
pub(crate) fn spelled(
    grammar: &NumberGrammar,
    spell: impl Fn(&mut dyn Out),
) -> Result<Text, NumberParserError> {
    let mut count = Count::default();
    spell(&mut count);
    grammar.check_count(count.0)?;
    let mut text = Text::new();
    spell(&mut text);
    Ok(text)
}

/// The refusal of a text too long to spell on the stack, which no grammar admits.
pub(crate) fn too_long(grammar: &NumberGrammar, spell: impl Fn(&mut dyn Out)) -> NumberParserError {
    let mut count = Count::default();
    spell(&mut count);
    match grammar.check_count(count.0) {
        Err(error) => error,
        Ok(()) => NumberParserError::Length {
            constraint: Constraint::MaxLength,
            count: Some(count.0),
            bound: grammar.max_length(),
        },
    }
}
