//! Reads a number's text in full, against a grammar the caller sets, to its form as written and its
//! exact value.
//!
//! - [`NumberGrammar`] says which texts are numbers, and takes one apart into its form. Its
//!   plainest setting, [`NumberGrammar::JSON`], is exactly the `number` of RFC 8259.
//! - [`NumberParser`] reads a text to a value, an [`i64`], an [`f64`], an [`f32`], a
//!   [`BigInt`](bigdecimal::num_bigint::BigInt) or a [`BigDecimal`](bigdecimal::BigDecimal), and
//!   holds it to bounds.
//! - [`NumberParserError`] says why a text is refused, and where.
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
//! This crate needs `alloc` and not `std`. So does its dependency, ltr8-unicode-units, which counts
//! a text's code points against `max_length` and `min_length`.
//!
//! An exact value is held to a size, so that a text of a few bytes, as `1e-20000000`, is not read
//! to a value that is slow to add or to hash. A `BigInt` read from a decimal has at most the
//! grammar's `max_length` digits written out, 128 unless it is set. A `BigDecimal`'s leading digit
//! is at a power of ten from -6,176 to 6,144, IEEE 754 decimal128's.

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

pub use error::{BuildError, Constraint, Limit, NumberParserError, Reason};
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
