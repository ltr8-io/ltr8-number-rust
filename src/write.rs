use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;

/// Writes an `f64` as a text that a grammar reads back to the same value.
///
/// A finite value is written in the fewest digits that do so, and [`NumberGrammar::JSON`] reads it.
/// NaN is `.nan`, and the infinities `.inf` and `-.inf`, which take a grammar that allows special
/// values. A [`FloatFormat`](crate::FloatFormat) writes a float to a format's rules; this is the
/// port's own spelling, and no format's.
///
/// [`NumberGrammar::JSON`]: crate::NumberGrammar::JSON
///
/// ```
/// use ltr8_number::float_text;
///
/// assert_eq!(float_text(0.1), "0.1");
/// assert_eq!(float_text(1e300), "1e300");
/// assert_eq!(float_text(f64::INFINITY), ".inf");
/// ```
pub fn float_text(value: f64) -> String {
    if value.is_nan() {
        ".nan".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { ".inf" } else { "-.inf" }.to_owned()
    } else {
        // `{}` writes 1e300 as 301 digits, which the default length refuses.
        format!("{value:?}")
    }
}
