# ltr8-number

`ltr8-number` is a Rust library that reads a number's text in full, against a grammar the caller
sets, and gives the number's form as written and its exact value. The grammar's plainest setting
reads exactly the `number` of [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259), JSON's.

It is the Rust port of the ltr8-number project, one library in several languages, whose hub is
[ltr8-io/ltr8-number](https://github.com/ltr8-io/ltr8-number). The documentation of the ltr8
libraries is published at https://ltr8.io.

Nothing is released yet, and the library is being written.

## Requirements

- Rust 1.85 or later. The library needs `alloc` and not the standard library.
- One dependency, [`bigdecimal`](https://crates.io/crates/bigdecimal), with the crates it brings.

## Building

```
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
```

The last builds for a target that has no standard library. `rustup target add thumbv7m-none-eabi`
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
