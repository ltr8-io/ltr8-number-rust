//! Reads and writes a number's text in full, against a grammar the caller sets: to its form as
//! written, its exact value, or the nearest float.
//!
//! - [`NumberGrammar`] says which texts are numbers, and takes one apart into its form. Its
//!   plainest setting, [`NumberGrammar::JSON`], is exactly the `number` of RFC 8259.
//! - A format reads a text to a value and holds it to its options, and writes a value back:
//!   [`IntegerFormat`] to a `BigInt`, an [`i64`] or a [`u64`]; [`DecimalFormat`] to a
//!   [`BigDecimal`](bigdecimal::BigDecimal); [`FloatFormat`] to an [`f64`] or an [`f32`];
//!   [`RationalFormat`] to a [`Rational`]; and [`ComplexFormat`] to a [`Complex`].
//! - [`DecimalWriter`] writes an exact decimal as plain text to a number of places.
//! - [`NumberParserError`] says why a text or a value is refused, and where, and holds nothing of
//!   either. A caller that wants an error of its own makes it at the call, with `map_err`.
//!
//! ```
//! use ltr8_number::{DecimalFormat, IntegerFormat, NumberGrammar, bigdecimal::BigDecimal};
//!
//! let grammar = NumberGrammar::builder().allow_separators(true).build()?;
//! let count = IntegerFormat::builder().grammar(grammar).min(0).build()?;
//! assert_eq!(count.read_i64("1_000")?, 1000);
//! let price: BigDecimal = DecimalFormat::STANDARD.read("1.50")?;
//! assert_eq!(price.as_bigint_and_scale().1, 2);
//! let mut text = String::new();
//! DecimalFormat::STANDARD.write(&mut text, &price)?;
//! assert_eq!(text, "1.50");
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
#![forbid(unsafe_code)]

extern crate alloc;

/// The crate whose `BigDecimal` and `BigInt` this one answers with, at the version it uses.
pub use bigdecimal;

mod bounds;
mod error;
mod exact;
mod format;
mod forms;
mod grammar;
mod read;
mod rounding;
mod scanner;
mod sink;
mod spell;
mod terms;
mod write;
mod writer;

pub use bounds::{IntegerSize, NumberBound};
pub use error::{BuildError, Constraint, Limit, NumberParserError, Reason, UnwritableReason};
pub use format::{
    DecimalFormat, DecimalFormatBuilder, FloatFormat, FloatFormatBuilder, IntegerFormat,
    IntegerFormatBuilder, Width,
};
pub use forms::{
    BasedIntegerForm, ComplexForm, FloatForm, IntegerForm, NumberForm, RationalForm, Sign,
    SpecialValue, SpecialValueForm,
};
pub use grammar::{NumberGrammar, NumberGrammarBuilder};
pub use read::FromNumber;
pub use sink::Sink;
pub use terms::{Complex, ComplexFormat, Rational, RationalFormat};
pub use write::float_text;
pub use writer::{DecimalWriter, DecimalWriterBuilder, DecimalWriterError, Rounding};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
