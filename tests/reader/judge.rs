//! A case judged against a format of the port: every read in every form, every write into both
//! sinks, the checks, the write of a text, the spelling out of bounds and its read back, and the
//! read again of a value refused for a constraint. A format's types are erased behind `Asks`, so
//! that an adapter's formats of different types sit in one list.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use serde_json::Value;

use super::adapter::{
    A_PART_GIVEN, Answer, Gives, HANDED_TEXT, Handed, Kind, Listing, Made, More, Options, Port,
    ReadEntry, Refusal, THE_TEXT_GIVEN, TOKEN, Takes, Target, Unit, WriteEntry, WriteText, Wrote,
};
use super::forms::{self, Form};
use super::json::{Json, same_json, shown};
use super::leak::{self, Source};
use super::suite::{COUNT, Case, Hub, LENGTHS, Reach, breaks, partner_of};

/// A format of the port, as its adapter states it.
pub struct Format<F, V> {
    pub name: &'static str,
    pub listing: Listing,
    /// The format made from a case's options, or its refusal of them, as data.
    pub make: fn(Option<&Options>) -> Made<F>,
    /// The short name of the type a refusal of options is, of the factory that makes the format.
    pub options_refusal: &'static str,
    /// Each step before the factory that may refuse the options, by its name, with the short name
    /// of its refusal's type: a profile made before the format.
    pub step_refusals: Vec<(&'static str, &'static str)>,
    /// The format of no option, by its name: `STANDARD`.
    pub standard: Option<(&'static str, F)>,
    /// The format built again from its accessors, where it has them.
    pub rebuilt: Option<fn(&F) -> F>,
    /// Where `accepted` is a form, the value the hub's README says a read of the form gives, of
    /// the form: each read is held to it, but a read that answers the form (`answers_form`).
    pub form_value: Option<fn(&Json) -> Json>,
    /// The full name of the type whose members the entries are, where it is not `F`: a type of
    /// the crate whose own functions read and write, as a value type's `parse`, so that `F` is
    /// the adapter's own and the surface holds the entries as that type's members.
    pub receiver: Option<&'static str>,
    /// The host's value of a value as the hub states it, or why the host's types cannot make it.
    pub value: fn(&Json) -> Result<V, &'static str>,
    /// The value as the hub states it, of the host's.
    pub fields: fn(&V) -> Json,
    pub reads: Vec<ReadEntry<F, V>>,
    pub writes: Vec<WriteEntry<F, V>>,
    pub write_text: Option<WriteText<F>>,
    /// Each variant of an error type the format refuses with, and its kind.
    pub refusals: Vec<Refusal>,
    /// The bound a refusal carries for an option that is no integer, as the hub would state it,
    /// of the option's value; none where the reader is to hold no bound of it.
    pub option_figure: fn(&str, &Json) -> Option<Json>,
    /// The bound a refusal carries for an option the case does not set, which holds a default.
    pub default_figures: Vec<(&'static str, Json)>,
    /// The bound a limit's refusal carries, where it is not the README's figure: the port's
    /// answer, which the run lists.
    pub limit_bound: Option<fn(&str, &Case) -> Option<Json>>,
    /// Each writer's reason the port gives by its limit refusal, with that limit.
    pub writer_limits: Vec<(&'static str, &'static str)>,
    /// Each writer's reason the port gives by its syntax refusal, the type its reads refuse with.
    pub writer_syntax: Vec<&'static str>,
    /// The options of a read again, as the README sets them, of the case's less those left out.
    pub read_again: fn(Options) -> Options,
    /// The digits of the run a bound of a run of digits bounds, in a text written.
    pub digit_run: Option<fn(&str, &str) -> Option<u64>>,
    /// Surroundings the hub's README states for a range, beside the reader's own.
    pub around: Vec<(&'static str, &'static str)>,
    /// The keys of a value read that a case may leave out, which are then not compared.
    pub partial: Vec<&'static str>,
    /// Each public function of the format's type the reader does not ask, with why.
    pub unasked: Vec<(&'static str, &'static str)>,
    /// What more the adapter asks of a case, and the names it asks.
    pub more: Option<More>,
    /// The types of the crate its make and its entries reach beside its own and its value's, as
    /// its builder's.
    pub reaches: Vec<&'static str>,
    /// The figures a refusal takes from the value, by the names `Said::figure` gives them, as the
    /// adapter computes them from the case: held to the refusal's both ways. None where no
    /// refusal of the format carries one.
    pub value_figures: Option<fn(&Case) -> BTreeMap<String, Json>>,
}

impl<F, V> Format<F, V> {
    /// A format with no entry point yet, and nothing stated but what it must.
    pub fn new(
        name: &'static str,
        listing: Listing,
        make: fn(Option<&Options>) -> Made<F>,
        value: fn(&Json) -> Result<V, &'static str>,
        fields: fn(&V) -> Json,
    ) -> Format<F, V> {
        Format {
            name,
            listing,
            make,
            options_refusal: "",
            step_refusals: Vec::new(),
            standard: None,
            rebuilt: None,
            receiver: None,
            form_value: None,
            value,
            fields,
            reads: Vec::new(),
            writes: Vec::new(),
            write_text: None,
            refusals: Vec::new(),
            option_figure: |_, _| None,
            default_figures: Vec::new(),
            limit_bound: None,
            writer_limits: Vec::new(),
            writer_syntax: Vec::new(),
            read_again: |options| options,
            digit_run: None,
            around: Vec::new(),
            partial: Vec::new(),
            unasked: Vec::new(),
            more: None,
            reaches: Vec::new(),
            value_figures: None,
        }
    }
}

/// A format as the reader asks it, its types erased.
pub trait Asks {
    fn name(&self) -> &'static str;
    fn listing(&self) -> &Listing;
    /// The full name of the type whose members the entries are: the receiver, or `F`.
    fn type_name(&self) -> &'static str;
    /// The full name of `F`, and the receiver the adapter states, where it states one.
    fn own_type(&self) -> &'static str;
    fn receiver(&self) -> Option<&'static str>;
    /// The entries that are members of another type than the format's, by that type's full name.
    fn members_of_others(&self) -> Vec<(&'static str, &'static str)>;
    /// The name the adapter states the format of no option by, as `STANDARD`.
    fn standard_name(&self) -> Option<&'static str>;
    /// The reads marked as answering the form, where the format states no value of a form.
    fn forms_unvalued(&self) -> Vec<&'static str>;
    /// The full name of the type its reads answer.
    fn value_type(&self) -> &'static str;
    fn writer_limits(&self) -> &[(&'static str, &'static str)];
    fn writer_syntax(&self) -> &[&'static str];
    fn step_refusals(&self) -> &[(&'static str, &'static str)];
    /// The writes the adapter states, and the write of a text.
    fn write_names(&self) -> BTreeSet<&'static str>;
    /// Every difference between the port and one case.
    fn judge(&self, hub: &Hub, case: &Case) -> Vec<String>;
    /// What the shape of a case asks, each name with its times, from the case and the adapter's
    /// entries alone.
    fn required(&self, hub: &Hub, case: &Case) -> BTreeMap<String, u64>;
    /// The names of the functions the entries call, and those the adapter says it does not ask.
    fn members(&self) -> (BTreeSet<&'static str>, Vec<(&'static str, &'static str)>);
    /// The format's refusals as the adapter states them.
    fn refusals(&self) -> &[Refusal];
    /// What the run notes of the format.
    fn notes(&self) -> Vec<String>;
    /// The types of the crate the format's statement reaches: its own, its value's, and those
    /// the adapter names.
    fn asked_types(&self) -> Vec<&'static str>;
    /// Whether it states any read, write or write of a text.
    fn has_entry(&self) -> bool;
    /// The names of all its entries and their checks, as the tally begins each question of one.
    fn entry_names(&self) -> BTreeSet<&'static str>;
    /// Each read by the form of the text it is given, as the surface names a function's forms:
    /// `read(&str)`, `read(octets)`.
    fn read_forms(&self) -> BTreeSet<String>;
    /// The reads the host's own types answer, each its type's full name and the entry's name.
    fn host_entries(&self) -> Vec<(&'static str, &'static str)>;
    /// The names of its entries that answer no refusal: quiet reads and checks, of a read and of
    /// a write.
    fn quiet_entries(&self) -> BTreeSet<&'static str>;
}

/// The refusal the contract asks of an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Expected {
    pub kind: Kind,
    pub name: String,
    pub index: Index,
    pub count: CountRule,
    /// The figures its bound may be, where they are known.
    pub bounds: Option<Vec<Json>>,
    pub bound_required: bool,
}

/// What an expected refusal holds of an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Index {
    /// None is compared, as of a write.
    Free,
    /// The refusal names no position.
    None,
    At(usize),
}

/// What an expected refusal holds of a count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CountRule {
    Absent,
    Is(u64),
    /// A count that breaks the length at its bound.
    Breaks(String, u64),
    /// Any, or none.
    Free,
}

impl Expected {
    pub fn text(&self) -> String {
        let at = match self.index {
            Index::Free => String::new(),
            Index::None => " at no index".to_string(),
            Index::At(i) => format!(" at {i}"),
        };
        let count = match &self.count {
            CountRule::Is(n) => format!(" of the count {n}"),
            CountRule::Breaks(l, b) => format!(" of a count that breaks {l} {b}"),
            _ => String::new(),
        };
        format!("{} {}{at}{count}", self.kind.word(), self.name)
    }
}

/// What an answer is held to: a refusal, or a value and its text.
#[derive(Clone, Debug)]
enum Want {
    Refused(Expected),
    Accepted(Json),
}

/// What a write is held to.
#[derive(Clone, Debug)]
enum Writes {
    Written(String),
    Refused(Expected),
}

/// The name of each sink a write is asked into, and whether it has room past what it holds.
pub const SINKS: [(&str, bool, bool); 4] = [
    ("String", false, false),
    ("String with room", false, true),
    ("Vec<u8>", true, false),
    ("Vec<u8> with room", true, true),
];

/// Whether an answer is one an entry point of a kind gives: a quiet read and a check build no
/// error.
pub fn fits(gives: Gives, answer: &Answer) -> bool {
    matches!(
        (gives, answer),
        (Gives::Raising, Answer::Value(_) | Answer::Refused(_))
            | (Gives::Quiet, Answer::Value(_) | Answer::Absent)
            | (Gives::Check, Answer::Bool(_))
            | (
                Gives::Borrowed,
                Answer::Borrowed { .. } | Answer::Refused(_)
            )
            | (
                Gives::ByValue,
                Answer::Called {
                    answer: Some(_),
                    ..
                }
            )
            | (
                Gives::QuietBorrowed,
                Answer::Borrowed { .. } | Answer::Absent
            )
            | (
                Gives::QuietByValue,
                Answer::Called {
                    answer: None | Some(Ok(_)),
                    ..
                }
            )
    )
}

/// The figures a limit's refusal may carry as its bound: the adapter's statement of the case,
/// or else the README's one figure. Of a range of two ends the adapter states the end, since no
/// sign of the text tells it (an exponent's, or a figure of raw bits): where it states none, the
/// figure is words that say so, which no refusal carries.
fn limit_figures<F, V>(
    hub: &Hub,
    fmt: &Format<F, V>,
    case: &Case,
    limit: &str,
) -> Option<Vec<Json>> {
    if let Some(stated) = fmt.limit_bound.and_then(|f| f(limit, case)) {
        return Some(vec![stated]);
    }
    let row = hub
        .readme
        .as_ref()?
        .limits
        .iter()
        .find(|r| r.refusal == limit && r.reads.contains(&case.format))?;
    let (low, high) = row.ends?;
    if low != high {
        return Some(vec![Value::String(format!(
            "the end of {low} to {high} that the adapter's limit_bound states, which it does not"
        ))]);
    }
    Some(vec![number(high)])
}

fn number(n: i128) -> Json {
    if let Ok(n) = i64::try_from(n) {
        Value::from(n)
    } else if let Ok(n) = u64::try_from(n) {
        Value::from(n)
    } else {
        Value::String(n.to_string())
    }
}

fn constraint_bounds<F, V>(
    hub: &Hub,
    fmt: &Format<F, V>,
    case: &Case,
    name: &str,
) -> (Option<Vec<Json>>, bool) {
    if LENGTHS.contains(&name) {
        let bound = hub
            .readme
            .as_ref()
            .and_then(|r| r.length_bound(&case.format, case.options.as_ref(), name));
        return (bound.map(|b| vec![Value::from(b)]), bound.is_some());
    }
    match case.option(name) {
        Some(set) if set.is_i64() || set.is_u64() => (Some(vec![set.clone()]), false),
        Some(set) => ((fmt.option_figure)(name, set).map(|f| vec![f]), false),
        None => (
            fmt.default_figures
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, f)| vec![f.clone()]),
            false,
        ),
    }
}

fn count_rule(hub: &Hub, refused: &Options) -> CountRule {
    if hub.relaxes(COUNT) {
        return CountRule::Free;
    }
    match refused.get(COUNT).and_then(Json::as_u64) {
        Some(n) => CountRule::Is(n),
        None => CountRule::Absent,
    }
}

/// The refusal a read of the case is asked to give.
fn read_expected<F, V>(hub: &Hub, fmt: &Format<F, V>, case: &Case, refused: &Options) -> Expected {
    let facts = hub.facts(&case.format);
    if let Some(reason) = refused.get("reason").and_then(Json::as_str) {
        let index = match refused.get("index").and_then(Json::as_u64) {
            Some(i) => Index::At(i as usize),
            None => Index::None,
        };
        if facts.limits.contains(reason) {
            return Expected {
                kind: Kind::Limit,
                name: reason.to_string(),
                index,
                count: CountRule::Absent,
                bounds: limit_figures(hub, fmt, case, reason),
                bound_required: true,
            };
        }
        // A syntax refusal holds no bound, but one of a bound on a run of digits, which may.
        let of_digits = fmt.listing.digit_bounds.iter().any(|(_, r)| *r == reason);
        return Expected {
            kind: Kind::Syntax,
            name: reason.to_string(),
            index,
            count: CountRule::Absent,
            bounds: if of_digits { None } else { Some(Vec::new()) },
            bound_required: false,
        };
    }
    let name = refused
        .get("constraint")
        .and_then(Json::as_str)
        .unwrap_or_default();
    let count = count_rule(hub, refused);
    if facts.limits.contains(name) {
        return Expected {
            kind: Kind::Limit,
            name: name.to_string(),
            index: Index::None,
            count,
            bounds: limit_figures(hub, fmt, case, name),
            bound_required: true,
        };
    }
    let (bounds, bound_required) = constraint_bounds(hub, fmt, case, name);
    Expected {
        kind: Kind::Constraint,
        name: name.to_string(),
        index: Index::None,
        count,
        bounds,
        bound_required,
    }
}

/// The refusal a write is asked to give (The kind of a write's refusal); no index is compared.
fn write_expected<F, V>(
    hub: &Hub,
    fmt: &Format<F, V>,
    case: &Case,
    refused: &Options,
    count: CountRule,
) -> Expected {
    let facts = hub.facts(&case.format);
    let free = |count: CountRule| {
        if hub.relaxes(COUNT) {
            CountRule::Free
        } else {
            count
        }
    };
    if let Some(reason) = refused.get("reason").and_then(Json::as_str) {
        if facts.writer_reasons.contains(reason) {
            if let Some((_, limit)) = fmt.writer_limits.iter().find(|(r, _)| *r == reason) {
                return Expected {
                    kind: Kind::Limit,
                    name: limit.to_string(),
                    index: Index::Free,
                    count: CountRule::Absent,
                    bounds: limit_figures(hub, fmt, case, limit),
                    bound_required: true,
                };
            }
        }
        let kind = if facts.writer_reasons.contains(reason) && !fmt.writer_syntax.contains(&reason)
        {
            Kind::Unwritable
        } else if facts.limits.contains(reason) {
            Kind::Limit
        } else {
            Kind::Syntax
        };
        return Expected {
            kind,
            name: reason.to_string(),
            index: Index::Free,
            count: CountRule::Absent,
            bounds: None,
            bound_required: false,
        };
    }
    let name = refused
        .get("constraint")
        .and_then(Json::as_str)
        .unwrap_or_default();
    if facts.limits.contains(name) {
        return Expected {
            kind: Kind::Limit,
            name: name.to_string(),
            index: Index::Free,
            count: free(count),
            bounds: limit_figures(hub, fmt, case, name),
            bound_required: true,
        };
    }
    let (bounds, bound_required) = constraint_bounds(hub, fmt, case, name);
    Expected {
        kind: Kind::Constraint,
        name: name.to_string(),
        index: Index::Free,
        count: free(count),
        bounds,
        bound_required,
    }
}

/// The words a plant gives a refusal of a read: the text read, its octets in hexadecimal, or a
/// figure of the text that no altered read keeps.
fn planted_words(hub: &Hub, read: &[u8], port: &mut Port) {
    if hub.plant.leak {
        port.display
            .push_str(&format!(" {}", String::from_utf8_lossy(read)));
    }
    if hub.plant.leak_hex {
        for b in read {
            port.display.push_str(&format!("{b:02x}"));
        }
    }
    if hub.plant.leak_run {
        let run: String = String::from_utf8_lossy(read).chars().take(3).collect();
        port.display.push_str(&format!(" ({run})"));
    }
    if hub.plant.leak_punctuation {
        let marks = read
            .windows(3)
            .find(|w| w.iter().all(u8::is_ascii_punctuation))
            .map(|w| String::from_utf8_lossy(w).to_string());
        if let Some(marks) = marks {
            port.display.push_str(&format!(" ({marks})"));
            if !marks.contains('~') {
                port.said.name.push_str("_MOVED");
            }
        }
    }
    if let Some(spell) = hub.plant.leak_spelt {
        port.display.push_str(&format!(" {}", spell(read)));
    }
    if hub.plant.words_of_text {
        let sum: u64 = read.iter().map(|b| u64::from(*b)).sum();
        port.display.push_str(&format!(" #{sum}"));
    }
}

/// Where a value function was handed otherwise than the adapter states of its read, each a
/// fault; and each call left with the value's parts alone, to be held to the case's value.
pub fn handed_faults(hub: &Hub, handed: Option<Handed>, calls: &mut [Json]) -> Vec<String> {
    let mut out = Vec::new();
    if !hub.on("what the value function is handed") {
        return out;
    }
    let handed = handed.filter(|_| !hub.plant.handed_unstated);
    if hub.plant.handed_copy {
        for call in calls.iter_mut() {
            if let Some(text) = call.get_mut(HANDED_TEXT) {
                *text = Json::from("another text than the one given");
            }
        }
    }
    let Some(handed) = handed else {
        out.push(
            "is a read by a value function whose adapter states not what the function is \
             handed: the value alone, or the text given as well (Handed)"
                .to_string(),
        );
        return out;
    };
    for call in calls.iter_mut() {
        let text = call.get(HANDED_TEXT).cloned();
        match (handed, text) {
            (Handed::ValueAlone, None) => {}
            (Handed::ValueAlone, Some(_)) => out.push(
                "handed its value function the text, and the adapter states the value alone"
                    .to_string(),
            ),
            (Handed::Text, Some(text)) => {
                if text != THE_TEXT_GIVEN {
                    out.push(format!(
                        "handed its value function {text}, and not {THE_TEXT_GIVEN}"
                    ));
                }
                *call = call.get("parts").cloned().unwrap_or(Json::Null);
            }
            (Handed::Text, None) => out.push(
                "handed its value function no text, and the adapter states the text given"
                    .to_string(),
            ),
            (Handed::PartOrNone, None) => {}
            (Handed::PartOrNone, Some(text)) => {
                if text != THE_TEXT_GIVEN && text != A_PART_GIVEN {
                    out.push(format!(
                        "handed its value function {text}, and not {A_PART_GIVEN}"
                    ));
                }
                *call = call.get("parts").cloned().unwrap_or(Json::Null);
            }
        }
    }
    out
}

/// What differs between the port's refusal and the one the contract asks, or none.
pub fn refusal_differs(
    hub: &Hub,
    port: &Port,
    expected: &Expected,
    map: &dyn Fn(usize) -> Result<usize, String>,
) -> Option<String> {
    let said = &port.said;
    if hub.on("the kind") && said.kind != expected.kind {
        return Some(format!("the kind {}", said.kind.word()));
    }
    if hub.on("the name") && said.name != expected.name {
        return Some(format!("the name {}", said.name));
    }
    if hub.on("the index") {
        match (expected.index, said.index) {
            (Index::None, Some(_)) => {
                return Some("an index, where the refusal names no position".to_string());
            }
            (Index::At(_), None) => return Some("no index".to_string()),
            (Index::At(want), Some(at)) => match map(at) {
                Err(fault) => return Some(format!("an index at no place: {fault}")),
                Ok(at) if at != want => return Some(format!("the index {at}")),
                Ok(_) => {}
            },
            _ => {}
        }
    }
    if hub.on("the count") {
        match (&expected.count, said.count) {
            (CountRule::Absent, Some(n)) => {
                return Some(format!("the count {n}, where the refusal holds none"));
            }
            (CountRule::Is(want), got) if got != Some(*want) => {
                return Some(format!("the count {got:?}"));
            }
            (CountRule::Breaks(length, bound), got)
                if !got.is_some_and(|n| breaks(length, *bound, n)) =>
            {
                return Some(format!(
                    "the count {got:?}, which breaks no {length} of {bound}"
                ));
            }
            _ => {}
        }
    }
    if hub.on("the bound") {
        match (&said.bound, &expected.bounds) {
            (None, Some(bounds)) if expected.bound_required && !bounds.is_empty() => {
                return Some(format!("no bound, where the bound is {}", bounds[0]));
            }
            (Some(bound), Some(bounds)) if bounds.is_empty() => {
                return Some(format!("the bound {bound}, where the refusal holds none"));
            }
            (Some(bound), Some(bounds)) if !bounds.iter().any(|b| same_json(b, bound)) => {
                return Some(format!("the bound {bound}, where it is {}", bounds[0]));
            }
            _ => {}
        }
    }
    None
}

/// The hub's spelling of an identifier of `Debug`: `MaxLength` is `max_length` or `MAX_LENGTH`.
/// Whether a hub's name and the snake case of an identifier are one, in either case, with an
/// underscore before a digit left out of both.
pub fn same_name(hub: &str, snake: &str) -> bool {
    let bare = |s: &str| {
        let chars: Vec<char> = s.chars().collect();
        let mut out = String::new();
        for (at, c) in chars.iter().enumerate() {
            let before_digit = chars.get(at + 1).is_some_and(char::is_ascii_digit);
            if !(*c == '_' && before_digit) {
                out.push(c.to_ascii_lowercase());
            }
        }
        out
    };
    let (h, s) = (bare(hub), bare(snake));
    h == s && (hub == hub.to_ascii_lowercase() || hub == hub.to_ascii_uppercase())
}

pub fn snake(identifier: &str) -> String {
    let mut out = String::new();
    let mut last: Option<char> = None;
    for (i, c) in identifier.chars().enumerate() {
        let digit_after_letter =
            c.is_ascii_digit() && last.is_some_and(|l| l.is_ascii_alphabetic());
        if (c.is_ascii_uppercase() && i > 0) || digit_after_letter {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
        last = Some(c);
    }
    out
}

/// Every identifier a `Debug` text of a field holds.
fn identifiers(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        .collect()
}

/// What in a refusal departs from what the adapter states of the format's refusals, and from what
/// the error's own `Debug` holds.
pub fn port_faults(hub: &Hub, refusals: &[Refusal], format: &str, port: &Port) -> Vec<String> {
    let mut out = Vec::new();
    let crate_root = format!("{}::", hub.adapter.crate_name);
    if port.type_name == "planted" {
        return out;
    }
    if hub.on("the crate's own") && !port.type_name.starts_with(&crate_root) {
        out.push(format!(
            "the refusal is a {}, no type of the crate",
            port.type_name
        ));
    }
    let row = refusals
        .iter()
        .find(|r| r.type_name == port.short_type() && r.variant == port.variant);
    if hub.on("the type and variant") {
        match row {
            None => out.push(format!(
                "the refusal is {}::{}, which the adapter states of no kind of {format}",
                port.short_type(),
                port.variant
            )),
            Some(row) if row.kind != port.said.kind => out.push(format!(
                "the adapter reads {}::{} as {}, and states it of {}",
                port.short_type(),
                port.variant,
                port.said.kind.word(),
                row.kind.word()
            )),
            Some(row) if !row.names.is_empty() && !row.names.contains(&port.said.name.as_str()) => {
                out.push(format!(
                    "the adapter reads {}::{} as {}, which it states of none of its names",
                    port.short_type(),
                    port.variant,
                    port.said.name
                ))
            }
            Some(_) => {}
        }
    }
    if hub.on("no source") && !port.sourceless {
        out.push("its source() is some: no refusal keeps a cause".to_string());
    }
    if hub.on("the adapter reads the error's fields") {
        let field = |name: &str| port.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v);
        let figure = |text: &str| -> Option<Option<u64>> {
            if text == "None" {
                return Some(None);
            }
            let inner = text
                .strip_prefix("Some(")
                .and_then(|t| t.strip_suffix(')'))
                .unwrap_or(text);
            inner.parse::<u64>().ok().map(Some)
        };
        for (name, said) in [
            ("index", port.said.index.map(|i| i as u64)),
            ("count", port.said.count),
        ] {
            match field(name).map(|t| figure(t)) {
                Some(Some(held)) if held != said => out.push(format!(
                    "the adapter reads the {name} {said:?}, and the error holds {held:?}"
                )),
                None if said.is_some() => out.push(format!(
                    "the adapter reads the {name} {said:?}, which the error holds no field of"
                )),
                _ => {}
            }
        }
        if let (Some(Value::Number(said)), Some(Some(Some(held)))) =
            (&port.said.bound, field("bound").map(|t| figure(t)))
        {
            if said.as_u64() != Some(held) {
                out.push(format!(
                    "the adapter reads the bound {said}, and the error holds {held}"
                ));
            }
        }
        let mut idents: Vec<&str> = vec![port.variant.as_str()];
        for (_, value) in &port.fields {
            idents.extend(identifiers(value));
        }
        // The hubs spell a run of digits after a letter both ways, `OCTET_ABOVE_255` and
        // `NOT_IPV6`: the names are compared with an underscore before a digit left out of each.
        // A variant that stands for its one name is named by the row, which the surface holds.
        // It stands only where the library spells the name otherwise.
        let stands = row.is_some_and(|r| r.stands && r.names == [port.said.name.as_str()]);
        let spelt = idents.iter().any(|i| same_name(&port.said.name, &snake(i)));
        if stands && spelt {
            out.push(format!(
                "the adapter says {} stands for {}, which the error's Debug spells",
                port.variant, port.said.name
            ));
        }
        if !stands && !spelt {
            out.push(format!(
                "the adapter reads the name {}, which the error's Debug names not",
                port.said.name
            ));
        }
    }
    out
}

/// What the input of a read is, for the questions of a refusal.
struct Asked<'a> {
    form: &'a Form,
    /// The text read, as a string, where it is one.
    text: Option<&'a str>,
    /// Whether the case's index counts octets.
    octet_index: bool,
}

impl<F: Clone + PartialEq + Debug + 'static, V: 'static> Format<F, V> {
    fn tallied(&self, rest: &str) -> String {
        format!("{}: {rest}", self.name)
    }

    /// Notes a question to the tally; none is asked where a plant drops it.
    fn ask(&self, hub: &Hub, rest: &str) -> Option<String> {
        let name = self.tallied(rest);
        if hub.plant.drop.contains(&name) {
            return None;
        }
        hub.tally.borrow_mut().note(&name);
        Some(name)
    }

    fn made(&self, hub: &Hub, options: Option<&Options>, out: &mut Vec<String>) -> Option<F> {
        self.ask(hub, "make")?;
        // Consulted wherever options are made, so that a plant of a false cause is tried on
        // every case of options.
        let cause_held = options.is_some() && hub.on("a cause of an adapter");
        match self.planted_make(hub, options) {
            Made::Format(f) => {
                if let Some(rebuilt) = self.rebuilt {
                    if self.ask(hub, "rebuilt from its accessors").is_some()
                        && hub.on("a format is a value")
                        && (rebuilt(&f) != f || hub.plant.unequal)
                    {
                        out.push(format!(
                            "the format of {} is not == to one built again from its accessors",
                            shown(&Value::Object(options.cloned().unwrap_or_default()))
                        ));
                    }
                }
                Some(f)
            }
            Made::Refused(refusal) => {
                out.push(format!("the options made no format: {}", refusal.display));
                None
            }
            Made::Unstated(why) => {
                if cause_held && !why.holds(options) {
                    out.push(format!(
                        "the adapter states the options unstated by {}, which they are not: {}",
                        why.words(),
                        shown(&Value::Object(options.cloned().unwrap_or_default()))
                    ));
                }
                hub.tally
                    .borrow_mut()
                    .note(&self.tallied(&format!("held by no format: {}", why.words())));
                None
            }
        }
    }

    /// The formats a case is asked of: the one its options make, and the standard where it sets
    /// none, which is the one of no option.
    fn asked(&self, hub: &Hub, case: &Case, out: &mut Vec<String>) -> Vec<F> {
        let Some(made) = self.made(hub, case.options.as_ref(), out) else {
            return Vec::new();
        };
        let mut formats = vec![made];
        if let (None, Some((name, standard))) = (&case.options, &self.standard) {
            if self.ask(hub, name).is_some() {
                if hub.on("a format is a value") && (*standard != formats[0] || hub.plant.unequal) {
                    out.push(format!("{name} is not == to the format of no option"));
                }
                formats.push(standard.clone());
            }
        }
        formats
    }

    fn judge_options_refused(&self, hub: &Hub, case: &Case, out: &mut Vec<String>) {
        if self.ask(hub, "make").is_none() {
            return;
        }
        let cause_held = hub.on("a cause of an adapter");
        match self.planted_make(hub, case.options.as_ref()) {
            Made::Format(_) => out.push("the options made a format, expected a refusal".into()),
            Made::Refused(refusal) => {
                let crate_root = format!("{}::", hub.adapter.crate_name);
                let own = refusal.type_name.starts_with(&crate_root) && !hub.plant.foreign_options;
                let short = super::adapter::short_type(refusal.type_name);
                // A step's type is held to the refusals of that step alone, and the factory's to
                // its own type alone.
                let (named, stated) = match refusal.step {
                    None => (
                        short == self.options_refusal,
                        self.options_refusal.to_string(),
                    ),
                    Some(step) => {
                        hub.tally
                            .borrow_mut()
                            .note(&self.tallied(&format!("{STEP_REFUSED}{step}")));
                        let of_step: Vec<&str> = self
                            .step_refusals
                            .iter()
                            .filter(|(s, _)| *s == step)
                            .map(|(_, t)| *t)
                            .collect();
                        (
                            of_step.contains(&short),
                            format!("{} of the step {step}", of_step.join(", ")),
                        )
                    }
                };
                if hub.on("the refusal of options") && !(own && named) {
                    out.push(format!(
                        "the options were refused by a {}, and the adapter states {stated}",
                        refusal.type_name
                    ));
                }
            }
            Made::Unstated(why) => {
                if cause_held && !why.holds(case.options.as_ref()) {
                    out.push(format!(
                        "the adapter states the options unstated by {}, which they are not",
                        why.words()
                    ));
                }
                hub.tally
                    .borrow_mut()
                    .note(&self.tallied(&format!("held by no format: {}", why.words())));
            }
        }
    }

    /// One entry asked of one form: the answer, after any plant, and the value read.
    fn call_read(
        &self,
        hub: &Hub,
        entry: &ReadEntry<F, V>,
        f: &F,
        form: &Form,
        tallied: &str,
    ) -> (Answer, Option<V>) {
        let (start, end) = match (form.ranged, hub.plant.reach) {
            (true, Some(Reach::FromStart)) => (0, form.end),
            (true, Some(Reach::ToEnd)) => (form.start, form.buffer.len()),
            (true, Some(reach @ (Reach::CheckedBefore | Reach::CheckedAfter)))
                if form.name == "a range of octets"
                    && std::str::from_utf8(if reach == Reach::CheckedBefore {
                        &form.buffer[..form.start]
                    } else {
                        &form.buffer[form.end..]
                    })
                    .is_err() =>
            {
                (0, form.buffer.len())
            }
            _ => (form.start, form.end),
        };
        let mut buffer = Vec::with_capacity(form.buffer.len());
        buffer.extend_from_slice(&form.buffer);
        let (mut answer, value) = match entry.takes {
            Takes::Str => {
                let text = String::from_utf8(buffer).unwrap_or_default();
                let slice = text.get(start..end).unwrap_or("");
                (entry.call)(f, super::adapter::Given::Str(slice))
            }
            Takes::Octets => (entry.call)(f, super::adapter::Given::Octets(&buffer[start..end])),
        };
        if let Some(plant) = &hub.plant.answer {
            plant(tallied, &mut answer);
        }
        let value = match answer {
            Answer::Value(_) => value,
            _ => None,
        };
        (answer, value)
    }

    fn index_map<'a>(
        &self,
        entry: &ReadEntry<F, V>,
        asked: &'a Asked<'a>,
    ) -> impl Fn(usize) -> Result<usize, String> + 'a {
        let unit = entry.unit;
        move |at: usize| -> Result<usize, String> {
            if asked.octet_index {
                let len = asked.form.end - asked.form.start;
                // No wrong answer reaches this bound alone: an octet index maps to itself, and
                // one past the end differs from every index a case states, which is at most len.
                return if at <= len {
                    Ok(at)
                } else {
                    Err(format!("the index {at} is past the octets' end, at {len}"))
                };
            }
            let text = asked.text.unwrap_or_default();
            match unit {
                Unit::Octets => forms::code_point_of_octet(text, at),
                Unit::CodePoints => {
                    let len = text.chars().count();
                    if at <= len {
                        Ok(at)
                    } else {
                        Err(format!("the index {at} is past the text's end, at {len}"))
                    }
                }
                Unit::Utf16 => forms::code_point_of_utf16(text, at),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn judge_read(
        &self,
        hub: &Hub,
        case: &Case,
        entry: &ReadEntry<F, V>,
        form: &Form,
        f: &F,
        want: &Want,
        out: &mut Vec<String>,
    ) {
        let Some(tallied) = self.ask(hub, &format!("{}({})", entry.name, form.name)) else {
            return;
        };
        let (mut answer, _) = self.call_read(hub, entry, f, form, &tallied);
        if let Answer::Refused(port) = &mut answer {
            planted_words(hub, &form.buffer[form.start..form.end], port);
            if hub.plant.index_from_buffer && form.ranged {
                port.said.index = port.said.index.map(|i| i + form.start);
            }
        }
        if let Answer::Called { calls, .. } = &mut answer {
            for fault in handed_faults(hub, entry.handed, calls) {
                out.push(format!("{tallied} {fault}"));
            }
        }
        let text = case.input_str();
        let asked = Asked {
            form,
            text,
            octet_index: case.octets.is_some(),
        };
        let map = self.index_map(entry, &asked);
        let kind = entry_gives(entry);
        let said = |what: String| format!("{tallied} {what}");
        if hub.on("the answer's kind") && !fits(kind, &answer) {
            out.push(said(format!(
                "answered {}, which it gives not",
                answer.text()
            )));
            return;
        }
        match (want, &answer) {
            (Want::Accepted(accepted), _) => {
                let accepted = match self.form_value {
                    Some(value_of) if !entry.form => &value_of(accepted),
                    _ => accepted,
                };
                if let Some(fault) = self.accepted_fault(hub, accepted, &answer) {
                    out.push(said(fault));
                }
            }
            (Want::Refused(expected), Answer::Refused(port)) => {
                self.refused_faults(hub, case, &tallied, port, expected, &map, out);
                let again = |_: usize, altered: &[u8]| -> Option<Port> {
                    if entry.takes == Takes::Str && std::str::from_utf8(altered).is_err() {
                        return None;
                    }
                    let form = Form {
                        name: form.name.clone(),
                        takes: entry.takes,
                        buffer: altered.to_vec(),
                        start: 0,
                        end: altered.len(),
                        ranged: false,
                    };
                    match self.call_read(hub, entry, f, &form, &tallied).0 {
                        Answer::Refused(mut port) => {
                            planted_words(hub, altered, &mut port);
                            Some(port)
                        }
                        _ => None,
                    }
                };
                let source = Source::of_read(case, form);
                for fault in leak::leak_faults(hub, case, port, &source, &again) {
                    out.push(said(fault));
                }
            }
            (Want::Refused(_), Answer::Absent) => {}
            (Want::Refused(_), Answer::Bool(false)) => {}
            (Want::Refused(expected), Answer::Called { answer, calls }) => {
                if hub.on("the value function") && !calls.is_empty() {
                    out.push(said(format!(
                        "called the value function {} times, and refused",
                        calls.len()
                    )));
                }
                match answer {
                    Some(Err(port)) => {
                        self.refused_faults(hub, case, &tallied, port, expected, &map, out)
                    }
                    Some(Ok(_)) => out.push(said(format!(
                        "accepted, expected the refusal {}",
                        expected.text()
                    ))),
                    None => {}
                }
            }
            (Want::Refused(expected), other) => out.push(said(format!(
                "answered {}, expected the refusal {}",
                other.text(),
                expected.text()
            ))),
        }
    }

    fn accepted_fault(&self, hub: &Hub, accepted: &Json, answer: &Answer) -> Option<String> {
        let whether = self.listing.answers_whether;
        match answer {
            Answer::Value(value) => {
                let held = self.trimmed(value, accepted);
                (hub.on("the value") && !same_json(&held, accepted))
                    .then(|| format!("answered {}, expected {}", shown(&held), shown(accepted)))
            }
            Answer::Bool(b) => {
                let want = if whether {
                    accepted.as_bool() == Some(*b)
                } else {
                    *b
                };
                (hub.on("the verdict") && !want).then(|| format!("answered {b}"))
            }
            Answer::Borrowed { same, shown } => (hub.on("the text as given") && !same)
                .then(|| format!("answered {shown}, and not the text given")),
            Answer::Called { answer, calls } => {
                if !hub.on("the value function") {
                    return None;
                }
                match answer {
                    Some(Ok(token)) if calls.len() == 1 && *token == TOKEN => {
                        let held = self.trimmed(&calls[0], accepted);
                        (!same_json(&held, accepted)).then(|| {
                            format!(
                                "handed the value function {}, expected {}",
                                shown(&held),
                                shown(accepted)
                            )
                        })
                    }
                    Some(Ok(token)) => Some(format!(
                        "answered {token}, the function called {} times, and not what the \
                         function made",
                        calls.len()
                    )),
                    Some(Err(port)) => {
                        Some(format!("refused, {}", Answer::Refused(port.clone()).text()))
                    }
                    None => Some(format!(
                        "answered nothing, the function called {} times",
                        calls.len()
                    )),
                }
            }
            other => Some(format!(
                "answered {}, expected {}",
                other.text(),
                shown(accepted)
            )),
        }
    }

    /// A value read, less the keys the format's `partial` names that the case leaves out.
    fn trimmed(&self, value: &Json, accepted: &Json) -> Json {
        match (value, accepted) {
            (Value::Object(map), Value::Object(want)) if !self.partial.is_empty() => {
                let mut map = map.clone();
                for key in &self.partial {
                    if !want.contains_key(*key) {
                        map.remove(*key);
                    }
                }
                Value::Object(map)
            }
            _ => value.clone(),
        }
    }

    /// Where the figures a refusal takes from the value are not those the adapter computes from
    /// the case.
    fn value_figure_fault(&self, hub: &Hub, case: &Case, port: &Port) -> Option<String> {
        if !hub.on("the figures of the value") {
            return None;
        }
        let want = self.value_figures.map(|f| f(case)).unwrap_or_default();
        (port.said.figures != want).then(|| {
            format!(
                "carries the figures {:?} of the value, and the adapter computes {:?} from the \
                 case",
                port.said.figures, want
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn refused_faults(
        &self,
        hub: &Hub,
        case: &Case,
        tallied: &str,
        port: &Port,
        expected: &Expected,
        map: &dyn Fn(usize) -> Result<usize, String>,
        out: &mut Vec<String>,
    ) {
        if let Some(fault) = self.value_figure_fault(hub, case, port) {
            out.push(format!("{tallied} {fault}"));
        }
        if let Some(differs) = refusal_differs(hub, port, expected, map) {
            out.push(format!(
                "{tallied} refused with {}: {differs}, expected {}",
                Answer::Refused(port.clone()).text(),
                expected.text()
            ));
        }
        for fault in port_faults(hub, &self.refusals, self.name, port) {
            out.push(format!("{tallied}: {fault}"));
        }
    }

    fn value_read(&self, f: &F, case: &Case, text: Option<&str>) -> Option<V> {
        let entry = self.reads.iter().find(|e| {
            e.gives_value
                && match (text, &case.octets) {
                    (Some(_), _) => e.takes == Takes::Str,
                    (None, Some(_)) => e.takes == Takes::Octets,
                    _ => false,
                }
        })?;
        let given = match (text, &case.octets) {
            (Some(text), _) => super::adapter::Given::Str(text),
            (None, Some(octets)) => super::adapter::Given::Octets(octets),
            _ => return None,
        };
        (entry.call)(f, given).1
    }

    #[allow(clippy::too_many_arguments)]
    fn judge_writes(
        &self,
        hub: &Hub,
        case: &Case,
        formats: &[F],
        value: &V,
        _fields: &Json,
        want: &Writes,
        again: &str,
        out: &mut Vec<String>,
    ) {
        let plain = case.options.is_none() && again.is_empty();
        for (at, f) in formats.iter().enumerate() {
            for entry in &self.writes {
                if entry.standard_only && !(plain && at == 0) {
                    continue;
                }
                // The value's own writer, which no option bounds, is held to no value case, to no
                // refusal of a text and to no spelling out of bounds, which only a format gives.
                let cause = if case.value.is_some() {
                    Some(OF_VALUE)
                } else if matches!(want, Writes::Refused(_)) {
                    Some(if case.refused.is_some() {
                        OF_REFUSAL
                    } else {
                        OF_BOUNDS
                    })
                } else {
                    None
                };
                if let (true, Some(cause)) = (entry.of_value_alone, cause) {
                    self.ask(hub, &format!("declined by {}{again}: {cause}", entry.name));
                    continue;
                }
                if entry.of == super::adapter::Of::Parts && !parts_made(entry, value) {
                    if hub.on("a cause of an adapter") {
                        if let Some(fault) = decline_fault(entry.declines_held_by) {
                            out.push(format!("{}{again} declined: {fault}", entry.name));
                        }
                    }
                    for _ in SINKS {
                        let declined = format!("declined by {}{again}", entry.name);
                        self.ask(hub, &declined);
                    }
                    continue;
                }
                let mut answers: Vec<(&str, Wrote)> = Vec::new();
                for (sink, octets, room) in SINKS {
                    let rest = format!("{}({sink}){again}", entry.name);
                    let Some(tallied) = self.ask(hub, &rest) else {
                        continue;
                    };
                    let Some(mut wrote) =
                        write_into(hub, octets, room, |into| (entry.call)(f, value, into))
                    else {
                        out.push(format!("{tallied} was declined, and its parts were made"));
                        continue;
                    };
                    let strings = |value: &Json| {
                        let mut texts = Vec::new();
                        leak::strings_of(value, &mut texts);
                        texts.concat().into_bytes()
                    };
                    if let (Err(port), Some(given)) = (&mut wrote.answer, &case.value) {
                        planted_words(hub, &strings(given), port);
                    }
                    if let Some(plant) = &hub.plant.wrote {
                        plant(&tallied, &mut wrote);
                    }
                    let again = |k: usize, altered: &[u8]| -> Option<Port> {
                        let given = case.value.as_ref()?;
                        let altered =
                            leak::with_string(given, k, std::str::from_utf8(altered).ok()?);
                        let value = (self.value)(&altered).ok()?;
                        let wrote =
                            write_into(hub, octets, room, |into| (entry.call)(f, &value, into))?;
                        match wrote.answer {
                            Err(mut port) => {
                                planted_words(hub, &strings(&altered), &mut port);
                                Some(port)
                            }
                            Ok(()) => None,
                        }
                    };
                    self.judge_wrote(hub, case, &tallied, &wrote, want, &again, out);
                    answers.push((sink, wrote));
                }
                if hub.on("the sinks answer alike") {
                    if let Some(fault) = alike(&answers) {
                        out.push(format!("{}{again}: {fault}", self.tallied(entry.name)));
                    }
                }
                if let Some((name, check)) = &entry.check {
                    let Some(tallied) = self.ask(hub, &format!("{name}{again}")) else {
                        continue;
                    };
                    let Some(mut said) = check(f, value).map(Answer::Bool) else {
                        out.push(format!(
                            "{tallied} was declined, and the write's parts were made"
                        ));
                        continue;
                    };
                    if let Some(plant) = &hub.plant.answer {
                        plant(&tallied, &mut said);
                    }
                    let writes = matches!(want, Writes::Written(_));
                    if hub.on("the check of a write")
                        && !matches!(said, Answer::Bool(b) if b == writes)
                    {
                        out.push(format!(
                            "{tallied} answered {}, where the write {}",
                            said.text(),
                            if writes { "writes" } else { "refuses" }
                        ));
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn judge_wrote(
        &self,
        hub: &Hub,
        case: &Case,
        tallied: &str,
        wrote: &Wrote,
        want: &Writes,
        again: &dyn Fn(usize, &[u8]) -> Option<Port>,
        out: &mut Vec<String>,
    ) {
        let kept = wrote.after.starts_with(&wrote.before);
        if hub.on("the sink is kept") && !kept {
            out.push(format!("{tallied} did not keep what the sink held"));
            return;
        }
        let appended = &wrote.after[wrote.before.len().min(wrote.after.len())..];
        match (want, &wrote.answer) {
            (Writes::Written(text), Ok(())) => {
                if hub.on("the text written") && appended != text.as_bytes() {
                    out.push(format!(
                        "{tallied} wrote {:?}, expected {text:?}",
                        String::from_utf8_lossy(appended)
                    ));
                }
            }
            (Writes::Written(text), Err(port)) => out.push(format!(
                "{tallied} refused with {}, expected to write {text:?}",
                Answer::Refused(port.clone()).text()
            )),
            (Writes::Refused(expected), Ok(())) => out.push(format!(
                "{tallied} wrote {:?}, expected the refusal {}",
                String::from_utf8_lossy(appended),
                expected.text()
            )),
            (Writes::Refused(expected), Err(port)) => {
                if hub.on("a refused write writes nothing")
                    && (wrote.after != wrote.before || wrote.capacity.0 != wrote.capacity.1)
                {
                    out.push(format!(
                        "{tallied} refused, and changed the sink: {} octets to {}, of a capacity \
                         {} to {}",
                        wrote.before.len(),
                        wrote.after.len(),
                        wrote.capacity.0,
                        wrote.capacity.1
                    ));
                }
                let declared = hub.relaxes(super::suite::WRITE_REASONS);
                if !declared {
                    let none = |_: usize| Ok(0);
                    if let Some(differs) = refusal_differs(hub, port, expected, &none) {
                        out.push(format!(
                            "{tallied} refused with {}: {differs}, expected {}",
                            Answer::Refused(port.clone()).text(),
                            expected.text()
                        ));
                    }
                }
                for fault in port_faults(hub, &self.refusals, self.name, port) {
                    out.push(format!("{tallied}: {fault}"));
                }
                if let Some(fault) = self.value_figure_fault(hub, case, port) {
                    out.push(format!("{tallied} {fault}"));
                }
                let source = Source::of_write(case);
                for fault in leak::leak_faults(hub, case, port, &source, again) {
                    out.push(format!("{tallied} {fault}"));
                }
            }
        }
    }

    fn judge_write_text(&self, hub: &Hub, case: &Case, formats: &[F], out: &mut Vec<String>) {
        let (Some(entry), Some(text)) = (&self.write_text, case.input_str()) else {
            return;
        };
        let want = match &case.refused {
            None => Writes::Written(text.to_string()),
            Some(refused) => Writes::Refused(read_expected(hub, self, case, refused)),
        };
        let around = (hub.around.before.as_str(), hub.around.after.as_str());
        for f in formats {
            for (ranged, form) in [(false, "a str"), (true, "a range of a str")] {
                if ranged && !entry.ranged {
                    continue;
                }
                let mut answers: Vec<(&str, Wrote)> = Vec::new();
                for (sink, octets, room) in SINKS {
                    let rest = format!("{}({form}, {sink})", entry.name);
                    let Some(tallied) = self.ask(hub, &rest) else {
                        continue;
                    };
                    let larger = format!("{}{text}{}", around.0, around.1);
                    let given = if ranged {
                        &larger[around.0.len()..around.0.len() + text.len()]
                    } else {
                        text
                    };
                    let Some(mut wrote) =
                        write_into(hub, octets, room, |into| Some((entry.call)(f, given, into)))
                    else {
                        continue;
                    };
                    if let Err(port) = &mut wrote.answer {
                        planted_words(hub, text.as_bytes(), port);
                    }
                    if let Some(plant) = &hub.plant.wrote {
                        plant(&tallied, &mut wrote);
                    }
                    let again = |_: usize, altered: &[u8]| -> Option<Port> {
                        let altered = std::str::from_utf8(altered).ok()?;
                        let wrote = write_into(hub, octets, room, |into| {
                            Some((entry.call)(f, altered, into))
                        })?;
                        match wrote.answer {
                            Err(mut port) => {
                                planted_words(hub, altered.as_bytes(), &mut port);
                                Some(port)
                            }
                            Ok(()) => None,
                        }
                    };
                    match (&want, &wrote.answer) {
                        (Writes::Refused(expected), Err(port)) => {
                            let map = |at: usize| match entry.unit {
                                Unit::Octets => forms::code_point_of_octet(text, at),
                                Unit::Utf16 => forms::code_point_of_utf16(text, at),
                                Unit::CodePoints => Ok(at),
                            };
                            let changed =
                                wrote.after != wrote.before || wrote.capacity.0 != wrote.capacity.1;
                            if changed && hub.on("a refused write writes nothing") {
                                out.push(format!("{tallied} refused, and changed the sink"));
                            }
                            self.refused_faults(hub, case, &tallied, port, expected, &map, out);
                            let source = Source::of_text(case, text);
                            for fault in leak::leak_faults(hub, case, port, &source, &again) {
                                out.push(format!("{tallied} {fault}"));
                            }
                        }
                        _ => self.judge_wrote(hub, case, &tallied, &wrote, &want, &again, out),
                    }
                    answers.push((sink, wrote));
                }
                if hub.on("the sinks answer alike") {
                    if let Some(fault) = alike(&answers) {
                        out.push(format!("{}: {fault}", self.tallied(entry.name)));
                    }
                }
                if let Some((name, check)) = entry.check {
                    if ranged && !entry.check_ranged {
                        continue;
                    }
                    let Some(tallied) = self.ask(hub, &format!("{name}({form})")) else {
                        continue;
                    };
                    let larger = format!("{}{text}{}", around.0, around.1);
                    let given = if ranged {
                        &larger[around.0.len()..around.0.len() + text.len()]
                    } else {
                        text
                    };
                    let mut said = Answer::Bool(check(f, given));
                    if let Some(plant) = &hub.plant.answer {
                        plant(&tallied, &mut said);
                    }
                    let writes = matches!(want, Writes::Written(_));
                    if hub.on("the check of a write")
                        && !matches!(said, Answer::Bool(b) if b == writes)
                    {
                        out.push(format!("{tallied} answered {}", said.text()));
                    }
                }
            }
        }
    }

    /// A spelling out of bounds: the bounds `written` breaks, each with whether the case sets
    /// it, the first first; whether it is past the ceiling; and the refusal of the write of the
    /// value read under the case's options, or none where it writes `written`.
    fn spelling(&self, hub: &Hub, case: &Case) -> Option<Spelling> {
        let written = case.written.as_ref()?.string.as_ref()?;
        let readme = hub.readme.as_ref()?;
        case.accepted.as_ref()?;
        let count = written.chars().count() as u64;
        let mut found: Vec<(String, bool, bool, Option<Expected>)> = Vec::new();
        for length in self.text_lengths() {
            let bound = readme.length_bound(&case.format, case.options.as_ref(), length);
            if let Some(bound) = bound.filter(|b| breaks(length, *b, count)) {
                let _ = bound;
                let ceiling = (length == "max_length")
                    .then(|| readme.length_ceiling(&case.format, case.options.as_ref()))
                    .flatten();
                let past = ceiling.is_some_and(|c| count > c);
                let refused = constraint_of(length);
                let expected = write_expected(hub, self, case, &refused, CountRule::Is(count));
                found.push((
                    length.to_string(),
                    case.option(length).is_some(),
                    past,
                    Some(expected),
                ));
            }
        }
        for row in &readme.digit_bounds {
            if !row.formats.contains(&case.format) {
                continue;
            }
            let set = case.option(&row.option).and_then(Json::as_u64);
            let figure = set.or_else(|| {
                self.default_figures
                    .iter()
                    .find(|(n, _)| *n == row.option)
                    .and_then(|(_, f)| f.as_u64())
            });
            let run = self.digit_run.and_then(|d| d(&row.option, written));
            if let (Some(figure), Some(run)) = (figure, run) {
                if run > figure {
                    let kind = if hub.facts(&case.format).limits.contains(&row.reason) {
                        Kind::Limit
                    } else {
                        Kind::Syntax
                    };
                    let expected = Expected {
                        kind,
                        name: row.reason.clone(),
                        index: Index::Free,
                        count: CountRule::Absent,
                        bounds: None,
                        bound_required: false,
                    };
                    found.push((row.option.clone(), set.is_some(), false, Some(expected)));
                }
            }
        }
        for exact in &readme.exact_bounds {
            if exact.formats.contains(&case.format) && case.option(&exact.name).is_some() {
                let partner = partner_of(hub, case, &exact.name);
                let refused = constraint_of(&exact.name);
                let expected =
                    partner.map(|_| write_expected(hub, self, case, &refused, CountRule::Free));
                found.push((exact.name.clone(), true, false, expected));
            }
        }
        if found.is_empty() {
            return None;
        }
        Some(Spelling {
            broken: found.iter().map(|(b, s, _, _)| (b.clone(), *s)).collect(),
            past_ceiling: found.iter().any(|(_, _, p, _)| *p),
            expected: found[0].3.clone(),
        })
    }

    /// The lengths of the format that count the text: a length of two units is one.
    fn text_lengths(&self) -> Vec<&'static str> {
        LENGTHS
            .into_iter()
            .filter(|n| self.listing.has_constraint(n) && !self.listing.value_lengths.contains(n))
            .collect()
    }

    fn on_text(&self, constraint: &str) -> bool {
        self.listing.text_constraints.contains(&constraint)
            || self.text_lengths().contains(&constraint)
    }

    /// The options of the format that writes a spelling out of bounds; none where the refused
    /// write is all there is to ask.
    fn lifted(&self, hub: &Hub, case: &Case, spelling: &Spelling) -> Option<Options> {
        if spelling.past_ceiling
            || spelling
                .broken
                .iter()
                .any(|(bound, set)| !set && bound != "max_length")
        {
            return None;
        }
        let mut less = case.options.clone().unwrap_or_default();
        for (bound, _) in &spelling.broken {
            less.remove(bound);
        }
        if !spelling.broken.iter().any(|(b, _)| b == "max_length") {
            return Some(less);
        }
        let ceiling = hub
            .readme
            .as_ref()?
            .length_ceiling(&case.format, case.options.as_ref())?;
        less.insert("max_length".into(), Value::from(ceiling));
        Some(less)
    }

    fn read_back(
        &self,
        hub: &Hub,
        options: Option<&Options>,
        written: &str,
        fields: &Json,
        out: &mut Vec<String>,
    ) {
        if hub.plant.skip.contains("read back") || self.ask(hub, "read back").is_none() {
            return;
        }
        let made = match self.planted_make(hub, options) {
            Made::Format(f) => f,
            _ => {
                out.push("the options of the read back made no format".to_string());
                return;
            }
        };
        let case = Case::default();
        let back = self.value_read(&made, &case, Some(written));
        let mut answer = match &back {
            Some(v) => Answer::Value((self.fields)(v)),
            None => Answer::Absent,
        };
        if let Some(plant) = &hub.plant.answer {
            plant(&self.tallied("read back"), &mut answer);
        }
        match answer {
            Answer::Value(value) if hub.on("the read back") && !same_json(&value, fields) => {
                out.push(format!(
                    "the text written was read back as {}, and not {}",
                    shown(&value),
                    shown(fields)
                ));
            }
            Answer::Value(_) => {}
            other if hub.on("the read back") => {
                out.push(format!("the text written was read back: {}", other.text()))
            }
            _ => {}
        }
    }

    fn judge_written(&self, hub: &Hub, case: &Case, formats: &[F], out: &mut Vec<String>) {
        let Some(made) = formats.first() else {
            return;
        };
        if self.listing.writes_by_text {
            let Some(text) = case.input_str() else {
                return;
            };
            let fields = Value::String(text.to_string());
            let value = match (self.value)(&fields) {
                Ok(value) => value,
                Err(why) => {
                    hub.tally
                        .borrow_mut()
                        .note(&self.tallied(&format!("held by no value: {why}")));
                    return;
                }
            };
            let want = match &case.refused {
                None => Writes::Written(text.to_string()),
                Some(refused) => {
                    let mut expected = read_expected(hub, self, case, refused);
                    expected.index = Index::Free;
                    Writes::Refused(expected)
                }
            };
            self.judge_writes(hub, case, formats, &value, &fields, &want, "", out);
            return;
        }
        let (None, Some(written)) = (&case.refused, &case.written) else {
            return;
        };
        let Some(written) = written.string.clone() else {
            return;
        };
        let Some(value) = self.value_read(made, case, case.input_str()) else {
            return;
        };
        let fields = (self.fields)(&value);
        if self.writes.is_empty() {
            return;
        }
        let Some(spelling) = self.spelling(hub, case) else {
            let want = Writes::Written(written.clone());
            self.judge_writes(hub, case, formats, &value, &fields, &want, "", out);
            self.read_back(hub, case.options.as_ref(), &written, &fields, out);
            return;
        };
        let want = match (&spelling.expected, hub.on("a spelling out of bounds")) {
            (Some(expected), true) => Writes::Refused(expected.clone()),
            _ => Writes::Written(written.clone()),
        };
        self.judge_writes(hub, case, formats, &value, &fields, &want, "", out);
        if spelling.past_ceiling {
            self.ask(hub, "written past the ceiling");
            return;
        }
        let Some(options) = self.lifted(hub, case, &spelling) else {
            return;
        };
        let Some(lifted) = self.made(hub, Some(&options), out) else {
            return;
        };
        let want = Writes::Written(written.clone());
        self.judge_writes(hub, case, &[lifted], &value, &fields, &want, " lifted", out);
        self.read_back(hub, Some(&options), &written, &fields, out);
    }

    /// Whether the constraint a text is refused for is on the value, so that it is read again.
    fn on_value(&self, refused: &Options) -> bool {
        let Some(constraint) = refused.get("constraint").and_then(Json::as_str) else {
            return false;
        };
        if self.listing.two_unit_lengths.contains(&constraint) {
            return !refused.contains_key(COUNT);
        }
        !self.on_text(constraint)
    }

    fn again_options(&self, case: &Case, constraint: &str) -> Options {
        let kept = |option: &str| {
            self.on_text(option)
                && !(self.listing.two_unit_lengths.contains(&option) && option == constraint)
        };
        let mut options = case.options.clone().unwrap_or_default();
        for c in &self.listing.constraints {
            if !kept(c) {
                options.remove(*c);
            }
        }
        (self.read_again)(options)
    }

    fn judge_constraint(&self, hub: &Hub, case: &Case, formats: &[F], out: &mut Vec<String>) {
        let Some(refused) = &case.refused else {
            return;
        };
        if !self.on_value(refused) || case.code_points().is_none() {
            return;
        }
        let constraint = refused
            .get("constraint")
            .and_then(Json::as_str)
            .unwrap_or_default();
        if hub.plant.skip.contains("read again") || self.ask(hub, "read again").is_none() {
            return;
        }
        let options = self.again_options(case, constraint);
        let mut quiet = Vec::new();
        let Some(f) = self.made(hub, Some(&options), &mut quiet) else {
            self.ask(hub, "read again, nothing read");
            return;
        };
        let Some(value) = self.value_read(&f, case, case.input_str()) else {
            self.ask(hub, "read again, nothing read");
            return;
        };
        if hub.plant.skip.contains("write again") {
            return;
        }
        let fields = (self.fields)(&value);
        let expected = self.written_again(hub, case, refused, &value, &fields);
        let want = Writes::Refused(expected);
        self.judge_writes(
            hub,
            case,
            &formats[..1],
            &value,
            &fields,
            &want,
            " again",
            out,
        );
    }

    /// The refusal of a value read again, written under all the case's options.
    fn written_again(
        &self,
        hub: &Hub,
        case: &Case,
        refused: &Options,
        value: &V,
        _fields: &Json,
    ) -> Expected {
        let constraint = refused
            .get("constraint")
            .and_then(Json::as_str)
            .unwrap_or_default();
        let mut bare = case.options.clone().unwrap_or_default();
        for c in &self.listing.constraints {
            bare.remove(*c);
        }
        let ceiling = hub
            .readme
            .as_ref()
            .and_then(|r| r.length_ceiling(&case.format, case.options.as_ref()));
        if let (Some(ceiling), true) = (ceiling, self.listing.has_constraint("max_length")) {
            bare.insert("max_length".into(), Value::from(ceiling));
        }
        let plain = match self.planted_make(hub, Some(&(self.read_again)(bare))) {
            Made::Format(f) => Some(f),
            _ => None,
        };
        let spelt = plain.and_then(|f| {
            let entry = self.writes.first()?;
            let mut text = String::new();
            let answer = (entry.call)(&f, value, Target::Text(&mut text))?;
            Some((answer, text))
        });
        if let Some((Err(port), _)) = &spelt {
            if port.said.kind == Kind::Constraint && port.said.name == "max_length" {
                let rule = match (
                    constraint == "max_length",
                    refused.get(COUNT).and_then(Json::as_u64),
                ) {
                    (true, Some(n)) => CountRule::Is(n),
                    _ => CountRule::Free,
                };
                return write_expected(hub, self, case, &constraint_of("max_length"), rule);
            }
        }
        let count = match &spelt {
            Some((Ok(()), text)) => Some(text.chars().count() as u64),
            _ => None,
        };
        let broken = count.and_then(|count| {
            self.text_lengths().into_iter().find(|length| {
                case.option(length)
                    .and_then(Json::as_u64)
                    .is_some_and(|set| breaks(length, set, count))
            })
        });
        if let Some(broken) = broken.filter(|b| *b != constraint) {
            return write_expected(hub, self, case, &constraint_of(broken), CountRule::Free);
        }
        if self.listing.two_unit_lengths.contains(&constraint) {
            let bound = hub
                .readme
                .as_ref()
                .and_then(|r| r.length_bound(&case.format, case.options.as_ref(), constraint))
                .unwrap_or(0);
            let rule = CountRule::Breaks(constraint.to_string(), bound);
            return write_expected(hub, self, case, refused, rule);
        }
        if let Some(broken) = broken {
            return write_expected(hub, self, case, &constraint_of(broken), CountRule::Free);
        }
        write_expected(hub, self, case, refused, count_rule(hub, refused))
    }

    fn judge_value(&self, hub: &Hub, case: &Case, out: &mut Vec<String>) {
        let fields = case.value.clone().unwrap_or(Value::Null);
        let value = match (self.value)(&fields) {
            Ok(value) => value,
            Err(why) => {
                hub.tally
                    .borrow_mut()
                    .note(&self.tallied(&format!("held by no value: {why}")));
                return;
            }
        };
        let want = match (&case.refused, &case.written) {
            (Some(refused), _) => Writes::Refused(write_expected(
                hub,
                self,
                case,
                refused,
                count_rule(hub, refused),
            )),
            (None, Some(written)) => Writes::Written(written.string.clone().unwrap_or_default()),
            (None, None) => return,
        };
        let formats = self.asked(hub, case, out);
        if formats.is_empty() {
            return;
        }
        if self.writes.is_empty() {
            out.push(format!("no write of {} is asked of the value", self.name));
        }
        match self.value_held_by(case, &value) {
            None => {}
            Some(Ok(test)) => {
                self.ask(hub, &format!("{HELD_BY_TEST}{test}"));
            }
            Some(Err(())) => out.push(format!(
                "no write of {} is asked of the value: each is declined, and the adapter names no \
                 test of the port that holds the values declined",
                self.name
            )),
        }
        self.judge_writes(hub, case, &formats, &value, &fields, &want, "", out);
    }

    fn judge_text(&self, hub: &Hub, case: &Case, out: &mut Vec<String>) {
        let formats = self.asked(hub, case, out);
        if formats.is_empty() {
            return;
        }
        let want = match (&case.refused, &case.accepted) {
            (Some(refused), _) => Want::Refused(read_expected(hub, self, case, refused)),
            (None, Some(accepted)) => Want::Accepted(accepted.clone()),
            (None, None) => return,
        };
        let forms = self.forms_of_case(hub, case);
        for form in &forms {
            for (at, f) in formats.iter().enumerate() {
                for entry in &self.reads {
                    if entry.takes != form.takes || (form.ranged && !entry.ranged) {
                        continue;
                    }
                    if entry.standard_only && (case.options.is_some() || at > 0) {
                        continue;
                    }
                    self.judge_read(hub, case, entry, form, f, &want, out);
                }
            }
        }
        self.judge_write_text(hub, case, &formats, out);
        self.judge_written(hub, case, &formats, out);
        self.judge_constraint(hub, case, &formats, out);
    }

    /// Of a value case of which every write is declined, the port's test that holds the values
    /// declined, or `Err` where the adapter names none the port's tests hold; none where a write
    /// is asked.
    fn value_held_by(&self, case: &Case, value: &V) -> Option<Result<&'static str, ()>> {
        let plain = case.options.is_none();
        let asked = |e: &&WriteEntry<F, V>| {
            (!e.standard_only || plain)
                && !e.of_value_alone
                && (e.of != super::adapter::Of::Parts || parts_made(e, value))
        };
        if self.writes.is_empty() || self.writes.iter().any(|e| asked(&e)) {
            return None;
        }
        Some(
            self.writes
                .iter()
                .filter_map(|e| e.declines_held_by)
                .find(|t| decline_fault(Some(t)).is_none())
                .ok_or(()),
        )
    }

    /// The forms a case's text is asked in; of a format that reads no text, one form of no text,
    /// which each read is asked once in, whole.
    fn forms_of_case(&self, hub: &Hub, case: &Case) -> Vec<Form> {
        if !self.listing.reads_text {
            return vec![Form {
                name: NO_TEXT.to_string(),
                takes: Takes::Str,
                buffer: Vec::new(),
                start: 0,
                end: 0,
                ranged: false,
            }];
        }
        let takes: BTreeSet<Takes> = self.reads.iter().map(|e| e.takes).collect();
        forms::forms_of(
            hub,
            case.input_str(),
            case.octets.as_deref(),
            &takes,
            &self.around,
        )
    }

    /// What the making of a format asks, as `made` asks it, and the format made.
    /// The format a case's options make, or, under the plant, every option set unstated.
    fn planted_make(&self, hub: &Hub, options: Option<&Options>) -> Made<F> {
        if hub.plant.unstated && options.is_some() {
            return Made::Unstated(super::adapter::Unstated::BelowZero { ty: "u64" });
        }
        (self.make)(options)
    }

    fn make_chain(
        &self,
        hub: &Hub,
        options: Option<&Options>,
        out: &mut BTreeMap<String, u64>,
    ) -> Option<F> {
        *out.entry(self.tallied("make")).or_default() += 1;
        match self.planted_make(hub, options) {
            Made::Format(f) => {
                if self.rebuilt.is_some() {
                    *out.entry(self.tallied("rebuilt from its accessors"))
                        .or_default() += 1;
                }
                Some(f)
            }
            Made::Unstated(why) => {
                let name = self.tallied(&format!("held by no format: {}", why.words()));
                *out.entry(name).or_default() += 1;
                None
            }
            Made::Refused(_) => None,
        }
    }

    fn required_writes(
        &self,
        value: &V,
        again: &str,
        (times, plain, declined_by): (u64, bool, Option<&'static str>),
        out: &mut BTreeMap<String, u64>,
    ) {
        for entry in &self.writes {
            if entry.standard_only && !plain {
                continue;
            }
            let times = if entry.standard_only { 1 } else { times };
            if let (true, Some(cause)) = (entry.of_value_alone, declined_by) {
                let name = format!("declined by {}{again}: {cause}", entry.name);
                *out.entry(self.tallied(&name)).or_default() += times;
                continue;
            }
            let declined = entry.of == super::adapter::Of::Parts && !parts_made(entry, value);
            for (sink, _, _) in SINKS {
                let name = if declined {
                    self.tallied(&format!("declined by {}{again}", entry.name))
                } else {
                    self.tallied(&format!("{}({sink}){again}", entry.name))
                };
                *out.entry(name).or_default() += times;
            }
            if let (Some((name, _)), false) = (&entry.check, declined) {
                *out.entry(self.tallied(&format!("{name}{again}")))
                    .or_default() += times;
            }
        }
    }
}

/// Whether an entry by parts makes its parts of a value, asking nothing of the library.
/// Why the value's own writer is not asked of a case: a case of a `value` states the write of a
/// format, under its options and their defaults, which the value's own writer is held to none of.
pub const OF_VALUE: &str = "the value's own writer, which no option bounds, of a value case";

/// Why the value's own writer is not asked of a text a format refuses, whose value is written by
/// text: the refusal is the format's, which no writer of no option gives.
pub const OF_REFUSAL: &str =
    "the value's own writer, which no option bounds, of a text the format refuses";

/// Why the value's own writer is not asked of a spelling out of bounds: the format refuses to
/// write it for a length of its own, which no writer of no option holds.
pub const OF_BOUNDS: &str =
    "the value's own writer, which no option bounds, of a spelling out of the format's bounds";

/// What is wrong with a decline of a write by parts: no test named, or one the port's tests hold
/// not.
fn decline_fault(test: Option<&str>) -> Option<String> {
    let Some(test) = test else {
        return Some("the adapter names no test of the port that holds the values declined".into());
    };
    if port_tests().contains(test) {
        return None;
    }
    Some(format!(
        "the adapter names the test {test}, which no function under #[test] of a file of tests/ \
         is"
    ))
}

/// The functions under `#[test]` of the files of `tests/` but the reader's and the adapter's, in
/// their source with comments and strings blanked.
fn port_tests() -> &'static BTreeSet<String> {
    static TESTS: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    TESTS.get_or_init(|| tests_in(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")))
}

/// The functions under `#[test]` of the Rust files under `dir`, but those of `reader/` and
/// `hub/`, in their source with comments and strings blanked: a test only named in a comment
/// is none.
pub fn tests_in(dir: &std::path::Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() && name != "reader" && name != "hub" {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let text = super::surface::blank(&text);
                for (at, _) in text.match_indices("fn ") {
                    let before = &text[..at];
                    if before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let start = before.rfind(['}', ';', '{']).map_or(0, |p| p + 1);
                    if !before[start..].contains("#[test]") {
                        continue;
                    }
                    let name: String = text[at + 3..]
                        .trim_start()
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    out.insert(name);
                }
            }
        }
    }
    out
}

fn parts_made<F, V>(entry: &WriteEntry<F, V>, value: &V) -> bool {
    entry.made.as_ref().is_none_or(|made| made(value))
}

fn constraint_of(name: &str) -> Options {
    let mut refused = Options::new();
    refused.insert("constraint".into(), Value::String(name.to_string()));
    refused
}

fn entry_gives<F, V>(entry: &ReadEntry<F, V>) -> Gives {
    entry.gives
}

/// The words of a value case of which every write is declined, held by the port's test named.
pub const HELD_BY_TEST: &str = "held by a port test: ";

/// The words of the tally of options refused by a step before the factory, by the step's name.
pub const STEP_REFUSED: &str = "options refused at the step ";

/// The form of a read of a format that reads no text: a function of its options alone.
pub const NO_TEXT: &str = "no text";

/// A spelling out of bounds.
struct Spelling {
    broken: Vec<(String, bool)>,
    past_ceiling: bool,
    expected: Option<Expected>,
}

/// A write into a sink of a kind, holding what the surroundings hold before it, with room or
/// none: what it did, or none where the adapter declined to ask it.
fn write_into(
    hub: &Hub,
    octets: bool,
    room: bool,
    call: impl FnOnce(Target<'_>) -> Option<Result<(), Port>>,
) -> Option<Wrote> {
    if octets {
        let mut sink: Vec<u8> = hub.around.before_octets.clone();
        if room {
            sink.reserve(64);
        } else {
            sink.shrink_to_fit();
        }
        let before = sink.clone();
        let capacity = sink.capacity();
        let answer = call(Target::Octets(&mut sink))?;
        Some(Wrote {
            before,
            capacity: (capacity, sink.capacity()),
            after: sink,
            answer,
        })
    } else {
        let mut sink: String = hub.around.before.clone();
        if room {
            sink.reserve(64);
        } else {
            sink.shrink_to_fit();
        }
        let before = sink.as_bytes().to_vec();
        let capacity = sink.capacity();
        let answer = call(Target::Text(&mut sink))?;
        Some(Wrote {
            before,
            capacity: (capacity, sink.capacity()),
            after: sink.into_bytes(),
            answer,
        })
    }
}

/// Where the answers of one write into each sink part.
fn alike(answers: &[(&str, Wrote)]) -> Option<String> {
    let first = answers.first()?;
    let appended = |w: &Wrote| w.after[w.before.len().min(w.after.len())..].to_vec();
    for other in &answers[1..] {
        let same = match (&first.1.answer, &other.1.answer) {
            (Ok(()), Ok(())) => appended(&first.1) == appended(&other.1),
            (Err(a), Err(b)) => a.said == b.said && a.type_name == b.type_name,
            _ => false,
        };
        if !same {
            return Some(format!(
                "the sinks {} and {} answer otherwise",
                first.0, other.0
            ));
        }
    }
    None
}

impl<F: Clone + PartialEq + Debug + 'static, V: 'static> Asks for Format<F, V> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn listing(&self) -> &Listing {
        &self.listing
    }

    fn type_name(&self) -> &'static str {
        self.receiver.unwrap_or(std::any::type_name::<F>())
    }

    fn own_type(&self) -> &'static str {
        std::any::type_name::<F>()
    }

    fn forms_unvalued(&self) -> Vec<&'static str> {
        if self.form_value.is_some() {
            return Vec::new();
        }
        self.reads
            .iter()
            .filter(|e| e.form)
            .map(|e| e.name)
            .collect()
    }

    fn standard_name(&self) -> Option<&'static str> {
        self.standard.as_ref().map(|(name, _)| *name)
    }

    fn members_of_others(&self) -> Vec<(&'static str, &'static str)> {
        let mut out = Vec::new();
        for e in &self.reads {
            if let (Some(ty), false, false) = (e.member_of, e.standard_only, e.host) {
                let form = match e.takes {
                    Takes::Str => super::surface::STR_FORM,
                    Takes::Octets => super::surface::OCTETS_FORM,
                };
                out.push((ty, e.name));
                out.push((
                    ty,
                    &*Box::leak(format!("{}({form})", e.name).into_boxed_str()),
                ));
            }
        }
        out
    }

    fn receiver(&self) -> Option<&'static str> {
        self.receiver
    }

    fn value_type(&self) -> &'static str {
        std::any::type_name::<V>()
    }

    fn writer_limits(&self) -> &[(&'static str, &'static str)] {
        &self.writer_limits
    }
    fn writer_syntax(&self) -> &[&'static str] {
        &self.writer_syntax
    }
    fn step_refusals(&self) -> &[(&'static str, &'static str)] {
        &self.step_refusals
    }
    fn write_names(&self) -> BTreeSet<&'static str> {
        let mut out: BTreeSet<&'static str> = self.writes.iter().map(|e| e.name).collect();
        out.extend(self.write_text.as_ref().map(|e| e.name));
        out
    }

    fn refusals(&self) -> &[Refusal] {
        &self.refusals
    }

    fn judge(&self, hub: &Hub, case: &Case) -> Vec<String> {
        let mut out = Vec::new();
        if case.octets.is_some() && !self.reads.iter().any(|e| e.takes == Takes::Octets) {
            out.push(format!(
                "{} reads no octets, and the case is of octets",
                self.name
            ));
        }
        if case.options_refused() {
            self.judge_options_refused(hub, case, &mut out);
        } else if case.value.is_some() {
            self.judge_value(hub, case, &mut out);
        } else if self.listing.reads_text && case.input.as_ref().is_some_and(|t| t.lone()) {
            out.push(format!(
                "{} is asked a text that holds a lone surrogate, which no &str holds",
                self.name
            ));
        } else {
            self.judge_text(hub, case, &mut out);
        }
        if let Some(more) = self.more {
            let (faults, names) = more(case);
            for name in names {
                self.ask(hub, &name);
            }
            out.extend(faults);
        }
        out
    }

    fn required(&self, hub: &Hub, case: &Case) -> BTreeMap<String, u64> {
        let mut out: BTreeMap<String, u64> = BTreeMap::new();
        let add = |out: &mut BTreeMap<String, u64>, name: String, times: u64| {
            *out.entry(name).or_default() += times;
        };
        if let Some(more) = self.more {
            for name in more(case).1 {
                add(&mut out, self.tallied(&name), 1);
            }
        }
        if case.options_refused() {
            add(&mut out, self.tallied("make"), 1);
            if let Made::Unstated(why) = self.planted_make(hub, case.options.as_ref()) {
                add(
                    &mut out,
                    self.tallied(&format!("held by no format: {}", why.words())),
                    1,
                );
            }
            return out;
        }
        let value = match &case.value {
            Some(value) => match (self.value)(value) {
                Err(why) => {
                    add(
                        &mut out,
                        self.tallied(&format!("held by no value: {why}")),
                        1,
                    );
                    return out;
                }
                Ok(value) => Some(value),
            },
            None => None,
        };
        let lone = case.input.as_ref().is_some_and(|t| t.lone());
        if value.is_none() && self.listing.reads_text && lone {
            return out;
        }
        let Some(made) = self.make_chain(hub, case.options.as_ref(), &mut out) else {
            return out;
        };
        let plain = case.options.is_none();
        let times = match (&case.options, &self.standard) {
            (None, Some((name, _))) => {
                add(&mut out, self.tallied(name), 1);
                2
            }
            _ => 1,
        };
        if let Some(value) = &value {
            if let Some(Ok(test)) = self.value_held_by(case, value) {
                add(&mut out, self.tallied(&format!("{HELD_BY_TEST}{test}")), 1);
            }
            self.required_writes(value, "", (times, plain, Some(OF_VALUE)), &mut out);
            return out;
        }
        let forms = self.forms_of_case(hub, case);
        for form in &forms {
            for entry in &self.reads {
                if entry.takes != form.takes || (form.ranged && !entry.ranged) {
                    continue;
                }
                if entry.standard_only && !plain {
                    continue;
                }
                let times = if entry.standard_only { 1 } else { times };
                add(
                    &mut out,
                    self.tallied(&format!("{}({})", entry.name, form.name)),
                    times,
                );
            }
        }
        if let (Some(entry), Some(_)) = (&self.write_text, case.input_str()) {
            for (ranged, form) in [(false, "a str"), (true, "a range of a str")] {
                if ranged && !entry.ranged {
                    continue;
                }
                for (sink, _, _) in SINKS {
                    add(
                        &mut out,
                        self.tallied(&format!("{}({form}, {sink})", entry.name)),
                        times,
                    );
                }
                if let Some((name, _)) = entry.check {
                    if !ranged || entry.check_ranged {
                        add(&mut out, self.tallied(&format!("{name}({form})")), times);
                    }
                }
            }
        }
        let written = case.written.as_ref().and_then(|w| w.string.as_ref());
        if self.listing.writes_by_text {
            if let Some(text) = case.input_str() {
                match (self.value)(&Value::String(text.to_string())) {
                    Ok(value) => {
                        let cause = case.refused.is_some().then_some(OF_REFUSAL);
                        self.required_writes(&value, "", (times, plain, cause), &mut out)
                    }
                    Err(why) => add(
                        &mut out,
                        self.tallied(&format!("held by no value: {why}")),
                        1,
                    ),
                }
            }
        } else if let (None, Some(_), Some(_)) = (&case.refused, written, &case.accepted) {
            let read = self.value_read(&made, case, case.input_str());
            if let (Some(value), false) = (read, self.writes.is_empty()) {
                // A spelling out of bounds is a write the format refuses, which the value's own
                // writer is not asked.
                let spelling = self.spelling(hub, case);
                let refused = spelling
                    .as_ref()
                    .is_some_and(|s| s.expected.is_some() && hub.on("a spelling out of bounds"));
                let cause = refused.then_some(OF_BOUNDS);
                self.required_writes(&value, "", (times, plain, cause), &mut out);
                match spelling {
                    None => add(&mut out, self.tallied("read back"), 1),
                    Some(spelling) if spelling.past_ceiling => {
                        add(&mut out, self.tallied("written past the ceiling"), 1)
                    }
                    Some(spelling) => {
                        if let Some(options) = self.lifted(hub, case, &spelling) {
                            if self.make_chain(hub, Some(&options), &mut out).is_some() {
                                self.required_writes(&value, " lifted", (1, false, None), &mut out);
                                add(&mut out, self.tallied("read back"), 1);
                            }
                        }
                    }
                }
            }
        }
        if let (Some(refused), Some(_)) = (&case.refused, case.code_points()) {
            if self.on_value(refused) {
                add(&mut out, self.tallied("read again"), 1);
                let constraint = refused
                    .get("constraint")
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                let options = self.again_options(case, constraint);
                let again = self
                    .make_chain(hub, Some(&options), &mut out)
                    .and_then(|f| self.value_read(&f, case, case.input_str()));
                match again {
                    None => add(&mut out, self.tallied("read again, nothing read"), 1),
                    Some(value) => {
                        self.required_writes(&value, " again", (1, false, None), &mut out)
                    }
                }
            }
        }
        out
    }

    fn members(&self) -> (BTreeSet<&'static str>, Vec<(&'static str, &'static str)>) {
        let mut names: BTreeSet<&'static str> = self
            .reads
            .iter()
            .filter(|e| !e.standard_only && e.member_of.is_none())
            .map(|e| e.name)
            .collect();
        // The standard format is asked where a case of no option reaches it, which the run holds,
        // and not where the adapter names it unasked. `default`, of the trait `Default`, is no
        // member the type's source has.
        names.extend(
            self.standard
                .as_ref()
                .map(|(name, _)| *name)
                .filter(|name| *name != "default")
                .filter(|name| !self.unasked.iter().any(|(n, _)| n == name)),
        );
        // Each read by the form of the text it is given, as the surface names the forms.
        let form = |name: &str, form: &str| -> &'static str {
            Box::leak(format!("{name}({form})").into_boxed_str())
        };
        for e in self
            .reads
            .iter()
            .filter(|e| !e.standard_only && e.member_of.is_none())
            .filter(|_| self.listing.reads_text)
        {
            names.insert(form(
                e.name,
                match e.takes {
                    Takes::Str => super::surface::STR_FORM,
                    Takes::Octets => super::surface::OCTETS_FORM,
                },
            ));
        }
        // A write's value may be a text or octets, as of a value of octets: its parameters are
        // the value's, and no form of a text read.
        let forms = [super::surface::STR_FORM, super::surface::OCTETS_FORM];
        for entry in self.writes.iter().filter(|e| !e.standard_only) {
            names.insert(entry.name);
            names.extend(forms.map(|f| form(entry.name, f)));
            if let Some((check, _)) = &entry.check {
                names.insert(check);
                names.extend(forms.map(|f| form(check, f)));
            }
        }
        if let Some(entry) = &self.write_text {
            names.insert(entry.name);
            names.insert(form(entry.name, super::surface::STR_FORM));
            if let Some((check, _)) = entry.check {
                names.insert(check);
                names.insert(form(check, super::surface::STR_FORM));
            }
        }
        (names, self.unasked.clone())
    }

    fn host_entries(&self) -> Vec<(&'static str, &'static str)> {
        self.reads
            .iter()
            .filter(|e| e.host)
            .filter_map(|e| e.member_of.map(|ty| (ty, e.name)))
            .collect()
    }

    fn read_forms(&self) -> BTreeSet<String> {
        if !self.listing.reads_text {
            return BTreeSet::new();
        }
        self.reads
            .iter()
            .filter(|e| !e.standard_only && e.member_of.is_none())
            .map(|e| {
                let form = match e.takes {
                    Takes::Str => super::surface::STR_FORM,
                    Takes::Octets => super::surface::OCTETS_FORM,
                };
                format!("{}({form})", e.name)
            })
            .collect()
    }

    fn entry_names(&self) -> BTreeSet<&'static str> {
        let mut out: BTreeSet<&'static str> = self.reads.iter().map(|e| e.name).collect();
        for e in &self.writes {
            out.insert(e.name);
            out.extend(e.check.as_ref().map(|c| c.0));
        }
        if let Some(e) = &self.write_text {
            out.insert(e.name);
            out.extend(e.check.as_ref().map(|c| c.0));
        }
        out
    }

    fn has_entry(&self) -> bool {
        !self.reads.is_empty() || !self.writes.is_empty() || self.write_text.is_some()
    }

    fn quiet_entries(&self) -> BTreeSet<&'static str> {
        let mut out: BTreeSet<&'static str> = self
            .reads
            .iter()
            .filter(|e| {
                matches!(
                    e.gives,
                    Gives::Quiet | Gives::Check | Gives::QuietBorrowed | Gives::QuietByValue
                )
            })
            .map(|e| e.name)
            .collect();
        out.extend(
            self.writes
                .iter()
                .filter_map(|e| e.check.as_ref().map(|c| c.0)),
        );
        out.extend(
            self.write_text
                .iter()
                .filter_map(|e| e.check.as_ref().map(|c| c.0)),
        );
        out
    }

    fn asked_types(&self) -> Vec<&'static str> {
        let mut out = vec![std::any::type_name::<F>(), std::any::type_name::<V>()];
        out.extend(self.reaches.iter().copied());
        out
    }

    fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        let held_by: BTreeSet<&str> = self
            .writes
            .iter()
            .filter_map(|e| e.declines_held_by)
            .collect();
        for test in held_by {
            out.push(format!(
                "NOT HELD: the values declined are held by {test} of {}, which the run does not \
                 judge",
                self.name
            ));
        }
        for (ty, name) in self.host_entries() {
            out.push(format!(
                "NOT HELD: {} is answered by the host's `{ty}::{name}`, which the crate does not \
                 export",
                self.name
            ));
        }
        for entry in &self.reads {
            if !entry.ranged {
                out.push(format!(
                    "NOT HELD: {}: {} is asked of no slice of a larger text",
                    self.name, entry.name
                ));
            }
            if entry.handed == Some(Handed::PartOrNone) {
                out.push(format!(
                    "NOT HELD: {}: {} hands its value function a part of the text or none, and \
                     which calls hand none",
                    self.name, entry.name
                ));
            }
        }
        if self.form_value.is_some() {
            out.push(format!(
                "NOT HELD: {}: the value of a form is the adapter's function of it, which an \
                 assessor reads against the README",
                self.name
            ));
        }
        if self.value_figures.is_some() {
            out.push(format!(
                "NOT HELD: {}: the figures a refusal takes from the value are held to the \
                 adapter's function of the case, which an assessor reads against the README",
                self.name
            ));
        }
        if self.limit_bound.is_some() {
            out.push(format!(
                "NOT HELD: {}: the bound of a limit's refusal is the adapter's statement where \
                 it gives one, as the port's answer, in place of the README's figure",
                self.name
            ));
        }
        for (name, figure) in &self.default_figures {
            out.push(format!(
                "NOT HELD: {}: the default of {name}, {figure}, is the adapter's statement",
                self.name
            ));
        }
        if !self.partial.is_empty() {
            out.push(format!(
                "{}: a value read is held without {} where the case states none",
                self.name,
                self.partial.join(", ")
            ));
        }
        if self.write_text.is_none() {
            out.push(format!("{}: has no write of a text", self.name));
        }
        if !self.reads.iter().any(|e| e.takes == Takes::Octets) {
            out.push(format!("{}: reads no octets", self.name));
        }
        if self.rebuilt.is_none() {
            out.push(format!(
                "NOT HELD: {}: no format is held == to one built from its accessors, which the \
                 adapter states it has not",
                self.name
            ));
        }
        for (member, why) in &self.unasked {
            out.push(format!(
                "NOT HELD: {}: {member} is not asked: {why}",
                self.name
            ));
        }
        out
    }
}
