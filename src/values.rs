use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use core::fmt;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;

/// An exact fraction, in lowest terms, so that equal fractions are equal values.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rational {
    pub(crate) numerator: BigInt,
    pub(crate) denominator: BigInt,
}

impl Rational {
    /// The numerator, which has the sign.
    pub fn numerator(&self) -> &BigInt {
        &self.numerator
    }

    /// The denominator, which is above zero.
    pub fn denominator(&self) -> &BigInt {
        &self.denominator
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

/// An exact complex number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Complex {
    pub(crate) real: BigDecimal,
    pub(crate) imaginary: BigDecimal,
}

impl Complex {
    /// The real part.
    pub fn real(&self) -> &BigDecimal {
        &self.real
    }

    /// The imaginary part.
    pub fn imaginary(&self) -> &BigDecimal {
        &self.imaginary
    }
}

/// Writes an `f64` as a text that a grammar reads back to the same value.
///
/// A finite value is written in the fewest digits that do so, and [`NumberGrammar::JSON`] reads it. NaN
/// is `.nan`, and the infinities `+.inf` and `-.inf`, which take a grammar that allows a plus sign and
/// special values.
///
/// [`NumberGrammar::JSON`]: crate::NumberGrammar::JSON
///
/// ```
/// use ltr8_number::float_text;
///
/// assert_eq!(float_text(0.1), "0.1");
/// assert_eq!(float_text(1e300), "1e300");
/// assert_eq!(float_text(f64::INFINITY), "+.inf");
/// ```
pub fn float_text(value: f64) -> String {
    if value.is_nan() {
        ".nan".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { "+.inf" } else { "-.inf" }.to_owned()
    } else {
        // `{}` writes 1e300 as 301 digits, which the default length refuses.
        format!("{value:?}")
    }
}
