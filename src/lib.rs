//! Reads a number's text in full, against a grammar the caller sets, to its form as written and its
//! exact value.

#![no_std]

/// The crate whose `BigDecimal` and `BigInt` this one answers with, at the version it uses.
pub use bigdecimal;
