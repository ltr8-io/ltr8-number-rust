use core::str;

use crate::error::{NumberParserError, Reason};
use crate::forms::{
    BasedIntegerForm, ComplexForm, Decimal, FloatForm, HexFloatForm, IntegerForm, MaxLength,
    NumberForm, RationalForm, Sign, SpecialValue, SpecialValueForm,
};
use crate::grammar::NumberGrammar;

/// The form stops before it is complete, at the place the scanner has reached.
pub(crate) struct Incomplete;

type Scanned<T> = Result<T, Incomplete>;

/// Reads a form from the start of a text, a method for each rule of the hub's ABNF.
///
/// Each rule takes a byte only where some text of the form has it there. So wherever a rule stops,
/// what it has taken is the longest prefix that some text of the form begins with, which is where a
/// refusal's index is.
pub(crate) struct Scanner<'g, 't> {
    grammar: &'g NumberGrammar,
    text: &'t [u8],
    at: usize,
}

impl<'g, 't> Scanner<'g, 't> {
    pub(crate) fn new(grammar: &'g NumberGrammar, text: &'t [u8]) -> Self {
        Self {
            grammar,
            text,
            at: 0,
        }
    }

    /// Reads the whole text by a rule.
    pub(crate) fn whole<F>(
        mut self,
        rule: impl FnOnce(&mut Self) -> Scanned<F>,
    ) -> Result<F, NumberParserError> {
        match rule(&mut self) {
            Ok(form) if self.at == self.text.len() => Ok(form),
            _ => Err(self.refusal()),
        }
    }

    pub(crate) fn end_of_number(mut self) -> Result<usize, NumberParserError> {
        match self.number() {
            Ok(_) => Ok(self.at),
            Err(Incomplete) => Err(self.refusal()),
        }
    }

    fn refusal(&self) -> NumberParserError {
        let reason = if self.at == self.text.len() {
            Reason::End
        } else {
            Reason::Character
        };
        NumberParserError::syntax(reason, self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    /// Takes the next byte where it is one of these.
    fn take(&mut self, bytes: &[u8]) -> Option<u8> {
        let byte = self.peek().filter(|byte| bytes.contains(byte))?;
        self.at += 1;
        Some(byte)
    }

    fn literal(&mut self, bytes: &[u8]) -> Scanned<()> {
        for &byte in bytes {
            self.take(&[byte]).ok_or(Incomplete)?;
        }
        Ok(())
    }

    fn since(&self, start: usize) -> &'t str {
        str::from_utf8(&self.text[start..self.at]).expect("every byte a rule takes is ASCII")
    }

    fn sign(&mut self, bytes: &[u8]) -> Option<Sign> {
        self.take(bytes).map(|byte| match byte {
            b'-' => Sign::Minus,
            _ => Sign::Plus,
        })
    }

    fn lead(&mut self) -> Option<Sign> {
        self.sign(if self.grammar.plus_sign { b"-+" } else { b"-" })
    }

    fn digits(&mut self, radix: u32) -> Scanned<&'t str> {
        let start = self.at;
        loop {
            match self.peek() {
                Some(byte) if char::from(byte).is_digit(radix) => self.at += 1,
                _ => return Err(Incomplete),
            }
            while self
                .peek()
                .is_some_and(|byte| char::from(byte).is_digit(radix))
            {
                self.at += 1;
            }
            if !self.grammar.separators || self.take(b"_").is_none() {
                return Ok(self.since(start));
            }
        }
    }

    fn natural(&mut self) -> Scanned<&'t str> {
        let start = self.at;
        match self.take(b"0") {
            Some(_) => Ok(self.since(start)),
            None => self.digits(10),
        }
    }

    fn fraction(&mut self) -> Scanned<Option<&'t str>> {
        match self.take(b".") {
            Some(_) => self.digits(10).map(Some),
            None => Ok(None),
        }
    }

    fn exponent(&mut self) -> Scanned<Option<(Option<Sign>, &'t str)>> {
        match self.take(b"eE") {
            Some(_) => Ok(Some((self.sign(b"-+"), self.digits(10)?))),
            None => Ok(None),
        }
    }

    /// A `natural`, a `decimal`, or what is left of a decimal whose point opens it.
    fn decimal(&mut self) -> Scanned<Decimal<'t>> {
        let integer = match self.peek() {
            Some(b'.') if self.grammar.leading_point => None,
            _ => Some(self.natural()?),
        };
        Ok(Decimal {
            integer,
            fraction: self.fraction()?,
            exponent: self.exponent()?,
        })
    }

    pub(crate) fn number(&mut self) -> Scanned<NumberForm<'t>> {
        let sign = self.lead();
        let next = self.text.get(self.at + 1).copied();
        match (self.peek(), next) {
            (Some(b'0'), Some(b'x')) if self.grammar.radix_prefixes => self.based(sign, 16),
            (Some(b'0'), Some(b'o')) if self.grammar.radix_prefixes => self.based(sign, 8),
            (Some(b'0'), Some(b'b')) if self.grammar.radix_prefixes => self.based(sign, 2),
            (Some(b'.'), next) if self.grammar.special_values => match next {
                Some(byte) if self.grammar.leading_point && byte.is_ascii_digit() => {
                    self.plain(sign)
                }
                _ => self.special(sign),
            },
            _ => self.plain(sign),
        }
    }

    fn plain(&mut self, sign: Option<Sign>) -> Scanned<NumberForm<'t>> {
        Ok(match self.decimal()? {
            Decimal {
                integer: Some(digits),
                fraction: None,
                exponent: None,
            } => NumberForm::Integer(IntegerForm { sign, digits }),
            decimal => NumberForm::Float(FloatForm {
                sign,
                decimal,
                // A grammar's is 1,024 at most.
                max_length: MaxLength(self.grammar.max_length as u16),
            }),
        })
    }

    fn based(&mut self, sign: Option<Sign>, radix: u32) -> Scanned<NumberForm<'t>> {
        self.at += 2;
        let digits = self.digits(radix)?;
        Ok(NumberForm::BasedInteger(BasedIntegerForm {
            sign,
            radix,
            digits,
        }))
    }

    fn special(&mut self, sign: Option<Sign>) -> Scanned<NumberForm<'t>> {
        self.literal(b".")?;
        let value = if sign.is_none() && self.peek() == Some(b'n') {
            self.literal(b"nan")?;
            SpecialValue::Nan
        } else {
            self.literal(b"inf")?;
            if self.peek() == Some(b'i') {
                self.literal(b"inity")?;
            }
            SpecialValue::Infinity
        };
        Ok(NumberForm::SpecialValue(SpecialValueForm { sign, value }))
    }

    pub(crate) fn rational(&mut self) -> Scanned<RationalForm<'t>> {
        let sign = self.lead();
        let numerator = self.natural()?;
        self.literal(b"/")?;
        if self.peek() == Some(b'0') {
            return Err(Incomplete);
        }
        Ok(RationalForm {
            sign,
            numerator,
            denominator: self.digits(10)?,
        })
    }

    pub(crate) fn complex(&mut self) -> Scanned<ComplexForm<'t>> {
        let sign = self.lead();
        let first = self.magnitude()?;
        let form = match self.sign(b"-+") {
            Some(imaginary_sign) => ComplexForm {
                real: Some((sign, first)),
                imaginary_sign: Some(imaginary_sign),
                imaginary: self.magnitude()?,
            },
            None => ComplexForm {
                real: None,
                imaginary_sign: sign,
                imaginary: first,
            },
        };
        self.take(b"ij").ok_or(Incomplete)?;
        Ok(form)
    }

    fn magnitude(&mut self) -> Scanned<&'t str> {
        let start = self.at;
        self.decimal()?;
        Ok(self.since(start))
    }

    pub(crate) fn hex_float(&mut self) -> Scanned<HexFloatForm<'t>> {
        let sign = self.lead();
        self.literal(b"0x")?;
        let integer = match self.peek() {
            Some(b'.') => "",
            _ => self.digits(16)?,
        };
        let fraction = match self.take(b".") {
            Some(_) => self.digits(16)?,
            None => "",
        };
        self.take(b"pP").ok_or(Incomplete)?;
        Ok(HexFloatForm {
            sign,
            integer,
            fraction,
            exponent: (self.sign(b"-+"), self.digits(10)?),
        })
    }
}
