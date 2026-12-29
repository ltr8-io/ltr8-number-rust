//! A refusal holds nothing of the input: in its `Display`, its `Debug` (`{:?}` and `{:#?}`), and
//! so in every field, since the reader holds each error type's `Debug` derived (`surface`), and a
//! derived `Debug` writes every field; and no `source()`. A refusal of a read and one of a write
//! are held alike.
//!
//! What is looked for: each character of the input outside printable ASCII, as itself and as its
//! escapes (`\u{e9}`, `\u00e9`); each run of three octets of the input holding one outside
//! printable ASCII, as base16 in either case, as `\x..` escapes and as the decimal list `Debug` of
//! a slice writes; and each run of three octets or more that the input and the words share, as
//! the words hold it or as base16 or a decimal list in them. A figure the refusal carries is exempt
//! where a run equals it whole, and nothing else is.
//!
//! A shared run is the input's only where it moves with the input: the text is asked again with
//! the run's digits and letters moved to others of their kind, and where the refusal is the same,
//! of kind, name, index, count, bound and figures, its words must be the same too. Where they are,
//! the run is the crate's own wording (a reason's digits, a field's name, `Debug`'s punctuation);
//! where they differ, it is a fault. No list of the crate's words is kept. A run of no digit or
//! letter cannot be moved, and one whose every move changes the refusal cannot be told: the run
//! counts each, under `NOT HELD`.
//!
//! The words as a whole are held the same way: the text is asked again with its digits and letters
//! moved, but the run the refusal points at, and where the refusal is the same its words must be.

use std::collections::{BTreeSet, HashSet};
use std::fmt::{self, Write};

use super::adapter::Port;
use super::json::{self, Json};
use super::suite::{Case, Hub};

/// Whether a refusal is of a read or of a write: the names of what the run notes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Read,
    Write,
}

/// The ends of the names the run notes alone, of the words as a whole and of each shared run, and
/// whether each is a claim the run could not hold.
pub const NOTES: [(&str, bool); 9] = [
    (": held by an altered read", false),
    (": held by no altered read", true),
    (": nothing to alter", false),
    (": held by an altered write", false),
    (": held by no altered write", true),
    (": nothing to alter of a write", false),
    (": a run of the input in its words, the crate's own", false),
    (
        ": a run of the input in its words, held by no altered ask",
        true,
    ),
    (
        ": a run of the input in its words, of no digit or letter",
        true,
    ),
];

const HELD: [usize; 2] = [0, 3];
const UNHELD: [usize; 2] = [1, 4];
const NOTHING: [usize; 2] = [2, 5];
const RUN_OWN: usize = 6;
const RUN_UNTOLD: usize = 7;
const RUN_UNMOVED: usize = 8;

/// A text the caller gave that a refusal must not hold: its octets, what it is, and the octet the
/// refusal points at, if any.
pub struct Item {
    pub octets: Vec<u8>,
    pub what: &'static str,
    pub at: Option<usize>,
}

/// What the caller gave that a refusal must not hold.
pub struct Source {
    pub items: Vec<Item>,
    pub of: Of,
}

impl Source {
    /// The source of a read of a form of a case.
    pub fn of_read(case: &Case, form: &super::forms::Form) -> Source {
        let read = form.buffer[form.start..form.end].to_vec();
        Source {
            items: vec![Item {
                octets: read,
                what: "the text read",
                at: at_of(case),
            }],
            of: Of::Read,
        }
    }

    /// The source of a write of a case's value: each string it holds.
    pub fn of_write(case: &Case) -> Source {
        let mut texts = Vec::new();
        if let Some(value) = &case.value {
            strings_of(value, &mut texts);
        }
        Source {
            items: texts
                .into_iter()
                .map(|t| Item {
                    octets: t.into_bytes(),
                    what: "a string of the value",
                    at: None,
                })
                .collect(),
            of: Of::Write,
        }
    }

    /// The source of a write of the case's text.
    pub fn of_text(case: &Case, text: &str) -> Source {
        Source {
            items: vec![Item {
                octets: text.as_bytes().to_vec(),
                what: "the text written",
                at: at_of(case),
            }],
            of: Of::Write,
        }
    }
}

/// The octet of the input the case's refusal points at.
fn at_of(case: &Case) -> Option<usize> {
    case.refused_u64("index").map(|i| i as usize).and_then(|i| {
        match (case.input_str(), &case.octets) {
            (Some(text), _) => super::forms::octet_of_code_point(text, i),
            (None, Some(_)) => Some(i),
            _ => None,
        }
    })
}

/// Each string a value holds, in order.
pub fn strings_of(value: &Json, out: &mut Vec<String>) {
    match value {
        Json::String(s) => out.push(s.clone()),
        Json::Array(items) => items.iter().for_each(|v| strings_of(v, out)),
        Json::Object(map) => map.values().for_each(|v| strings_of(v, out)),
        _ => {}
    }
}

/// The value with its `k`th string, in the order `strings_of` gives, put in place of the one it
/// holds.
pub fn with_string(value: &Json, k: usize, text: &str) -> Json {
    fn walk(value: &Json, k: usize, text: &str, seen: &mut usize) -> Json {
        match value {
            Json::String(s) => {
                let at = *seen;
                *seen += 1;
                Json::String(if at == k { text.to_string() } else { s.clone() })
            }
            Json::Array(items) => {
                Json::Array(items.iter().map(|v| walk(v, k, text, seen)).collect())
            }
            Json::Object(map) => Json::Object(
                map.iter()
                    .map(|(key, v)| (key.clone(), walk(v, k, text, seen)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    walk(value, k, text, &mut 0)
}

/// A byte moved to its partner of its kind: a digit to the other of its pair, `0` and `1`, `2`
/// and `3`, and on, so that a figure keeps its size; a letter to the next, in its case.
pub fn moved(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b'0' + ((b - b'0') ^ 1),
        b'z' => b'a',
        b'Z' => b'A',
        _ if b.is_ascii_alphabetic() => b + 1,
        _ => b,
    }
}

/// The punctuation a run of it alone is moved through, each to the next, the last to the first.
const PUNCTUATION: &[u8] = b"!#$%&*+,-./:;<=>?@^_|~";

/// A byte of punctuation moved to the next of `PUNCTUATION`; any other kept.
fn punctuation_moved(b: u8) -> u8 {
    match PUNCTUATION.iter().position(|p| *p == b) {
        Some(at) => PUNCTUATION[(at + 1) % PUNCTUATION.len()],
        None => b,
    }
}

/// A byte moved by one: a digit down, or up from `0`; a letter to the next.
fn nudged(b: u8) -> u8 {
    match b {
        b'0' => b'1',
        b'1'..=b'9' => b - 1,
        _ => moved(b),
    }
}

/// The alterations of octets tried in turn, each keeping the run of ASCII digits and letters that
/// `at` stands in: the last digit of each other run of digits moved down by one, or up from `0`;
/// moved up by one, or down from `9`; every other digit moved to its partner, those after `at`,
/// those before it; the letters moved; both; and the last octet alone. A read that judges a field
/// by its value is given others of a like value, so that it refuses as it did.
pub fn alterations(octets: &[u8], at: Option<usize>) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let alnum = |i: usize| octets.get(i).is_some_and(|b| b.is_ascii_alphanumeric());
    let (kept_from, kept_to) = match at {
        Some(at) if alnum(at) => {
            let mut from = at;
            while from > 0 && alnum(from - 1) {
                from -= 1;
            }
            let mut to = at;
            while alnum(to) {
                to += 1;
            }
            (from, to)
        }
        Some(at) => (at, at + 1),
        None => (usize::MAX, usize::MAX),
    };
    let at_ = at.unwrap_or(usize::MAX);
    let last_digit =
        |i: usize| octets[i].is_ascii_digit() && !octets.get(i + 1).is_some_and(u8::is_ascii_digit);
    for run in [true, false] {
        let kept = |i: usize| {
            if run {
                (kept_from..kept_to).contains(&i)
            } else {
                i == at_
            }
        };
        let mut push = |moves: &dyn Fn(usize, u8) -> Option<u8>| {
            let altered: Vec<u8> = octets
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    if kept(i) {
                        *b
                    } else {
                        moves(i, *b).unwrap_or(*b)
                    }
                })
                .collect();
            if altered != octets && !out.contains(&altered) {
                out.push(altered);
            }
        };
        push(&|i, b| last_digit(i).then(|| if b > b'0' { b - 1 } else { b + 1 }));
        push(&|i, b| last_digit(i).then(|| if b < b'9' { b + 1 } else { b - 1 }));
        push(&|_, b| b.is_ascii_digit().then(|| moved(b)));
        if let Some(at) = at {
            push(&|i, b| (i > at && b.is_ascii_digit()).then(|| moved(b)));
            push(&|i, b| (i < at && b.is_ascii_digit()).then(|| moved(b)));
        }
        push(&|_, b| b.is_ascii_alphabetic().then(|| moved(b)));
        push(&|_, b| b.is_ascii_alphanumeric().then(|| moved(b)));
        let last = octets.len().saturating_sub(1);
        push(&|i, b| (i == last && b.is_ascii_alphanumeric()).then(|| moved(b)));
    }
    out
}

/// The alterations of a run of octets, tried in turn, that move it and nothing else: every digit
/// and letter of it moved to its partner; its last nudged by one; its first nudged by one.
fn run_alterations(octets: &[u8], from: usize, to: usize) -> Vec<Vec<u8>> {
    let alnum: Vec<usize> = (from..to)
        .filter(|i| octets[*i].is_ascii_alphanumeric())
        .collect();
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut push = |at: &[usize], how: fn(u8) -> u8| {
        let mut altered = octets.to_vec();
        for i in at {
            altered[*i] = how(altered[*i]);
        }
        if altered != octets && !out.contains(&altered) {
            out.push(altered);
        }
    };
    push(&alnum, moved);
    if let Some(last) = alnum.last() {
        push(&[*last], nudged);
    }
    if let Some(first) = alnum.first() {
        push(&[*first], nudged);
    }
    out
}

/// Each item spelt into one string.
fn spelt<T>(
    items: impl Iterator<Item = T>,
    spell: impl Fn(&mut String, T) -> fmt::Result,
) -> String {
    let mut out = String::new();
    for item in items {
        let _ = spell(&mut out, item);
    }
    out
}

fn words_of(port: &Port) -> [(&'static str, &str); 3] {
    [
        ("its message", port.display.as_str()),
        ("its Debug", port.debug.as_str()),
        ("its pretty Debug", port.pretty.as_str()),
    ]
}

/// The octets the words spell: themselves, each run of six base16 digits or more read at each of
/// its two alignments, and each decimal list of three octets or more, as `Debug` of a slice
/// writes it.
/// The spellings of a character outside printable ASCII the leak hold looks for: itself, Rust's
/// escapes, `\u{..}` and UTF-16's `\u....` in either case, `U+....`, and its decimal code point
/// after `#` or as an HTML reference.
pub fn character_forms(c: char) -> Vec<String> {
    let n = u32::from(c);
    let mut units = [0u16; 2];
    let utf16 = c.encode_utf16(&mut units);
    let mut forms = vec![
        c.to_string(),
        c.escape_debug().to_string(),
        c.escape_unicode().to_string(),
        format!("\\u{{{n:X}}}"),
        spelt(utf16.iter(), |s, u| write!(s, "\\u{u:04x}")),
        spelt(utf16.iter(), |s, u| write!(s, "\\u{u:04X}")),
        format!("U+{n:04X}"),
        format!("u+{n:04x}"),
        format!("#{n}"),
        format!("&#x{n:X};"),
    ];
    forms.dedup();
    forms
}

/// The spellings of three octets, one of them outside printable ASCII, the leak hold looks for:
/// `\x..` and hexadecimal joined by nothing, a space or a comma and a space, bare or after `0x`,
/// in either case, and Rust's escape.
pub fn octet_forms(window: &[u8]) -> Vec<String> {
    let decimal: Vec<String> = window.iter().map(u8::to_string).collect();
    let mut forms = vec![window.escape_ascii().to_string(), decimal.join(", ")];
    for upper in [false, true] {
        let hex = |b: &u8| {
            if upper {
                format!("{b:02X}")
            } else {
                format!("{b:02x}")
            }
        };
        let each: Vec<String> = window.iter().map(hex).collect();
        forms.push(
            each.iter()
                .map(|h| format!("\\x{h}"))
                .collect::<Vec<_>>()
                .concat(),
        );
        for join in ["", " ", ", "] {
            forms.push(each.join(join));
            let prefixed: Vec<String> = each.iter().map(|h| format!("0x{h}")).collect();
            forms.push(prefixed.join(join));
        }
    }
    forms
}

/// Whether every place the words hold the run lies within a figure of the refusal the words
/// spell whole, as a part of a bound's text: the figure's, and none of the input's own.
fn within_figures(words: &[u8], run: &[u8], figures: &BTreeSet<Vec<u8>>) -> bool {
    let mut covered = vec![false; words.len()];
    for figure in figures.iter().filter(|f| f.len() > run.len()) {
        for at in places(words, figure) {
            covered[at..at + figure.len()].fill(true);
        }
    }
    let mut held = places(words, run).peekable();
    held.peek().is_some() && held.all(|at| covered[at..at + run.len()].iter().all(|c| *c))
}

/// Each place `within` holds `run`.
fn places<'a>(within: &'a [u8], run: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    within
        .windows(run.len().max(1))
        .enumerate()
        .filter(move |(_, w)| !run.is_empty() && *w == run)
        .map(|(at, _)| at)
}

fn spellings(words: &str) -> Vec<Vec<u8>> {
    let bytes = words.as_bytes();
    let mut out = vec![bytes.to_vec()];
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_hexdigit() {
            i += 1;
            continue;
        }
        let from = i;
        while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
            i += 1;
        }
        if i - from >= 6 {
            for skip in [0, 1] {
                let run = &words[from + skip..i];
                let decoded: Vec<u8> = run
                    .as_bytes()
                    .chunks_exact(2)
                    .filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
                    .collect();
                if decoded.len() >= 3 {
                    out.push(decoded);
                }
            }
        }
    }
    let mut i = 0;
    while i < bytes.len() {
        let starts = bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_digit());
        if !starts {
            i += 1;
            continue;
        }
        let mut list: Vec<u8> = Vec::new();
        loop {
            let from = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            match words[from..i].parse::<u8>() {
                Ok(b) => list.push(b),
                Err(_) => break,
            }
            let more = bytes
                .get(i..i + 3)
                .is_some_and(|n| n[0] == b',' && n[1] == b' ' && n[2].is_ascii_digit());
            if !more {
                break;
            }
            i += 2;
        }
        if list.len() >= 3 {
            out.push(list);
        }
    }
    out
}

/// The runs of three octets or more that `input` and `words` share, each the longest from where
/// it starts: where it starts in `input`, and its length.
fn shared_runs(input: &[u8], words: &[u8]) -> Vec<(usize, usize)> {
    if input.len() < 3 || words.len() < 3 {
        return Vec::new();
    }
    let grams: HashSet<&[u8]> = words.windows(3).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 <= input.len() {
        if !grams.contains(&input[i..i + 3]) {
            i += 1;
            continue;
        }
        let mut len = 3;
        while i + len < input.len() && contains(words, &input[i..i + len + 1]) {
            len += 1;
        }
        out.push((i, len));
        i += len;
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// What a refusal holds of the input, each a fault. `again` asks the same entry of the `k`th item
/// of the source altered, and answers its refusal, where it refuses.
pub fn leak_faults(
    hub: &Hub,
    case: &Case,
    port: &Port,
    source: &Source,
    again: &dyn Fn(usize, &[u8]) -> Option<Port>,
) -> Vec<String> {
    let mut faults: Vec<String> = Vec::new();
    if port.type_name == "planted" || !hub.on("a refusal holds nothing of the input") {
        return faults;
    }
    let of = source.of as usize;
    let note = |end: usize| {
        hub.tally
            .borrow_mut()
            .note(&format!("{}{}", case.format, NOTES[end].0));
    };
    let same_refusal = |other: &Port| other.figures() == port.figures();
    let same_words = |other: &Port| {
        words_of(other)
            .iter()
            .zip(words_of(port).iter())
            .all(|(a, b)| a.1 == b.1)
    };
    let fault = |faults: &mut Vec<String>, words: String| {
        if !faults.contains(&words) {
            faults.push(words);
        }
    };
    // The words as a whole, held by an altered ask of each item; each item's octets that a read
    // giving the same words moved.
    let mut proved: Vec<Vec<bool>> = source
        .items
        .iter()
        .map(|i| vec![false; i.octets.len()])
        .collect();
    let mut kinds = Vec::new();
    for (k, item) in source.items.iter().enumerate() {
        let tried = alterations(&item.octets, item.at);
        if tried.is_empty() {
            kinds.push(NOTHING[of]);
            continue;
        }
        let mut held = false;
        for altered in tried {
            let Some(other) = again(k, &altered) else {
                continue;
            };
            if !same_refusal(&other) {
                continue;
            }
            held = true;
            if same_words(&other) {
                for (i, b) in altered.iter().enumerate() {
                    proved[k][i] = *b != item.octets[i];
                }
            } else if hub.on("the words are the crate's own") {
                fault(
                    &mut faults,
                    "refusal changes its words with the text where the refusal does not"
                        .to_string(),
                );
            }
            break;
        }
        kinds.push(if held { HELD[of] } else { UNHELD[of] });
    }
    let kind = if kinds.contains(&UNHELD[of]) {
        UNHELD[of]
    } else if kinds.contains(&HELD[of]) {
        HELD[of]
    } else {
        NOTHING[of]
    };
    note(kind);
    let stated = json::json_text(
        &Json::Object(case.options.clone().unwrap_or_default()),
        json::Order::Sorted,
    );
    let mut figures: BTreeSet<Vec<u8>> = BTreeSet::new();
    if let Some(count) = port.said.count {
        figures.insert(count.to_string().into_bytes());
    }
    let mut figure = |f: &Json| match f {
        Json::String(s) => figures.insert(s.clone().into_bytes()),
        other => figures.insert(other.to_string().into_bytes()),
    };
    if let Some(bound) = &port.said.bound {
        figure(bound);
    }
    for f in port
        .said
        .figures
        .values()
        .chain(port.said.spellings.values())
    {
        figure(f);
    }
    let mut characters: Vec<(char, Vec<String>)> = Vec::new();
    let mut windows: Vec<Vec<String>> = Vec::new();
    for item in &source.items {
        if let Ok(text) = std::str::from_utf8(&item.octets) {
            for c in text.chars() {
                let printable = (' '..='~').contains(&c);
                if !printable && !stated.contains(c) && !characters.iter().any(|(d, _)| *d == c) {
                    characters.push((c, character_forms(c)));
                }
            }
        }
        for window in item.octets.windows(3) {
            if !window.iter().all(|b| (0x20..=0x7E).contains(b)) {
                windows.push(octet_forms(window));
            }
        }
    }
    for (what, words) in words_of(port) {
        // Each character outside printable ASCII, as itself or spelt, and each run of three
        // octets holding one, spelt: none to look for where the input is printable ASCII.
        for (c, forms) in &characters {
            let skip = usize::from(*c == '\n' && what == "its pretty Debug");
            if forms[skip..].iter().any(|f| words.contains(f.as_str())) {
                fault(
                    &mut faults,
                    format!(
                        "refusal: {what} holds a character of the input outside printable ASCII"
                    ),
                );
                break;
            }
        }
        if windows.iter().flatten().any(|f| words.contains(f.as_str())) {
            fault(
                &mut faults,
                format!("refusal: {what} holds the octets of the input, spelt"),
            );
        }
        // Each run the input and the words share, as they hold it, in base16, or as a list: the
        // input's only where it moves with the input.
        for spelling in spellings(words) {
            for (k, item) in source.items.iter().enumerate() {
                for (from, len) in shared_runs(&item.octets, &spelling) {
                    let to = from + len;
                    let run = &item.octets[from..to];
                    // A figure of the refusal, whole, or with the punctuation and spaces around
                    // it that the words set it in.
                    let core = run
                        .iter()
                        .position(u8::is_ascii_alphanumeric)
                        .zip(run.iter().rposition(u8::is_ascii_alphanumeric))
                        .map_or(&run[..0], |(a, b)| &run[a..=b]);
                    if figures.contains(run)
                        || figures.contains(core)
                        || within_figures(&spelling, run, &figures)
                    {
                        continue;
                    }
                    let alnum: Vec<usize> = (from..to)
                        .filter(|i| item.octets[*i].is_ascii_alphanumeric())
                        .collect();
                    // A refusal the moved text changes, whose words then hold the moved run where
                    // they held the run, moves its words with the input, whatever it became.
                    // A figure the refusal takes from the text moves its words lawfully: only a
                    // refusal of the same figures, whatever its kind and name, is held so.
                    let moves = |other: &Port, altered: &[u8]| {
                        let (a, b) = (&port.said, &other.said);
                        if (&a.figures, a.count, &a.bound) != (&b.figures, b.count, &b.bound) {
                            return false;
                        }
                        let new = &altered[from..to];
                        words_of(port)
                            .iter()
                            .zip(words_of(other).iter())
                            .any(|(a, b)| {
                                contains(a.1.as_bytes(), run)
                                    && contains(b.1.as_bytes(), new)
                                    && !contains(b.1.as_bytes(), run)
                            })
                    };
                    let leaks = |faults: &mut Vec<String>| {
                        fault(
                            faults,
                            format!(
                                "refusal: {what} holds a run of {}, which moves with it",
                                item.what
                            ),
                        );
                    };
                    if alnum.is_empty() {
                        // A run of punctuation alone, each moved to the next of its kind.
                        let mut altered = item.octets.clone();
                        for b in &mut altered[from..to] {
                            *b = punctuation_moved(*b);
                        }
                        let other = again(k, &altered);
                        match other {
                            Some(other)
                                if hub.on("the words are the crate's own")
                                    && moves(&other, &altered) =>
                            {
                                leaks(&mut faults)
                            }
                            _ => note(RUN_UNMOVED),
                        }
                        continue;
                    }
                    if alnum.iter().all(|i| proved[k][*i]) {
                        note(RUN_OWN);
                        continue;
                    }
                    let mut told = false;
                    for altered in run_alterations(&item.octets, from, to) {
                        let Some(other) = again(k, &altered) else {
                            continue;
                        };
                        if !same_refusal(&other) {
                            if hub.on("the words are the crate's own") && moves(&other, &altered) {
                                told = true;
                                leaks(&mut faults);
                                break;
                            }
                            continue;
                        }
                        told = true;
                        if same_words(&other) {
                            note(RUN_OWN);
                        } else if hub.on("the words are the crate's own") {
                            leaks(&mut faults);
                        }
                        break;
                    }
                    if !told {
                        note(RUN_UNTOLD);
                    }
                }
            }
        }
    }
    faults
}
