//! The hub's conformance suite, read by the shared reader of case format version 3 through this
//! port's adapter. The suite runs whole: its runner refuses a filter.

#[path = "../reader/mod.rs"]
mod reader;

mod adapter;

fn main() {
    reader::main(adapter::adapter);
}
