//! The reader's own tests, which need no hub of the port's: the runner, the shared files, the
//! pin, the README's tables, and a made-up library of no formats read through a made-up hub.

use std::fs;
use std::path::Path;

use super::adapter::Unit;
use super::adapter::{Answer, Member};
use super::made_up::{self, MadeUpHub};
use super::readme::{bound_of, figure, read_readme};
use super::run;
use super::runner::{Run, Test, asked};
use super::suite::{Plant, open_hub_at, pin_in};

/// Every test of the reader's own, by its name.
pub const TESTS: [Test; 36] = [
    own(
        "a_refusal_of_options_is_held_to_the_step_that_gave_it",
        a_refusal_of_options_is_held_to_the_step_that_gave_it,
    ),
    own(
        "a_long_refused_text_is_held_for_its_spellings_in_under_a_second",
        a_long_refused_text_is_held_for_its_spellings_in_under_a_second,
    ),
    own(
        "a_run_of_punctuation_no_text_without_it_gives_is_a_copy",
        a_run_of_punctuation_no_text_without_it_gives_is_a_copy,
    ),
    own(
        "the_functions_of_a_public_module_are_exports",
        the_functions_of_a_public_module_are_exports,
    ),
    own(
        "a_writer_s_reason_given_by_the_syntax_refusal_is_stated_so",
        a_writer_s_reason_given_by_the_syntax_refusal_is_stated_so,
    ),
    own(
        "the_value_s_own_writer_is_held_to_no_spelling_out_of_bounds",
        the_value_s_own_writer_is_held_to_no_spelling_out_of_bounds,
    ),
    own(
        "a_named_port_test_is_a_function_under_test",
        a_named_port_test_is_a_function_under_test,
    ),
    own(
        "a_format_of_no_entry_fails_unless_a_declaration_skips_it",
        a_format_of_no_entry_fails_unless_a_declaration_skips_it,
    ),
    own(
        "a_read_the_host_answers_is_stated_so",
        a_read_the_host_answers_is_stated_so,
    ),
    own(
        "a_port_of_no_write_or_quiet_read_is_held_on_the_made_up_library",
        a_port_of_no_write_or_quiet_read_is_held_on_the_made_up_library,
    ),
    own(
        "a_format_that_reads_no_text_is_asked_once_and_a_form_is_held_to_its_function",
        a_format_that_reads_no_text_is_asked_once_and_a_form_is_held_to_its_function,
    ),
    own(
        "a_case_that_asks_the_port_nothing_passes_not",
        a_case_that_asks_the_port_nothing_passes_not,
    ),
    own(
        "the_value_s_own_writer_is_held_to_no_refusal_of_a_text",
        the_value_s_own_writer_is_held_to_no_refusal_of_a_text,
    ),
    own(
        "the_standard_format_is_asked_and_not_unasked",
        the_standard_format_is_asked_and_not_unasked,
    ),
    own(
        "the_runner_refuses_what_would_run_fewer_tests",
        the_runner_refuses_what_would_run_fewer_tests,
    ),
    own(
        "the_shared_files_name_no_library",
        the_shared_files_name_no_library,
    ),
    own(
        "the_pin_is_one_line_of_forty_hex",
        the_pin_is_one_line_of_forty_hex,
    ),
    own(
        "the_readme_s_figures_and_tables_are_read",
        the_readme_s_figures_and_tables_are_read,
    ),
    own("a_library_of_no_formats_fits", a_library_of_no_formats_fits),
    own(
        "an_index_in_another_unit_is_mapped",
        an_index_in_another_unit_is_mapped,
    ),
    own(
        "the_made_up_hub_at_another_commit_is_a_fault",
        the_made_up_hub_at_another_commit_is_a_fault,
    ),
    own(
        "the_hub_s_tool_runs_on_a_python_of_3_13",
        the_hub_s_tool_runs_on_a_python_of_3_13,
    ),
    own(
        "each_spelling_of_the_text_in_a_refusal_fails",
        each_spelling_of_the_text_in_a_refusal_fails,
    ),
    own(
        "a_declaration_and_an_index_cell_are_held_both_ways",
        a_declaration_and_an_index_cell_are_held_both_ways,
    ),
    own(
        "a_type_a_macro_declares_is_held_in_its_rules",
        a_type_a_macro_declares_is_held_in_its_rules,
    ),
    own(
        "every_kind_of_asks_takes_each_form_of_call",
        every_kind_of_asks_takes_each_form_of_call,
    ),
    own(
        "a_variant_that_stands_for_a_name_is_held_one_to_one",
        a_variant_that_stands_for_a_name_is_held_one_to_one,
    ),
    own(
        "a_format_of_a_value_type_s_own_read_names_its_receiver",
        a_format_of_a_value_type_s_own_read_names_its_receiver,
    ),
    own(
        "a_count_that_breaks_no_length_fails",
        a_count_that_breaks_no_length_fails,
    ),
    own(
        "a_value_function_handed_a_part_of_the_text_or_none_is_held",
        a_value_function_handed_a_part_of_the_text_or_none_is_held,
    ),
    own(
        "the_holds_proved_on_the_made_up_library_are_proved",
        the_holds_proved_on_the_made_up_library_are_proved,
    ),
    own(
        "a_read_of_a_form_and_a_read_of_its_value_are_held_apart",
        a_read_of_a_form_and_a_read_of_its_value_are_held_apart,
    ),
    own(
        "an_entry_is_held_by_the_form_of_its_text",
        an_entry_is_held_by_the_form_of_its_text,
    ),
    own(
        "an_answer_is_compared_by_its_type_first",
        an_answer_is_compared_by_its_type_first,
    ),
    own(
        "a_run_of_the_text_moving_with_it_fails_and_the_crate_s_words_pass",
        a_run_of_the_text_moving_with_it_fails_and_the_crate_s_words_pass,
    ),
    own(
        "what_a_value_function_is_handed_and_a_value_s_figures_and_members_are_held",
        what_a_value_function_is_handed_and_a_value_s_figures_and_members_are_held,
    ),
];

const fn own(name: &'static str, run: fn()) -> Test {
    Test {
        name,
        run: Run::Own(run),
    }
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// A filter, `--skip`, `--exact`, `--ignored` and `--include-ignored` each refuse the run; the
/// harness's other arguments are read.
pub fn the_runner_refuses_what_would_run_fewer_tests() {
    for words in [
        &["the_suite_passes"][..],
        &["--skip", "the_suite_passes"],
        &["--exact", "the_suite_passes"],
        &["--ignored"],
        &["--include-ignored"],
        &["--test-threads", "2", "suite"],
    ] {
        assert!(asked(&args(words)).is_err(), "{words:?} was taken");
    }
    let taken = asked(&args(&[
        "--test-threads=3",
        "-q",
        "--nocapture",
        "--color",
        "never",
    ]));
    let taken = taken.expect("the harness's arguments");
    assert_eq!((taken.threads, taken.quiet, taken.list), (3, true, false));
    assert!(asked(&args(&["--test-threads", "0"])).is_err());
    assert!(asked(&args(&["--list"])).expect("a list").list);
    assert!(asked(&args(&["--shuffle", "--shuffle-seed", "7"])).is_ok());
}

/// The words no shared file holds: each library's name, in each case and spelling a port gives
/// it, and words of their types. Each is given in two parts, so that this file holds none.
const LIBRARY_WORDS: [[&str; 2]; 19] = [
    ["date", "time"],
    ["date_", "time"],
    ["epoch", "_seconds"],
    ["uu", "id"],
    ["json", "pointer"],
    ["ire", "gex"],
    ["unicode", "-identifier"],
    ["unicode", "_identifier"],
    ["unicode", "-units"],
    ["unicode", "_units"],
    ["structured", "fields"],
    ["ltr8-", "bytes"],
    ["ltr8_", "bytes"],
    ["ltr8-", "http"],
    ["ltr8_", "http"],
    ["ltr8-", "internet"],
    ["ltr8_", "internet"],
    ["ltr8-", "number"],
    ["ltr8_", "number"],
];

/// Every shared file is ASCII, of lines of at most 100 columns, and names no library; the made-up
/// library's directory is the reader's own. The files are those of `tests/reader`.
pub fn the_shared_files_name_no_library() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reader");
    let mut files = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            let entries = fs::read_dir(&path).expect("the shared files");
            stack.extend(entries.filter_map(Result::ok).map(|e| e.path()));
        } else {
            files.push(path);
        }
    }
    files.sort();
    let words: Vec<String> = LIBRARY_WORDS.iter().map(|w| w.concat()).collect();
    let mut faults = Vec::new();
    for path in &files {
        let name = path
            .strip_prefix(&dir)
            .unwrap_or(path)
            .display()
            .to_string();
        let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{name}: {e}"));
        for (n, line) in text.lines().enumerate() {
            if !line.is_ascii() {
                faults.push(format!("{name}:{}: a character outside ASCII", n + 1));
            }
            if line.chars().count() > 100 {
                faults.push(format!("{name}:{}: past 100 columns", n + 1));
            }
            let lower = line.to_ascii_lowercase();
            for word in &words {
                if lower.contains(word.as_str()) {
                    faults.push(format!("{name}:{}: the library word {word}", n + 1));
                }
            }
        }
    }
    println!("the shared files: {}", files.len());
    for path in &files {
        println!(
            "    tests/reader/{}",
            path.strip_prefix(&dir).unwrap_or(path).display()
        );
    }
    assert!(faults.is_empty(), "the shared files: {faults:#?}");
    assert!(files.len() > 10, "too few shared files: {files:?}");
}

/// The pin is the one line `NAME="<40 hex>"` of a script, by any name a port gives its line;
/// none, two, a short one and one of another name are each refused.
pub fn the_pin_is_one_line_of_forty_hex() {
    let pin = "0123456789abcdef0123456789abcdef01234567";
    let script = format!("#!/bin/sh\nset -eu\nNAME_PIN=\"{pin}\"\nOTHER_PIN=\"{pin}\"\n");
    assert_eq!(pin_in(&script, "fetch.sh", "NAME_PIN").as_deref(), Ok(pin));
    assert_eq!(pin_in(&script, "fetch.sh", "OTHER_PIN").as_deref(), Ok(pin));
    let upper = script.replace("abcdef", "ABCDEF");
    assert_eq!(pin_in(&upper, "fetch.sh", "NAME_PIN").as_deref(), Ok(pin));
    let two = format!("{script}NAME_PIN=\"{pin}\"\n");
    for (text, name) in [
        (script.as_str(), "HUB_PIN"),
        (two.as_str(), "NAME_PIN"),
        ("NAME_PIN=\"0123\"\n", "NAME_PIN"),
        (
            "NAME_PIN=0123456789abcdef0123456789abcdef01234567\n",
            "NAME_PIN",
        ),
        (
            "  NAME_PIN=\"0123456789abcdef0123456789abcdef01234567\"\n",
            "NAME_PIN",
        ),
    ] {
        assert!(
            pin_in(text, "fetch.sh", name).is_err(),
            "{text:?} gave a pin of {name}"
        );
    }
}

/// A figure is read as the hub's tool reads it, `128 MiB` among them; a limit's bound, a table of
/// one row, and two tables under one heading are read.
pub fn the_readme_s_figures_and_tables_are_read() {
    assert_eq!(figure("128 MiB"), Some(128 * 1024 * 1024));
    assert_eq!(figure("16 MiB"), Some(16 * 1024 * 1024));
    assert_eq!(figure("64 KiB"), Some(64 * 1024));
    assert_eq!(figure("1,481"), Some(1481));
    assert_eq!(figure("6,932"), Some(6932));
    for wrong in ["1,48", "", "12 GiB", "a", "1,4811", ",481"] {
        assert_eq!(figure(wrong), None, "{wrong:?} was read");
    }
    assert_eq!(
        bound_of("2^63 - 1"),
        Some((i128::from(i64::MAX), i128::from(i64::MAX)))
    );
    assert_eq!(
        bound_of("-2^31 to 2^31 - 1"),
        Some((-(1 << 31), (1 << 31) - 1))
    );
    assert_eq!(bound_of("nine digits"), Some((9, 9)));
    let one_row = made_up::README.replace(
        "| `NOT_UTF8_START` | `utf8-text` | an octet begins no sequence | that octet |\n\
         | `TRUNCATED` | `utf8-text` | the octets end inside a sequence | the sequence's first \
         octet |\n",
        "",
    )
    .replace(
        "| `NOT_DIGIT` | `octet` | a character that is no digit, or no character | that character, \
         or 0 |\n\
         | `ABOVE_255` | `octet` | digits of a number above 255 | 0 |\n",
        "",
    );
    let readme = read_readme(Some(&one_row)).expect("a README of a table of one row");
    assert_eq!(
        readme.tabled["reason"].iter().collect::<Vec<_>>(),
        ["DIGIT"]
    );
    let two_tables = made_up::README.replace(
        "| `DIGIT` | `digit-free` | a digit, where the text is to hold none | that character |\n",
        "\nAnd of the other function:\n\n| Reason | Format | What is wrong | `index` |\n\
         |---|---|---|---|\n\
         | `DIGIT` | `digit-free` | a digit, where the text is to hold none | that character |\n",
    );
    assert_ne!(two_tables, made_up::README);
    let readme = read_readme(Some(&two_tables)).expect("a README of two tables under a heading");
    let reasons: Vec<&String> = readme.tabled["reason"].iter().collect();
    assert_eq!(
        reasons,
        [
            "ABOVE_255",
            "DIGIT",
            "NOT_DIGIT",
            "NOT_UTF8_START",
            "TRUNCATED"
        ]
    );
    let total = made_up::README.replace("| Total | 16 |", "| Total | 17 |");
    assert!(
        read_readme(Some(&total)).is_err(),
        "a total the rows do not sum to was read"
    );
}

/// A library of no formats, whose functions are its formats, is read whole through a made-up hub
/// and passes: its README of no limit and no writer's reason, its cases of counts, booleans,
/// texts and refusals, and its functions held as the crate's exports.
pub fn a_library_of_no_formats_fits() {
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    println!("{}", line.text());
    assert!(line.ok(), "the made-up hub: {}", line.text());
    assert_eq!((line.cases, line.run, line.passed), (16, 16, 16));
}

/// The index a port counts in UTF-16 units, stated so, is mapped to the hub's code points; the
/// same index stated in octets, or in code points, fails the case whose text holds a character
/// above U+FFFF before it.
pub fn an_index_in_another_unit_is_mapped() {
    let hub = MadeUpHub::new(None);
    for wrong in [Unit::Octets, Unit::CodePoints] {
        let adapter = made_up::adapter(&hub, wrong);
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        let line = run::run(&opened, false);
        assert!(
            line.failed.contains_key("refusals.digit-free.1"),
            "the index stated in {wrong:?} passed: {}",
            line.text()
        );
    }
}

/// The made-up hub, its README changed after its commit, or its checkout at another commit than
/// the made-up port's pin, is a fault, and skips nothing.
pub fn the_made_up_hub_at_another_commit_is_a_fault() {
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let readme = hub.root().join("conformance/cases/README.md");
    fs::write(&readme, format!("{}\n", made_up::README)).expect("the README");
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    assert!(
        !opened.faults.is_empty(),
        "a changed checkout gave no fault"
    );
    let other = MadeUpHub::new(Some(
        &made_up::README.replace("made-up library", "made-up library of another commit"),
    ));
    let opened = open_hub_at(&adapter, &other.root(), Plant::default(), None);
    assert!(
        opened
            .faults
            .iter()
            .any(|f| f.contains(", and the pin is ")),
        "another commit gave {:?}",
        opened.faults
    );
}

/// The hub's tool runs on the Python the variable names, or `python3`; one older than 3.13 is
/// refused, so that a test that asks the tool fails and skips nothing.
pub fn the_hub_s_tool_runs_on_a_python_of_3_13() {
    let python = super::tool::python().unwrap_or_else(|why| panic!("{why}"));
    assert!(!python.is_empty());
    let dir = super::tool::TempDir::new("old-python");
    let old = dir.path.join("python");
    fs::write(&old, "#!/bin/sh\necho 3.12\n").expect("an old python");
    let made = std::process::Command::new("chmod")
        .arg("755")
        .arg(&old)
        .status();
    assert!(made.is_ok_and(|s| s.success()));
    let refused = super::tool::python_named(Some(old.to_string_lossy().into_owned()));
    assert!(
        refused.is_err_and(|why| why.contains("3.13")),
        "a Python of 3.12 was taken"
    );
}

/// The made-up hub's run, under a plant, as the faults and the failed cases' words.
fn made_up_run(plant: Plant) -> Vec<String> {
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), plant, None);
    let line = run::run(&opened, false);
    let mut out = line.faults.clone();
    for (id, words) in &line.failed {
        out.extend(words.iter().map(|w| format!("{id}: {w}")));
    }
    out
}

/// The made-up hub's cases share runs with the crate's fixed words, a reason's digits (`255` of
/// `Over255` in `2550`), a reason's letters (`Digit` in `Digit 7`) and a `Debug`'s field names
/// and punctuation (`, digit: 5 }`), of reads and of a write, and pass whole: no false leak. A
/// run of three code points of the text planted in a refusal's words, which moves with the
/// text, fails a read and a write; and a write's refusal planted with the text whole fails.
pub fn a_run_of_the_text_moving_with_it_fails_and_the_crate_s_words_pass() {
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    assert!(line.ok(), "the made-up hub: {}", line.text());
    for (format, note) in [
        (
            "octet",
            ": a run of the input in its words, the crate's own",
        ),
        (
            "digit-free",
            ": a run of the input in its words, the crate's own",
        ),
        ("digit-free", ": held by an altered write"),
    ] {
        assert!(
            made_up::COUNTS
                .asked
                .iter()
                .any(|(n, k)| *n == format!("{format}{note}") && *k > 0),
            "the made-up hub's counts state no {format}{note}"
        );
    }
    let planted = made_up_run(Plant {
        leak_run: true,
        ..Plant::default()
    });
    for (id, entry) in [
        ("octets.octet.2", "read(str)"),
        ("refusals.digit-free.3", "digit_free(str)"),
        ("refusals.digit-free.4", "write_digit_free(a str, String)"),
    ] {
        assert!(
            planted
                .iter()
                .any(|f| f.starts_with(id) && f.contains(entry) && f.contains("moves with it")),
            "a run of the text in the words of {entry} passed {id}: {planted:#?}"
        );
    }
    let planted = made_up_run(Plant {
        leak: true,
        ..Plant::default()
    });
    assert!(
        planted
            .iter()
            .any(|f| f.contains("write_digit_free(a str, String)")),
        "a write's refusal holding the text passed: {planted:#?}"
    );
    // Three marks of the grammar's punctuation from the input, whose moving changes the reason.
    let planted = made_up_run(Plant {
        leak_punctuation: true,
        ..Plant::default()
    });
    assert!(
        planted
            .iter()
            .any(|f| f.starts_with("refusals.digit-free.5")
                && f.contains("digit_free(str)")
                && f.contains("moves with it")),
        "a run of the input's punctuation in the words passed: {planted:#?}"
    );
}

/// A read by a value function hands what its adapter states, by identity where it hands the
/// text: a copy of the text fails, and a read that states nothing is a fault. A refusal's figure
/// of the value is held to the adapter's function of the case, both ways. The public methods of
/// a type a read answers are each stated, asked or unasked, both ways. A ranged read's index
/// counted from the larger text's start fails.
pub fn what_a_value_function_is_handed_and_a_value_s_figures_and_members_are_held() {
    let copied = made_up_run(Plant {
        handed_copy: true,
        ..Plant::default()
    });
    assert!(
        copied
            .iter()
            .any(|f| f.contains("letters_with") && f.contains("and not the text given")),
        "a value function handed a copy of the text passed: {copied:#?}"
    );
    let unstated = made_up_run(Plant {
        handed_unstated: true,
        ..Plant::default()
    });
    assert!(
        unstated
            .iter()
            .any(|f| f.contains("letters_with") && f.contains("states not what the function")),
        "a read by a value function stating nothing passed: {unstated:#?}"
    );
    let figure = made_up_run(Plant {
        answer: Some(Box::new(|_, answer| {
            if let Answer::Refused(port) = answer {
                if let Some(d) = port.said.figures.get_mut("digit") {
                    *d = serde_json::json!(d.as_u64().unwrap_or(0) + 1);
                }
            }
        })),
        ..Plant::default()
    });
    assert!(
        figure
            .iter()
            .any(|f| f.starts_with("refusals.digit-free") && f.contains("of the value")),
        "a figure of the value planted wrong passed: {figure:#?}"
    );
    let added = made_up_run(Plant {
        answer: Some(Box::new(|_, answer| {
            if let Answer::Refused(port) = answer {
                port.said
                    .figures
                    .insert("planted".into(), serde_json::json!(1));
            }
        })),
        ..Plant::default()
    });
    assert!(
        added
            .iter()
            .any(|f| f.starts_with("octets.octet") && f.contains("of the value")),
        "a figure of the value no case computes passed: {added:#?}"
    );
    let ranged = made_up_run(Plant {
        index_from_buffer: true,
        ..Plant::default()
    });
    assert!(
        ranged
            .iter()
            .any(|f| f.starts_with("refusals.digit-free.1") && f.contains("a range of a str")),
        "an index counted from the larger text's start passed: {ranged:#?}"
    );
    let hub = MadeUpHub::new(None);
    let surface_of = |members: Vec<(&'static str, &'static [(&'static str, Member)])>| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        adapter.value_members = members;
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        super::surface::surface_faults(&opened)
    };
    assert!(surface_of(made_up::adapter(&hub, Unit::Utf16).value_members).is_empty());
    let none = surface_of(vec![]);
    assert!(
        none.iter().any(|f| f.contains("the type Octet")),
        "a type a read answers, its members unstated, passed: {none:?}"
    );
    let fewer = surface_of(vec![("Octet", &[("value", Member::Asked)])]);
    assert!(
        fewer.iter().any(|f| f.contains("Octet::is_zero")),
        "a member of a value left unstated passed: {fewer:?}"
    );
    let more = surface_of(vec![(
        "Octet",
        &[
            ("value", Member::Asked),
            ("is_zero", Member::Unasked("a plant")),
            ("planted", Member::Unasked("a plant")),
        ],
    )]);
    assert!(
        more.iter().any(|f| f.contains("Octet::planted")),
        "a member of a value the source lacks passed: {more:?}"
    );
}

/// An answer is the value the case states only where it is of the same type: an integer is no
/// float of its value, no string of its digits and no boolean, and a float is the float it is.
pub fn an_answer_is_compared_by_its_type_first() {
    use super::json::same_json;
    use serde_json::json;
    for (a, b) in [
        (json!(1), json!(1)),
        (json!(u64::MAX), json!(u64::MAX)),
        (json!(-1), json!(-1)),
        (json!(1.5), json!(1.5)),
        (json!({"a": [1, "x"]}), json!({"a": [1, "x"]})),
    ] {
        assert!(same_json(&a, &b), "{a} and {b} were told apart");
    }
    for (a, b) in [
        (json!(1), json!(1.0)),
        (json!(1), json!("1")),
        (json!(1), json!(true)),
        (json!(0), json!(null)),
        (json!(1.5), json!(1.25)),
        (json!(-1), json!(u64::MAX)),
        (json!([1]), json!([1.0])),
        (json!({"a": 1}), json!({"a": 1, "b": 2})),
    ] {
        assert!(!same_json(&a, &b), "{a} and {b} were taken alike");
    }
}

/// The characters of a text outside printable ASCII, where it is UTF-8.
fn beyond_chars(read: &[u8]) -> Vec<char> {
    String::from_utf8_lossy(read)
        .chars()
        .filter(|c| !(' '..='~').contains(c) && *c != char::REPLACEMENT_CHARACTER)
        .collect()
}

/// Each spelling of a text that a refusal's message may hold, as a host's formatting writes it:
/// of its characters outside printable ASCII, and of all its octets. Each is a row, and the next
/// spelling found is one more.
const SPELLINGS: [(&str, fn(&[u8]) -> String); 15] = [
    ("the characters", |r| beyond_chars(r).into_iter().collect()),
    ("{:?} of the characters", |r| {
        beyond_chars(r)
            .iter()
            .map(|c| c.escape_debug().to_string())
            .collect()
    }),
    ("\\u{..}", |r| {
        beyond_chars(r)
            .iter()
            .map(|c| c.escape_unicode().to_string())
            .collect()
    }),
    ("\\u{..} in upper case", |r| {
        beyond_chars(r)
            .iter()
            .map(|c| format!("\\u{{{:X}}}", u32::from(*c)))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("UTF-16's \\u....", |r| {
        let mut out = String::new();
        for c in beyond_chars(r) {
            let mut units = [0u16; 2];
            for u in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
        out
    }),
    ("U+....", |r| {
        beyond_chars(r)
            .iter()
            .map(|c| format!("U+{:04X} ", u32::from(*c)))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("# and the decimal code point", |r| {
        beyond_chars(r)
            .iter()
            .map(|c| format!("#{} ", u32::from(*c)))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("{:x?} of the octets", |r| format!("{:x?}", r)),
    ("{:02X?} of the octets", |r| format!("{:02X?}", r)),
    ("{:?} of the octets", |r| format!("{:?}", r)),
    ("0x and the octets, spaced", |r| {
        r.iter()
            .map(|b| format!("0x{b:02x} "))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("the octets in hexadecimal", |r| {
        r.iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("the octets in hexadecimal, spaced", |r| {
        r.iter()
            .map(|b| format!("{b:02X} "))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("\\x and the octets", |r| {
        r.iter()
            .map(|b| format!("\\x{b:02x}"))
            .collect::<Vec<_>>()
            .concat()
    }),
    ("the octets escaped", |r| r.escape_ascii().to_string()),
];

/// A refusal's message planted with each spelling of the input's part outside printable ASCII
/// fails a case of a text beyond ASCII and a case of octets beyond it: `refusals.digit-free.1`,
/// of a character past U+FFFF, and `refusals.utf8-text.2`, of octets that end inside one.
pub fn each_spelling_of_the_text_in_a_refusal_fails() {
    let mut passed = Vec::new();
    for (what, spell) in SPELLINGS {
        let planted = made_up_run(Plant {
            leak_spelt: Some(spell),
            ..Plant::default()
        });
        let leaked = |id: &str| {
            planted
                .iter()
                .any(|f| f.starts_with(id) && f.contains("refusal: its message holds"))
        };
        if !leaked("refusals.digit-free.1") {
            passed.push(format!("{what}, of a text"));
        }
        if what.contains("octets") && !leaked("refusals.utf8-text.2") {
            passed.push(format!("{what}, of octets"));
        }
    }
    assert!(
        passed.is_empty(),
        "spellings of the text that passed: {passed:#?}"
    );
}

/// A capability the port declares it lacks, whose every case it answers as the hub states, is a
/// fault; and a README's `index` cell is held to the adapter's listing, and so to the cases, of
/// each of the contract's words for no index.
pub fn a_declaration_and_an_index_cell_are_held_both_ways() {
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.declared = vec![("octets", "a plant: the port reads octets")];
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    assert!(
        line.faults
            .iter()
            .any(|f| f.contains("declares the port lacks octets")),
        "a capability declared that the port answers passed: {:?}",
        line.faults
    );
    let row =
        "| `DIGIT` | `digit-free` | a digit, where the text is to hold none | that character |";
    // A cell's word, and the word with words after it that say more of it.
    let words = super::readme::NO_INDEX
        .iter()
        .copied()
        .chain(["none: the reason names no position"]);
    for word in words {
        let planted = made_up::README.replace(row, &row.replace("that character", word));
        assert_ne!(planted, made_up::README);
        let hub = MadeUpHub::new(Some(&planted));
        let adapter = made_up::adapter(&hub, Unit::Utf16);
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        assert!(
            opened
                .faults
                .iter()
                .any(|f| f.contains("says DIGIT names no index")),
            "an index cell of {word:?} passed: {:?}",
            opened.faults
        );
    }
    // One row of two says no index: held by the row, not by the reason's cells together.
    let planted = made_up::README.replace(
        row,
        &format!("{row}\n{}", row.replace("that character", "absent")),
    );
    let hub = MadeUpHub::new(Some(&planted));
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    assert!(
        opened
            .faults
            .iter()
            .any(|f| f.contains("says DIGIT names no index, and no format's")),
        "one index cell of two passed: {:?}",
        opened.faults
    );
}

/// A method that takes a text as `&str` and as octets is asked in each form: the made-up
/// reader's `read`, its read of octets left out while its read of a text stays, is a fault that
/// names the form.
pub fn an_entry_is_held_by_the_form_of_its_text() {
    use super::surface::{OCTETS_FORM, STR_FORM, text_forms};
    // The forms are of the parameters alone: not of the type returned, nor a closure's.
    for (signature, forms) in [
        ("name(&self) -> &str", &[][..]),
        ("judged(&self, judge: impl Fn(&str) -> bool) -> bool", &[]),
        ("each<J: FnMut(&[u8]) -> &str>(&self, j: J) -> &str", &[]),
        (
            "read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Octet, E>",
            &[STR_FORM, OCTETS_FORM],
        ),
        (
            "expand(&self, text: &str, f: fn(&[u8]) -> bool)",
            &[STR_FORM],
        ),
        (
            "write<S>(&self, sink: &mut S, octets: &[u8]) -> Result<(), E>",
            &[OCTETS_FORM],
        ),
    ] {
        assert_eq!(text_forms(signature), forms, "{signature}");
    }
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    let at = adapter
        .formats
        .iter()
        .position(|f| f.name() == "octet")
        .expect("the octet format");
    let mut reads = made_up::octet_reads();
    reads.retain(|e| e.takes != super::adapter::Takes::Octets);
    adapter.formats[at] = made_up::octet_format_of(reads);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = super::surface::surface_faults(&opened);
    assert!(
        faults
            .iter()
            .any(|f| f.contains("OctetReader::read(octets) is neither asked")),
        "a read of octets left out passed: {faults:?}"
    );
}

/// A type a macro declares is derived where the adapter names the macro, its rules derive
/// `Debug` for the type they declare, and an invocation names the type; a macro that derives
/// none, names it in no invocation, or names a type the crate declares itself, is a fault.
pub fn a_type_a_macro_declares_is_held_in_its_rules() {
    let dir = std::env::temp_dir().join(format!("ltr8-reader-macro-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("a directory");
    let source = "macro_rules! refusal {\n    ($name:ident) => {\n        \
                  #[derive(Debug, Clone)]\n        pub enum $name { One }\n    };\n}\n\
                  macro_rules! plain {\n    ($name:ident) => {\n        \
                  pub enum $name { One }\n    };\n}\n\
                  refusal! { MadeError }\nplain! { PlainError }\n\
                  #[derive(Debug)]\npub struct OwnError;\nrefusal! { OwnError }\n";
    fs::write(dir.join("lib.rs"), source).expect("a source");
    let root = dir.to_string_lossy().to_string();
    let surface = super::surface::surface(&[root.as_str()]);
    let faults = |stated: &[(&str, &str)]| super::surface::macro_debug_faults(&surface, stated);
    assert!(faults(&[("MadeError", "refusal")]).is_empty());
    assert!(!faults(&[("PlainError", "plain")]).is_empty());
    assert!(!faults(&[("OtherError", "refusal")]).is_empty());
    // An invocation names it, and the crate declares it outside the macro.
    let own = faults(&[("OwnError", "refusal")]);
    assert!(own.iter().any(|f| f.contains("outside a macro")), "{own:?}");
    assert!(!surface.derived.contains("MadeError"));
    let _ = fs::remove_dir_all(&dir);
}

/// Each kind of `asks!` takes a call of a method, of a type's function and of a bare function,
/// and a write that answers its text is put into each sink; an entry built by hand is a fault.
pub fn every_kind_of_asks_takes_each_form_of_call() {
    use super::adapter::{Given, ReadEntry, Target, WriteEntry};
    use super::made_up_lib::{Octet, OctetReader, TextError, octet};
    fn shown(v: &Octet) -> Result<String, TextError> {
        Ok(v.value().to_string())
    }
    let reads: [ReadEntry<OctetReader, Octet>; 3] = [
        crate::asks!(read_str, made_up::octet_fields => |f, t| f.read(t)),
        crate::asks!(read_str, made_up::octet_fields => |f, t| OctetReader::read(f, t)),
        crate::asks!(read_str, made_up::octet_fields => |f, t| octet(t)),
    ];
    let names: Vec<&str> = reads.iter().map(|e| e.name).collect();
    assert_eq!(names, ["read", "read", "octet"]);
    for entry in &reads {
        let (answer, value) = (entry.call)(&OctetReader::default(), Given::Str("7"));
        assert!(value.is_some_and(|v| v.value() == 7), "{answer:?}");
    }
    let checks: [ReadEntry<OctetReader, Octet>; 2] = [
        crate::asks!(check_str => |f, t| OctetReader::read(f, t).is_ok()),
        crate::asks!(check_str => |f, t| octet(t).is_ok()),
    ];
    assert_eq!(checks.map(|e| e.name), ["read", "octet"]);
    let by_hand = "f.reads.push(ReadEntry::check_str(\"is_valid\", |_, t| check(t)));\n\
                   let e: ReadEntry<F, V> = asks!(check_str => |f, t| f.is_valid(t));\n";
    let faults = super::surface::hand_built(&[("adapter.rs".into(), by_hand.to_string())]);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].starts_with("adapter.rs:1: "), "{faults:?}");
    let write: WriteEntry<OctetReader, Octet> = crate::asks!(answers | f, v | shown(v));
    assert_eq!(write.name, "shown");
    let seven = octet("7").expect("an octet");
    let (mut text, mut octets) = (String::new(), Vec::new());
    for into in [Target::Text(&mut text), Target::Octets(&mut octets)] {
        let wrote = (write.call)(&OctetReader::default(), &seven, into);
        assert!(matches!(wrote, Some(Ok(()))));
    }
    assert_eq!((text.as_str(), octets.as_slice()), ("7", b"7".as_slice()));
}

/// A variant of the port's own that stands for a name its `Debug` spells not passes where its
/// row says so; the row unsaid, a row of two names, two rows of one name, a variant the source
/// has not, and a row of another kind than the refusal's are each a fault.
pub fn a_variant_that_stands_for_a_name_is_held_one_to_one() {
    let hub = MadeUpHub::new(None);
    let faults_of = |change: fn(&mut Vec<super::adapter::Refusal>)| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        let at = adapter
            .formats
            .iter()
            .position(|f| f.name() == "octet")
            .expect("the octet format");
        let mut rows = made_up::refusals();
        change(&mut rows);
        adapter.formats[at] = made_up::octet_format_with(made_up::octet_reads(), rows);
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        let line = run::run(&opened, true);
        let mut all = super::surface::surface_faults(&opened);
        all.extend(line.failed.values().flatten().cloned());
        all
    };
    fn stands(rows: &mut [super::adapter::Refusal]) -> &mut super::adapter::Refusal {
        rows.iter_mut().find(|r| r.stands).expect("a standing row")
    }
    assert!(faults_of(|_| {}).is_empty(), "{:?}", faults_of(|_| {}));
    let words = [
        (
            (|rows| stands(rows).stands = false) as fn(&mut Vec<_>),
            "which the error's Debug names not",
        ),
        (
            |rows| stands(rows).names = &["ABOVE_255", "NOT_DIGIT"],
            "stands for one name alone",
        ),
        (
            |rows| {
                let mut again = stands(rows).clone();
                again.variant = "Syntax";
                rows.push(again);
            },
            "both stand for ABOVE_255",
        ),
        (
            |rows| stands(rows).variant = "Nowhere",
            "the source has no Nowhere",
        ),
        (
            |rows| stands(rows).kind = super::adapter::Kind::Constraint,
            "and states it of",
        ),
        (
            |rows| {
                let syntax = rows
                    .iter_mut()
                    .find(|r| r.variant == "Syntax")
                    .expect("Syntax");
                syntax.names = &["NOT_DIGIT"];
                syntax.stands = true;
            },
            "which the error's Debug spells",
        ),
    ];
    for (change, words) in words {
        let faults = faults_of(change);
        assert!(
            faults.iter().any(|f| f.contains(words)),
            "{words}: {faults:?}"
        );
    }
}

/// A format whose reads are a value type's own functions, `Octet::parse`, is stated with `F` the
/// adapter's own and its receiver the value type: the surface holds the entries as the type's
/// members. Its receiver unsaid, the same entries are a fault.
pub fn a_format_of_a_value_type_s_own_read_names_its_receiver() {
    use super::adapter::{Made, ReadEntry, integer_shape};
    use super::judge::Format;
    use super::made_up_lib::Octet;
    let hub = MadeUpHub::new(None);
    let faults_of = |receiver: Option<&'static str>| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        let at = adapter
            .formats
            .iter()
            .position(|f| f.name() == "octet")
            .expect("the octet format");
        let mut listing = adapter.formats[at].listing().clone();
        listing.value = Some(integer_shape);
        let mut f: Format<(), Octet> = Format::new(
            "octet",
            listing,
            |_| Made::Format(()),
            |v| {
                let text = v.as_u64().ok_or("no integer")?.to_string();
                Octet::parse(&text).map_err(|_| "no octet")
            },
            made_up::octet_fields,
        );
        let reads: Vec<ReadEntry<(), Octet>> =
            vec![crate::asks!(read_str, made_up::octet_fields => |f, t| Octet::parse(t))];
        f.reads = reads;
        f.refusals = made_up::refusals();
        f.receiver = receiver;
        f.unasked = vec![
            ("value", "a figure of the value"),
            ("is_zero", "a question"),
        ];
        adapter.formats[at] = Box::new(f);
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        super::surface::surface_faults(&opened)
    };
    let named = faults_of(Some(std::any::type_name::<Octet>()));
    assert!(
        !named.iter().any(|f| f.contains("parse")),
        "the receiver named: {named:?}"
    );
    let unnamed = faults_of(None);
    assert!(
        unnamed.iter().any(|f| f.contains("parse")),
        "the receiver unsaid: {unnamed:?}"
    );
    let outside = faults_of(Some("std::string::String"));
    assert!(
        outside.iter().any(|f| f.contains("no type of the crate")),
        "a receiver outside the crate: {outside:?}"
    );
    // A format of the crate's own type given another receiver: its type's members would be held
    // by nothing.
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    let at = adapter
        .formats
        .iter()
        .position(|f| f.name() == "octet")
        .expect("the octet format");
    let reads = made_up::octet_reads();
    adapter.formats[at] = made_up::octet_format_received(
        reads,
        made_up::refusals(),
        Some(std::any::type_name::<Octet>()),
    );
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let lied = super::surface::surface_faults(&opened);
    assert!(
        lied.iter().any(|f| f.contains("is the crate's")),
        "a receiver of a format of the crate's type: {lied:?}"
    );
}

/// A write refused for a length counted in two units holds a count that breaks it, which the
/// reader cannot compute: a count that breaks no such length, or none, is a fault, and one that
/// breaks it is not. No case of the made-up hub writes, so the rule is asked directly.
pub fn a_count_that_breaks_no_length_fails() {
    use super::adapter::{Kind, Port, Said};
    use super::judge::{CountRule, Expected, Index, refusal_differs};
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let expected = Expected {
        kind: Kind::Constraint,
        name: "max_length".into(),
        index: Index::Free,
        count: CountRule::Breaks("max_length".into(), 10),
        bounds: None,
        bound_required: false,
    };
    let differs = |count: Option<u64>| {
        let port = Port {
            said: Said::new(Kind::Constraint, "max_length").count(count),
            type_name: "",
            variant: String::new(),
            display: String::new(),
            debug: String::new(),
            pretty: String::new(),
            fields: Vec::new(),
            sourceless: true,
        };
        refusal_differs(&opened, &port, &expected, &|at| Ok(at))
    };
    assert_eq!(differs(Some(11)), None);
    for count in [Some(10), Some(0), None] {
        assert!(
            differs(count).is_some_and(|d| d.contains("breaks no max_length")),
            "{count:?}: {:?}",
            differs(count)
        );
    }
}

/// A read whose value function is handed a part of the text, or none, states
/// `Handed::PartOrNone`: a part inside the slice given, the whole, or none passes, and a text of
/// another place fails, as does a part where the adapter states the whole.
pub fn a_value_function_handed_a_part_of_the_text_or_none_is_held() {
    use super::adapter::{Handed, handing, told};
    use super::judge::handed_faults;
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let given = b"name.example:80".to_vec();
    let other = given.clone();
    let faults = |handed: Handed, text: Option<&[u8]>| {
        let call = match text {
            Some(text) => handing(serde_json::json!(1), text),
            None => serde_json::json!(1),
        };
        let mut calls = told(vec![call], &given);
        handed_faults(&opened, Some(handed), &mut calls)
    };
    assert!(faults(Handed::PartOrNone, Some(&given[..12])).is_empty());
    assert!(faults(Handed::PartOrNone, Some(&given)).is_empty());
    assert!(faults(Handed::PartOrNone, None).is_empty());
    assert!(!faults(Handed::PartOrNone, Some(&other[..12])).is_empty());
    assert!(!faults(Handed::Text, Some(&given[..12])).is_empty());
    assert!(!faults(Handed::Text, None).is_empty());
}

/// Each hold a port may have nothing to hold by is proved on the made-up library: its plant fails
/// with the hold on and passes with it off.
pub fn the_holds_proved_on_the_made_up_library_are_proved() {
    // Holds a port may give nothing to prove by: a refusal of one kind alone, no quiet read or
    // check, and no write refused.
    for hold in ["the kind", "the answer's kind", "the sinks answer alike"] {
        assert!(
            super::mutants::made_up_proof(hold).is_some(),
            "the made-up library proves no {hold:?}"
        );
    }
    for (hold, by, proof) in super::mutants::MADE_UP_PROOFS {
        assert!(proof(), "{hold}: {by} proves nothing");
    }
}

/// Where a format's `accepted` is a form, each read is held to the value the form gives
/// (`form_value`), and a read that answers the form (`answers_form`) to the form itself; an entry
/// of another type's member (`member_of`) is held as that type's.
pub fn a_read_of_a_form_and_a_read_of_its_value_are_held_apart() {
    use super::adapter::ReadEntry;
    use super::made_up_lib::{Octet, OctetReader};
    let hub = MadeUpHub::new(None);
    // The octet's "form" is its integer, and its value that integer in an object.
    let valued: fn(&Octet) -> serde_json::Value = |v| serde_json::json!({ "of": v.value() });
    let failed = |form_value: bool, form: bool| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        let at = adapter
            .formats
            .iter()
            .position(|f| f.name() == "octet")
            .expect("the octet format");
        let parse = crate::asks!(read_str, made_up::octet_fields => |f, t| Octet::parse(t))
            .member_of(std::any::type_name::<Octet>());
        let reads: Vec<ReadEntry<OctetReader, Octet>> = vec![
            crate::asks!(read_str, valued => |f, t| f.read(t)),
            if form { parse.answers_form() } else { parse },
        ];
        adapter.formats[at] = made_up::octet_format_formed(
            reads,
            form_value.then_some(|f| serde_json::json!({ "of": f })),
        );
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        let line = run::run(&opened, true);
        let failed: Vec<String> = line.failed.values().flatten().cloned().collect();
        (failed, adapter.formats[at].members_of_others())
    };
    let (held, others) = failed(true, true);
    assert!(held.is_empty(), "{held:?}");
    let octet = std::any::type_name::<Octet>();
    assert_eq!(others, [(octet, "parse"), (octet, "parse(&str)")]);
    let (unvalued, _) = failed(false, true);
    assert!(
        unvalued.iter().any(|f| f.contains("read(str) answered")),
        "a read of the value held to the form: {unvalued:?}"
    );
    let (unformed, _) = failed(true, false);
    assert!(
        unformed.iter().any(|f| f.contains("parse(str) answered")),
        "a read of the form held to the value: {unformed:?}"
    );
    // A read marked as answering the form, of a format that states no value of one.
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    let at = adapter
        .formats
        .iter()
        .position(|f| f.name() == "octet")
        .expect("the octet format");
    let parse = crate::asks!(read_str, made_up::octet_fields => |f, t| Octet::parse(t));
    adapter.formats[at] = made_up::octet_format_formed(vec![parse.answers_form()], None);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = super::surface::surface_faults(&opened);
    assert!(
        faults
            .iter()
            .any(|f| f.contains("states no value of a form")),
        "a read of the form with no value of one passed: {faults:?}"
    );
}

/// A format of no entry, whose cases run, is a fault; and a declaration that skips its every case
/// is lawful, and not held answered by the cases nothing asks.
pub fn a_format_of_no_entry_fails_unless_a_declaration_skips_it() {
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters-more-than");
    adapter
        .formats
        .push(made_up::of_no_entry("letters-more-than"));
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    assert!(
        line.faults
            .iter()
            .any(|f| f.contains("the format letters-more-than states no read")),
        "a format of no entry passed: {}",
        line.text()
    );
    adapter.own = vec![("no_letters", |c| c.format == "letters-more-than")];
    adapter.declared = vec![("no_letters", "a plant: the port has no function of it")];
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    assert!(line.skipped.get("no_letters").is_some_and(|n| *n > 0));
    for words in ["declares the port lacks no_letters", "states no read"] {
        assert!(
            !line.faults.iter().any(|f| f.contains(words)),
            "a format of no entry that a declaration skips: {}",
            line.text()
        );
    }
}

/// A read the host's `str` answers is stated so, passes, and is listed under `NOT HELD`; a type
/// of the crate stated as the host's is a fault.
pub fn a_read_the_host_answers_is_stated_so() {
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters");
    adapter.formats.push(made_up::letters_by_host::<str>());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, true);
    // The figures of the made-up adapter's counts are of its own statement, which this changes.
    assert!(
        line.failed.is_empty(),
        "a read of the host's: {}",
        line.text()
    );
    let faults = super::surface::surface_faults(&opened);
    assert!(faults.is_empty(), "a read of the host's: {faults:?}");
    assert!(
        run::notes(&opened, &line)
            .iter()
            .any(|n| n.contains("letters is answered by the host's `str::bytes`")),
        "no note of the host's read"
    );
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters");
    adapter
        .formats
        .push(made_up::letters_by_host::<super::made_up_lib::OctetReader>());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = super::surface::surface_faults(&opened);
    assert!(
        faults
            .iter()
            .any(|f| f.contains("the host's, which is a type of the crate")),
        "a type of the crate stated as the host's passed: {faults:?}"
    );
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters");
    adapter
        .formats
        .push(made_up::letters_by_host_of_the_crate());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = super::surface::surface_faults(&opened);
    assert!(
        faults
            .iter()
            .any(|f| f.contains("the host's, and the crate has an item letters_with")),
        "a read of the crate stated as the host's passed: {faults:?}"
    );
}

/// A port of no write and no quiet read or check plants none of its own; the plants are held on
/// the made-up library's, which has each.
pub fn a_port_of_no_write_or_quiet_read_is_held_on_the_made_up_library() {
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter
        .formats
        .retain(|f| ["letters", "letters-more-than"].contains(&f.name()));
    let mut opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    assert!(super::hub_tests::write_plants_passed(&mut opened).is_none());
    assert!(super::hub_tests::quiet_plants(&adapter, &mut opened).is_none());
    let note = super::hub_tests::no_write_note(&adapter);
    assert!(note.contains("the port has no write"), "{note}");
    // A port whose adapter states a write no case asks is said to state it.
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "octet");
    adapter.formats.push(made_up::octet_shown());
    let note = super::hub_tests::no_write_note(&adapter);
    assert!(
        note.contains("the adapter states the writes ") && note.contains("octet: "),
        "{note}"
    );
    // A hub of its own: the run made once is kept by the checkout's place.
    let whole = MadeUpHub::new(None);
    let adapter = made_up::adapter(&whole, Unit::Utf16);
    let mut opened = open_hub_at(&adapter, &whole.root(), Plant::default(), None);
    let passed = super::hub_tests::write_plants_passed(&mut opened);
    assert_eq!(passed, Some(Vec::new()), "the made-up library's write");
    let quiet = super::hub_tests::quiet_plants(&adapter, &mut opened);
    // Picked by the kind of the entry: `try_utf8_text` and `valid_utf8`, each of three forms,
    // the check's name of no prefix a quiet read's has.
    assert!(
        quiet
            .as_ref()
            .is_some_and(|(held, passed)| *held == 6 && passed.is_empty()),
        "the made-up library's quiet read and check: {quiet:?}"
    );
}

/// A format that reads no text asks each read once, of no text, and holds its answer; and a read
/// stated of a form of the text its function takes not is a fault.
pub fn a_format_that_reads_no_text_is_asked_once_and_a_form_is_held_to_its_function() {
    use super::json::Text;
    use super::suite::Case;
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters-more-than");
    adapter
        .formats
        .push(made_up::letters_more_than_of_no_text());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let case = |accepted: bool| Case {
        id: "no-text.letters-more-than.1".into(),
        format: "letters-more-than".into(),
        input: Some(Text::of("")),
        options: serde_json::json!({ "max": -1 }).as_object().cloned(),
        accepted: Some(serde_json::Value::Bool(accepted)),
        ..Case::default()
    };
    assert_eq!(run::judged(&opened, &case(true)), Vec::<String>::new());
    assert!(
        opened
            .tally
            .borrow()
            .case
            .contains_key("letters-more-than: letters_more_than(no text)"),
        "the read of no text was not asked: {:?}",
        opened.tally.borrow().case
    );
    assert!(
        !run::judged(&opened, &case(false)).is_empty(),
        "a wrong answer of no text passed"
    );
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters");
    adapter.formats.push(made_up::letters_of_octets());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = super::surface::surface_faults(&opened);
    assert!(
        faults.iter().any(|f| f.contains(
            "letters(octets) of letters, a form of the text the function's parameters do not take"
        )),
        "a form the function takes not passed: {faults:?}"
    );
}

/// A case that asks the port nothing passes not: a value case of which the value's own writer
/// alone is stated fails, where no test of the port is named; and a case of a stated cause is
/// counted apart.
pub fn a_case_that_asks_the_port_nothing_passes_not() {
    use super::json::Text;
    use super::suite::Case;
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "octet");
    adapter.formats.push(made_up::octet_shown());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let case = Case {
        id: "values.octet.1".into(),
        format: "octet".into(),
        value: Some(serde_json::json!(7)),
        written: Some(Text::of("7")),
        ..Case::default()
    };
    let differs = run::judged(&opened, &case);
    assert!(
        differs
            .iter()
            .any(|d| d.contains("no write of octet is asked of the value")),
        "a value case of no write asked passed: {differs:?}"
    );
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let mut plant = Plant {
        unstated: true,
        ..Plant::default()
    };
    plant.off.insert("a cause of an adapter");
    let opened = open_hub_at(&adapter, &hub.root(), plant, None);
    let line = run::run(&opened, false);
    let of_options = opened.cases().filter(|c| c.options.is_some()).count() as u64;
    assert!(of_options > 0);
    assert_eq!(
        (line.apart, line.passed),
        (of_options, line.run - of_options),
        "the cases of a stated cause: {}",
        line.text()
    );
}

/// The standard format, asked of every case of no option, is asked: named unasked, it is a
/// fault, and left out of `unasked`, it is none; and a standard of `Default` is no member the
/// source is held to.
pub fn the_standard_format_is_asked_and_not_unasked() {
    for unasked in [false, true] {
        // A hub of its own for each run, which is kept by the checkout's place.
        let hub = MadeUpHub::new(None);
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        adapter.formats.retain(|f| f.name() != "octet");
        adapter
            .formats
            .push(made_up::octet_with_standard("STANDARD", unasked));
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        let faults = run::run(&opened, true).faults;
        let named = faults.iter().any(|f| f.contains("STANDARD of octet"));
        assert_eq!(
            named, unasked,
            "the standard named unasked {unasked}: {faults:?}"
        );
    }
    // A standard of the trait `Default`, `default`, is no member the type's source has to hold.
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "octet");
    adapter
        .formats
        .push(made_up::octet_with_standard("default", false));
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = run::run(&opened, true).faults;
    assert!(
        !faults.iter().any(|f| f.contains("which the source of")),
        "the standard of Default: {faults:?}"
    );
    // A standard no case of no option reaches is no question asked.
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "letters-more-than");
    adapter
        .formats
        .push(made_up::letters_more_than_with_standard());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let faults = run::run(&opened, true).faults;
    assert!(
        faults.iter().any(|f| f
            .contains("states STANDARD of letters-more-than, which no case of no option reaches")),
        "a standard no case reaches passed: {faults:?}"
    );
}

/// A format written by text asks the value's own writer of each text it reads, and holds it to
/// no refusal, which only the format gives: the refused texts of `digit-free` pass, and the
/// writer is declined of them.
pub fn the_value_s_own_writer_is_held_to_no_refusal_of_a_text() {
    let hub = MadeUpHub::new(None);
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "digit-free");
    adapter.formats.push(made_up::digit_free_by_text());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let line = run::run(&opened, false);
    assert!(
        line.failed.is_empty(),
        "a text written by text: {}",
        line.text()
    );
    assert!(
        line.asked
            .keys()
            .any(|k| k.starts_with("digit-free: declined by clone: ")),
        "the writer was not declined of a refused text: {:?}",
        line.asked
    );
    assert!(
        line.asked
            .keys()
            .any(|k| k.starts_with("digit-free: clone(")),
        "the writer was asked of no text: {:?}",
        line.asked
    );
}

/// The exports of a crate are the public items of `lib.rs` and of each public module, through
/// public modules: a function of a `pub mod`, `const` or not, is an export, and one of a private
/// module or of a `pub(crate)` one's is none. A function of a `char` is known as one.
pub fn the_functions_of_a_public_module_are_exports() {
    let dir = super::tool::TempDir::new("public-module");
    let src = dir.path.join("src");
    fs::create_dir_all(src.join("inner")).expect("the source's directory");
    let files = [
        (
            "lib.rs",
            "pub mod field;\npub mod inner;\nmod private;\npub fn root() {}\n",
        ),
        (
            "field.rs",
            "pub fn is_tchar(c: char) -> bool { c == 'a' }\n\
             pub const fn is_ows(c: char) -> bool { c == ' ' }\n\
             pub(crate) fn of_the_crate() {}\npub mod deeper;\n",
        ),
        ("field/deeper.rs", "pub fn deepest() {}\n"),
        ("inner/mod.rs", "pub fn of_inner() {}\npub fn root() {}\n"),
        ("private.rs", "pub fn of_private() {}\n"),
    ];
    for (name, text) in files {
        let path = src.join(name);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        fs::write(path, text).expect("a source");
    }
    let root = src.to_string_lossy().into_owned();
    let surface = super::surface::surface(&[root.as_str()]);
    let exports = &surface.exports;
    for name in ["root", "is_tchar", "is_ows", "deepest", "of_inner"] {
        assert!(exports.contains(name), "{name} is no export: {exports:?}");
    }
    for name in ["of_the_crate", "of_private", "fn"] {
        assert!(!exports.contains(name), "{name} is an export: {exports:?}");
    }
    // Two modules' functions of one name are one export, which the run lists under NOT HELD.
    assert_eq!(
        surface.shared_exports,
        std::collections::BTreeSet::from(["root".to_string()]),
        "the names two files export"
    );
    // A function of a `char` is asked by a read of a text of one character.
    for (name, of_char) in [("is_tchar", true), ("is_ows", true), ("root", false)] {
        assert_eq!(
            surface.takes_char.contains(name),
            of_char,
            "{name}: {:?}",
            surface.takes_char
        );
    }
}

/// A writer's reason a write gives by the syntax refusal its reads give is held so where the
/// adapter states it, and fails where it does not; a reason stated that is no writer's reason,
/// or that no case refuses a write with, is a fault.
pub fn a_writer_s_reason_given_by_the_syntax_refusal_is_stated_so() {
    use super::suite::Case;
    let readme = made_up::README.replace(
        "No format of this library has a writer's reason.",
        "| Reason | Of | What is wrong |\n|---|---|---|\n| `DIGIT` | `digit-free` | a digit |",
    );
    let hub = MadeUpHub::new(Some(&readme));
    let case = Case {
        id: "writes.digit-free.1".into(),
        format: "digit-free".into(),
        value: Some(serde_json::json!("a7")),
        refused: serde_json::json!({"reason": "DIGIT"}).as_object().cloned(),
        ..Case::default()
    };
    let judged = |stated: &[&'static str]| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        adapter.formats.retain(|f| f.name() != "digit-free");
        adapter.formats.push(made_up::digit_free_writer(stated));
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        // The hold is the hub's, made when the suite is read.
        (run::judged(&opened, &case), opened.faults.clone())
    };
    let (failed, faults) = judged(&["DIGIT"]);
    assert!(
        failed.is_empty(),
        "a writer's reason stated of the syntax refusal: {failed:?}"
    );
    // The made-up hub has no case of a write: the reason stated is refused by none.
    assert!(
        faults
            .iter()
            .any(|f| f.contains("no case that runs refuses a write of digit-free with it")),
        "{faults:?}"
    );
    // A case that refuses the write with it is held where it runs, and not where a declaration
    // skips it: here a case of octets, which the capability `octets` marks.
    let skipped = |declared: bool| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        adapter.formats.retain(|f| f.name() != "digit-free");
        adapter.formats.push(made_up::digit_free_writer(&["DIGIT"]));
        if declared {
            adapter.declared = vec![("octets", "a plant: the octets declared")];
        }
        let mut opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        let mut written = case.clone();
        written.octets = Some(vec![b'a', b'7']);
        opened.families[0].cases.push(written);
        super::listing::writer_syntax_faults(&opened)
    };
    assert!(skipped(false).is_empty(), "{:?}", skipped(false));
    assert!(
        skipped(true)
            .iter()
            .any(|f| f.contains("no case that runs refuses a write of digit-free with it")),
        "a reason only a skipped case gives passed: {:?}",
        skipped(true)
    );
    let (failed, _) = judged(&[]);
    assert!(
        failed.iter().any(|f| f.contains("unwritable")),
        "a writer's reason given by the syntax refusal, stated not, passed: {failed:?}"
    );
    let (_, faults) = judged(&["NOT_DIGIT"]);
    assert!(
        faults
            .iter()
            .any(|f| f.contains("NOT_DIGIT of digit-free by its syntax refusal, and it is no")),
        "{faults:?}"
    );
}

/// A case's `written` past the format's default `max_length` is a write the format refuses,
/// which the value's own writer, held to no length of the format, is not asked: its shape and
/// its judge agree.
pub fn the_value_s_own_writer_is_held_to_no_spelling_out_of_bounds() {
    use super::json::Text;
    use super::suite::Case;
    let readme = made_up::README.replace(
        "No refusal of this library is a limit.\n",
        "No refusal of this library is a limit.\n\n| `max_length` of | Default | Ceiling |\n\
         |---|---:|---:|\n| `digit-free` | 2 | 16 |\n",
    );
    let hub = MadeUpHub::new(Some(&readme));
    let mut adapter = made_up::adapter(&hub, Unit::Utf16);
    adapter.formats.retain(|f| f.name() != "digit-free");
    adapter.formats.push(made_up::digit_free_bounded());
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    // Of no option, so that the value's own writer, asked of the format of none, is asked.
    let case = Case {
        id: "bounds.digit-free.1".into(),
        format: "digit-free".into(),
        input: Some(Text::of("abc")),
        accepted: Some(serde_json::json!("abc")),
        written: Some(Text::of("abc")),
        ..Case::default()
    };
    assert_eq!(run::judged(&opened, &case), Vec::<String>::new());
    let declined = format!("digit-free: declined by clone: {}", super::judge::OF_BOUNDS);
    assert!(
        opened.tally.borrow().case.contains_key(&declined),
        "the value's own writer was not declined: {:?}",
        opened.tally.borrow().case
    );
}

/// A test a decline names is a function under `#[test]`, not a name in a comment or a helper;
/// and the run lists each such test under `NOT HELD`.
pub fn a_named_port_test_is_a_function_under_test() {
    let dir = super::tool::TempDir::new("port-tests");
    fs::write(
        dir.path.join("tie.rs"),
        "// fn holds_nothing_at_all() {}\n\
         /* #[test] fn in_a_comment() {} */\n\
         fn helper() {}\n\
         #[test]\nfn holds_something() { helper() }\n\
         #[test]\n#[ignore]\npub fn holds_more() {}\n",
    )
    .expect("a test file");
    let found = super::judge::tests_in(&dir.path);
    let want: std::collections::BTreeSet<String> = ["holds_something", "holds_more"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(found, want);
    let format = made_up::digit_free_writer(&[]);
    assert!(
        format.notes().iter().any(|n| n
            == "NOT HELD: the values declined are held by holds_the_values_declined of \
                digit-free, which the run does not judge"),
        "{:?}",
        format.notes()
    );
}

/// Each form of three octets and of a character the leak hold names is read from words that hold
/// it; and a refused
/// text of 64 KB beyond ASCII is judged, the leak hold over every read of it among the rest, in
/// under a second: the words are read for what they spell, and no form of the text is built.
pub fn a_long_refused_text_is_held_for_its_spellings_in_under_a_second() {
    use super::json::Text;
    use super::leak::{character_forms, chars_spelt, octet_forms, octets_spelt};
    use super::suite::Case;
    for window in [[0xC3u8, 0xA9, b'a'], [b'~', 0x80, 0x0A], [0, 1, 0xFF]] {
        for form in octet_forms(&window) {
            let words = format!("the words ({form}) end");
            assert!(
                octets_spelt(&words)
                    .iter()
                    .any(|s| s.windows(3).any(|w| w == window)),
                "{window:?} spelt {form:?} is not read from the words"
            );
            // A form within a longer run of digits, as a substring of the words.
            let words = format!("the words 1{form}9 end");
            assert!(
                octets_spelt(&words)
                    .iter()
                    .any(|s| s.windows(3).any(|w| w == window)),
                "{window:?} spelt {form:?} within a longer run is not read from the words"
            );
        }
    }
    for words in ["the words 0e2 82 ac end", "the words 1226, 130, 172 end"] {
        assert!(
            octets_spelt(words)
                .iter()
                .any(|s| s.windows(3).any(|w| w == [0xE2, 0x82, 0xAC])),
            "e2 82 ac is not read from {words:?}"
        );
    }
    for c in [
        '\u{e9}',
        '\n',
        '\u{1F600}',
        '\u{7}',
        '\u{200B}',
        '\u{10FFFF}',
    ] {
        for (at, form) in character_forms(c).iter().enumerate() {
            let words = format!("the words ({form}) end");
            assert!(
                chars_spelt(&words, false).contains(&c),
                "{c:?} spelt {form:?} is not read from the words"
            );
            // A pretty `Debug` breaks its lines: its own line breaks are no character spelt.
            let pretty = chars_spelt(&words, true).contains(&c);
            assert_eq!(
                pretty,
                !(c == '\n' && at == 0),
                "{c:?} spelt {form:?}, pretty"
            );
        }
    }
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let text = format!("{}7", "\u{e9}".repeat(32_768));
    let case = Case {
        id: "long.digit-free.1".into(),
        format: "digit-free".into(),
        input: Some(Text::of(&text)),
        refused: serde_json::json!({"reason": "DIGIT", "index": 32_768})
            .as_object()
            .cloned(),
        ..Case::default()
    };
    let started = std::time::Instant::now();
    let failed = run::judged(&opened, &case);
    let took = started.elapsed();
    assert!(failed.is_empty(), "the long text: {failed:?}");
    assert!(
        took < std::time::Duration::from_secs(1),
        "a refused text of 64 KB took {took:?}"
    );
}

/// A refusal's words that hold a run of the input's punctuation, which a move of it cannot tell,
/// copy it where no refusal of a text without it holds it, and are the crate's own where one
/// does.
pub fn a_run_of_punctuation_no_text_without_it_gives_is_a_copy() {
    use super::adapter::{Kind, Port, Said};
    use super::leak::{Item, Of, Source, leak_faults};
    use super::suite::Case;
    let port = |words: &str| Port {
        said: Said::new(Kind::Syntax, "TILDE"),
        type_name: "made_up::TildeError",
        variant: "Tilde".into(),
        display: words.to_string(),
        debug: format!("Tilde({words:?})"),
        pretty: format!("Tilde(\n    {words:?},\n)"),
        fields: Vec::new(),
        sourceless: true,
    };
    let hub = MadeUpHub::new(None);
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
    let case = Case {
        id: "tilde.digit-free.1".into(),
        format: "digit-free".into(),
        ..Case::default()
    };
    let source = || Source {
        items: vec![Item {
            octets: b"x~~/".to_vec(),
            what: "the text read",
            at: Some(1),
        }],
        of: Of::Read,
    };
    // The port refuses only a text of a tilde, its words holding the text's run of marks; the
    // run moved, or taken out, is read.
    let copied = |t: &[u8]| {
        let marks: String = String::from_utf8_lossy(t)
            .chars()
            .filter(|c| "~/".contains(*c))
            .collect();
        t.contains(&b'~')
            .then(|| port(&format!("a tilde begins no escape: {marks}")))
    };
    let faults = leak_faults(
        &opened,
        &case,
        &copied(b"x~~/").expect("a refusal"),
        &source(),
        &|_, t| copied(t),
    );
    assert!(
        faults
            .iter()
            .any(|f| f.contains("holds a run of punctuation of the text read")),
        "a run of punctuation copied passed: {faults:?}"
    );
    // The words fixed, as a format's own example: every text refused holds them.
    let fixed = || port("a tilde begins ~0 or ~1, as in a~~/b");
    let faults = leak_faults(&opened, &case, &fixed(), &source(), &|_, _| Some(fixed()));
    assert!(
        faults.is_empty(),
        "the crate's own words failed: {faults:?}"
    );
}

/// A refusal of options by a step before the factory, as a profile made before the format, is
/// held to the types the adapter states of that step, and the factory's to its own type alone:
/// a step's type given by the factory fails, a step's refusal of a type stated of the factory
/// alone fails, and a step stated that refused no case's options is a fault.
pub fn a_refusal_of_options_is_held_to_the_step_that_gave_it() {
    use super::suite::Case;
    let case = Case {
        id: "steps.letters-more-than.1".into(),
        format: "letters-more-than".into(),
        options: serde_json::json!({"max": -1}).as_object().cloned(),
        input: Some(super::json::Text::of("abc")),
        refused: serde_json::json!({"options": true}).as_object().cloned(),
        ..Case::default()
    };
    let judged = |by_step: bool, stated: &[(&'static str, &'static str)], factory| {
        let hub = MadeUpHub::new(None);
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        adapter.formats.retain(|f| f.name() != "letters-more-than");
        adapter
            .formats
            .push(made_up::letters_more_than_refused(by_step, stated, factory));
        let opened = open_hub_at(&adapter, &hub.root(), Plant::default(), None);
        (run::judged(&opened, &case), run::run(&opened, true).faults)
    };
    let profile = [("profile", "TextError")];
    let (failed, _) = judged(true, &profile, "OctetError");
    assert!(failed.is_empty(), "a step's refusal stated: {failed:?}");
    let (failed, _) = judged(true, &[("length", "TextError")], "TextError");
    assert!(
        failed.iter().any(|f| f.contains("of the step profile")),
        "a step's refusal stated of another step, and of the factory, passed: {failed:?}"
    );
    let (failed, _) = judged(false, &profile, "OctetError");
    assert!(
        failed
            .iter()
            .any(|f| f.contains("the adapter states OctetError")),
        "the factory's refusal of a step's type passed: {failed:?}"
    );
    let (failed, _) = judged(false, &[], "TextError");
    assert!(failed.is_empty(), "the factory's refusal: {failed:?}");
    // The made-up hub has no case of options refused: the step stated refused none.
    let (_, faults) = judged(false, &profile, "TextError");
    assert!(
        faults
            .iter()
            .any(|f| f.contains("of the step profile of letters-more-than, and no case's")),
        "a step that refused no case passed: {faults:?}"
    );
}
