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

Nothing is released yet.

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

`parse` reads to an `i64`, an `f64`, a `BigInt` or a `BigDecimal`. Nothing is lost silently: a read
refuses what its type does not hold, and only an `f64` is rounded. A bound and a step judge the
exact value the text writes, never the `f64` it rounds to.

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
three forms that no `number` is, whatever its switches: `parse_hex_float`, `parse_rational` and
`parse_complex`. `parse_binary32` gives the nearest `f32`, rounded once from the exact value.

`form.to::<T>()` reads a form to the types that `parse` does, as a parser with no option reads its
text. A rational and a complex number are read to their parts as written, and to no value.

A `NumberGrammar` may be a constant, and so may a `NumberParser::new`. A parser with bounds is built
when the program runs, and a `LazyLock` holds one for the whole program.

## What it refuses

A read that refuses gives a `NumberError`, which is one of two:

| | What it holds |
|---|---|
| `Syntax` | a `reason`, and an `index` in bytes |
| `Constraint` | the `constraint`, which is the option broken, and for a length its `limit` |

| `Reason` | What is wrong |
|---|---|
| `Character` | a character no text of the form continues with |
| `End` | the text ends before its form is complete: `-`, `1.`, `0x` |
| `Decimal` | a decimal read to an integer |
| `SpecialValue` | `.nan` or an infinity read to a type that has none |
| `Range` | a value the type does not hold |

A grammar refuses with the first two only. These enums may gain a member, and so may `NumberForm`,
so a `match` has an arm for the rest. A refusal holds nothing of the text, so it is safe to log. To
ask only whether a text is a number, `.is_ok()` answers.

With `allow_integral_decimals`, a decimal whose value is an integer, `1.0` or `1e3`, is read to one.
Options that make no grammar or no parser, such as a `min` above the `max`, are a `BuildError` when
it is built.

### How long a text may be

| What is read | Default | At most | Counted in |
|---|---|---|---|
| A number, rational, complex number or hexadecimal float | 128 | 1,024 | UTF-8 bytes of the text |
| A `BigInt` read from a decimal, with `allow_integral_decimals` | 128 | 1,024 | UTF-8 bytes of the text, and then digits of the integer, those an exponent adds among them: `1e128` has 129 |

Both limits are this library's and no standard's. Every integer of 256 bits fits the default, in
decimal or hexadecimal, separators and all. A grammar takes a longer text, up to 1,024:

```rust
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{Constraint, NumberError, NumberGrammar, NumberParser};

let digits = "9".repeat(617);
let long = NumberGrammar::builder().max_length(1000).build().unwrap();
assert!(NumberParser::new(long).parse::<BigInt>(&digits).is_ok());

let refusal = NumberGrammar::JSON.parse(&digits).unwrap_err();
assert_eq!(refusal.to_string(), "the text is longer than max_length, 128 UTF-8 bytes");
assert!(matches!(
    refusal,
    NumberError::Constraint { constraint: Constraint::MaxLength, .. }
));
```

The library does not read a text past 1,024 bytes, which takes a parser of one's own. The limit
bounds the work a text costs and not its value, which `max` does.

A text past the limit is refused before any of it is read, so it may be a number or not. It is a
`Constraint`, and never the `Syntax` of a malformed text. `scan` holds no length, since it makes
nothing and takes time in line with the text. `min_length` refuses a shorter text in the same way,
and one above 128 needs a `max_length` beside it. Neither is on a text that is written: `float_text`
writes its value whole.

A bound or a `multiple_of` has at most 1,024 digits, and a power of ten of -8,192 to 8,192.

### A large exponent

No read does work in proportion to an exponent, but some of what `bigdecimal` does with the value
is, in time and in memory. `1e-20000000` is eleven bytes of text, and to add 1 to it took two
seconds. To add, subtract, take a remainder, round, hash, ask `is_integer` or convert to an integer
may write out every zero. A zero has an exponent too, as `0e-20000000` has.

**Bounds do not prevent it**: that text is within a `min` of 0 and a `max` of 100. A program that
computes with a `BigDecimal` of text it does not trust checks the scale first, against the greatest
it has a use for:

```rust
use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::{NumberGrammar, NumberParser};

fn price(text: &str) -> Option<BigDecimal> {
    let parser = NumberParser::builder(NumberGrammar::JSON).min(0).max(100).build().ok()?;
    let price: BigDecimal = parser.parse(text).ok()?;
    // The digits after the point, or below zero for the zeros before it.
    let scale = price.fractional_digit_count();
    (-30..=30).contains(&scale).then_some(price)
}

assert!(price("1.50").is_some());
assert!(price("1e-20000000").is_none());
assert!(price("0e-20000000").is_none());
```

## Requirements

- Rust 1.85 or later. The library needs `alloc` and not the standard library.
- One dependency, [`bigdecimal`](https://crates.io/crates/bigdecimal), with the crates it brings. It
  is exported as `ltr8_number::bigdecimal`, so that a program uses the version this library does.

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

Every port of the project answers the same questions, and the same version number means the same
answers in each, but for the
[differences the hub lists](https://github.com/ltr8-io/ltr8-number/blob/main/docs/differences.md).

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

Apache License 2.0; see [LICENSE](LICENSE).
