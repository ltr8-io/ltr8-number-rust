# Changelog

What each version of `ltr8-number` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

Refs ltr8-io/ltr8-number#59. A limit is its own kind of refusal.

- Changed: the enum of a refusal is `NumberParserError`, the base of a parse's three kinds, and was
  `NumberError`. It gains `Limit { limit, bound, index }`.
- Changed: `Limit` is now the enum of the two limits, `Range` and `Exponent`, and was what a length
  counted (`CodePoints`, `Digits`). `Reason::Range` and `Constraint::Exponent` move to it. `Range`
  keeps its index, 0; `Exponent` has none. A `bound` is the figure passed, on the side it passed.
- Changed: a length refusal carries `bound: Option<usize>` and `digits: bool`, in place of
  `limit: Option<Limit>`.
- Changed: `refuse_overflow` refuses as the constraint `Constraint::RefuseOverflow`, with no bound,
  and was `Reason::Range`.

An exact decimal is bounded by IEEE 754 decimal128's exponents, not by its digits written out
(ltr8-io/ltr8-number#50). A program that matches every `Constraint` adds an arm for the new one, as
a minor version may add one; a program that relied on a `BigDecimal` read refusing a value of many
digits written out bounds the value itself.

- Added: `Constraint::Exponent`, the refusal of a `BigDecimal` read whose value is not zero and
  whose leading digit's power of ten is outside -6,176 to 6,144. No `limit` goes with it, and no
  option moves it. It is judged from the text's digits and exponent, so `1e1000000000` is refused as
  `1e6145` is, after `max_length` and before `min`.
- Changed: a `BigDecimal` read no longer holds `max_length` on its value's digits written out.
  `1e200`, `1e1024`, `1e4932` and `1e-6176` are read at the default length, which `1e128` and
  `1e-128` were not, and `1e6145` and `1e-6177` are refused as `Exponent`. A zero is read whatever
  its exponent, with a scale of 0 to 6,176: `0e-9999` has a scale of 6,176. A `BigInt` read keeps
  `max_length` on its digits written out, so `Limit::Digits` is of an integer alone, and `1e128` is
  still refused. `NumberForm::to::<BigDecimal>` holds the same range.
- Changed: a text's length counts code points, as every port's does, where it counted UTF-8 bytes.
  `max_length` and `min_length` keep their figures, 128 by default and 1,024 at most. A text of 100
  two-byte characters, over the limit before, is within it now. Each maximal subpart of ill-formed
  UTF-8 counts one code point, so `E2 82` is one. A refusal's message says "code points", and an
  index still counts bytes (ltr8-io/ltr8-number#41).
- Removed: `Limit::Bytes`. `Limit::CodePoints` takes its place, and a program that matched on it
  matches on the new name (ltr8-io/ltr8-number#41).
- Added: the crate depends on `ltr8-unicode-units` 1.0, which needs `alloc`, as the crate does.
- Changed: the messages of a `Reason::SpecialValue` and a `Reason::Range` refusal state the byte
  index, as the others do: `the value at byte 0 is past the range of the type`
  (ltr8-io/ltr8-number#45).
- Added: a number's text read in full, against a grammar the caller sets, from the `number` of RFC
  8259 to wider forms other standards define. It gives the form as written, and the exact value as
  an `i64`, a `BigInt` or a `BigDecimal`, held to bounds and a step.
- Added: the nearest `f64` and `f32` to a number, and to a hexadecimal float by `parse_hex_float`
  and `parse_hex_float32`. Each is rounded once and held to the same bounds and step. A text past
  the greatest is an infinity, or is refused with `refuse_overflow`. `float128` and `float256` are
  not supported. ltr8-io/ltr8-number#25
