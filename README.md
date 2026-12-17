# ltr8-number

`ltr8-number` is a Rust library that reads a number's text in full, against a grammar the caller
sets, and gives the number's form as written and its exact value. The grammar's plainest setting
reads exactly the `number` of [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259), JSON's. Its wider
settings read forms other standards define: the hexadecimal floating constant of C99, ISO/IEC
9899:1999 ([WG14](https://www.open-std.org/jtc1/sc22/wg14/www/standards)), which
[IEEE 754-2019](https://standards.ieee.org/ieee/754/6210/) names for a hexadecimal significand,
and the special values `.nan` and `.inf` of the core schema of
[YAML 1.2.2](https://yaml.org/spec/1.2.2/).

It is the Rust port of the ltr8-number project, one library in several languages, whose hub is
[ltr8-io/ltr8-number](https://github.com/ltr8-io/ltr8-number). The documentation of the ltr8
libraries is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-number
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-number = "1.0"
```

## Use

```rust
use ltr8_number::bigdecimal::{BigDecimal, num_bigint::BigInt};
use ltr8_number::{NumberGrammar, NumberParser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = NumberParser::new(NumberGrammar::JSON);
    let tenth: f64 = json.parse("0.1")?; // the nearest binary64
    let count: i64 = json.parse("42")?;
    let wide = json.parse::<BigInt>("123456789012345678901234567890")?;
    let price = json.parse::<BigDecimal>("1.50")?; // 150, and a scale of 2

    let grammar = NumberGrammar::builder().allow_separators(true).build()?;
    let cents = NumberParser::builder(grammar)
        .min(0)
        .multiple_of(json.parse::<BigDecimal>("0.01")?)
        .build()?;
    assert_eq!(cents.parse::<f64>("1_000.30")?, 1000.3);
    assert!(cents.parse::<f64>("0.305").is_err()); // no whole number of cents
    Ok(())
}
```

`parse` reads to an `i64`, an `f64`, an `f32`, a `BigInt` or a `BigDecimal`. An integer and a
`BigDecimal` are exact, and a text that the type does not hold is refused. A bound and a step judge
the exact value the text writes, never the float it rounds to.

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or bytes
that may not be UTF-8. A part of a larger text is a slice of it, `&document[4..12]`, and nothing is
copied. An index counts bytes from the start of what is given.

A grammar takes a text apart into its form, the parts as they are written, which borrow from it:

```rust
use ltr8_number::{NumberForm, NumberGrammar};

const GRAMMAR: NumberGrammar = match NumberGrammar::builder().allow_radix_prefixes(true).build() {
    Ok(grammar) => grammar,
    Err(_) => panic!("no such grammar"),
};

let Ok(NumberForm::BasedInteger(form)) = GRAMMAR.parse("0xFF") else { panic!() };
assert_eq!((form.radix(), form.digits()), (16, "FF"));
assert_eq!(form.to::<i64>(), Ok(255));

// Where the number that opens a text ends.
assert_eq!(GRAMMAR.scan(&"[12,3]"[1..]), Ok(2));
```

| Switch | Admits |
|---|---|
| `allow_plus_sign` | `+1` |
| `allow_leading_point` | `.5` |
| `allow_separators` | `1_000`, a `_` between two digits |
| `allow_radix_prefixes` | `0xFF`, `0o17`, `0b101` |
| `allow_special_values` | `.nan`, `.inf`, `.infinity` and the last two signed |

Every switch is off until it is set, which is `NumberGrammar::JSON`. Beside `parse`, a grammar reads
two forms that no `number` is, whatever its switches: `parse_rational` and `parse_complex`. They are
read to their parts as written, and to no value.

`form.to::<T>()` reads a form to the types that `parse` does, as a parser with no option reads its
text.

A `NumberGrammar` may be a constant, and so may a `NumberParser::new`. A parser with bounds is built
when the program runs, and a `LazyLock` holds one for the whole program.

### A float

An `f64` and an `f32` are the nearest to the exact value of the text, ties to even, each rounded
once. The nearest may be an infinity: `1e999` is one to an `f64`, and `1e40` to an `f32`. It may be
a zero, as of `1e-999`. With `refuse_overflow`, a finite text that rounds to an infinity is refused.
That option changes no zero, and no text that says `.inf`.

```rust
use ltr8_number::{NumberGrammar, NumberParser};

let plain = NumberParser::new(NumberGrammar::JSON);
assert_eq!(plain.parse::<f64>("1e999"), Ok(f64::INFINITY));

let finite = NumberParser::builder(NumberGrammar::JSON).refuse_overflow(true).build().unwrap();
assert!(finite.parse::<f64>("1e999").is_err());
assert_eq!(finite.parse::<f64>("1e40"), Ok(1e40));
assert!(finite.parse::<f32>("1e40").is_err());

// A hexadecimal float is no number, and has reads of its own.
assert_eq!(finite.parse_hex_float("0x1.8p3"), Ok(12.0));
assert!(finite.parse::<f64>("0x1.8p3").is_err());
```

`parse_hex_float` reads a hexadecimal float to an `f64`, and `parse_hex_float32` to an `f32`. The
bounds, the step and `refuse_overflow` hold for both as they do for `parse`.

A `max` does not take the place of `refuse_overflow`. It judges the exact value, so one past the
greatest float still admits an infinity: `1e350` is within a `max` of `1e400`, and is an infinity to
an `f64`. It holds one side alone too: under a `max` of 10, `-1e999` is an infinity.

The library reads to a binary64 and to a binary32, and to no other format of IEEE 754. A binary128
and a binary256, `float128` and `float256`, are not supported. That is a decision on what the
library is for. Both are rare in data interchange, and call for handling of the caller's own. None
of the languages that the library is written in, or is next to be, has a stable built-in type for
either: Java, TypeScript, Rust, Go and Python.

In place of them, the form of a number holds its text whole, whatever its exponent. Its exact
decimal covers a binary128's range, which goes to about 1.19e4932, and not a binary256's: its
exponent is held to decimal128's (How long a text may be).

## What it refuses

A read that refuses gives a `NumberParserError`, the base of every refusal of a parse, which is one
of three kinds:

| | What it holds |
|---|---|
| `Syntax` | a `reason`, and an `index` in bytes |
| `Constraint` | the `constraint`, which is the option broken, and for a length its `bound`, the figure the length was held to, and `digits`, whether it counts the digits of an integer's value and not the code points of the text. `None` for every other option |
| `Limit` | the `limit` passed, a bound no option moves, its `bound` as an `i64` on the side the value passed, and an `index`, which `Exponent` has none of |

| `Limit` | What it holds | `bound` |
|---|---|---|
| `Range` | an integer an `i64` does not hold, at its index 0 | `i64::MIN` or `i64::MAX` |
| `Exponent` | a `BigDecimal` whose leading digit's power of ten is outside decimal128's | -6,176 or 6,144 |

| `Reason` | What is wrong |
|---|---|
| `Character` | a character no text of the form continues with |
| `End` | the text ends before its form is complete: `-`, `1.`, `0x` |
| `Decimal` | a decimal read to an integer |
| `SpecialValue` | `.nan` or an infinity read to a type that has none |

A grammar refuses with the first two kinds only. With `refuse_overflow`, a finite text that rounds
to an infinity is refused as the constraint `RefuseOverflow`, with no bound. A minor version may add
a kind, a reason, a limit or a constraint, and a member to `NumberForm`; a caller that matches every
one keeps a default arm. A refusal holds nothing of the text, so it is safe to log. To ask only
whether a text is a number, `.is_ok()` answers.

With `allow_integral_decimals`, a decimal whose value is an integer, `1.0` or `1e3`, is read to one.
Options that make no grammar or no parser, such as a `min` above the `max`, are a `BuildError` when
it is built.

### How long a text may be

| What is read | Default | At most | Counted in |
|---|---|---|---|
| A number, rational, complex number or hexadecimal float | 128 | 1,024 | code points of the text |
| The exact value of a `BigInt` | 128 | 1,024 | digits of the value written out with no exponent, its sign and its point aside |

An exponent makes a long integer of a short text. `1e127` has 128 digits written out and is read,
and `1e128` is refused. An `i64`, an `f64`, an `f32` and an integer in base 16, 8 or 2 are held to
the length of the text alone.

A `BigDecimal` is held to a size instead, IEEE 754 decimal128's exponents. The power of ten of a
value's leading digit lies from -6,176 to 6,144, subnormals included, and a value past either end
is refused as `Limit::Exponent`, whatever the length. So `1e200`, `1e1024` and `1e-6176` are
read at the default length, and `1e6145` and `1e-6177` are not. `Limit::Exponent` is a rule of
the format and no option: no index goes with it, and `max_length` does not move it. It is judged
from the text's digits and exponent, before the value is made, after the length and before the
bounds and the step, so an exponent of any size costs nothing: `1e1000000000` is refused as
`1e6145` is. A zero is read whatever its exponent, with a scale of 0 to 6,176: `0e9` is read as 0,
`0.00` keeps its scale of 2, and `0e-9999` has a scale of 6,176. Every arbitrary-precision decimal
holds `1e1024` cheaply, as a digit and an exponent, and it is writing a value out, or adding two of
far exponents, that costs. The range bounds both: the sum of `9e6144` and `9e-6176` has 12,321
digits.

These limits are this library's and no standard's, but for the exponent's, which is decimal128's.
Every integer of 256 bits fits the default, in decimal or hexadecimal, separators and all. A
grammar takes a longer text, up to 1,024:

```rust
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{Constraint, NumberGrammar, NumberParser, NumberParserError};

let digits = "9".repeat(617);
let long = NumberGrammar::builder().max_length(1000).build().unwrap();
assert!(NumberParser::new(long).parse::<BigInt>(&digits).is_ok());

let refusal = NumberGrammar::JSON.parse(&digits).unwrap_err();
assert_eq!(refusal.to_string(), "the text is longer than max_length, 128 code points");
assert!(matches!(
    refusal,
    NumberParserError::Constraint { constraint: Constraint::MaxLength, .. }
));
```

The library does not read a text past 1,024 code points, which takes a parser of one's own. The
limit bounds the work that a text and its value cost. A `max` bounds the value.

A text past the limit is refused before any of it is read as a number, so it may be one or not. A
text of at most the limit in bytes is not counted, since a code point is a byte or more; one of
more than four times the limit in bytes is refused unread; one between is counted, in code
points, as far as the limit and no further. Each maximal subpart of ill-formed UTF-8 counts one, so
`E2 82` is one and `ED A0 80` is three, as ltr8-unicode-units counts them. It is a
`Constraint`, and never the `Syntax` of a malformed text. `scan` holds no length, since it makes
nothing and takes time in line with the text. `min_length` refuses a shorter text in the same way,
and one above 128 needs a `max_length` beside it. Neither is on a text that is written: `float_text`
writes its value whole.

A bound or a `multiple_of` has at most 1,024 digits, and a power of ten of -8,192 to 8,192.

## Requirements

- Rust 1.85 or later. The library needs `alloc` and not the standard library, and so does its
  dependency ltr8-unicode-units, which this crate takes with its default `alloc` feature and which
  then declares `extern crate alloc`
  ([ltr8-io/ltr8-unicode-units#30](https://github.com/ltr8-io/ltr8-unicode-units/issues/30)).
- Two dependencies: [`ltr8-unicode-units`](https://crates.io/crates/ltr8-unicode-units), which counts
  a text's code points against a limit, and [`bigdecimal`](https://crates.io/crates/bigdecimal), with
  the crates it brings. The second is exported as `ltr8_number::bigdecimal`, so that a program uses
  the version this library does.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
```

The build is for a target that has no standard library. `rustup target add thumbv7m-none-eabi`
installs it.

## Issues and contributions

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub
lists](https://github.com/ltr8-io/ltr8-number/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-number/issues), whichever port it concerns. Pull requests
are not accepted here: the ports must answer alike, so a change is made by the project across
every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-number/blob/main/CONTRIBUTING.md) gives the
policy in full.

## Origin

`ltr8-number` is written for [TSON](https://tson.io) (Typed Schema Object Notation), whose values
include numbers. It knows nothing of TSON and is useful without it.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see
[LICENSE](https://github.com/ltr8-io/ltr8-number-rust/blob/main/LICENSE).
