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
    /// Whether the rule is to read the whole text, and not a number that opens it.
    whole: bool,
    /// A refusal for what a part of the text is, which no index of the rule gives.
    refused: Option<(Reason, usize)>,
}

impl<'g, 't> Scanner<'g, 't> {
    pub(crate) fn new(grammar: &'g NumberGrammar, text: &'t [u8]) -> Self {
        Self {
            grammar,
            text,
            at: 0,
            whole: true,
            refused: None,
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
        self.whole = false;
        match self.number() {
            Ok(_) => Ok(self.at),
            Err(Incomplete) => Err(self.refusal()),
        }
    }

    fn refusal(&self) -> NumberParserError {
        if let Some((reason, index)) = self.refused {
            return NumberParserError::syntax(reason, index);
        }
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
        if self.grammar.leading_zeros {
            return self.digits(10);
        }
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
        if self.grammar.refuse_exponent {
            return Ok(None);
        }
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
        let start = self.at;
        let sign = self.lead();
        if !self.grammar.special_values && self.peek() == Some(b'.') {
            if let Some(reason) = self.left_out(sign) {
                self.refused = Some((reason, start));
                return Err(Incomplete);
            }
        }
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

    /// The reason a special value is refused for where the switch leaves it out: where, with the
    /// switch on, a special value stands here, whole where the rule reads the whole text.
    fn left_out(&self, sign: Option<Sign>) -> Option<Reason> {
        let mut probe = Scanner {
            grammar: self.grammar,
            text: self.text,
            at: self.at,
            whole: self.whole,
            refused: None,
        };
        let Ok(NumberForm::SpecialValue(form)) = probe.special(sign) else {
            return None;
        };
        if self.whole && probe.at != self.text.len() {
            return None;
        }
        Some(match form.value {
            SpecialValue::Nan => Reason::Nan,
            SpecialValue::Infinity => Reason::Infinity,
        })
    }

    /// The reason a text that is, whole, a special value with the switch on, is refused for by a
    /// rule that holds none: `NAN` or `INFINITY`, and the caller says `SPECIAL_VALUE` where the
    /// switch is on.
    pub(crate) fn special_whole(mut self) -> Option<Reason> {
        let sign = self.lead();
        if self.peek() != Some(b'.') {
            return None;
        }
        self.left_out(sign)
    }

    fn plain(&mut self, sign: Option<Sign>) -> Scanned<NumberForm<'t>> {
        Ok(match self.bounded_decimal()? {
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

    /// A `decimal` or a `natural` of `number`, held to the bounds on digits.
    ///
    /// A bound stops a run where the grammar with no bound would read on, a digit or a separator
    /// after the last digit the bound admits, or a point or an exponent's letter after more digits
    /// than a decimal's bound admits; there the rule stops, so that a scan does not end there.
    fn bounded_decimal(&mut self) -> Scanned<Decimal<'t>> {
        let grammar = self.grammar;
        let integer = match self.peek() {
            Some(b'.') if grammar.leading_point => None,
            _ if grammar.leading_zeros => Some(self.bounded_digits(grammar.max_integer_digits)?),
            _ => match self.take(b"0") {
                Some(_) => Some((self.since(self.at - 1), 1)),
                None => Some(self.bounded_digits(grammar.max_integer_digits)?),
            },
        };
        if let (Some((_, count)), Some(bound)) = (integer, grammar.decimal_integer_digits()) {
            let decimal = match self.peek() {
                Some(b'.') => true,
                Some(b'e' | b'E') => !grammar.refuse_exponent,
                _ => false,
            };
            if decimal && count > bound {
                return Err(Incomplete);
            }
        }
        let fraction = match self.take(b".") {
            Some(_) => Some(self.bounded_digits(grammar.max_fraction_digits)?.0),
            None => None,
        };
        Ok(Decimal {
            integer: integer.map(|(digits, _)| digits),
            fraction,
            exponent: self.exponent()?,
        })
    }

    /// A run of decimal digits of at most `bound` digits, and its count of digits.
    fn bounded_digits(&mut self, bound: Option<u64>) -> Scanned<(&'t str, u64)> {
        let start = self.at;
        let mut count = 0u64;
        loop {
            match self.peek() {
                Some(byte) if byte.is_ascii_digit() => {
                    self.at += 1;
                    count += 1;
                }
                _ => return Err(Incomplete),
            }
            loop {
                let full = bound.is_some_and(|bound| count >= bound);
                match self.peek() {
                    Some(byte) if byte.is_ascii_digit() => {
                        if full {
                            return Err(Incomplete);
                        }
                        self.at += 1;
                        count += 1;
                    }
                    Some(b'_') if self.grammar.separators => {
                        if full {
                            return Err(Incomplete);
                        }
                        break;
                    }
                    _ => return Ok((self.since(start), count)),
                }
            }
            self.at += 1;
        }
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
        let start = self.at;
        if !self.grammar.leading_zeros && self.peek() == Some(b'0') {
            return Err(Incomplete);
        }
        let denominator = self.digits(10)?;
        // A whole run of zeros alone is refused at its start, where its fault is.
        if denominator.bytes().all(|byte| matches!(byte, b'0' | b'_')) {
            self.at = start;
            return Err(Incomplete);
        }
        Ok(RationalForm {
            sign,
            numerator,
            denominator,
        })
    }

    pub(crate) fn complex(&mut self) -> Scanned<ComplexForm<'t>> {
        let sign = self.lead();
        let first = self.magnitude()?;
        Ok(match self.sign(b"-+") {
            Some(imaginary_sign) => {
                let imaginary = self.magnitude()?;
                self.take(b"ij").ok_or(Incomplete)?;
                ComplexForm {
                    real: Some((sign, first)),
                    imaginary_sign: Some(imaginary_sign),
                    imaginary: Some(imaginary),
                }
            }
            None if self.take(b"ij").is_some() => ComplexForm {
                real: None,
                imaginary_sign: sign,
                imaginary: Some(first),
            },
            None => ComplexForm {
                real: Some((sign, first)),
                imaginary_sign: None,
                imaginary: None,
            },
        })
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
