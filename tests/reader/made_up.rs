//! A made-up hub, and the adapter of a made-up port of a library of no formats (`made_up/lib.rs`),
//! for the reader's own tests: a library of functions alone fits the reader, its README of no
//! formats and no limit is read, and an index the port counts in UTF-16 units is mapped to the
//! hub's code points. Its cases share runs of the input with the crate's fixed words, a reason's
//! digits, the letters of a reason and the punctuation of a `Debug`, which are no leak; one
//! refusal carries a figure of the value, one function hands its value function the text it
//! read, one writes a text, and one answers a type of the crate's with public methods. The hub is
//! written to a directory of the test's own and committed there, with the hub's tool where given.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::adapter::{
    Adapter, Counts, Handed, Kind, Listing, Made, Member, Options, Pin, PortError, ReadEntry,
    Refusal, Said, Section, Sure, Target, Unit, WriteText, boolean_shape, handing, integer_shape,
    text_shape,
};
use super::json::{Json, file_text};
use super::judge::{Asks, Format};
use super::made_up_lib::{
    Octet, OctetReader, Reason, TextError, digit_free, letters, letters_more_than, letters_with,
    octet, utf8_text, write_digit_free,
};
use super::tool::{TempDir, git};
use crate::asks;

/// The made-up hub's README: the contract's place held by its markers, a library of five
/// functions, no limit, no writer's reason and no writer's option.
pub const README: &str = "# The conformance suite

This directory is the conformance suite of a made-up library of functions alone, for the tests of
the shared reader.

The cases are written to version 3 of the case format.

## The limits

No refusal of this library is a limit.

<!-- common: begin -->
## The contract

The contract every hub's suite shares stands here, which the reader does not read.
<!-- common: end -->

## The formats

| Format | The question | Reads | `accepted` |
|---|---|---|---|
| `letters` | How many ASCII letters a text holds | a text | an integer |
| `letters-more-than` | Whether a text holds more than `max` letters | a text | `true` or `false` |
| `utf8-text` | The text octets encode, where they are UTF-8 | octets | the text; or refused |
| `digit-free` | The text, where it holds no ASCII digit | a text | the text; or refused |
| `octet` | The octet a text's decimal digits give | a text | an integer; or refused |

## The reasons

| Reason | Format | What is wrong | `index` |
|---|---|---|---|
| `NOT_UTF8_START` | `utf8-text` | an octet begins no sequence | that octet |
| `TRUNCATED` | `utf8-text` | the octets end inside a sequence | the sequence's first octet |
| `DIGIT` | `digit-free` | a digit, where the text is to hold none | that character |
| `NOT_DIGIT` | `octet` | a character that is no digit, or no character | that character, or 0 |
| `ABOVE_255` | `octet` | digits of a number above 255 | 0 |

## The options

| Option | Format | What it holds |
|---|---|---|
| `max` | `letters-more-than` | the limit, an integer, those below 0 among them |

## The writer's reasons

No format of this library has a writer's reason.

## The writer's options

No option of this library is a writer's.

## The capabilities

| Capability | Cases it marks | A port lacks it where |
|---|---:|---|
| `octets` | 2 | its reads take no octets |
| `write_reasons` | 0 | its write's refusal carries no reason as data |
| `count` | 0 | its refusal for a length carries no count |

## The families

| Family | Cases | What it aims at |
|---|---:|---|
| [`counts`](counts.json) | 5 | Letters counted, and a limit passed or not |
| [`refusals`](refusals.json) | 8 | Octets that are not UTF-8, and a digit where none belongs |
| [`octets`](octets.json) | 3 | An octet's digits, a number above 255, and a character of none |
| Total | 16 | |
";

/// The name of the pin's line in the made-up port's script.
pub const PIN_NAME: &str = "MADE_UP_PIN";

/// The families of the made-up hub, each its name, what it is about, and its cases.
pub fn families() -> Vec<(&'static str, &'static str, Vec<Json>)> {
    vec![
        (
            "counts",
            "Letters counted, and a limit passed or not.",
            vec![
                json!({"id": "counts.letters.1", "format": "letters", "input": "ab1c",
                    "accepted": 3}),
                json!({"id": "counts.letters.2", "format": "letters",
                    "input": "\u{1F600}xy", "accepted": 2}),
                json!({"id": "counts.letters-more-than.1", "format": "letters-more-than",
                    "options": {"max": 2}, "input": "abc", "accepted": true}),
                json!({"id": "counts.letters-more-than.2", "format": "letters-more-than",
                    "options": {"max": -1}, "input": "", "accepted": true}),
                json!({"id": "counts.letters-more-than.3", "format": "letters-more-than",
                    "options": {"max": 3}, "input": "abc", "accepted": false}),
            ],
        ),
        (
            "refusals",
            "Octets that are not UTF-8, and a digit where none belongs.",
            vec![
                json!({"id": "refusals.utf8-text.1", "format": "utf8-text", "octets": "80",
                    "refused": {"reason": "NOT_UTF8_START", "index": 0}}),
                json!({"id": "refusals.utf8-text.2", "format": "utf8-text", "octets": "61e282",
                    "refused": {"reason": "TRUNCATED", "index": 1}}),
                json!({"id": "refusals.utf8-text.3", "format": "utf8-text", "input": "ab",
                    "accepted": "ab"}),
                json!({"id": "refusals.digit-free.1", "format": "digit-free",
                    "input": "\u{1F600}a7", "refused": {"reason": "DIGIT", "index": 2}}),
                json!({"id": "refusals.digit-free.2", "format": "digit-free", "input": "ab",
                    "accepted": "ab"}),
                // The letters of the reason, which the refusal's Debug holds as its own.
                json!({"id": "refusals.digit-free.3", "format": "digit-free",
                    "input": "Digit 7", "refused": {"reason": "DIGIT", "index": 6}}),
                // The punctuation and a field's name of the refusal's Debug.
                json!({"id": "refusals.digit-free.4", "format": "digit-free",
                    "input": "x, digit: 5 }", "refused": {"reason": "DIGIT", "index": 10}}),
                // Three marks of punctuation before the digit, which no refusal holds.
                json!({"id": "refusals.digit-free.5", "format": "digit-free", "input": "~/%7",
                    "refused": {"reason": "DIGIT", "index": 3}}),
            ],
        ),
        (
            "octets",
            "An octet's digits, a number above 255, and a character of none.",
            vec![
                json!({"id": "octets.octet.1", "format": "octet", "input": "200",
                    "accepted": 200}),
                // The digits of the reason's own name, `Above255`, in the text.
                json!({"id": "octets.octet.2", "format": "octet", "input": "2550",
                    "refused": {"reason": "ABOVE_255", "index": 0}}),
                json!({"id": "octets.octet.3", "format": "octet", "input": "2x",
                    "refused": {"reason": "NOT_DIGIT", "index": 1}}),
            ],
        ),
    ]
}

/// The made-up hub's `check.py`, which the hub's tool reads for its spec: no format, so that the
/// tool plants no write and says so.
pub const CHECK: &str = "\"\"\"The made-up hub's spec, of no format.\"\"\"

import ltr8cases as lc

SPEC = lc.Spec({})
";

/// A made-up hub written and committed in a directory of its own, with the made-up port's
/// script that pins its commit; `readme` in place of the README, where given.
pub struct MadeUpHub {
    pub dir: TempDir,
    pub script: String,
}

impl MadeUpHub {
    pub fn new(readme: Option<&str>) -> MadeUpHub {
        MadeUpHub::with_tool(readme, None)
    }

    /// The made-up hub, with the hub's tool `ltr8cases.py` copied from `tool` and a `check.py` of
    /// no format beside it.
    pub fn with_tool(readme: Option<&str>, tool: Option<&Path>) -> MadeUpHub {
        let dir = TempDir::new("made-up-hub");
        let cases = dir.path.join("hub/conformance/cases");
        fs::create_dir_all(&cases).expect("the cases' directory");
        if let Some(tool) = tool {
            let tools = dir.path.join("hub/conformance/tools");
            fs::create_dir_all(&tools).expect("the tools' directory");
            fs::copy(tool, tools.join("ltr8cases.py")).expect("the hub's tool");
            fs::write(tools.join("check.py"), CHECK).expect("the spec");
        }
        fs::write(cases.join("README.md"), readme.unwrap_or(README)).expect("the README");
        for (name, about, family) in families() {
            fs::write(
                cases.join(format!("{name}.json")),
                file_text(name, about, &family),
            )
            .expect("a family");
        }
        let hub = dir.path.join("hub");
        git(&hub, &["init", "-q"]).expect("a repository");
        git(&hub, &["add", "-A"]).expect("the files added");
        git(&hub, &["commit", "-q", "-m", "the made-up hub"]).expect("a commit");
        let commit = git(&hub, &["rev-parse", "HEAD"]).expect("the commit");
        let script = dir.path.join("fetch.sh");
        fs::write(&script, format!("#!/bin/sh\n{PIN_NAME}=\"{commit}\"\n")).expect("the script");
        MadeUpHub {
            script: script.to_string_lossy().into_owned(),
            dir,
        }
    }

    pub fn root(&self) -> std::path::PathBuf {
        self.dir.path.join("hub")
    }
}

impl PortError for TextError {
    fn said(&self) -> Said {
        match *self {
            TextError::Syntax { reason, index } => {
                let name = match reason {
                    Reason::NotUtf8Start => "NOT_UTF8_START",
                    Reason::Truncated => "TRUNCATED",
                    Reason::Digit => "DIGIT",
                    Reason::NotDigit => "NOT_DIGIT",
                    Reason::Above255 => "ABOVE_255",
                };
                Said::new(Kind::Syntax, name).index(index)
            }
            TextError::Digit { index, digit } => Said::new(Kind::Syntax, "DIGIT")
                .index(index)
                .figure("digit", json!(digit)),
            TextError::Over255 { index } => Said::new(Kind::Syntax, "ABOVE_255").index(index),
        }
    }
}

/// The figure a refusal of `digit-free` takes from the value, as the adapter computes it from the
/// case: the value of the text's first digit.
fn digit_of(case: &super::suite::Case) -> std::collections::BTreeMap<String, Json> {
    let first = case
        .input_str()
        .and_then(|t| t.chars().find(char::is_ascii_digit));
    first
        .map(|c| ("digit".to_string(), json!(c as u8 - b'0')))
        .into_iter()
        .collect()
}

/// The options of a case as the made-up library's functions take them: no format of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub max: Option<i64>,
}

fn made(options: Option<&Options>) -> Made<Asked> {
    let max = options.and_then(|o| o.get("max")).and_then(Value::as_i64);
    Made::Format(Asked { max })
}

fn listing(options: &[(&'static str, super::adapter::Shape)], reasons: &[&'static str]) -> Listing {
    Listing {
        options: options.to_vec(),
        reasons: reasons.iter().map(|r| (*r, true)).collect(),
        reads_text: true,
        ..Listing::default()
    }
}

fn count_of(value: &Json) -> Result<u64, &'static str> {
    value.as_u64().ok_or("no count")
}

fn whether_of(value: &Json) -> Result<bool, &'static str> {
    value.as_bool().ok_or("no boolean")
}

fn text_of(value: &Json) -> Result<String, &'static str> {
    value.as_str().map(str::to_string).ok_or("no text")
}

fn count_fields(v: &u64) -> Json {
    json!(v)
}

fn whether_fields(v: &bool) -> Json {
    json!(v)
}

fn text_fields(v: &String) -> Json {
    json!(v)
}

/// The refusals of the made-up formats: `Over255` stands for `ABOVE_255`, which its `Debug`
/// spells not.
pub fn refusals() -> Vec<Refusal> {
    vec![
        Refusal {
            kind: Kind::Syntax,
            type_name: "TextError",
            variant: "Syntax",
            names: &[],
            stands: false,
        },
        Refusal {
            kind: Kind::Syntax,
            type_name: "TextError",
            variant: "Digit",
            names: &["DIGIT"],
            stands: false,
        },
        Refusal {
            kind: Kind::Syntax,
            type_name: "TextError",
            variant: "Over255",
            names: &["ABOVE_255"],
            stands: true,
        },
    ]
}

fn octet_of(value: &Json) -> Result<Octet, &'static str> {
    let text = value.as_u64().ok_or("no integer")?.to_string();
    octet(&text).map_err(|_| "no octet")
}

/// The fields of an octet read: its value.
pub fn octet_fields(v: &Octet) -> Json {
    json!(v.value())
}

fn letters_format() -> Box<dyn Asks> {
    let mut l = listing(&[], &[]);
    l.value = Some(integer_shape);
    let mut f = Format::new("letters", l, made, count_of, count_fields);
    f.reads
        .push(asks!(read_str, count_fields => |f, t| letters(t).sure()));
    f.reads.push(ReadEntry::by_value_str(
        "letters_with",
        Handed::Text,
        |_, t, k| letters_with(t, |text, n| k(handing(json!(n), text.as_bytes()))).sure(),
    ));
    Box::new(f)
}

fn letters_more_than_format() -> Box<dyn Asks> {
    let mut l = listing(&[("max", integer_shape)], &[]);
    l.value = Some(boolean_shape);
    let mut f = Format::new("letters-more-than", l, made, whether_of, whether_fields);
    f.reads.push(
        asks!(read_str, whether_fields => |f, t| letters_more_than(t, f.max.unwrap_or(0))
        .sure()),
    );
    Box::new(f)
}

fn utf8_text_format() -> Box<dyn Asks> {
    let mut l = listing(&[], &["NOT_UTF8_START", "TRUNCATED"]);
    l.value = Some(text_shape);
    let mut f = Format::new("utf8-text", l, made, text_of, text_fields);
    f.reads
        .push(asks!(read_octets, text_fields => |f, t| utf8_text(t).map(str::to_string)));
    f.refusals = refusals();
    f.reaches = vec!["Reason"];
    Box::new(f)
}

fn digit_free_format(unit: Unit) -> Box<dyn Asks> {
    let mut l = listing(&[], &["DIGIT"]);
    l.value = Some(text_shape);
    let mut f = Format::new("digit-free", l, made, text_of, text_fields);
    let read = asks!(read_str, text_fields => |f, t| digit_free(t).map(str::to_string));
    f.reads.push(read.counting(unit));
    f.write_text = Some(
        WriteText::new("write_digit_free", |_, t, into| match into {
            Target::Text(s) => write_digit_free(t, s),
            Target::Octets(v) => {
                let mut s = String::new();
                write_digit_free(t, &mut s)?;
                v.extend_from_slice(s.as_bytes());
                Ok(())
            }
        })
        .counting(unit),
    );
    f.refusals = refusals();
    f.reaches = vec!["Reason"];
    f.value_figures = Some(digit_of);
    Box::new(f)
}

/// The octet format's reads: the reader's one method, of a text and of octets, each form asked.
pub fn octet_reads() -> Vec<ReadEntry<OctetReader, Octet>> {
    vec![
        asks!(read_str, octet_fields => |f, t| f.read(t)),
        asks!(read_octets, octet_fields => |f, t| f.read(t)),
    ]
}

/// The octet format, its reads those given.
pub fn octet_format_of(reads: Vec<ReadEntry<OctetReader, Octet>>) -> Box<dyn Asks> {
    octet_format_with(reads, refusals())
}

/// The octet format, its reads and its refusals those given.
pub fn octet_format_with(
    reads: Vec<ReadEntry<OctetReader, Octet>>,
    rows: Vec<Refusal>,
) -> Box<dyn Asks> {
    octet_format_received(reads, rows, None)
}

/// The octet format, its reads those given, and the value of its form where `accepted` is one.
pub fn octet_format_formed(
    reads: Vec<ReadEntry<OctetReader, Octet>>,
    form_value: Option<fn(&Json) -> Json>,
) -> Box<dyn Asks> {
    let mut l = listing(&[], &["NOT_DIGIT", "ABOVE_255"]);
    l.value = Some(integer_shape);
    let mut f = Format::new(
        "octet",
        l,
        |_| Made::Format(OctetReader::default()),
        octet_of,
        octet_fields,
    );
    f.reads = reads;
    f.refusals = refusals();
    f.form_value = form_value;
    f.reaches = vec!["Reason"];
    Box::new(f)
}

/// The octet format, its reads, its refusals and its receiver those given.
pub fn octet_format_received(
    reads: Vec<ReadEntry<OctetReader, Octet>>,
    rows: Vec<Refusal>,
    receiver: Option<&'static str>,
) -> Box<dyn Asks> {
    let mut l = listing(&[], &["NOT_DIGIT", "ABOVE_255"]);
    l.value = Some(integer_shape);
    let mut f = Format::new(
        "octet",
        l,
        |_| Made::Format(OctetReader::default()),
        octet_of,
        octet_fields,
    );
    f.reads = reads;
    f.refusals = rows;
    f.receiver = receiver;
    f.unasked = vec![
        (
            "name",
            "an accessor of the format's own name, which no case states",
        ),
        ("judged", "a question of a closure, which no case states"),
    ];
    f.reaches = vec!["Reason"];
    Box::new(f)
}

/// The figures of a run of the made-up hub.
pub const COUNTS: Counts = Counts {
    run: 16,
    left_out: &[],
    skipped: &[],
    asked: &[
        (
            "digit-free: a run of the input in its words, the crate's own",
            66,
        ),
        (
            "digit-free: digit_free(a range of a str in its own characters)",
            5,
        ),
        ("digit-free: digit_free(a range of a str)", 5),
        ("digit-free: digit_free(str)", 5),
        ("digit-free: held by an altered read", 9),
        ("digit-free: held by an altered write", 24),
        ("digit-free: make", 5),
        ("digit-free: nothing to alter", 3),
        ("digit-free: nothing to alter of a write", 8),
        (
            "digit-free: write_digit_free(a range of a str, String with room)",
            5,
        ),
        ("digit-free: write_digit_free(a range of a str, String)", 5),
        (
            "digit-free: write_digit_free(a range of a str, Vec<u8> with room)",
            5,
        ),
        ("digit-free: write_digit_free(a range of a str, Vec<u8>)", 5),
        ("digit-free: write_digit_free(a str, String with room)", 5),
        ("digit-free: write_digit_free(a str, String)", 5),
        ("digit-free: write_digit_free(a str, Vec<u8> with room)", 5),
        ("digit-free: write_digit_free(a str, Vec<u8>)", 5),
        (
            "letters-more-than: letters_more_than(a range of a str in its own characters)",
            2,
        ),
        ("letters-more-than: letters_more_than(a range of a str)", 3),
        ("letters-more-than: letters_more_than(str)", 3),
        ("letters-more-than: make", 3),
        (
            "letters: letters(a range of a str in its own characters)",
            2,
        ),
        ("letters: letters(a range of a str)", 2),
        ("letters: letters(str)", 2),
        (
            "letters: letters_with(a range of a str in its own characters)",
            2,
        ),
        ("letters: letters_with(a range of a str)", 2),
        ("letters: letters_with(str)", 2),
        ("letters: make", 2),
        (
            "octet: a run of the input in its words, the crate's own",
            12,
        ),
        ("octet: held by an altered read", 12),
        ("octet: make", 3),
        ("octet: read(a range of a str in its own characters)", 3),
        ("octet: read(a range of a str)", 3),
        ("octet: read(a range of octets in its own characters)", 3),
        ("octet: read(a range of octets)", 3),
        ("octet: read(octets)", 3),
        ("octet: read(str)", 3),
        ("utf8-text: held by an altered read", 3),
        ("utf8-text: make", 3),
        ("utf8-text: nothing to alter", 3),
        (
            "utf8-text: utf8_text(a range of octets in its own characters)",
            3,
        ),
        ("utf8-text: utf8_text(a range of octets)", 3),
        ("utf8-text: utf8_text(octets)", 3),
    ],
};

/// The made-up port's adapter, of the hub's checkout at `hub`; its index of `digit-free`
/// counted in `unit`, which the library counts in UTF-16 units.
pub fn adapter(hub: &MadeUpHub, unit: Unit) -> Adapter {
    let script: &'static str = Box::leak(hub.script.clone().into_boxed_str());
    Adapter {
        hub: "made-up-hub",
        source: &["tests/reader/made_up"],
        crate_name: "hub::reader::made_up_lib",
        variable: "THE_MADE_UP_HUB",
        pin: Pin {
            script,
            name: PIN_NAME,
        },
        formats: vec![
            letters_format(),
            letters_more_than_format(),
            utf8_text_format(),
            digit_free_format(unit),
            octet_format_of(octet_reads()),
        ],
        declared: vec![],
        own: vec![],
        sections: vec![
            (
                "The formats",
                Section::Nothing("its table names the four functions, each a format here"),
            ),
            (
                "The reasons",
                Section::Nothing("its table is read as a table of names"),
            ),
            (
                "The options",
                Section::Nothing("its table is read as a table of names"),
            ),
        ],
        differences: vec![],
        counts: COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![(
            "octet",
            "the function OctetReader::read calls, asked through it",
        )],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![],
        value_members: vec![(
            "Octet",
            &[
                ("value", Member::Asked),
                (
                    "is_zero",
                    Member::Unasked("a question of the value that no case states"),
                ),
                (
                    "parse",
                    Member::Unasked("the read `octet` makes, which the octet format asks"),
                ),
            ],
        )],
    }
}

/// Whether a path is of the made-up library's source, which names the made-up hub alone.
pub fn is_made_up(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "made_up")
}
