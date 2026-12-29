# ltr8-number — a number's text and its value

A Rust library that reads a number's text in full and gives its exact value, and writes a number's
text: RFC 8259's `number`, and the forms other standards define.

`src/grammar.rs` holds the options of a grammar and its reads, `src/scanner.rs` the rules, a method
each, and `src/forms.rs` what they read and its values. `src/format.rs` holds the formats of an
integer, a decimal and a float, `src/terms.rs` those of a rational and a complex number,
`src/bounds.rs` their sizes, bounds and steps, and `src/writer.rs` the `DecimalWriter`.
`src/spell.rs` spells a written text on the stack, and `src/sink.rs` is what a write appends to.
`src/read.rs` holds the types read to, `src/exact.rs` the judging of an exact value, and
`src/rounding.rs` the rounding of a significand of base 2, 8 or 16.

`README.md` is the account a consumer reads.

This repository is the Rust port of the ltr8-number project, one library in several languages,
managed from its hub, `../ltr8-number`
([ltr8-io/ltr8-number](https://github.com/ltr8-io/ltr8-number)). The hub holds what every port
shares:

- the issues, for every port: this repository takes none and keeps no list of outstanding work;
- `conformance/` — the suite that says the ports agree;
- `docs/surface.md` — each question's name in each language;
- `docs/differences.md` — the differences that are deliberate;
- `docs/releasing.md` — the rules every release keeps.

Five rules are the project's:

- **No port is the reference.** Where two ports differ is settled by the standard that defines
  the form, and never by what another port answers. What the hub does not answer is asked there.
- **The value's type is the language's, where it has one**, `i64`, `f64` and `f32`. Rust has none
  for an integer of any size or for an exact decimal, so those are `bigdecimal`'s `BigDecimal` and
  the `BigInt` it uses. The library reads the text itself, and uses another's parser only to make a
  value of text it has already judged.
- **A read refuses with a typed error** that carries a stable reason and an index, or the option
  broken. They are the contract between ports; the message is this port's own. No read panics.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-number#N` and never close: an issue that names ports is closed at the hub, when
  its fix is released in every port it names. No issue is opened here, and no pull request is
  taken from outside the project (`CONTRIBUTING.md`): a change is made in every port at once.
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-references.sh    # the hub's suite, at its pinned commit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action is used but the checkout and the
Python of the hub's tool. A toolchain is named on the command line to run another than the default:
`cargo +1.85 test`.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_NUMBER` names another checkout of the hub, so that the port is tested on a change to the
suite before the pin moves; a checkout at another commit than the pin, or changed from its commit,
is a fault and skips nothing.

The suite's reader is `tests/reader/`, the reader of case format version 3 that every Rust port
shares: its files are the same bytes in each, name no library, and are copied, never edited here
alone. `tests/hub/adapter.rs` is this port's adapter, the one file of the reader that names the
library, and `tests/hub/counts.rs` the figures of a run at the pin, which the run holds exactly;
`LTR8_WRITE_COUNTS=<file> cargo test --test hub` writes them after a change. The test `hub` has a
runner of its own, which runs every test or none: a filter, `--skip`, `--exact` and `--ignored` fail
the run. So `cargo test <filter>` fails, at the target `hub`, whatever the filter matches elsewhere;
a filter is given to one target, as `cargo test --lib <filter>` or `cargo test --test <name>
<filter>`. Its tests plant wrong answers in the port's answers, in the README and, through the
hub's own tool (`conformance/tools/ltr8cases.py plant`), in a copy of the suite, and fail unless the
reader fails; and each hold of the reader, turned off by its name, is proved by a plant that passes
only then (`each_hold_turned_off_lets_a_plant_pass`). The hub's tool runs on the Python that
`LTR8_HUB_TOOLS_PYTHON` names, or `python3`, which must be 3.13 or later; an older one fails the
tests that ask it. A copy is made under the temporary directory, which `TMPDIR` names. The tests
build at `opt-level = 1`, by `[profile.test]` in `Cargo.toml`, which changes no build that a
dependent of the crate makes; the test `hub` takes about 40 seconds on two threads.

`Cargo.lock` is committed, so that a dependency's new version breaks no build here. A change moves
it. Those who use the library resolve their own.

## A change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. A commit to a branch waits for nothing. A pull request of code
is reviewed by someone who did not write it. Whoever writes a change does not merge it.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases.
2. **A fix's test fails without the fix.** Undo the change in the working tree, run the new test,
   watch it fail, restore.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change.
5. **Each invariant below still names the test that holds it.**
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-number#N`, where the hub has an issue, then the co-author
line. CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together under the hub's
`docs/releasing.md`; a patch is this port's alone.

1. A pull request, `release/<version>`, sets `version` in `Cargo.toml` and `Cargo.lock`, removes
   `publish = false`, gives `CHANGELOG.md`'s `## Unreleased` section its version and day, and takes
   from the README that nothing is released, with the install line in its place.
2. It is merged, and CI is green for its merge commit on `main`, matched by SHA:
   `gh run list --commit <sha>`. On the owner's word that commit is tagged `v<version>`.
3. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
4. From the tagged merge commit, the owner runs `cargo publish --locked` by hand with a token of
   their own. crates.io has no pending publisher, so the first version cannot be published by a
   workflow, and nothing but publishing takes the name.
5. Trusted publishing and `release.yml`, on a pushed tag `v*`, follow for the second version, as
   `docs/port-setup.md` of ltr8-io-standards lists under Rust, Release.

## Conventions

- `ltr8-unicode-units` 1.0 and `bigdecimal` are the runtime dependencies, `bigdecimal` with its
  default features off. ltr8-unicode-units, with its default `alloc`
  feature, which this crate keeps, declares `extern crate alloc` (ltr8-io/ltr8-unicode-units#30),
  so the crate needs `alloc`, as this one already does. Dev-dependencies are few.
- No unsafe code, which `Cargo.toml` forbids, and no use of the standard library in `src/`.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  comment says what.
- A behaviour is pinned by a test that asserts results exactly.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite runs and passes, but the seven of `lone_surrogates`**, which the
  port declares it lacks: no text of Rust's holds one (`tests/hub`, Build). A member the suite
  cannot ask is named unasked in the adapter with the test of this port that holds it, and each
  such test fails when the member's answer is planted wrong.
- **The scanner is the hub's ABNF, a method a rule, and takes a byte only where some text has it
  there.** Where it stops is then a refusal's index. `tests/grammar.rs` reads the ABNF a second way
  and asks both of every short text.
- **A text of a length the grammar does not admit is refused before any of it is read**, by every
  read but `scan` (`tests/refusals.rs`, which holds the figures `README.md` states). A refusal of a
  length counts the text's code points, and a write's counts the text it would write
  (`an_index_is_of_the_range_and_a_count_of_its_code_points`).
- **A write is judged by the read of the text it would write**, and refuses with that read's error,
  its index into that text; a refused write leaves the sink as it was. The text is counted, and
  spelled on the stack only where the count is within the grammar's lengths, so no value of any
  size is written out to be refused (`tests/formats.rs`).
- **A check answers as its read or its write does, makes no error, and takes no heap** but for a
  step, and a bound or a size against a based integer past 128 bits (`tests/tie.rs`,
  `tests/allocations.rs`, and every case in `tests/hub`).
- **No read does work in proportion to an exponent.** A value is compared and its step judged on
  its digits and its power of ten, in `src/exact.rs`, and not by `BigDecimal`, some of whose
  operations write out the zeros (`no_text_runs_long`,
  `an_exponent_is_judged_from_the_text_and_costs_nothing`).
- **An exact decimal's size is its exponent, and an integer's is its digits written out.** A
  `BigDecimal` read holds the power of ten of a non-zero value's leading digit to decimal128's,
  subnormals included, -6,176 to 6,144, as `Limit::Exponent`, which no option moves and which
  has no index. It is judged from the text's digits and exponent before the value is made, after
  the length and before the bounds. A zero is read whatever its exponent, with a scale of 0 to
  6,176, since `bigdecimal` writes out the zeros of a zero (`tests/exponent.rs`, and
  `a_decimal_is_held_to_decimal128s_exponent` in `tests/values.rs`). A `BigInt` read keeps the
  grammar's `max_length` on its digits written out, counted before the value is made, and a form
  holds the limit of the grammar that read it for that
  (`a_length_is_128_code_points_by_default_and_1024_at_most`,
  `an_integer_keeps_its_limit_on_its_digits`). The widest values read are quick to compute with
  (`no_value_is_slow_to_compute_with`).
- **No text panics** (`no_text_panics`). Each `expect` in `src/` says what makes it so.
- **A bound of an integer or a decimal and every step judge the exact value of the text.** A float
  format's bounds are rounded once to its width where it is made, and judge the float read
  (`a_bound_and_a_step_judge_the_exact_value`,
  `a_hexadecimal_float_is_judged_by_its_exact_value`).
- **A float is written in its fewest digits, the nearest, and of two as near the even**, judged
  in integers on the stack where `{:e}` gives the odd of two; and a float format with a step is
  made only where a multiple of it rounds to a float within its rounded bounds, the range past the
  greatest float ending, not held, where a value rounds to the infinity. Each is held against an
  oracle of exact fractions of the test's own (`tests/oracle`).
- **Two formats are equal where their options are**, as the accessors answer them: a bound of `1`
  and of `1.0` differ (`every_type_is_send_and_sync_and_compared_by_value`).
- **A hexadecimal float's step is judged in powers of two**, never written out
  (`a_hexadecimal_float_is_judged_however_far_its_exponent`).
- **A read rounds once**, to an `f64` or an `f32`. The platform's parser rounds a decimal, and
  `src/rounding.rs` the rest (`tests/values.rs`).
- **A float read answers the nearest, which may be an infinity**, where the grammar reads special
  values and `refuse_overflow` is off; otherwise a finite text that rounds to one is refused, and
  `read_hex_float` always refuses it. A form has no option, so it answers the infinity
  (`an_overflow_is_an_infinity_until_it_is_refused`).
- **A hexadecimal float is no number**: `parse` refuses it to every type, and `read_hex_float` and
  `read_hex_float32` alone read it (`tests/grammar.rs`). No float is written as one.
- **`float128` and `float256` are not supported**, which is the project's decision. The README says
  so in the hub README's words.
- **A refusal holds nothing of the text**, so it is safe to log.
- **The errors and their enums are `#[non_exhaustive]`**, so that a new reason breaks no caller.
- **A grammar's options, a `RationalFormat`, a `ComplexFormat`, a `DecimalWriter` and each
  `STANDARD` work in a constant**, and a grammar's reads do not
  (`a_grammar_and_a_plain_format_are_constants`).
- **Every format, builder and error is `Send` and `Sync`**, asserted where it compiles
  (`every_type_is_send_and_sync_and_compared_by_value`).
- **`unsafe` is forbidden in `src/`**, and allowed in `tests/allocations.rs` alone, which wraps the
  system allocator to count.
- **`Cargo.toml` asks for the oldest `bigdecimal` that works.** `scripts/test-lowest.sh` runs the
  tests on it, with the oldest of what it brings.
