# Changelog

What each version of `ltr8-number` changed. The versions are the project's, the same in every port.

## Unreleased

- Added: a number's text read in full, against a grammar the caller sets, from the `number` of RFC
  8259 to wider forms other standards define. It gives the form as written, and the exact value as
  an `i64`, a `BigInt` or a `BigDecimal`, held to bounds and a step.
- Added: the nearest `f64` and `f32` to a number, and to a hexadecimal float by `parse_hex_float`
  and `parse_hex_float32`. Each is rounded once and held to the same bounds and step. A text past
  the greatest is an infinity, or is refused with `refuse_overflow`. `float128` and `float256` are
  not supported. ltr8-io/ltr8-number#25
