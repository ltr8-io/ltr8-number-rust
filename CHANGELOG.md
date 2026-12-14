# Changelog

What each version of `ltr8-number` changed. The versions are the project's, the same in every port.

## Unreleased

- Added: a number's text read in full, against a grammar the caller sets, from the `number` of RFC
  8259 to wider forms other standards define. It gives the form as written, and the exact value as
  an `i64`, an `f64`, a `BigInt` or a `BigDecimal`, held to bounds and a step.
