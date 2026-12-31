# Changelog

What each version of `ltr8-number` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## 1.1.0 - YYYY-MM-DD

The parser is replaced by formats, each of which reads a text to a value and writes a value back.
These break a 1.0 caller; the README's From 1.0 says what each becomes.

The tests read the hub's suite at version 3 of the case format, through the reader the Rust ports
share. The published crate is unchanged by it.

- `NumberParser`, `NumberParserBuilder`, `parse::<T>`, `parse_hex_float` and `parse_hex_float32`
  are gone. `IntegerFormat` reads to a `BigInt`, an `i64` or a `u64`; `DecimalFormat` to a
  `BigDecimal`; `FloatFormat` to an `f64` or an `f32`, and a hexadecimal float by
  `read_hex_float` and `read_hex_float32`; `RationalFormat` to a `Rational`; and `ComplexFormat`
  to a `Complex`. Each is made by `builder()`, takes a grammar by `.grammar(g)`, and has a
  `STANDARD` of no option, which `Default` answers. Each read has a `try_` form, which makes no
  error, and `read_str` and `is_valid`.
- Each format writes, to a `String` or a `Vec<u8>` (`Sink`): `write`, `write_str`, and of a
  rational and a complex number `write_parts`, with `is_writable` beside each. A write refuses as
  the read of the text it would write does, and leaves the sink as it was. An integer is written as
  RFC 8259's `int`; a decimal as the General Decimal Arithmetic's scientific string with its scale
  kept and a lowercase `e`; a float in ECMAScript's layout with `-0` kept, and `.nan`, `.inf` and
  `-.inf`; a rational as its terms, not reduced; and a complex number with both parts, so 42 is
  `42+0i`. Under `refuse_exponent` a decimal and a float are written plain.
- `DecimalWriter` writes an exact decimal as plain text to a number of places, rounded by
  `Rounding::HalfEven` or `Rounding::HalfAwayFromZero`, with `max_fraction_digits`,
  `min_fraction_digits` and `max_integer_digits`. A text longer than 2^29 - 24 code points is
  `DecimalWriterError::TooLong`, refused before it is built.
- The grammar has two switches more, `allow_leading_zeros` and `refuse_exponent`, and three bounds
  on digits, `max_integer_digits`, `max_decimal_integer_digits` and `max_fraction_digits`, each of
  1 to 1,024. A digit past one is refused as `Character`, by `scan` too. Its lengths are `u64`.
- A complex number may be a real part alone, and `ComplexForm::imaginary` and
  `ComplexForm::imaginary_sign` answer `None` of one. A rational, a complex number and a
  hexadecimal float of a whole special value are refused as `Nan` or `Infinity`, or as
  `SpecialValue` where the grammar reads special values.
- `.nan` and an infinity where the grammar reads no special value are refused as the new reasons
  `Nan` and `Infinity`, at their start, and not as `Character`. A float format refuses `.nan` as
  `Nan` where it has a bound or a step.
- A format of an integer, a decimal or a float takes a `size`, `IntegerSize::signed(bits)` or
  `IntegerSize::unsigned(bits)`, of 1 to 3,401 bits, refused as `NumberParserError::Size`.
- `IntegerFormat::read_u64` reads to a `u64`, and `FromNumber` is implemented for `u64`.
  `Limit::Range` of a `u64` has the bound 0, or -1, the raw bits of `u64::MAX`.
- A float format rounds its bounds once to its width, where it is made, and judges the float read
  by them; the step judges the text's exact value. A bound that rounds to an infinity makes no
  format, nor do bounds with no float between them. Two bounds are ordered as they round, so a
  binary32 format of `min` 1e-46 and `max` 0, which 1.0 refused, is made and reads `0`. A step
  makes a format where a multiple of it rounds to a float within the rounded bounds, and no other.
  So `exclusive_min` 0.99999999999999999999, `max` 1.5 and `multiple_of` 1, of which 1.0 made a
  parser that read `1`, make none, since the bound rounds to 1 and excludes it; and bounds that
  hold no exact multiple of the step may make one. Above the greatest float, the values that round
  to it end where a value rounds to the infinity, so `min` and `max` of 1.7976931348623157e308
  with `multiple_of` 1e308 make no format, and the same of either sign and either width. A finite
  text that rounds to an infinity is refused as `RefuseOverflow`, before the bounds, where the
  grammar reads no special value as well as under `refuse_overflow`, and always by
  `read_hex_float`. `read_f32` of a format of binary64 refuses a value no `f32` holds as
  `Limit::Width`, and `write` of a format of binary32 an `f64` no `f32` holds as
  `NumberParserError::Unwritable`.
- `NumberParserError::Constraint` is split. A length is `Length { constraint, count, bound }`, with
  the count of the text's code points, and none where an integer has more digits written out than
  `max_length`. A bound or `RefuseOverflow` is `Constraint { constraint }`. `NumberParserError`
  is `Copy`, `Eq` and `Hash`, and `constraint()` answers the constraint of any kind.
- `float_text` writes a positive infinity as `.inf`, and no longer as `+.inf`.
- The messages of the refusals are reworded, and none holds anything of the text.

These are added, and break no caller:

- `NumberBound` is `Eq` and `Hash`, of its digits and its scale as given, so `1` and `1.0` are not
  equal, and a format is equal to another where its options are, as its accessors answer them.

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
