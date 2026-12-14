//! Reads a number's text in full, against a grammar the caller sets, to its form as written and its
//! exact value.
//!
//! - [`NumberGrammar`] says which texts are numbers, and takes one apart into its form. Its
//!   plainest setting, [`NumberGrammar::JSON`], is exactly the `number` of RFC 8259.
//! - [`NumberParser`] reads a text to a value, an [`i64`], an [`f64`], a
//!   [`BigInt`](bigdecimal::num_bigint::BigInt) or a [`BigDecimal`](bigdecimal::BigDecimal), and
//!   holds it to bounds.
//! - [`NumberError`] says why a text is refused, and where.
//!
//! ```
//! use ltr8_number::{NumberGrammar, NumberParser, bigdecimal::BigDecimal};
//!
//! let grammar = NumberGrammar::builder().allow_separators(true).build()?;
//! let parser = NumberParser::builder(grammar).min(0).build()?;
//! let count: i64 = parser.parse("1_000")?;
//! let price = parser.parse::<BigDecimal>("1.50")?;
//! assert_eq!(count, 1000);
//! assert_eq!(price.as_bigint_and_scale().1, 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # A large exponent
//!
//! No read here does work in proportion to an exponent, but some of what `bigdecimal` does with the
//! value is, in time and in memory. `1e-20000000` is eleven bytes of text, and to add 1 to it took
//! two seconds. To add, subtract, take a remainder, round, hash, ask `is_integer` or convert to an
//! integer may write out every zero. A zero has an exponent too, as `0e-20000000` has.
//!
//! **Bounds do not prevent it**: that text is within a `min` of 0 and a `max` of 100. A program
//! that computes with a [`BigDecimal`] of text it does not trust checks the scale first:
//!
//! ```
//! use ltr8_number::{NumberGrammar, NumberParser, bigdecimal::BigDecimal};
//!
//! let parser = NumberParser::new(NumberGrammar::JSON);
//! let price: BigDecimal = parser.parse("1e-20000000")?;
//! let usable = (-30..=30).contains(&price.fractional_digit_count());
//! assert!(!usable);
//! # Ok::<(), ltr8_number::NumberError>(())
//! ```
//!
//! [`BigDecimal`]: bigdecimal::BigDecimal

#![no_std]

extern crate alloc;

/// The crate whose `BigDecimal` and `BigInt` this one answers with, at the version it uses.
pub use bigdecimal;

mod error;
mod exact;
mod forms;
mod grammar;
mod parser;
mod read;
mod rounding;
mod scanner;
mod write;

pub use error::{BuildError, Constraint, Limit, NumberError, Reason};
pub use forms::{
    BasedIntegerForm, ComplexForm, FloatForm, IntegerForm, NumberForm, RationalForm, Sign,
    SpecialValue, SpecialValueForm,
};
pub use grammar::{NumberGrammar, NumberGrammarBuilder};
pub use parser::{NumberBound, NumberParser, NumberParserBuilder};
pub use read::FromNumber;
pub use write::float_text;

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
