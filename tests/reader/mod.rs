//! The reader of case format version 3, shared by the Rust ports: every file of this directory is
//! the same in each, and names no library. A port mounts it as `reader` at its test crate's root,
//! beside an adapter of its own, which is the one place the library's names appear:
//!
//! ```text
//! #[path = "../reader/mod.rs"]
//! mod reader;
//! mod adapter;
//!
//! fn main() {
//!     reader::main(adapter::adapter);
//! }
//! ```
//!
//! Each hold has a name (`Plant::off`), and `each_hold_turned_off_lets_a_plant_pass` proves every
//! hold the port's suite consults: a plant that fails with it on passes with it off, or a case of
//! the suite fails. The holds, with the tests of `hub_tests` and `own_tests` that plant each:
//!
//! - Every answer is compared, of every entry point the case's shape requires, by exact figures:
//!   the answer's kind, the value, the verdict, the text as given, the value function
//!   (`each_entry_planted_wrong_fails`); the tally is the shape's, both ways
//!   (`each_entry_left_out_fails`, `the_figures_are_counted_from_the_cases`); the figures are the
//!   adapter's, exactly (`the_figures_of_the_adapter_are_held`). An unknown key is a fault.
//! - The README is read and not restated: its tables of names and the rows that give formats
//!   their names, both ways, its figures and the sections stated
//!   (`each_table_of_the_readme_is_held_both_ways`, `the_readme_s_figures_and_tables_are_read`);
//!   the pin is the checkout's commit, and another commit, none, or a change is a fault
//!   (`a_checkout_at_another_commit_or_none_is_a_fault`,
//!   `a_checkout_changed_from_its_commit_is_a_fault`, `the_pin_is_one_line_of_forty_hex`); a run
//!   of fewer tests fails (`the_runner_refuses_what_would_run_fewer_tests`).
//! - A refusal is held whole: the kind, the name, the index, the count, the bound, the crate's
//!   own type, the type and variant, no source, the fields its `Debug` holds, and the refusal of
//!   options (`each_figure_of_a_refusal_planted_wrong_fails`).
//! - A refusal holds nothing of the input, and its words are the crate's own: a message planted
//!   to hold the text, its octets in hexadecimal, a run of three of its octets, or a figure of the
//!   text fails, of a read and of a write; the `Debug` of each error is derived, and the surface
//!   is asked or set aside (`each_figure_of_a_refusal_planted_wrong_fails`,
//!   `each_hold_turned_off_lets_a_plant_pass`). A run the input shares with the words is the
//!   input's only where it moves with the input: the text is asked again with the run's digits
//!   and letters moved, and where the refusal is the same and its words are not, it is a fault.
//!   No list of the crate's words is stated: a reason's own digits, its letters, and a `Debug`'s
//!   field names and punctuation pass
//!   (`a_run_of_the_text_moving_with_it_fails_and_the_crate_s_words_pass`).
//! - A refusal's figures of the value, which `Said::figure` gives, are held to the adapter's
//!   `value_figures` of the case, both ways; a bound in another unit is a `Said::spelling`.
//! - A read by a value function states what the function is handed (`Handed`): the value alone,
//!   or the text given as well, held by identity; one that states nothing is a fault. The public
//!   functions of each type of the crate a read answers are stated in `value_members`, asked or
//!   unasked, and held to the type's source both ways; a format type that serves several formats
//!   is held once, of them all
//!   (`what_a_value_function_is_handed_and_a_value_s_figures_and_members_are_held`).
//! - A quiet read and a check build no error (`a_refusal_from_a_quiet_read_or_a_check_fails`).
//! - A spelling out of bounds, and the read back of what is written (`the_suite_passes`,
//!   `each_entry_planted_wrong_fails`).
//! - The hub's tool's plants each fail, a plant of a skipped case is not proved, the tool's note
//!   that it plants nothing of a kind is no plant, and the tool runs on a Python of 3.13
//!   (`each_plant_of_the_hub_s_tool_fails`, `the_hub_s_tool_planting_nothing_is_no_plant`,
//!   `the_hub_s_tool_runs_on_a_python_of_3_13`).
//! - A difference is held both ways (`a_difference_where_the_port_answers_as_the_hub_fails`).
//! - A range is read within a larger text, a character of four octets or octets of no UTF-8
//!   directly beside it, and its refusal's index counted from the range's start; and a write
//!   keeps its sink: the sink is kept, the text written, a refused write writes nothing, the
//!   sinks answer alike (`a_ranged_read_past_its_range_fails`, `each_write_planted_wrong_fails`);
//!   an index of another unit is mapped (`an_index_in_another_unit_is_mapped`).
//! - The check of a write agrees with the write (`each_entry_planted_wrong_fails`).
//! - A format is a value: `==` to one rebuilt from its accessors, and to `STANDARD`.
//! - What is not held is listed under `NOT HELD`, counted (`the_line_states_every_figure`).
//! - A library of no formats fits (`a_library_of_no_formats_fits`).
//!
//! The limits, which the run lists under `NOT HELD` where they arise: a section of the README the
//! adapter states as asking nothing; a read asked of no slice of a larger text; a default the
//! adapter states; a value or options no type of the host holds; a format of no
//! accessors, which no `==` is held of; a bound the port gives otherwise than the README, by the
//! adapter's statement; the adapter's function of a refusal's figures of the value; a member of
//! a value the adapter states unasked; a field of a type of another crate, read through its own
//! `Debug`; a `Debug` written by hand; and a run the input shares with a refusal's words where
//! every move of it changes the refusal, or that holds no digit or letter, which is counted.
//!
//! The members of a type a read answers are read from the crate's source by the reader's own
//! scanner (`surface.rs`), as the exports are: rustdoc's JSON is unstable and would need a
//! nightly toolchain, and a crate that lists a public API would be a new dependency. The scanner
//! reads each `impl` of the type and each `macro_rules!` that makes one, with comments and
//! strings blanked; it does not follow a `pub use` of another crate's methods or a trait's
//! methods, which the adapter states as the type's own where a read answers them.
//!
//! The suite's tests build at `opt-level = 1`, by the port's `[profile.test]`, which changes no
//! build of the crate that a dependent makes.

// The reader's types are of functions and tables, which a type alias would only hide; an answer's
// refusal is large, and made only where a case is refused.
#![allow(dead_code, clippy::type_complexity, clippy::result_large_err)]

pub mod adapter;
pub mod forms;
pub mod hub_tests;
pub mod json;
pub mod judge;
pub mod leak;
pub mod listing;
pub mod made_up;
#[path = "made_up/lib.rs"]
pub mod made_up_lib;
pub mod mutants;
pub mod own_tests;
pub mod readme;
pub mod run;
pub mod runner;
pub mod suite;
pub mod surface;
pub mod tool;

/// Runs the suite's tests of the hub, by the port's adapter, and the reader's own.
pub fn main(adapter: fn() -> adapter::Adapter) {
    let mut tests: Vec<runner::Test> = hub_tests::TESTS.to_vec();
    tests.extend(own_tests::TESTS.iter().copied());
    runner::main(&tests, adapter);
}
