//! The forms a case's text is asked in: whole, in its own allocation, and as a slice of a larger
//! text with surroundings on either side, as a `&str` and as octets.
//!
//! The surroundings of a `&str` hold a character past U+FFFF and one beyond ASCII, the one past
//! U+FFFF, of four octets, directly beside the range on either side; those of octets hold octets
//! that are no UTF-8, directly beside the range, and the UTF-8 of a character past U+FFFF. They
//! are chosen from characters no case of the hub holds, so that no answer is one of the
//! surroundings' own. A text is also asked among its own characters (its first three times before
//! it and its last three times after), so that a read that runs on past its range's end reads what
//! continues the text.

use std::collections::BTreeSet;

use super::adapter::Takes;
use super::suite::{Around, Hub};

/// Candidates for the surroundings, in the order they are tried: before, and after.
const BEFORE: [&str; 4] = [
    "\u{A7}\u{1F40D}",
    "\u{2020}\u{1F600}",
    "\u{2603}\u{1D11E}",
    "\u{FE}\u{10FFFD}",
];
const AFTER: [&str; 4] = [
    "\u{1F980}\u{B6}",
    "\u{1F601}\u{2021}",
    "\u{1D11F}\u{2604}",
    "\u{10FFFC}\u{FD}",
];

/// The name of the form among a text's own characters.
pub const CONTINUED: &str = "in its own characters";

/// The surroundings of the hub's ranges: the first pair of candidates whose characters no case
/// holds.
pub fn around_of(hub: &Hub) -> Around {
    let held = characters_of(hub);
    let free = |c: &&str| !c.chars().any(|ch| held.contains(&ch));
    let before = BEFORE.iter().copied().find(free).unwrap_or("");
    let after = AFTER.iter().copied().find(free).unwrap_or("");
    let octets = |text: &str, invalid: u8, first: bool| {
        let mut out = Vec::new();
        if first {
            out.extend_from_slice(text.as_bytes());
            out.push(invalid);
        } else {
            out.push(invalid);
            out.extend_from_slice(text.as_bytes());
        }
        out
    };
    Around {
        before: before.to_string(),
        after: after.to_string(),
        before_octets: octets(before, 0xFF, true),
        after_octets: octets(after, 0xFE, false),
    }
}

fn characters_of(hub: &Hub) -> BTreeSet<char> {
    let mut held = BTreeSet::new();
    for case in hub.cases() {
        for text in [&case.input, &case.written].into_iter().flatten() {
            held.extend(text.points.iter().filter_map(|p| char::from_u32(*p)));
        }
        if let Some(octets) = &case.octets {
            held.extend(String::from_utf8_lossy(octets).chars());
        }
    }
    held
}

/// The fault of surroundings that no candidate gives, named by the characters the cases hold.
pub fn around_faults(hub: &Hub) -> Vec<String> {
    let held = characters_of(hub);
    let mut faults = Vec::new();
    for (what, chosen, candidates) in [
        ("before", &hub.around.before, &BEFORE),
        ("after", &hub.around.after, &AFTER),
    ] {
        if chosen.is_empty() || chosen.chars().any(|c| held.contains(&c)) {
            faults.push(format!(
                "no surroundings {what} a range are free: the cases hold a character of each of \
                 {candidates:?}"
            ));
        }
    }
    faults
}

/// A form a text is asked in.
#[derive(Clone, Debug)]
pub struct Form {
    /// The name the tally gives it.
    pub name: String,
    pub takes: Takes,
    /// The buffer it is cut from, and where the text is in it, in octets.
    pub buffer: Vec<u8>,
    pub start: usize,
    pub end: usize,
    /// Whether it is a slice of a larger buffer.
    pub ranged: bool,
}

impl Form {
    /// The text as a `&str`, which a form of a string is.
    pub fn str_of<'a>(&self, buffer: &'a str) -> &'a str {
        &buffer[self.start..self.end]
    }
}

/// The forms of a case's text: of a `&str` where it is one and an entry takes one, and of octets
/// where an entry takes them; each whole, and each ranged where an entry is.
pub fn forms_of(
    hub: &Hub,
    text: Option<&str>,
    octets: Option<&[u8]>,
    takes: &BTreeSet<Takes>,
    around: &[(&'static str, &'static str)],
) -> Vec<Form> {
    let mut out = Vec::new();
    let whole = |name: &str, takes: Takes, bytes: &[u8]| Form {
        name: name.to_string(),
        takes,
        buffer: bytes.to_vec(),
        start: 0,
        end: bytes.len(),
        ranged: false,
    };
    let ranged = |name: String, takes: Takes, before: &[u8], bytes: &[u8], after: &[u8]| {
        let mut buffer = Vec::with_capacity(before.len() + bytes.len() + after.len());
        buffer.extend_from_slice(before);
        buffer.extend_from_slice(bytes);
        buffer.extend_from_slice(after);
        Form {
            name,
            takes,
            buffer,
            start: before.len(),
            end: before.len() + bytes.len(),
            ranged: true,
        }
    };
    let a = &hub.around;
    if let (Some(text), true) = (text, takes.contains(&Takes::Str)) {
        out.push(whole("str", Takes::Str, text.as_bytes()));
        out.push(ranged(
            "a range of a str".into(),
            Takes::Str,
            a.before.as_bytes(),
            text.as_bytes(),
            a.after.as_bytes(),
        ));
        if let (Some(first), Some(last)) = (text.chars().next(), text.chars().last()) {
            let before: String = [first; 3].iter().collect();
            let after: String = [last; 3].iter().collect();
            out.push(ranged(
                format!("a range of a str {CONTINUED}"),
                Takes::Str,
                before.as_bytes(),
                text.as_bytes(),
                after.as_bytes(),
            ));
        }
        for (at, (before, after)) in around.iter().enumerate() {
            out.push(ranged(
                format!("a range of a str within the hub's surroundings {}", at + 1),
                Takes::Str,
                before.as_bytes(),
                text.as_bytes(),
                after.as_bytes(),
            ));
        }
    }
    let bytes = octets.or(text.map(str::as_bytes));
    if let (Some(bytes), true) = (bytes, takes.contains(&Takes::Octets)) {
        out.push(whole("octets", Takes::Octets, bytes));
        out.push(ranged(
            "a range of octets".into(),
            Takes::Octets,
            &a.before_octets,
            bytes,
            &a.after_octets,
        ));
        if let (Some(first), Some(last)) = (bytes.first(), bytes.last()) {
            out.push(ranged(
                format!("a range of octets {CONTINUED}"),
                Takes::Octets,
                &[*first; 3],
                bytes,
                &[*last; 3],
            ));
        }
        for (at, (before, after)) in around.iter().enumerate() {
            out.push(ranged(
                format!("a range of octets within the hub's surroundings {}", at + 1),
                Takes::Octets,
                before.as_bytes(),
                bytes,
                after.as_bytes(),
            ));
        }
    }
    out
}

/// The octet index of the code-point index `at` of a text.
pub fn octet_of_code_point(text: &str, at: usize) -> Option<usize> {
    if at == text.chars().count() {
        return Some(text.len());
    }
    text.char_indices().nth(at).map(|(i, _)| i)
}

/// The code-point index of an octet index of a text: exact, before a character or at the end,
/// and a fault where it falls inside one or outside the text.
pub fn code_point_of_octet(text: &str, at: usize) -> Result<usize, String> {
    if at > text.len() {
        return Err(format!(
            "the index {at} is past the text's end, at {}",
            text.len()
        ));
    }
    if !text.is_char_boundary(at) {
        return Err(format!("the index {at} falls inside a character"));
    }
    Ok(text[..at].chars().count())
}

/// The code-point index of a UTF-16 index of a text, exact.
pub fn code_point_of_utf16(text: &str, at: usize) -> Result<usize, String> {
    let mut units = 0;
    for (i, c) in text.chars().enumerate() {
        if units == at {
            return Ok(i);
        }
        units += c.len_utf16();
        if units > at {
            return Err(format!("the UTF-16 index {at} falls inside a character"));
        }
    }
    if units == at {
        Ok(text.chars().count())
    } else {
        Err(format!("the UTF-16 index {at} is past the text's end"))
    }
}
