# ltr8-number

`ltr8-number` is a Rust library that reads a number's text in full, against a grammar the caller
sets, and writes a number's text. It reads a text to its form as written, to its exact value or to
the nearest float, and holds the value to a format's options. The grammar's plainest setting reads
exactly the `number` of [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259), JSON's. Its wider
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
use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::{DecimalFormat, FloatFormat, IntegerFormat, NumberGrammar};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tenth = FloatFormat::STANDARD.read("0.1")?; // the nearest binary64
    let count = IntegerFormat::STANDARD.read_i64("42")?;
    let wide = IntegerFormat::STANDARD.read("123456789012345678901234567890")?;
    let price: BigDecimal = DecimalFormat::STANDARD.read("1.50")?; // 150, and a scale of 2
    assert_eq!((tenth, count, wide.to_string().len()), (0.1, 42, 30));

    let grammar = NumberGrammar::builder().allow_separators(true).build()?;
    let cents = DecimalFormat::builder()
        .grammar(grammar)
        .min(0)
        .multiple_of(DecimalFormat::STANDARD.read("0.01")?)
        .build()?;
    assert_eq!(cents.read("1_000.30")?.to_string(), "1000.30");
    assert!(cents.read("0.305").is_err()); // no whole number of cents

    // A write appends to a String or a Vec<u8>, and keeps the scale read.
    let mut text = String::from("price: ");
    DecimalFormat::STANDARD.write(&mut text, &price)?;
    assert_eq!(text, "price: 1.50");
    Ok(())
}
```

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or bytes
that may not be UTF-8. A part of a larger text is a slice of it, `&document[4..12]`, and nothing is
copied. An index counts bytes from the start of what is given.

## The formats

A format reads a text to a value and holds the value to its options, and writes a value back. Each
takes a grammar, [`NumberGrammar::JSON`] unless it is given one, and each has a `STANDARD` of no
option, which `Default` answers.

| Format | Reads | Options beside the grammar |
|---|---|---|
| `IntegerFormat` | `read` to a `BigInt`, `read_i64`, `read_u64` | `allow_integral_decimals`, `size`, the bounds and the step |
| `DecimalFormat` | `read` to a `BigDecimal`, its digits and its scale as written | `size`, the bounds and the step |
| `FloatFormat` | `read` to an `f64`, `read_f32`, `read_hex_float`, `read_hex_float32` | `width`, `refuse_overflow`, `size`, the bounds and the step |
| `RationalFormat` | `read` to a `Rational`, its terms as written, `3/4` | none |
| `ComplexFormat` | `read` to a `Complex`, two `BigDecimal` parts, `1.5-2i` | none |

Each read has a `try_` form, which answers an `Option` and makes no error, and `read_str`, which
judges a text and answers it as given. `is_valid` answers whether `read` reads a text. It makes no
error, and neither it nor `is_writable` takes the heap, but to judge a step, or a bound or a size
against an integer in base 16, 8 or 2 of more than 128 bits. A `RationalFormat` and a
`ComplexFormat` have `read_value`, which hands the parts to a function of the caller's.

Each write appends to a `Sink`, a `String` or a `Vec<u8>`: `write` of the value, `write_str` of a
text as given, where `read` reads it, and, of a rational and a complex number, `write_parts` of the
two parts. `is_writable` answers whether `write` writes a value. A write judges the text it would
write as the format's read does, and refuses with the read's error; then the sink is as it was. A
caller that wants an error of its own makes it at the call, with `map_err`.

| Format | Writes |
|---|---|
| `IntegerFormat` | RFC 8259's `int`: `-` before a negative integer, and no leading zero, so `-42` |
| `DecimalFormat` | the General Decimal Arithmetic's scientific string, with its scale kept, a lowercase `e` and a signed exponent: `1.50`, `1e+3`, `1.23e-7`; plain under `refuse_exponent`, so `1000` |
| `FloatFormat` | ECMAScript's layout, as `JSON.stringify` writes a number, with `-0` kept: `0.1`, `1e+21`, `5e-324`; plain under `refuse_exponent`; `.nan`, `.inf` and `-.inf` |
| `RationalFormat` | the terms as they are, not reduced: `6/4`, `-1/2` |
| `ComplexFormat` | both parts and `i`, each as a `DecimalFormat` writes it: 42 is `42+0i`, and a part of zero has no sign |

A decimal is plain where its exponent is 0 or below and its leading digit's power of ten is -6 or
above, so `100.00` and `0.000001`. A zero of a power of ten above 0, as `0e+3` is read, is written
`0`, and one below -6,176, which no read makes, is written at -6,176. Under `refuse_exponent` a
value whose scale is below 0 is written with its zeros, and reads back as the same number at a
scale of 0. A float is plain where its leading digit's power of ten is -6 to 20.

```rust
use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{ComplexFormat, FloatFormat, NumberGrammar, Rational, RationalFormat};

let mut text = String::new();
FloatFormat::STANDARD.write(&mut text, -0.0).unwrap();
text.push(' ');
FloatFormat::STANDARD.write(&mut text, 1e21).unwrap();
text.push(' ');
let six_fourths = Rational::new(BigInt::from(6), BigInt::from(4)).unwrap();
RationalFormat::STANDARD.write(&mut text, &six_fourths).unwrap();
text.push(' ');
let real = BigDecimal::from(42);
ComplexFormat::STANDARD
    .write_parts(&mut text, &real, &BigDecimal::from(0))
    .unwrap();
assert_eq!(text, "-0 1e+21 6/4 42+0i");

// A NaN is written as `.nan`, which a grammar of no special values does not read.
assert!(FloatFormat::STANDARD.write(&mut text, f64::NAN).is_err());
assert_eq!(text, "-0 1e+21 6/4 42+0i");
let yaml = NumberGrammar::builder().allow_special_values(true).build().unwrap();
let yaml = FloatFormat::builder().grammar(yaml).build().unwrap();
assert!(yaml.is_writable(f64::NAN) && yaml.is_writable(f64::INFINITY));
```

`DecimalWriter` writes an exact decimal as plain text to a number of places, rounded half to even or
half away from zero, and never with an exponent. Its options are `max_fraction_digits`,
`min_fraction_digits`, `rounding` and `max_integer_digits`, each up to 1,024. A text it would build
of more than `DecimalWriter::LONGEST` code points, 2^29 - 24, is refused as
`DecimalWriterError::TooLong` before any of it is built, a limit of the writer's own beside the
library's refusals.

```rust
use ltr8_number::{DecimalFormat, DecimalWriter, Rounding};

let money = DecimalWriter::builder()
    .max_fraction_digits(2)
    .min_fraction_digits(2)
    .rounding(Rounding::HalfAwayFromZero)
    .build()
    .unwrap();
let mut text = String::new();
money.write(&mut text, &DecimalFormat::STANDARD.read("2.675").unwrap()).unwrap();
assert_eq!(text, "2.68");
```

A `NumberGrammar`, a `RationalFormat`, a `ComplexFormat`, a `DecimalWriter`, and the `STANDARD` of
each format may each be a constant. A format with a size, a bound or a step is built when the
program runs, since a bound is a number of any size, and a `LazyLock` holds one for the whole
program. The grammar, the rational and complex formats and the writer are `Copy`. An
`IntegerFormat`, a `DecimalFormat` and a `FloatFormat` are `Clone` and not `Copy`, with a bound or
without one, since a bound is an exact number on the heap.

Two formats are equal where their options are, as the accessors answer them, and not where they
read the same texts: a bound of `1` and one of `1.0` differ, and so do a size that narrows nothing
and none. A format built again from its accessors equals the first.

## The grammar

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

| Switch | Admits or refuses |
|---|---|
| `allow_plus_sign` | `+1` |
| `allow_leading_point` | `.5` |
| `allow_separators` | `1_000`, a `_` between two digits |
| `allow_radix_prefixes` | `0xFF`, `0o17`, `0b101` |
| `allow_special_values` | `.nan`, `.inf`, `.infinity` and the last two signed |
| `allow_leading_zeros` | `007`, `00.5` and `00/1` |
| `refuse_exponent` | refuses `1e3`: the text ends before its exponent |

Every switch is off until it is set, which is `NumberGrammar::JSON`. Beside `parse`, a grammar reads
two forms that no `number` is, whatever its switches: `parse_rational` and `parse_complex`. A
complex number may be a real part alone, so `42` is one. A rational and a complex number hold no
special value, nor does a hexadecimal float: one whole is refused as `Nan` or `Infinity`, or as
`SpecialValue` with `allow_special_values`. A denominator of zeros alone is refused at the
character after the `/`.

Three bounds on digits hold `parse`, `scan` and the typed reads, each of 1 to 1,024 digits:
`max_integer_digits`, of the integer part of a number; `max_decimal_integer_digits`, of the integer
part of a decimal, which is `max_integer_digits` where it is not set and is at most it; and
`max_fraction_digits`. A text past one is refused as `Character` at the first digit past it.

`form.to::<T>()` reads a form to an `i64`, a `u64`, an `f64`, an `f32`, a `BigInt` or a
`BigDecimal`, as the format of no option reads its text.

## A float

An `f64` and an `f32` are the nearest to the exact value of the text, ties to even, each rounded
once: a format's `width`, binary64 unless it is set, says which. `read` answers the width's value
as an `f64`, and `read_f32` an `f32`, of a format of binary64 where an `f32` holds the value
exactly, and otherwise `Limit::Width`.

The nearest may be an infinity, as `1e999` is to an `f64`, or a zero, as of `1e-999`. A finite
text that rounds to an infinity is refused as the constraint `RefuseOverflow` where the grammar
reads no special value, since such a format answers no infinity, or where `refuse_overflow` is set.
That option changes no zero, and no text that says `.inf`.

```rust
use ltr8_number::{FloatFormat, NumberGrammar, Width};

assert!(FloatFormat::STANDARD.read("1e999").is_err());

let yaml = NumberGrammar::builder().allow_special_values(true).build().unwrap();
let floats = FloatFormat::builder().grammar(yaml).build().unwrap();
assert_eq!(floats.read("1e999"), Ok(f64::INFINITY));
let finite = FloatFormat::builder().grammar(yaml).refuse_overflow(true).build().unwrap();
assert!(finite.read("1e999").is_err());

let single = FloatFormat::builder().width(Width::Binary32).build().unwrap();
assert_eq!(single.read_f32("0.1"), Ok(0.1f32));
assert!(single.read("1e39").is_err()); // past the greatest f32

// A hexadecimal float is no number, and has reads of its own.
assert_eq!(FloatFormat::STANDARD.read_hex_float("0x1.8p3"), Ok(12.0));
assert!(FloatFormat::STANDARD.read("0x1.8p3").is_err());
```

A bound is rounded once to the width where the format is made, and judges the float read; the step
judges the text's exact value. A bound that rounds to an infinity makes no format, nor do bounds
with no float of the width between them, nor a step with no multiple whose float is between them.
An infinity read breaks the bound on its side, and is no multiple. `.nan` is refused as `Nan` where
any bound or the step is set. A hexadecimal float that rounds to an infinity is refused whatever
`refuse_overflow` is.

The library reads to a binary64 and to a binary32, and to no other format of IEEE 754. A binary128
and a binary256 are not supported: both are rare in data interchange, and none of the languages
the library is written in has a stable built-in type for either. In place of them, the form of a
number holds its text whole, whatever its exponent, and its exact decimal covers a binary128's
range.

## What it refuses

A read or a write that refuses gives a `NumberParserError`, which holds nothing of the text or of
the value, so it is safe to log. It is one of these kinds:

| Kind | What it holds |
|---|---|
| `Syntax` | a `reason`, and an `index` in bytes |
| `Length` | `MinLength` or `MaxLength`, the `bound` in code points, and the `count` of the text's code points; of an integer of more digits written out than `max_length`, no count |
| `Size` | the `bits` and the signedness of a format's size that the integer is outside |
| `Constraint` | the bound broken, `Min`, `ExclusiveMin`, `Max`, `ExclusiveMax` or `MultipleOf`, or `RefuseOverflow`; the bound itself is the format's to ask |
| `MaxIntegerDigits` | a `DecimalWriter`'s `max_integer_digits`, which the value has more integer digits than |
| `Limit` | the `limit` passed, a bound no option moves, its `bound` as an `i64`, and an `index`, which `Exponent` has none of |
| `Unwritable` | an `f64` given to a format of binary32 that no `f32` holds, `Width` |

| `Reason` | What is wrong |
|---|---|
| `Character` | a character no text of the form continues with, or a digit past a bound on digits |
| `End` | the text ends before its form is complete: `-`, `1.`, `0x` |
| `Decimal` | a decimal read to an integer, at its point, or at its exponent where it has none |
| `SpecialValue` | `.nan` or an infinity read to a type that has none |
| `Nan` | `.nan` where the grammar reads no special value, or to a float under a bound or a step |
| `Infinity` | an infinity where the grammar reads no special value |

| `Limit` | What is past | `bound` |
|---|---|---|
| `Range` | an integer an `i64` or a `u64` does not hold, at its index 0 | `i64::MIN` or `i64::MAX`; of a `u64`, 0, or -1, the raw bits of `u64::MAX` |
| `Exponent` | a `BigDecimal` whose leading digit's power of ten is outside decimal128's | -6,176 or 6,144 |
| `Width` | a value read to an `f32` from a format of binary64 that no `f32` holds | 32 |

A refusal comes in this order: the text's length; its form; a special value; a decimal read to an
integer; the size; the value's own limit; the bounds, the lower first; and the step. A minor
version may add a kind, a reason, a limit or a constraint, and a member to `NumberForm`; a caller
that matches every one keeps a default arm. Options that make no grammar, no format and no writer,
such as a `min` above the `max`, are a `BuildError` when it is built.

A size, `IntegerSize::signed(bits)` or `IntegerSize::unsigned(bits)` of 1 to 3,401 bits, holds an
integer, or a decimal's or a float's value, within the integers of that many bits. It is judged
where the format is made: a bound outside it makes no format, and of a decimal and a float that is
all it does.

### How long a text may be

| What is read | Default | At most | Counted in |
|---|---|---|---|
| A number, rational, complex number or hexadecimal float | 128 | 1,024 | code points of the text |
| The exact value of a `BigInt` | 128 | 1,024 | digits of the value written out with no exponent, its sign and its point aside |

An exponent makes a long integer of a short text. `1e127` has 128 digits written out and is read
by a format of `allow_integral_decimals`, and `1e128` is refused. An `i64`, a `u64`, an `f64`, an
`f32` and an integer in base 16, 8 or 2 are held to the length of the text alone.

A `BigDecimal` is held to a size instead, IEEE 754 decimal128's exponents. The power of ten of a
value's leading digit lies from -6,176 to 6,144, subnormals included, and a value past either end
is refused as `Limit::Exponent`, whatever the length. So `1e200`, `1e1024` and `1e-6176` are read
at the default length, and `1e6145` and `1e-6177` are not. It is judged from the text's digits and
exponent, before the value is made, after the length and before the bounds and the step, so an
exponent of any size costs nothing. A zero is read whatever its exponent, with a scale of 0 to
6,176: `0e9` is read as 0, `0.00` keeps its scale of 2, and `0e-9999` has a scale of 6,176.

These limits are this library's and no standard's, but for the exponent's, which is decimal128's.
Every integer of 256 bits fits the default, in decimal or hexadecimal, separators and all. A
grammar takes a longer text, up to 1,024:

```rust
use ltr8_number::{Constraint, IntegerFormat, NumberGrammar, NumberParserError};

let digits = "9".repeat(617);
let long = NumberGrammar::builder().max_length(1000).build().unwrap();
let integers = IntegerFormat::builder().grammar(long).build().unwrap();
assert!(integers.read(&digits).is_ok());

let refusal = NumberGrammar::JSON.parse(&digits).unwrap_err();
assert_eq!(
    refusal.to_string(),
    "the text is 617 code points, longer than max_length, 128 code points"
);
assert!(matches!(
    refusal,
    NumberParserError::Length { constraint: Constraint::MaxLength, count: Some(617), .. }
));
```

The library does not read a text past 1,024 code points, which takes a reader of one's own. The
limit bounds the work that a text and its value cost. A `max` bounds the value.

A text past the limit is refused before any of it is read as a number, so it may be one or not.
Each maximal subpart of ill-formed UTF-8 counts one, so `E2 82` is one and `ED A0 80` is three, as
ltr8-unicode-units counts them. `scan` holds no length, since it makes nothing and takes time in
line with the text. `min_length` refuses a shorter text in the same way, and one above 128 needs a
`max_length` beside it. A write is held to them too, of the text it would write.

A bound or a `multiple_of` has at most 1,024 digits, and a power of ten of -8,192 to 8,192.

## From 1.0

The parser is gone; each read is a call on a format, and each format writes.

| 1.0 | Now |
|---|---|
| `NumberParser::new(grammar)`, `NumberParser::builder(grammar)` and `NumberParserBuilder` | `IntegerFormat`, `DecimalFormat` or `FloatFormat`, each `::builder().grammar(grammar)`, and its `...FormatBuilder` |
| `parser.parse::<i64>(text)`, `::<BigInt>`, `::<BigDecimal>`, `::<f64>`, `::<f32>` | `integers.read_i64(text)`, `integers.read(text)`, `decimals.read(text)`, `floats.read(text)`, `floats.read_f32(text)` of a format of `Width::Binary32` |
| `parser.parse_hex_float(text)`, `parser.parse_hex_float32(text)` | `floats.read_hex_float(text)`, and `read_hex_float32` of a format of `Width::Binary32` |
| `.refuse_overflow(true)` of a parser | the same of a `FloatFormat`; a text that rounds to an infinity is now refused too where the grammar reads no special value, and always by `read_hex_float` |
| `.allow_integral_decimals(true)` of a parser | the same of an `IntegerFormat` |
| a bound on a float judging the exact value | a bound rounded once to the width, judging the float; the step still judges the exact value |
| `.min_length(n)`, `.max_length(n)` of a `usize` | the same of a `u64` |
| `Constraint { constraint: MinLength or MaxLength, bound: Some(n), digits }` | `Length { constraint, count, bound: n }`, with no count of an integer's digits |
| `Constraint { constraint, bound: None, digits: false }` of a bound or `RefuseOverflow` | `Constraint { constraint }` |
| `Limit::Range` of an `i64` | the same, and of a `u64` a bound of 0 or -1 |
| `ComplexForm::imaginary()`, a `&str` | an `Option<&str>`, since a real alone is a complex number |
| `parse_rational` and `parse_complex` of a special value, `Character` | `Nan`, `Infinity` or `SpecialValue` at 0 |
| `.nan` or an infinity where the grammar reads none, `Character` | `Nan` or `Infinity` at its start |
| `float_text` of an infinity, `+.inf` | `.inf` |
| `.ok()` of a read | `try_read` and the other `try_` reads, which make no error |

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
installs it. The suite is read from the hub at the commit the script pins, by the reader of case
format version 3 that the Rust ports share (`tests/reader/`), which needs git, and Python 3.13 or
later for the hub's tool: `python3`, or the one `LTR8_HUB_TOOLS_PYTHON` names.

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
include numbers. It knows nothing of TSON and is useful without it. This port was written from the
hub's documents, [`docs/surface.md`](https://github.com/ltr8-io/ltr8-number/blob/main/docs/surface.md)
and the contract of its conformance suite,
[`conformance/cases/README.md`](https://github.com/ltr8-io/ltr8-number/blob/main/conformance/cases/README.md),
and from RFC 8259; its tests ask it every case of that suite.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see
[LICENSE](https://github.com/ltr8-io/ltr8-number-rust/blob/main/LICENSE).
