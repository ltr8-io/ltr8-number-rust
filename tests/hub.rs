//! The hub's conformance suite, which `scripts/fetch-references.sh` fetches.

use std::path::Path;

/// A suite that is not there fails. A test that skipped would pass with nothing asked.
#[test]
fn the_suite_is_fetched() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".references/hubs/ltr8-number/conformance/cases");
    let contract = std::fs::read_to_string(cases.join("README.md"))
        .unwrap_or_else(|e| panic!("{}: {e}: run scripts/fetch-references.sh", cases.display()));
    assert!(
        contract
            .lines()
            .any(|line| line == "The cases are written to version 2 of the case format.")
    );
}
