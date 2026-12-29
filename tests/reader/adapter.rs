//! What an adapter states of its library: each format of the hub's listing, how it is made from a
//! case's options, its entry points, its values both ways, its refusals, and the figures of a run.
//! The adapter is the one place a library's names appear; everything here is shared.
//!
//! An entry point is given as a call, through `asks!`, so that the name the reader records is the
//! name of the function the call makes. Each answer is erased to what the reader compares
//! (`Answer`, `Wrote`) at the call, so that a plant can put another answer in its place whatever
//! the library's types.

use std::any::type_name;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Debug;

use super::json::Json;

/// The options of a case.
pub type Options = serde_json::Map<String, Json>;

/// Whether a JSON value is of a shape: an option's value, `accepted`, `value`.
pub type Shape = fn(&Json) -> bool;

/// The kind of a refusal, as the contract names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A syntax refusal: a reason, and an index where the reason names a position.
    Syntax,
    /// A constraint refusal, a length's among them.
    Constraint,
    /// A limit refusal.
    Limit,
    /// The refusal of a value a write cannot write.
    Unwritable,
}

impl Kind {
    /// The contract's word for it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Syntax => "syntax",
            Kind::Constraint => "constraint",
            Kind::Limit => "limit",
            Kind::Unwritable => "unwritable",
        }
    }
}

/// What an adapter reads of a refusal of its library: the hub's names and figures.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub kind: Kind,
    /// The reason or the constraint, as the hub names it.
    pub name: String,
    /// The index, in the unit the entry point states (octets of the text read, in Rust).
    pub index: Option<usize>,
    pub count: Option<u64>,
    /// The bound, as the hub would state it: a number, or a text.
    pub bound: Option<Json>,
    /// Each figure the refusal takes from the value, by its field's name, which the adapter's
    /// `value_figures` computes from the case.
    pub figures: BTreeMap<String, Json>,
    /// Each figure above spelt as the error's fields hold it, as a bound in another unit: held
    /// through the figure it spells, and exempt where the words hold it whole.
    pub spellings: BTreeMap<String, Json>,
}

impl Said {
    /// A refusal of a kind and a name, with no figure yet.
    pub fn new(kind: Kind, name: &str) -> Said {
        Said {
            kind,
            name: name.to_string(),
            index: None,
            count: None,
            bound: None,
            figures: BTreeMap::new(),
            spellings: BTreeMap::new(),
        }
    }

    pub fn index(mut self, index: usize) -> Said {
        self.index = Some(index);
        self
    }

    pub fn count(mut self, count: Option<u64>) -> Said {
        self.count = count;
        self
    }

    pub fn bound(mut self, bound: Json) -> Said {
        self.bound = Some(bound);
        self
    }

    pub fn figure(mut self, name: &str, figure: Json) -> Said {
        self.figures.insert(name.to_string(), figure);
        self
    }

    pub fn spelling(mut self, name: &str, figure: Json) -> Said {
        self.spellings.insert(name.to_string(), figure);
        self
    }
}

/// An error of the library as an adapter reads it. An adapter implements it for each error type
/// of its crate; the reader reads everything else of the error itself.
pub trait PortError: Error + 'static {
    /// The hub's names and figures of the refusal.
    fn said(&self) -> Said;
}

/// A refusal of the port, as the reader holds it: what the adapter says of it, and what the reader
/// reads of it alone.
#[derive(Clone, Debug)]
pub struct Port {
    pub said: Said,
    /// The full name of its type, `type_name` gives it.
    pub type_name: &'static str,
    /// The variant `Debug` begins with.
    pub variant: String,
    pub display: String,
    pub debug: String,
    pub pretty: String,
    /// Each field of the variant, by its name, with what `{:#?}` writes of it.
    pub fields: Vec<(String, String)>,
    /// Whether `source()` answers none.
    pub sourceless: bool,
}

impl Port {
    /// The refusal of an error of the library.
    pub fn of<E: PortError>(error: &E) -> Port {
        let debug = format!("{error:?}");
        let pretty = format!("{error:#?}");
        Port {
            said: error.said(),
            type_name: type_name::<E>(),
            variant: leading_identifier(&debug),
            display: error.to_string(),
            fields: fields_of(&pretty),
            debug,
            pretty,
            sourceless: error.source().is_none(),
        }
    }

    /// A refusal no library gave, which a plant puts in place of an answer.
    pub fn planted() -> Port {
        Port {
            said: Said::new(Kind::Syntax, "PLANTED"),
            type_name: "planted",
            variant: "Planted".into(),
            display: "planted".into(),
            debug: "Planted".into(),
            pretty: "Planted".into(),
            fields: Vec::new(),
            sourceless: true,
        }
    }

    /// The short name of its type.
    pub fn short_type(&self) -> &str {
        short_type(self.type_name)
    }

    /// The figures a refusal's judgement compares.
    pub fn figures(
        &self,
    ) -> (
        Kind,
        &str,
        Option<usize>,
        Option<u64>,
        Option<&Json>,
        &BTreeMap<String, Json>,
    ) {
        let s = &self.said;
        (
            s.kind,
            s.name.as_str(),
            s.index,
            s.count,
            s.bound.as_ref(),
            &s.figures,
        )
    }
}

/// The last segment of a type's path, without its generics.
pub fn short_type(name: &str) -> &str {
    let bare = name.split('<').next().unwrap_or(name);
    bare.rsplit("::").next().unwrap_or(bare)
}

/// The identifier a `Debug` text begins with.
pub fn leading_identifier(debug: &str) -> String {
    debug
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// The fields `{:#?}` writes of a variant or a struct: each line four spaces in, `name: value`,
/// the value to its line's end, or its nested lines, without the comma that ends it.
pub fn fields_of(pretty: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in pretty.lines().skip(1) {
        if let Some(rest) = line.strip_prefix("    ") {
            if !rest.starts_with(' ') {
                let named = rest.split_once(": ").filter(|(name, _)| {
                    !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                });
                if let Some((name, value)) = named {
                    let value = value.strip_suffix(',').unwrap_or(value);
                    out.push((name.to_string(), value.to_string()));
                    continue;
                }
            }
            if let Some(last) = out.last_mut() {
                last.1.push('\n');
                last.1.push_str(line);
            }
        }
    }
    out
}

/// What a read answered, erased to what the reader compares.
#[derive(Clone, Debug)]
pub enum Answer {
    /// A value read, in the hub's shape.
    Value(Json),
    /// A refusal.
    Refused(Port),
    /// A quiet read's absent value.
    Absent,
    /// A check's answer.
    Bool(bool),
    /// A read of the text as given: whether it is the text given, the same octets at the same
    /// place.
    Borrowed { same: bool, shown: String },
    /// A read by a value function: what the read answered, the reader's token where it answered
    /// what the function made, and the parts the function was called with.
    Called {
        /// None where a quiet read answered nothing.
        answer: Option<Result<u64, Port>>,
        calls: Vec<Json>,
    },
}

impl Answer {
    /// A short account of it.
    pub fn text(&self) -> String {
        match self {
            Answer::Value(value) => format!("the value {}", super::json::shown(value)),
            Answer::Refused(port) => format!(
                "a refusal {}::{} ({} {}{}{}{})",
                port.short_type(),
                port.variant,
                port.said.kind.word(),
                port.said.name,
                port.said
                    .index
                    .map_or(String::new(), |i| format!(" at {i}")),
                port.said
                    .count
                    .map_or(String::new(), |c| format!(" of the count {c}")),
                port.said
                    .bound
                    .as_ref()
                    .map_or(String::new(), |b| format!(" of the bound {b}")),
            ),
            Answer::Absent => "nothing".to_string(),
            Answer::Bool(b) => format!("{b}"),
            Answer::Borrowed { same, shown } => {
                if *same {
                    "the text given".to_string()
                } else {
                    format!("another text, {shown}")
                }
            }
            Answer::Called { answer, calls } => match answer {
                None => format!("nothing, the function called {} times", calls.len()),
                Some(Ok(token)) => {
                    format!(
                        "the token {token}, the function called {} times",
                        calls.len()
                    )
                }
                Some(Err(port)) => format!(
                    "{}, the function called {} times",
                    Answer::Refused(port.clone()).text(),
                    calls.len()
                ),
            },
        }
    }
}

/// What a sink is: a `String` or a `Vec<u8>`.
pub enum Target<'a> {
    Text(&'a mut String),
    Octets(&'a mut Vec<u8>),
}

/// What a write did: what the sink held and holds, its length and capacity before and after, and
/// what the write answered.
#[derive(Clone, Debug)]
pub struct Wrote {
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub capacity: (usize, usize),
    pub answer: Result<(), Port>,
}

/// The input of a read: a text, or octets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Takes {
    Str,
    Octets,
}

/// The unit an entry point's index counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// Octets of the text read, as Rust's slices count them.
    Octets,
    /// Code points.
    CodePoints,
    /// UTF-16 units.
    Utf16,
}

type ReadCall<F, V> = Box<dyn Fn(&F, Given<'_>) -> (Answer, Option<V>)>;

/// The input a read is asked: a text, or octets.
#[derive(Clone, Copy, Debug)]
pub enum Given<'a> {
    Str(&'a str),
    Octets(&'a [u8]),
}

/// The kind of an entry point, by the answer it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    /// A value, or a refusal as an error.
    Raising,
    /// A value, or nothing.
    Quiet,
    /// Whether the text is of the format.
    Check,
    /// The text as given, or a refusal.
    Borrowed,
    /// What a value function made, or a refusal.
    ByValue,
    /// The text as given, or nothing.
    QuietBorrowed,
    /// What a value function made, or nothing.
    QuietByValue,
}

/// A read of a format, as the adapter gives it.
pub struct ReadEntry<F, V> {
    pub name: &'static str,
    pub takes: Takes,
    /// Whether it is asked of a slice of a larger text; where it is not, the run says so.
    pub ranged: bool,
    pub unit: Unit,
    /// Whether it answers a value the writes are given: the first such read is the one.
    pub gives_value: bool,
    pub gives: Gives,
    /// Whether it reads by the standard's reading alone, as a value's `FromStr`: it is asked of the
    /// format of no option alone.
    pub standard_only: bool,
    /// What a read by a value function hands the function, which the adapter states of each.
    pub handed: Option<Handed>,
    /// Whether it answers the form `accepted` states, where the format's `accepted` is a form;
    /// every other read answers the value of it.
    pub form: bool,
    /// The full name of the type whose member it is, where not the format's.
    pub member_of: Option<&'static str>,
    /// Whether `member_of` is a type of the host's own, as `str`, which answers the format where
    /// the crate exports nothing.
    pub host: bool,
    pub call: ReadCall<F, V>,
}

/// What a read by a value function hands the function besides the value's parts. Every such read
/// states it; one that states nothing is a fault the run names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handed {
    /// The value's parts alone.
    ValueAlone,
    /// The value's parts and the text the read was given, by identity: the same slice, of the
    /// same place and length, and no copy. A Rust read is given a slice, so the range asked is
    /// the slice, and is held with it.
    Text,
    /// Of each call, a part of the text the read was given, inside the slice, or none: as a host
    /// name is handed its own part, and an address none. Which calls hand none is not held.
    PartOrNone,
}

/// The key of a value function's call that holds what it was handed of the text.
pub const HANDED_TEXT: &str = "handed the text";

/// What the reader says of a text a value function was handed: the text given, a part of it,
/// or another.
pub const THE_TEXT_GIVEN: &str = "the text given";
pub const A_PART_GIVEN: &str = "a part of the text given";

/// The parts a value function was handed with the text it was handed, as an adapter of a read
/// that states `Handed::Text` gives them to the reader's function.
pub fn handing(parts: Json, text: &[u8]) -> Json {
    let mut call = serde_json::Map::new();
    call.insert("parts".into(), parts);
    call.insert(
        HANDED_TEXT.into(),
        serde_json::json!([text.as_ptr() as usize as u64, text.len() as u64]),
    );
    Json::Object(call)
}

/// Each call of a value function with what it was handed of the text told against the text the
/// read was given: the text given, or another.
pub fn told(calls: Vec<Json>, given: &[u8]) -> Vec<Json> {
    calls
        .into_iter()
        .map(|mut call| {
            if let Some(handed) = call.get_mut(HANDED_TEXT) {
                let (start, len) = (given.as_ptr() as usize as u64, given.len() as u64);
                let place = handed
                    .as_array()
                    .filter(|h| h.len() == 2)
                    .and_then(|h| Some((h[0].as_u64()?, h[1].as_u64()?)));
                *handed = Json::from(match place {
                    Some(p) if p == (start, len) => THE_TEXT_GIVEN,
                    Some((at, n)) if at >= start && at + n <= start + len => A_PART_GIVEN,
                    _ => "another text than the one given",
                });
            }
            call
        })
        .collect()
}

impl<F: 'static, V: 'static> ReadEntry<F, V> {
    fn new(
        name: &'static str,
        takes: Takes,
        gives: Gives,
        call: ReadCall<F, V>,
    ) -> ReadEntry<F, V> {
        ReadEntry {
            name,
            takes,
            ranged: true,
            unit: Unit::Octets,
            gives_value: false,
            gives,
            standard_only: false,
            handed: None,
            form: false,
            member_of: None,
            host: false,
            call,
        }
    }

    /// What its value function is handed besides the value's parts.
    pub fn handing(mut self, handed: Handed) -> Self {
        self.handed = Some(handed);
        self
    }

    /// A read that returns its refusal as an error, of a text.
    pub fn read_str<E: PortError>(
        name: &'static str,
        fields: fn(&V) -> Json,
        call: fn(&F, &str) -> Result<V, E>,
    ) -> Self {
        let mut entry = Self::new(
            name,
            Takes::Str,
            Gives::Raising,
            Box::new(move |f, given| match given {
                Given::Str(t) => answered(call(f, t), fields),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        );
        entry.gives_value = true;
        entry
    }

    /// A read that returns its refusal as an error, of octets.
    pub fn read_octets<E: PortError>(
        name: &'static str,
        fields: fn(&V) -> Json,
        call: fn(&F, &[u8]) -> Result<V, E>,
    ) -> Self {
        let mut entry = Self::new(
            name,
            Takes::Octets,
            Gives::Raising,
            Box::new(move |f, given| match given {
                Given::Octets(t) => answered(call(f, t), fields),
                Given::Str(_) => (Answer::Absent, None),
            }),
        );
        entry.gives_value = true;
        entry
    }

    /// A read of another value than the format's, as a host's narrower integer.
    pub fn narrower_str<N: 'static, E: PortError>(
        name: &'static str,
        fields: fn(&N) -> Json,
        call: fn(&F, &str) -> Result<N, E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::Raising,
            Box::new(move |f, given| match given {
                Given::Str(t) => (answered(call(f, t), fields).0, None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
    }

    /// The same, of octets.
    pub fn narrower_octets<N: 'static, E: PortError>(
        name: &'static str,
        fields: fn(&N) -> Json,
        call: fn(&F, &[u8]) -> Result<N, E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::Raising,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (answered(call(f, t), fields).0, None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
    }

    /// A read that answers nothing where it refuses, of a text.
    pub fn quiet_str<N: 'static>(
        name: &'static str,
        fields: fn(&N) -> Json,
        call: fn(&F, &str) -> Option<N>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::Quiet,
            Box::new(move |f, given| match given {
                Given::Str(t) => (quietly(call(f, t), fields), None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
    }

    /// The same, of octets.
    pub fn quiet_octets<N: 'static>(
        name: &'static str,
        fields: fn(&N) -> Json,
        call: fn(&F, &[u8]) -> Option<N>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::Quiet,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (quietly(call(f, t), fields), None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
    }

    /// A read that answers whether the text is of the format.
    pub fn check_str(name: &'static str, call: fn(&F, &str) -> bool) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::Check,
            Box::new(move |f, given| match given {
                Given::Str(t) => (Answer::Bool(call(f, t)), None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
    }

    /// The same, of octets.
    pub fn check_octets(name: &'static str, call: fn(&F, &[u8]) -> bool) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::Check,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (Answer::Bool(call(f, t)), None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
    }

    /// A read of the text as given, which answers the text it read.
    pub fn borrowed_str<E: PortError>(
        name: &'static str,
        call: for<'a> fn(&F, &'a str) -> Result<&'a str, E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::Borrowed,
            Box::new(move |f, given| match given {
                Given::Str(t) => match call(f, t) {
                    Ok(read) => {
                        let same = read.as_ptr() == t.as_ptr() && read.len() == t.len();
                        let shown = format!("{} octets", read.len());
                        (Answer::Borrowed { same, shown }, None)
                    }
                    Err(e) => (Answer::Refused(Port::of(&e)), None),
                },
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
    }

    /// The same, of octets.
    pub fn borrowed_octets<E: PortError>(
        name: &'static str,
        call: for<'a> fn(&F, &'a [u8]) -> Result<&'a [u8], E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::Borrowed,
            Box::new(move |f, given| match given {
                Given::Octets(t) => match call(f, t) {
                    Ok(read) => {
                        let same = read.as_ptr() == t.as_ptr() && read.len() == t.len();
                        let shown = format!("{} octets", read.len());
                        (Answer::Borrowed { same, shown }, None)
                    }
                    Err(e) => (Answer::Refused(Port::of(&e)), None),
                },
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
    }

    /// A read by a value function: the adapter's call hands the function the parts as the hub
    /// states them, and answers what it answered.
    pub fn by_value_str<E: PortError>(
        name: &'static str,
        handed: Handed,
        call: fn(&F, &str, &mut dyn FnMut(Json) -> u64) -> Result<u64, E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::ByValue,
            Box::new(move |f, given| match given {
                Given::Str(t) => (by_value(|k| call(f, t, k), t.as_bytes()), None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
        .handing(handed)
    }

    /// The same, of octets.
    pub fn by_value_octets<E: PortError>(
        name: &'static str,
        handed: Handed,
        call: fn(&F, &[u8], &mut dyn FnMut(Json) -> u64) -> Result<u64, E>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::ByValue,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (by_value(|k| call(f, t, k), t), None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
        .handing(handed)
    }

    /// A read of the text as given that answers nothing where it refuses, of a text.
    pub fn quiet_borrowed_str(
        name: &'static str,
        call: for<'a> fn(&F, &'a str) -> Option<&'a str>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::QuietBorrowed,
            Box::new(move |f, given| match given {
                Given::Str(t) => (borrowed(call(f, t).map(str::as_bytes), t.as_bytes()), None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
    }

    /// The same, of octets.
    pub fn quiet_borrowed_octets(
        name: &'static str,
        call: for<'a> fn(&F, &'a [u8]) -> Option<&'a [u8]>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::QuietBorrowed,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (borrowed(call(f, t), t), None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
    }

    /// A read by a value function that answers nothing where it refuses, of a text.
    pub fn quiet_by_value_str(
        name: &'static str,
        handed: Handed,
        call: fn(&F, &str, &mut dyn FnMut(Json) -> u64) -> Option<u64>,
    ) -> Self {
        Self::new(
            name,
            Takes::Str,
            Gives::QuietByValue,
            Box::new(move |f, given| match given {
                Given::Str(t) => (quiet_by_value(|k| call(f, t, k), t.as_bytes()), None),
                Given::Octets(_) => (Answer::Absent, None),
            }),
        )
        .handing(handed)
    }

    /// The same, of octets.
    pub fn quiet_by_value_octets(
        name: &'static str,
        handed: Handed,
        call: fn(&F, &[u8], &mut dyn FnMut(Json) -> u64) -> Option<u64>,
    ) -> Self {
        Self::new(
            name,
            Takes::Octets,
            Gives::QuietByValue,
            Box::new(move |f, given| match given {
                Given::Octets(t) => (quiet_by_value(|k| call(f, t, k), t), None),
                Given::Str(_) => (Answer::Absent, None),
            }),
        )
        .handing(handed)
    }

    /// Read by the standard's reading alone, whatever the format: asked of the format of no
    /// option alone.
    pub fn standard_only(mut self) -> Self {
        self.standard_only = true;
        self
    }

    /// It answers the form `accepted` states, where the format's `accepted` is a form, as a
    /// grammar's read of the form does; it gives no value to write.
    pub fn answers_form(mut self) -> Self {
        self.form = true;
        self.gives_value = false;
        self
    }

    /// It is a member of another type than the format's, by the type's full name: the surface
    /// holds it there.
    pub fn member_of(mut self, type_name: &'static str) -> Self {
        self.member_of = Some(type_name);
        self
    }

    /// It is a member of a type of the host's own, `of_host::<str>()`, where the host answers
    /// the format exactly and the crate exports nothing: the run lists it under `NOT HELD`, and
    /// a type of the crate stated so, or a member the crate has an item of the name of, is a
    /// fault.
    pub fn of_host<T: ?Sized>(mut self) -> Self {
        self.member_of = Some(std::any::type_name::<T>());
        self.host = true;
        self
    }

    /// Asked of no slice of a larger text; the run lists it under `NOT HELD`.
    pub fn unranged(mut self) -> Self {
        self.ranged = false;
        self
    }

    /// Its index counts another unit than octets.
    pub fn counting(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }
}

fn answered<N, E: PortError>(read: Result<N, E>, fields: fn(&N) -> Json) -> (Answer, Option<N>) {
    match read {
        Ok(value) => (Answer::Value(fields(&value)), Some(value)),
        Err(error) => (Answer::Refused(Port::of(&error)), None),
    }
}

fn quietly<N>(read: Option<N>, fields: fn(&N) -> Json) -> Answer {
    match read {
        Some(value) => Answer::Value(fields(&value)),
        None => Answer::Absent,
    }
}

/// The token the reader's value function answers, which the read must answer in turn.
pub const TOKEN: u64 = 0x005E_ED0F_FACE;

fn by_value<E: PortError>(
    call: impl FnOnce(&mut dyn FnMut(Json) -> u64) -> Result<u64, E>,
    given: &[u8],
) -> Answer {
    let mut calls = Vec::new();
    let mut function = |parts: Json| {
        calls.push(parts);
        TOKEN + calls.len() as u64 - 1
    };
    let answer = call(&mut function).map_err(|e| Port::of(&e));
    Answer::Called {
        answer: Some(answer),
        calls: told(calls, given),
    }
}

fn quiet_by_value(
    call: impl FnOnce(&mut dyn FnMut(Json) -> u64) -> Option<u64>,
    given: &[u8],
) -> Answer {
    let mut calls = Vec::new();
    let mut function = |parts: Json| {
        calls.push(parts);
        TOKEN + calls.len() as u64 - 1
    };
    let answer = call(&mut function).map(Ok);
    Answer::Called {
        answer,
        calls: told(calls, given),
    }
}

fn borrowed(read: Option<&[u8]>, given: &[u8]) -> Answer {
    match read {
        Some(read) => Answer::Borrowed {
            same: read.as_ptr() == given.as_ptr() && read.len() == given.len(),
            shown: format!("{} octets", read.len()),
        },
        None => Answer::Absent,
    }
}

type WriteCall<F, V> = Box<dyn Fn(&F, &V, Target<'_>) -> Option<Result<(), Port>>>;
type CheckCall<F, V> = Box<dyn Fn(&F, &V) -> Option<bool>>;
type MadeCall<V> = Box<dyn Fn(&V) -> bool>;

/// What a write takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// The host's value.
    Value,
    /// Parts made from the hub's value.
    Parts,
}

/// A write of a value, by the host's value or by parts, and the check of it.
pub struct WriteEntry<F, V> {
    pub name: &'static str,
    pub of: Of,
    pub call: WriteCall<F, V>,
    pub check: Option<(&'static str, CheckCall<F, V>)>,
    /// Of a write by parts, whether the adapter makes the parts of a value, which asks nothing of
    /// the library's writes.
    pub made: Option<MadeCall<V>>,
    /// Whether it writes by the standard's spelling alone, as a value's `Display`: it is asked of
    /// the format of no option alone.
    pub standard_only: bool,
    /// Whether it is the value's own writer, which no option and no default bounds, as `shown`
    /// is: it is asked of no case of a `value`, whose write is a format's, and each such case is
    /// counted under `NOT HELD`. It is asked of the read back of every text written.
    pub of_value_alone: bool,
    /// Of a write by parts that declines a value, the port's own test that holds the values
    /// declined, which the reader finds under `tests/`; a decline with none is a fault.
    pub declines_held_by: Option<&'static str>,
}

impl<F: 'static, V: 'static> WriteEntry<F, V> {
    /// A write of the host's value into a sink.
    pub fn value<E: PortError>(
        name: &'static str,
        call: fn(&F, &V, Target<'_>) -> Result<(), E>,
    ) -> Self {
        WriteEntry {
            name,
            of: Of::Value,
            call: Box::new(move |f, v, into| Some(call(f, v, into).map_err(|e| Port::of(&e)))),
            check: None,
            made: None,
            standard_only: false,
            of_value_alone: false,
            declines_held_by: None,
        }
    }

    /// A value's own text, as its `Display` writes it, which no format's options move: asked of
    /// the format of no option alone.
    pub fn shown(name: &'static str, show: fn(&V) -> String) -> Self {
        WriteEntry {
            name,
            of: Of::Value,
            call: Box::new(move |_, v, into| {
                let text = show(v);
                match into {
                    Target::Text(s) => s.push_str(&text),
                    Target::Octets(s) => s.extend_from_slice(text.as_bytes()),
                }
                Some(Ok(()))
            }),
            check: None,
            made: None,
            standard_only: true,
            of_value_alone: true,
            declines_held_by: None,
        }
    }

    /// A write by parts, which the adapter makes of the host's value, or declines to.
    pub fn parts<P: 'static, E: PortError>(
        name: &'static str,
        parts: fn(&V) -> Option<P>,
        call: fn(&F, &P, Target<'_>) -> Result<(), E>,
    ) -> Self {
        WriteEntry {
            name,
            of: Of::Parts,
            call: Box::new(move |f, value, into| {
                let made = parts(value)?;
                Some(call(f, &made, into).map_err(|e| Port::of(&e)))
            }),
            check: None,
            made: Some(Box::new(move |value| parts(value).is_some())),
            standard_only: false,
            of_value_alone: false,
            declines_held_by: None,
        }
    }

    /// The port's own test that holds the values this write by parts declines.
    pub fn declines_held_by(mut self, test: &'static str) -> Self {
        self.declines_held_by = Some(test);
        self
    }

    /// The check of a write of the host's value.
    pub fn checked_value(mut self, name: &'static str, check: fn(&F, &V) -> bool) -> Self {
        self.check = Some((name, Box::new(move |f, v| Some(check(f, v)))));
        self
    }

    /// The check of a write by parts.
    pub fn checked_parts<P: 'static>(
        mut self,
        name: &'static str,
        parts: fn(&V) -> Option<P>,
        check: fn(&F, &P) -> bool,
    ) -> Self {
        self.check = Some((
            name,
            Box::new(move |f, value| Some(check(f, &parts(value)?))),
        ));
        self
    }
}

type TextCall<F> = Box<dyn Fn(&F, &str, Target<'_>) -> Result<(), Port>>;

/// A write of a text, which writes the text as given, and its check.
pub struct WriteText<F> {
    pub name: &'static str,
    pub call: TextCall<F>,
    pub check: Option<(&'static str, fn(&F, &str) -> bool)>,
    /// Whether the write and the check are asked of a slice of a larger text.
    pub ranged: bool,
    pub check_ranged: bool,
    /// What the index of its refusal counts in the text written.
    pub unit: Unit,
}

impl<F: 'static> WriteText<F> {
    pub fn new<E: PortError>(
        name: &'static str,
        call: fn(&F, &str, Target<'_>) -> Result<(), E>,
    ) -> Self {
        WriteText {
            name,
            call: Box::new(move |f, t, into| call(f, t, into).map_err(|e| Port::of(&e))),
            check: None,
            ranged: true,
            check_ranged: true,
            unit: Unit::Octets,
        }
    }

    /// Its refusal's index counted in `unit`.
    pub fn counting(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    pub fn checked(mut self, name: &'static str, check: fn(&F, &str) -> bool) -> Self {
        self.check = Some((name, check));
        self
    }
}

/// How a case's options come out.
pub enum Made<F> {
    /// A format.
    Format(F),
    /// The options refused: the refusal's type and what it says.
    Refused(MadeRefusal),
    /// Options the host's types cannot state, as a negative figure where the option is unsigned:
    /// no program can give them, and that is the port's refusal. The adapter says why, by a cause
    /// the reader holds against the case's own options.
    Unstated(Unstated),
}

/// Why a case's options cannot be stated in the host's types, each held against the options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstated {
    /// An option below zero, which the unsigned type named holds not.
    BelowZero { ty: &'static str },
    /// The option named is a number outside the range of the integer type named.
    Outside {
        option: &'static str,
        ty: &'static str,
        min: i64,
        max: u64,
    },
    /// The option named holds what the type its format takes cannot, and why: the reader holds
    /// that the case sets it, and lists the why under `NOT HELD`.
    OfType {
        option: &'static str,
        why: &'static str,
    },
}

impl Unstated {
    /// The words the run counts it by.
    pub fn words(&self) -> String {
        match self {
            Unstated::BelowZero { ty } => {
                format!("an option below 0, which no {ty} holds, so that no program can give it")
            }
            Unstated::Outside { option, ty, .. } => {
                format!("{option} outside the {ty} it is, so that no program can give it")
            }
            Unstated::OfType { option, why } => format!("{option}: {why}"),
        }
    }

    /// Whether the options hold what it says.
    pub fn holds(&self, options: Option<&Options>) -> bool {
        fn numbers(value: &serde_json::Value, out: &mut Vec<serde_json::Number>) {
            match value {
                serde_json::Value::Number(n) => out.push(n.clone()),
                serde_json::Value::Array(items) => items.iter().for_each(|v| numbers(v, out)),
                serde_json::Value::Object(map) => map.values().for_each(|v| numbers(v, out)),
                _ => {}
            }
        }
        let numbers_of = |value: Option<&serde_json::Value>| {
            let mut found = Vec::new();
            value.into_iter().for_each(|v| numbers(v, &mut found));
            found
        };
        match self {
            Unstated::BelowZero { .. } => options
                .into_iter()
                .flat_map(|o| o.values())
                .flat_map(|v| numbers_of(Some(v)))
                .any(|n| n.as_i64().is_some_and(|n| n < 0) || n.as_f64().is_some_and(|n| n < 0.0)),
            Unstated::Outside {
                option, min, max, ..
            } => numbers_of(options.and_then(|o| o.get(*option)))
                .iter()
                .any(|n| {
                    let below = n.as_i64().is_some_and(|n| n < *min);
                    let above = n.as_u64().is_some_and(|n| n > *max);
                    let whole = n.as_i64().is_some() || n.as_u64().is_some();
                    below || above || !whole
                }),
            Unstated::OfType { option, .. } => options.is_some_and(|o| o.contains_key(*option)),
        }
    }
}

/// The refusal of a format's options, as data.
#[derive(Clone, Debug)]
pub struct MadeRefusal {
    pub type_name: &'static str,
    pub display: String,
    pub debug: String,
    /// The step before the factory that returned it, by the name the adapter gives the step; none
    /// where the factory did.
    pub step: Option<&'static str>,
}

impl MadeRefusal {
    /// The factory's refusal: `build()` of the format's builder.
    pub fn of<B: Error + 'static>(error: &B) -> MadeRefusal {
        MadeRefusal {
            type_name: type_name::<B>(),
            display: error.to_string(),
            debug: format!("{error:?}"),
            step: None,
        }
    }

    /// The refusal of a step before the factory, as a profile's `build()` that the format's
    /// builder takes, by the step's name.
    pub fn of_step<B: Error + 'static>(step: &'static str, error: &B) -> MadeRefusal {
        MadeRefusal {
            step: Some(step),
            ..MadeRefusal::of(error)
        }
    }
}

/// A variant of an error type of the library, the kind it is given with, and the names it gives:
/// the reasons or constraints, or every one where none are listed.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub kind: Kind,
    pub type_name: &'static str,
    pub variant: &'static str,
    pub names: &'static [&'static str],
    /// Whether the variant stands for its one name, which its `Debug` spells not, as a variant of
    /// the port's own for a constraint in force by a rule: the reader holds the map one to one,
    /// and finds the variant in the source.
    pub stands: bool,
}

/// What the hub's README lists of one format, as the adapter states it; the reader holds it to the
/// README's tables both ways.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// Each option a case of the format may set, with the shape of its value.
    pub options: Vec<(&'static str, Shape)>,
    /// Each reason a read refuses for, and whether a case of it states an index.
    pub reasons: Vec<(&'static str, bool)>,
    /// Each constraint a refusal may name: options, and rules no option sets.
    pub constraints: Vec<&'static str>,
    /// The shape of `accepted` and of `value`.
    pub value: Option<Shape>,
    /// The options that hold a default where a case does not set them.
    pub defaults: Vec<&'static str>,
    /// Whether an accepted case holds `written`, and whether a case may hold a `value`.
    pub writes: bool,
    pub writes_value: bool,
    pub reads_text: bool,
    /// The constraints on the text; the lengths of two units; the lengths that count the value.
    pub text_constraints: Vec<&'static str>,
    pub two_unit_lengths: Vec<&'static str>,
    pub value_lengths: Vec<&'static str>,
    /// Whether its value is its text as given, written by the write of a text alone; and whether
    /// it answers only whether a text is of it.
    pub writes_by_text: bool,
    pub answers_whether: bool,
    /// What the README's tables of names give the format.
    pub writer_reasons: Vec<&'static str>,
    pub writer_options: Vec<&'static str>,
    pub limits: Vec<&'static str>,
    pub digit_bounds: Vec<(&'static str, &'static str)>,
    pub exact_bounds: Vec<&'static str>,
    pub unbroken: Vec<&'static str>,
}

impl Listing {
    pub fn has_option(&self, name: &str) -> bool {
        self.options.iter().any(|(n, _)| *n == name)
    }

    pub fn option_shape(&self, name: &str) -> Option<Shape> {
        self.options
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| *s)
    }

    pub fn reason(&self, name: &str) -> Option<bool> {
        self.reasons
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, i)| *i)
    }

    pub fn has_constraint(&self, name: &str) -> bool {
        self.constraints.contains(&name)
    }
}

/// A case the port answers otherwise, as the hub's `docs/differences.md` allows: the port's
/// answer, as the keys of a case would state it, and the entry that allows it.
#[derive(Clone, Debug)]
pub struct Difference {
    pub id: &'static str,
    /// The port's answer: a JSON object of `refused`, `accepted` or `written`.
    pub gives: &'static str,
    pub why: &'static str,
}

/// What a section of the README the reader does not read by its heading asks of the port.
#[derive(Clone, Debug)]
pub enum Section {
    /// The questions of the run that ask it, by their tally's names, each with its times.
    Asked(&'static [(&'static str, u64)]),
    /// It asks nothing a reader can hold, and why: listed under `NOT HELD`.
    Nothing(&'static str),
}

/// The figures of a run: the cases judged, those each declaration skips, and each question asked,
/// exactly.
#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub run: u64,
    /// What the adapter leaves out, by cause, summed over the formats: the first block a reviewer
    /// reads. `LTR8_WRITE_COUNTS` writes no larger figure here unless `LTR8_COUNTS_MAY_GROW` is
    /// set.
    pub left_out: &'static [(&'static str, u64)],
    pub skipped: &'static [(&'static str, u64)],
    pub asked: &'static [(&'static str, u64)],
}

/// Where the port states its pin: a line `NAME="<40 hex>"` of one of its scripts.
#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub script: &'static str,
    pub name: &'static str,
}

/// A function of the adapter's own that judges more of a case, and the names it asks.
pub type More = fn(&super::suite::Case) -> (Vec<String>, Vec<String>);

/// A hub's own capability, and what in a case marks it.
pub type Own = (&'static str, fn(&super::suite::Case) -> bool);

/// Everything an adapter states.
pub struct Adapter {
    /// The hub's repository, as `ltr8-<library>`.
    pub hub: &'static str,
    /// The directories of the crate's source, from its manifest's, which the surface is read
    /// from.
    pub source: &'static [&'static str],
    /// The crate's name as a path begins with it, as `ltr8_<library>`: every refusal is of a type
    /// of it.
    pub crate_name: &'static str,
    /// The variable that names another checkout of the hub.
    pub variable: &'static str,
    pub pin: Pin,
    pub formats: Vec<Box<dyn super::judge::Asks>>,
    /// Each capability the port lacks, with why; the first a case marks is the one it is skipped
    /// for, in this order.
    pub declared: Vec<(&'static str, &'static str)>,
    pub own: Vec<Own>,
    pub sections: Vec<(&'static str, Section)>,
    pub differences: Vec<Difference>,
    pub counts: Counts,
    /// Each name the listing gives that no table states, by `kind name`, with the heading of the
    /// section whose prose states it.
    pub untabled: Vec<(&'static str, &'static str)>,
    /// Of each format, each name of its listing that no case states, with why.
    pub uncased: Vec<(&'static str, &'static str, &'static str)>,
    /// Each public item of the crate the reader does not ask, with why.
    pub set_aside: Vec<(&'static str, &'static str)>,
    /// Each type of the crate whose `Debug` is written by hand, with why its text holds every
    /// field; the run lists it under `NOT HELD`.
    pub debug_by_hand: Vec<(&'static str, &'static str)>,
    /// Each type of the crate a `macro_rules!` of its own declares, with the macro's name: the
    /// reader finds the derive of `Debug` in the macro's rules and the type in an invocation.
    pub debug_in_macro: Vec<(&'static str, &'static str)>,
    /// The port's own tests that hold what a note of the run leaves, by the note's words.
    pub port_tests: Vec<(&'static str, &'static str)>,
    /// Of each type of the crate a read answers, each of its public functions and constants:
    /// asked, as the value's fields ask it, or unasked, with why. The reader holds the list to the
    /// type's source both ways, and the run lists each unasked under `NOT HELD`.
    pub value_members: Vec<(&'static str, &'static [(&'static str, Member)])>,
}

impl Adapter {
    pub fn format(&self, name: &str) -> Option<&dyn super::judge::Asks> {
        self.formats
            .iter()
            .find(|f| f.name() == name)
            .map(|f| f.as_ref())
    }

    pub fn declares(&self, capability: &str) -> bool {
        self.declared.iter().any(|(n, _)| *n == capability)
    }
}

/// A public function or constant of a type a read answers, as the adapter states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    /// Asked by the adapter's fields of the value, so that each case's value holds its answer.
    Asked,
    /// Not asked, with why.
    Unasked(&'static str),
}

/// The refusal of a function that refuses nothing, which no value is.
#[derive(Debug)]
pub enum Unrefused {}

impl std::fmt::Display for Unrefused {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

impl Error for Unrefused {}

impl PortError for Unrefused {
    fn said(&self) -> Said {
        match *self {}
    }
}

/// The answer of a function that refuses nothing, as a read's: `letters(t).sure()`.
pub trait Sure: Sized {
    fn sure(self) -> Result<Self, Unrefused> {
        Ok(self)
    }
}

impl<T> Sure for T {}

/// A shape that holds any value.
pub fn any_shape(_: &Json) -> bool {
    true
}

/// The shape of an integer.
pub fn integer_shape(value: &Json) -> bool {
    value.is_i64() || value.is_u64()
}

/// The shape of a boolean.
pub fn boolean_shape(value: &Json) -> bool {
    value.is_boolean()
}

/// The shape of a text.
pub fn text_shape(value: &Json) -> bool {
    value.is_string() || value.is_array()
}

/// Calls of the library erased, named for the function they call.
///
/// `asks!(read_str, fields => |f, t| f.read(t))` gives a `ReadEntry` named `read`; the name the
/// reader records is the identifier of the method or function the call makes, and no other. In
/// every kind a call may be `r.m(..)`, `Ty::m(..)` or a bare function `m(..)`. What follows the
/// call, as `.map(str::as_bytes)`, is kept. `answers |f, v| ..` is a write of a call that answers
/// its text, as `Result<String, E>`, which the reader puts into each sink itself.
#[macro_export]
macro_rules! asks {
    (@name $r:ident . $m:ident ( $($a:tt)* ) $($rest:tt)*) => { stringify!($m) };
    (@name $p:ident :: $m:ident ( $($a:tt)* ) $($rest:tt)*) => { stringify!($m) };
    (@name $m:ident ( $($a:tt)* ) $($rest:tt)*) => { stringify!($m) };
    (write |$f:ident, $v:ident, $s:ident| $($call:tt)+) => {
        $crate::reader::adapter::WriteEntry::value($crate::asks!(@name $($call)+), |$f, $v, into| {
            let _ = $f;
            match into {
                $crate::reader::adapter::Target::Text($s) => $($call)+,
                $crate::reader::adapter::Target::Octets($s) => $($call)+,
            }
        })
    };
    (answers |$f:ident, $v:ident| $($call:tt)+) => {
        $crate::reader::adapter::WriteEntry::value($crate::asks!(@name $($call)+), |$f, $v, into| {
            let _ = $f;
            match $($call)+ {
                Ok(text) => {
                    match into {
                        $crate::reader::adapter::Target::Text(s) => s.push_str(&text),
                        $crate::reader::adapter::Target::Octets(s) => {
                            s.extend_from_slice(text.as_bytes())
                        }
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        })
    };
    (parts $parts:expr => |$f:ident, $v:ident, $s:ident| $($call:tt)+) => {
        $crate::reader::adapter::WriteEntry::parts(
            $crate::asks!(@name $($call)+),
            $parts,
            |$f, $v, into| {
                let _ = $f;
                match into {
                    $crate::reader::adapter::Target::Text($s) => $($call)+,
                    $crate::reader::adapter::Target::Octets($s) => $($call)+,
                }
            },
        )
    };
    (text |$f:ident, $v:ident, $s:ident| $($call:tt)+) => {
        $crate::reader::adapter::WriteText::new($crate::asks!(@name $($call)+), |$f, $v, into| {
            let _ = $f;
            match into {
                $crate::reader::adapter::Target::Text($s) => $($call)+,
                $crate::reader::adapter::Target::Octets($s) => $($call)+,
            }
        })
    };
    (check $w:expr, value => |$f:ident, $v:ident| $($call:tt)+) => {
        $w.checked_value($crate::asks!(@name $($call)+), |$f, $v| {
            let _ = $f;
            $($call)+
        })
    };
    (check $w:expr, parts $parts:expr => |$f:ident, $v:ident| $($call:tt)+) => {
        $w.checked_parts($crate::asks!(@name $($call)+), $parts, |$f, $v| {
            let _ = $f;
            $($call)+
        })
    };
    (check $w:expr, text => |$f:ident, $v:ident| $($call:tt)+) => {
        $w.checked($crate::asks!(@name $($call)+), |$f, $v| {
            let _ = $f;
            $($call)+
        })
    };
    (shown => |$v:ident| $($call:tt)+) => {
        $crate::reader::adapter::WriteEntry::shown($crate::asks!(@name $($call)+), |$v| $($call)+)
    };
    ($ctor:ident, $fields:expr => |$f:ident, $t:ident| $($call:tt)+) => {
        $crate::reader::adapter::ReadEntry::$ctor(
            $crate::asks!(@name $($call)+),
            $fields,
            |$f, $t| {
                let _ = $f;
                $($call)+
            },
        )
    };
    ($ctor:ident => |$f:ident, $t:ident| $($call:tt)+) => {
        $crate::reader::adapter::ReadEntry::$ctor($crate::asks!(@name $($call)+), |$f, $t| {
            let _ = $f;
            $($call)+
        })
    };
    ($ctor:ident ($handed:expr) => |$f:ident, $t:ident, $k:ident| $($call:tt)+) => {
        $crate::reader::adapter::ReadEntry::$ctor(
            $crate::asks!(@name $($call)+),
            $handed,
            |$f, $t, $k| {
                let _ = $f;
                $($call)+
            },
        )
    };
}
