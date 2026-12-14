//! Reads a number's text in full, against a grammar the caller sets, to its form as written and its
//! exact value.
//!
//! - [`NumberGrammar`] says which texts are numbers, and takes one apart into its form. Its plainest
//!   setting, [`NumberGrammar::JSON`], is exactly the `number` of RFC 8259.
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
//! value is. `1e200000000` is eleven bytes of text, and to hash its [`BigDecimal`], to add to it or
//! to make it an integer writes out two hundred million zeros. So does `is_integer` for
//! `1e-200000000`. To compare one, to multiply it or to print it does not. A program that does the
//! first with text it does not trust sets bounds, or looks at `as_bigint_and_scale` before it does.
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
mod rounding;
mod scanner;
mod values;

pub use error::{BuildError, Constraint, Limit, NumberError, Reason};
pub use forms::{
    BasedIntegerForm, ComplexForm, FloatForm, IntegerForm, NumberForm, RationalForm, Sign,
    SpecialValue, SpecialValueForm,
};
pub use grammar::{NumberGrammar, NumberGrammarBuilder};
pub use parser::{FromNumber, NumberBound, NumberParser, NumberParserBuilder};
pub use values::{Complex, Rational, float_text};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
