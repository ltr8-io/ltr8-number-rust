# Changelog

What each version of `ltr8-number` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## 1.0.0 - 2026-12-17

The first release. It reads a number's text in full, against a grammar the caller sets, from the
`number` of RFC 8259 to wider forms other standards define, and gives its form as written and its
exact value. It needs Rust 1.85 or later and `alloc`, not the standard library. It depends on
`ltr8-unicode-units` 1.0, by which it counts a text's code points, and on `bigdecimal` 0.4.7 or
later, exported as `ltr8_number::bigdecimal`, for the exact decimal Rust has no type for.

- `NumberGrammar::builder()` makes a grammar of five switches, each off until set:
  `allow_plus_sign`, `allow_leading_point`, `allow_separators`, `allow_radix_prefixes` and
  `allow_special_values`. `NumberGrammar::JSON` reads exactly RFC 8259's `number`. A grammar
  reads a `number` to its `NumberForm` (`parse`), a `RationalForm` (`parse_rational`) and a
  `ComplexForm` (`parse_complex`), and answers where the number that opens a text ends (`scan`).
  A text is a `str` or bytes that may be no UTF-8, and an index counts its bytes.
- A text is held to `min_length` and `max_length`, in code points, before it is read: 128 at most
  unless the grammar sets another, and 1,024 at most whatever it sets. A scan is held to neither.
- `NumberParser::builder(grammar)` makes a parser, and `NumberParser::new(grammar)` one of no
  option. `parse::<T>` reads a text to an `i64`, a `BigInt`, the nearest `f64` or `f32`, or a
  `BigDecimal` with its digits as written, and `parse_hex_float` and `parse_hex_float32` read a
  hexadecimal float to the nearest `f64` or `f32`. A float is rounded once from the exact value,
  ties to even, and may be an infinity or a zero.
- The parser's options: `allow_integral_decimals`, which reads `1.0` and `1e3` as integers;
  `refuse_overflow`, which refuses a finite text that rounds to an infinity; and `min`,
  `exclusive_min`, `max`, `exclusive_max` and `multiple_of`, each a `NumberBound` made from an
  integer, a `BigInt` or a `BigDecimal`, each judging the exact value the text writes. Options
  that make no grammar or no parser are a `BuildError`.
- A `BigInt` read holds `max_length` on its value's digits written out too. A `BigDecimal` read
  holds the power of ten of a value's leading digit to IEEE 754 decimal128's, -6,176 to 6,144,
  subnormals included, and reads a zero whatever its exponent, with a scale of 0 to 6,176.
- A refusal is a `NumberParserError`, `#[non_exhaustive]`, of three kinds: `Syntax`, with a
  `Reason`, `Character`, `End`, `Decimal` or `SpecialValue`, and an `index`; `Constraint`, with the
  `Constraint` broken, the `bound` of a length and whether it counts an integer's `digits`; and
  `Limit`, with the `Limit`, `Exponent` or `Range`, its `bound` and an `index` where it names one.
  It holds nothing of the text.
- A form reads on to a value by `to::<T>()`, which refuses as the read of `T` does, and a
  `SpecialValueForm` to an `f64` by `to_f64()`. `float_text` writes an `f64` as a token the
  grammar reads.
