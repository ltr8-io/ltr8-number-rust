#!/usr/bin/env bash
#
# Runs the tests on the oldest dependencies that Cargo.toml admits. A program that uses this library
# may hold its own at any version from there, and Cargo.lock only ever tests the newest.
#
# num-bigint is at 0.4.2 and not 0.4.0, which bigdecimal admits: the two before it do not compile on
# a Rust that this library supports.
#
# It puts Cargo.lock back as it was.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

LOCK="$(mktemp)"
cp Cargo.lock "$LOCK"
trap 'cp "$LOCK" Cargo.lock; rm -f "$LOCK"' EXIT

# In this order, since each admits the older version of the next.
for oldest in ltr8-unicode-units@1.0.0 bigdecimal@0.4.7 num-bigint@0.4.2 num-integer@0.1.42 num-traits@0.2.11 libm@0.2.6; do
  cargo update --quiet "${oldest%@*}" --precise "${oldest#*@}"
done
cargo tree --locked --edges normal

cargo test --locked --test hub --test refusals --test values
