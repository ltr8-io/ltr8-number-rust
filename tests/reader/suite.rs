//! A hub opened and held: its pin, its README against the adapter's listing, and every file of its
//! suite to the contract. Every test of a suite opens it here, so that the README's sections are
//! checked inside the entry point that every test uses.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::adapter::{Adapter, Listing, Options};
use super::json::{
    self, CASE_KEYS, Json, REFUSAL_KEYS, Text, code_points_of_octets, file_text, holds_code_points,
    number_fault, octets_of_base16, text_of, texts_faults,
};
use super::readme::{self, Readme};
use super::run::Tally;

pub const LENGTHS: [&str; 3] = ["min_length", "max_length", "length"];
pub const OCTETS: &str = "octets";
pub const LONE_SURROGATES: &str = "lone_surrogates";
pub const WRITE_OPTIONS: &str = "write_options";
pub const WRITE_REASONS: &str = "write_reasons";
pub const COUNT: &str = "count";
/// The capabilities of an answer, which skip no case.
pub const ANSWERS: [&str; 2] = [WRITE_REASONS, COUNT];

/// A case, every key as the contract reads it.
#[derive(Clone, Debug, Default)]
pub struct Case {
    pub id: String,
    pub format: String,
    pub file: String,
    pub options: Option<Options>,
    pub input: Option<Text>,
    pub octets: Option<Vec<u8>>,
    pub value: Option<Json>,
    pub refused: Option<Options>,
    pub accepted: Option<Json>,
    pub written: Option<Text>,
}

impl Case {
    pub fn options_refused(&self) -> bool {
        self.refused
            .as_ref()
            .is_some_and(|r| r.get("options") == Some(&Value::Bool(true)))
    }

    /// The text of the case as a string: its input, or its octets where they are no UTF-8 of one.
    pub fn input_str(&self) -> Option<&str> {
        self.input.as_ref().and_then(|t| t.string.as_deref())
    }

    /// The refusal's string at a key.
    pub fn refused_str(&self, key: &str) -> Option<&str> {
        self.refused.as_ref()?.get(key)?.as_str()
    }

    pub fn refused_u64(&self, key: &str) -> Option<u64> {
        self.refused.as_ref()?.get(key)?.as_u64()
    }

    /// The length the case's text has, in code points: of the input, or of what its octets
    /// decode to.
    pub fn code_points(&self) -> Option<usize> {
        match (&self.input, &self.octets) {
            (Some(text), _) => Some(text.len()),
            (None, Some(octets)) => Some(code_points_of_octets(octets)),
            _ => None,
        }
    }

    pub fn option(&self, name: &str) -> Option<&Json> {
        self.options.as_ref()?.get(name)
    }
}

/// A file of the suite: its well-formed cases, and its faults.
#[derive(Clone, Debug, Default)]
pub struct Family {
    pub name: String,
    pub cases: Vec<Case>,
    pub faults: Vec<String>,
}

/// What the README's tables add to a format of the adapter's listing.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub writer_reasons: BTreeSet<String>,
    pub writer_options: BTreeSet<String>,
    pub limits: BTreeSet<String>,
}

/// A plant: what the reader is made to do wrong, or to be given, so that a test can show the hold
/// that finds it.
#[derive(Default)]
pub struct Plant {
    /// Names of the tally the reader leaves unasked, as an adapter that does not ask them.
    pub drop: BTreeSet<String>,
    /// The reader's own steps it skips.
    pub skip: BTreeSet<&'static str>,
    /// The holds turned off, by their names.
    pub off: BTreeSet<&'static str>,
    /// Another answer in place of an entry point's, by the name the tally gives it.
    #[allow(clippy::type_complexity)]
    pub answer: Option<Box<dyn Fn(&str, &mut super::adapter::Answer)>>,
    /// Another write in place of a write's, by the name the tally gives it.
    #[allow(clippy::type_complexity)]
    pub wrote: Option<Box<dyn Fn(&str, &mut super::adapter::Wrote)>>,
    /// Where a ranged read is planted to read from: the larger text's start, or to its end.
    pub reach: Option<Reach>,
    /// Whether each refusal's message is planted to hold the text it refused.
    pub leak: bool,
    /// Whether each refusal's message is planted to hold the octets it refused, in hexadecimal.
    pub leak_hex: bool,
    /// Whether each refusal's message is planted to hold the first three code points of the text
    /// it refused.
    pub leak_run: bool,
    /// Whether each refusal's message is planted to hold the text's first run of three marks of
    /// punctuation, its name changed where the run holds no `~`: punctuation the grammar reads,
    /// moved, changes the reason, and the words still hold it.
    pub leak_punctuation: bool,
    /// Whether each refusal's message is planted to hold a figure of the text it refused.
    pub words_of_text: bool,
    /// Whether a format is planted unequal to one rebuilt, and to `STANDARD`.
    pub unequal: bool,
    /// Whether a refusal of options is planted of another crate's type.
    pub foreign_options: bool,
    /// Whether the index of a ranged read's refusal is planted counted from the larger text's
    /// start, as a refusal inside another that is not moved by the range's.
    pub index_from_buffer: bool,
    /// Whether a value function is planted handed a copy of the text, where the adapter states
    /// the text given.
    pub handed_copy: bool,
    /// Whether every read by a value function is planted stating nothing of what it hands.
    pub handed_unstated: bool,
    /// A spelling of the text a refusal's message is planted to hold.
    pub leak_spelt: Option<fn(&[u8]) -> String>,
    /// Every set of options stated unstated, below zero, as an adapter may state them falsely.
    pub unstated: bool,
    /// The adapter's files read as this text, in place of `tests/hub`.
    pub adapter_text: Option<&'static str>,
}

/// A ranged read planted to read past its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    FromStart,
    ToEnd,
    /// The read of a range of octets, within the reader's own surroundings, checks that the
    /// octets before its range are UTF-8, or those after it, and reads the whole buffer where
    /// they are not.
    CheckedBefore,
    CheckedAfter,
}

impl Plant {
    pub fn on(&self, hold: &str) -> bool {
        !self.off.contains(hold)
    }

    /// Whether nothing is planted and every hold is on.
    pub fn is_default(&self) -> bool {
        let Plant {
            drop,
            skip,
            off,
            answer,
            wrote,
            reach,
            leak,
            leak_hex,
            leak_run,
            leak_punctuation,
            words_of_text,
            unequal,
            foreign_options,
            index_from_buffer,
            handed_copy,
            handed_unstated,
            leak_spelt,
            unstated,
            adapter_text,
        } = self;
        drop.is_empty()
            && skip.is_empty()
            && off.is_empty()
            && answer.is_none()
            && wrote.is_none()
            && reach.is_none()
            && leak_spelt.is_none()
            && adapter_text.is_none()
            && ![
                *unstated,
                *leak,
                *leak_hex,
                *leak_run,
                *leak_punctuation,
                *words_of_text,
                *unequal,
                *foreign_options,
                *index_from_buffer,
                *handed_copy,
                *handed_unstated,
            ]
            .contains(&true)
    }
}

/// The surroundings of a range: before and after, of a text and of octets.
#[derive(Clone, Debug)]
pub struct Around {
    pub before: String,
    pub after: String,
    pub before_octets: Vec<u8>,
    pub after_octets: Vec<u8>,
}

/// A hub, read and held.
pub struct Hub<'a> {
    pub adapter: &'a Adapter,
    pub root: PathBuf,
    /// The commit the checkout is at.
    pub commit: Option<String>,
    pub readme: Option<Readme>,
    pub facts: BTreeMap<String, Facts>,
    pub families: Vec<Family>,
    pub faults: Vec<String>,
    pub plant: Plant,
    pub tally: RefCell<Tally>,
    /// The holds the reader consulted, by their names, since this was last cleared.
    pub consulted: RefCell<BTreeSet<&'static str>>,
    pub around: Around,
    /// The cases refused for a bound of a text's exact value, by format, options and text.
    pub partners: BTreeMap<(String, String, String), Vec<String>>,
    /// Whether a case is judged as if the adapter declared nothing, to hold a declaration.
    pub strict: std::cell::Cell<bool>,
}

impl Hub<'_> {
    /// Whether a capability the port declares it lacks relaxes what is held of a case: where it
    /// is declared, and the case is not judged strictly.
    pub fn relaxes(&self, capability: &str) -> bool {
        self.adapter.declares(capability) && !self.strict.get()
    }

    pub fn cases(&self) -> impl Iterator<Item = &Case> {
        self.families.iter().flat_map(|f| f.cases.iter())
    }

    pub fn listing(&self, format: &str) -> Option<&Listing> {
        self.adapter.format(format).map(|f| f.listing())
    }

    pub fn facts(&self, format: &str) -> Facts {
        self.facts.get(format).cloned().unwrap_or_default()
    }

    /// Whether no file of the suite has a fault, so that what only every case could clear is held.
    pub fn whole(&self) -> bool {
        !self.families.iter().any(|f| !f.faults.is_empty())
    }

    /// Whether a hold is on, which the hub records as consulted.
    pub fn on(&self, hold: &'static str) -> bool {
        self.consulted.borrow_mut().insert(hold);
        self.plant.on(hold)
    }
}

/// Where the hub is read: the checkout the adapter's variable names, or the fetch's.
pub fn hub_root(adapter: &Adapter) -> PathBuf {
    hub_root_of(adapter, std::env::var_os(adapter.variable))
}

/// Where the hub is read, by the value of the adapter's variable.
pub fn hub_root_of(adapter: &Adapter, variable: Option<std::ffi::OsString>) -> PathBuf {
    match variable {
        Some(other) if !other.is_empty() => PathBuf::from(other),
        _ => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".references/hubs")
            .join(adapter.hub),
    }
}

/// The pin the port's script states: its line `NAME="<40 hex>"`, which is the one pin.
pub fn pin_of(adapter: &Adapter) -> Result<String, String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(adapter.pin.script);
    let text = fs::read_to_string(&script)
        .map_err(|e| format!("the pin's script {} is not read: {e}", adapter.pin.script))?;
    pin_in(&text, adapter.pin.script, adapter.pin.name)
}

/// The pin a script's text states, by the name of its line.
pub fn pin_in(text: &str, script: &str, name: &str) -> Result<String, String> {
    let head = format!("{name}=\"");
    let pins: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix(head.as_str())?.strip_suffix('"'))
        .collect();
    match pins.as_slice() {
        [pin] if pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Ok(pin.to_ascii_lowercase())
        }
        _ => Err(format!(
            "{script} states {} lines {head}<40 hex>\", and the pin is one",
            pins.len(),
        )),
    }
}

/// The commit a checkout is at, by its git `HEAD`.
pub fn commit_of(root: &Path) -> Result<String, String> {
    let done = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .output()
        .map_err(|e| format!("git did not run: {e}"))?;
    let head = String::from_utf8_lossy(&done.stdout).trim().to_string();
    if !done.status.success() || head.len() != 40 {
        return Err(format!(
            "the checkout at {} is at no commit of git: run scripts/fetch-references.sh",
            root.display()
        ));
    }
    Ok(head)
}

/// Whether the checkout's suite is its commit's: each file of `conformance/` on the disk hashed
/// as git hashes it and held to its commit's tree, so that a file git is told to take as unchanged
/// is held too; none changed, added or removed.
pub fn clean(root: &Path) -> Result<bool, String> {
    let git = |args: &[&str], input: Option<&str>| -> Result<String, String> {
        let mut command = Command::new("git");
        command.arg("-C").arg(root).args(args);
        command.stdin(std::process::Stdio::piped());
        command.stdout(std::process::Stdio::piped());
        command.stderr(std::process::Stdio::null());
        let mut child = command
            .spawn()
            .map_err(|e| format!("git did not run: {e}"))?;
        if let Some(input) = input {
            use std::io::Write as _;
            let mut stdin = child.stdin.take().ok_or("git took no input")?;
            stdin
                .write_all(input.as_bytes())
                .map_err(|e| format!("git took no input: {e}"))?;
        }
        drop(child.stdin.take());
        let done = child
            .wait_with_output()
            .map_err(|e| format!("git did not run: {e}"))?;
        if !done.status.success() {
            return Err(format!("git {} failed", args.join(" ")));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    };
    let tree: BTreeMap<String, String> =
        git(&["ls-tree", "-r", "HEAD", "--", "conformance"], None)?
            .lines()
            .filter_map(|l| {
                let (meta, path) = l.split_once('\t')?;
                Some((path.to_string(), meta.split(' ').nth(2)?.to_string()))
            })
            .collect();
    let added = git(
        &[
            "ls-files",
            "--others",
            "--exclude-standard",
            "--",
            "conformance",
        ],
        None,
    )?;
    if !added.trim().is_empty() {
        return Ok(false);
    }
    let files: Vec<&String> = tree.keys().collect();
    if files.iter().any(|f| !root.join(f).is_file()) {
        return Ok(false);
    }
    let paths: String = files.iter().flat_map(|f| [f.as_str(), "\n"]).collect();
    let hashed = git(&["hash-object", "--stdin-paths"], Some(&paths))?;
    let disk: BTreeMap<String, String> = files
        .into_iter()
        .cloned()
        .zip(hashed.lines().map(str::to_string))
        .collect();
    Ok(disk == tree)
}

/// The hub where `hub_root` finds it, read and held to the adapter's pin.
pub fn open_hub(adapter: &Adapter) -> Hub<'_> {
    open_hub_at(adapter, &hub_root(adapter), Plant::default(), None)
}

/// The hub at `root`, read and held: the commit its checkout is at to the pin, the README and its
/// sections against the adapter's listing, and every file of the suite. A planted copy is read
/// with the commit of the checkout it was copied from, `copied`, whose suite it changes.
pub fn open_hub_at<'a>(
    adapter: &'a Adapter,
    root: &Path,
    plant: Plant,
    copied: Option<&Path>,
) -> Hub<'a> {
    let mut faults = Vec::new();
    let planted = copied.is_some();
    let commit = match commit_of(copied.unwrap_or(root)) {
        Ok(commit) => Some(commit),
        Err(fault) => {
            faults.push(fault);
            None
        }
    };
    match (pin_of(adapter), &commit) {
        (Err(fault), _) => faults.push(fault),
        (Ok(pin), Some(commit)) if *commit != pin => {
            faults.push(format!("the checkout is at {commit}, and the pin is {pin}"))
        }
        (Ok(_), Some(_)) if !planted => match clean(root) {
            Ok(true) => {}
            Ok(false) => faults.push(
                "the checkout's conformance/ differs from its commit: fetch the suite again"
                    .to_string(),
            ),
            Err(fault) => faults.push(fault),
        },
        _ => {}
    }
    let mut hub = Hub {
        adapter,
        root: root.to_path_buf(),
        commit,
        readme: None,
        facts: BTreeMap::new(),
        families: Vec::new(),
        faults,
        plant,
        tally: RefCell::new(Tally::default()),
        consulted: RefCell::new(BTreeSet::new()),
        around: Around {
            before: String::new(),
            after: String::new(),
            before_octets: Vec::new(),
            after_octets: Vec::new(),
        },
        partners: BTreeMap::new(),
        strict: std::cell::Cell::new(false),
    };
    let cases_dir = root.join("conformance").join("cases");
    let path = cases_dir.join("README.md");
    let text = match fs::read(&path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Some(text),
            Err(error) => {
                hub.faults.push(format!(
                    "README.md: it is no UTF-8, at the octet {}",
                    error.utf8_error().valid_up_to()
                ));
                return hub;
            }
        },
        Err(_) => None,
    };
    let read = match readme::read_readme(text.as_deref()) {
        Ok(read) => read,
        Err(faults) => {
            hub.faults
                .extend(faults.into_iter().map(|f| format!("README.md: {f}")));
            return hub;
        }
    };
    for f in &adapter.formats {
        let name = f.name();
        let of = |rows: &[readme::OfRow]| -> BTreeSet<String> {
            rows.iter()
                .filter(|r| r.formats.iter().any(|x| x == name))
                .map(|r| r.name.clone())
                .collect()
        };
        hub.facts.insert(
            name.to_string(),
            Facts {
                writer_reasons: of(&read.writer_reasons),
                writer_options: of(&read.writer_options),
                limits: read
                    .limits
                    .iter()
                    .filter(|r| r.reads.iter().any(|x| x == name))
                    .map(|r| r.refusal.clone())
                    .collect(),
            },
        );
    }
    hub.readme = Some(read);
    let readme_faults = super::listing::readme_faults(&hub);
    hub.faults
        .extend(readme_faults.into_iter().map(|f| format!("README.md: {f}")));
    hub.families = read_suite(&mut hub, &cases_dir);
    hub.partners = partners_of(&hub);
    hub.around = super::forms::around_of(&hub);
    let faults = suite_faults(&hub);
    hub.faults.extend(faults);
    let faults = super::listing::writer_syntax_faults(&hub);
    hub.faults.extend(faults);
    hub
}

/// Each file of the suite, read and held to the contract; a fault of no one file is the hub's.
pub fn read_suite(hub: &mut Hub, directory: &Path) -> Vec<Family> {
    let mut families = Vec::new();
    let mut entries: Vec<(String, PathBuf)> = match fs::read_dir(directory) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect(),
        Err(_) => {
            hub.faults
                .push(format!("there is no suite at {}", directory.display()));
            return families;
        }
    };
    entries.sort();
    for (name, path) in entries {
        if !name.ends_with(".json") {
            continue;
        }
        let regular = fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file());
        if !regular {
            hub.faults.push(format!("{name} is no regular file"));
            continue;
        }
        families.push(read_family(hub, &name, &path));
    }
    if families.is_empty() {
        hub.faults.push("the suite has no file".to_string());
    } else if families
        .iter()
        .all(|f| f.cases.is_empty() && f.faults.is_empty())
    {
        hub.faults
            .push("the suite's files hold no case".to_string());
    }
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    for case in families.iter().flat_map(|f| f.cases.iter()) {
        *ids.entry(case.id.as_str()).or_default() += 1;
    }
    for (id, n) in ids {
        if n > 1 {
            hub.faults.push(format!("the id {id} appears {n} times"));
        }
    }
    families
}

fn read_family(hub: &Hub, name: &str, path: &Path) -> Family {
    let mut family = Family {
        name: name.to_string(),
        ..Family::default()
    };
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) => {
            family.faults.push(format!("it is not read: {error}"));
            return family;
        }
    };
    if data
        .iter()
        .any(|b| *b != b'\n' && !(0x20..=0x7E).contains(b))
    {
        family
            .faults
            .push("a byte is neither printable ASCII nor a line feed".to_string());
        return family;
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    let document: Json = match serde_json::from_str(&text) {
        Ok(document) => document,
        Err(error) => {
            family
                .faults
                .push(format!("it is no JSON this reader reads: {error}"));
            return family;
        }
    };
    let stem = name.strip_suffix(".json").unwrap_or(name);
    let check = || -> Result<(String, String, Vec<Json>), String> {
        if let Some(fault) = number_fault(&document) {
            return Err(format!("{fault}, in the file"));
        }
        let map = document.as_object().ok_or("the file is no object")?;
        let keys: BTreeSet<&str> = map.keys().map(String::as_str).collect();
        if keys != BTreeSet::from(["family", "about", "cases"]) {
            return Err("the keys of the file".to_string());
        }
        let family = map["family"].as_str().ok_or("the family is no string")?;
        if family != stem {
            return Err(format!("the family is {family}, not {stem}"));
        }
        let about = map["about"].as_str().ok_or("about is no string")?;
        if !about.ends_with('.') {
            return Err("about is no sentence".to_string());
        }
        let cases = map["cases"].as_array().ok_or("cases is no array")?;
        Ok((family.to_string(), about.to_string(), cases.clone()))
    };
    let (name_of, about, cases) = match check() {
        Ok(read) => read,
        Err(fault) => {
            family.faults.push(fault);
            return family;
        }
    };
    let laid_out = file_text(&name_of, &about, &cases);
    if laid_out != text {
        let at = laid_out
            .bytes()
            .zip(text.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(laid_out.len().min(text.len()));
        let line = text[..at.min(text.len())].matches('\n').count() + 1;
        family.faults.push(format!(
            "its layout departs from the contract's at line {line}"
        ));
    }
    for (position, raw) in cases.iter().enumerate() {
        match case_of(hub, raw, &name_of, name) {
            Ok(case) => family.cases.push(case),
            Err(fault) => {
                let named = raw
                    .get("id")
                    .and_then(Json::as_str)
                    .map_or(position.to_string(), str::to_string);
                family.faults.push(format!("case {named}: {fault}"));
            }
        }
    }
    family
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

fn case_of(hub: &Hub, raw: &Json, family: &str, file: &str) -> Result<Case, String> {
    let map = raw.as_object().ok_or("it is no object")?;
    let unknown: Vec<&String> = map
        .keys()
        .filter(|k| !CASE_KEYS.contains(&k.as_str()))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "it holds keys the contract does not name, {unknown:?}"
        ));
    }
    let id = map.get("id").and_then(Json::as_str).unwrap_or_default();
    let own = id
        .strip_prefix(family)
        .and_then(|r| r.strip_prefix('.'))
        .is_some_and(is_name);
    if !own {
        return Err(format!("the id {id:?} is not of its family"));
    }
    let format = map
        .get("format")
        .and_then(Json::as_str)
        .ok_or("it has no format")?;
    let listing = hub.listing(format).ok_or_else(|| {
        let listed = hub
            .readme
            .as_ref()
            .and_then(|r| r.tabled.get("Format"))
            .is_some_and(|names| names.contains(format));
        if listed {
            format!("the format {format:?} is none the adapter states, and the README lists it")
        } else {
            format!("the format {format:?} is none the adapter states, nor the README lists")
        }
    })?;
    let facts = hub.facts(format);
    let options = match map.get("options") {
        None => None,
        Some(Value::Object(options)) => {
            for (option, setting) in options {
                let shape = listing
                    .option_shape(option)
                    .ok_or_else(|| format!("the format takes no option {option:?}"))?;
                if let Some(fault) = texts_faults(setting) {
                    return Err(format!("{fault}, in options"));
                }
                if !shape(setting) {
                    return Err(format!("the option {option} is {setting}"));
                }
            }
            Some(options.clone())
        }
        Some(_) => return Err("options is no object".to_string()),
    };
    let subjects: Vec<&str> = ["input", "octets", "value"]
        .into_iter()
        .filter(|k| map.contains_key(*k))
        .collect();
    let answers: Vec<&str> = ["refused", "accepted", "written"]
        .into_iter()
        .filter(|k| map.contains_key(*k))
        .collect();
    if subjects.len() > 1 {
        return Err(format!("it holds {subjects:?}"));
    }
    let subject = subjects.first().copied();
    match subject {
        None => {
            if answers != ["refused"] {
                return Err("it asks nothing, and does not refuse its options".to_string());
            }
        }
        Some("value") => {
            if !listing.writes_value {
                return Err("its format writes no value".to_string());
            }
            if answers != ["refused"] && answers != ["written"] {
                return Err(format!("a value holds {answers:?}"));
            }
            if let Some(fault) = texts_faults(&map["value"]) {
                return Err(format!("{fault}, in value"));
            }
            if !listing.value.is_some_and(|shape| shape(&map["value"])) {
                return Err(format!("the value is {}", json::shown(&map["value"])));
            }
        }
        Some(_) => {
            if subject == Some("octets") && !listing.reads_text {
                return Err("its format reads no text".to_string());
            }
            let holds = listing.writes && !listing.writes_by_text && !listing.answers_whether;
            let accepted: &[&str] = if holds {
                &["accepted", "written"]
            } else {
                &["accepted"]
            };
            if answers != ["refused"] && answers != accepted {
                return Err(format!("a text holds {answers:?}"));
            }
        }
    }
    let input = match subject {
        Some("input") => Some(text_of(&map["input"]).map_err(|f| format!("{f}, in input"))?),
        _ => None,
    };
    if let Some(text) = &input {
        if !listing.reads_text && text.len() != 0 {
            return Err("a format that reads no text holds a text that is not empty".to_string());
        }
    }
    let octets = match subject {
        Some("octets") => {
            let base16 = map["octets"].as_str().unwrap_or("\u{0}");
            let octets = octets_of_base16(base16).ok_or("octets is no lower-case base16")?;
            if std::str::from_utf8(&octets).is_ok() {
                return Err("its octets are UTF-8, which a case states as its input".to_string());
            }
            Some(octets)
        }
        _ => None,
    };
    let mut case = Case {
        id: id.to_string(),
        format: format.to_string(),
        file: file.to_string(),
        options,
        input,
        octets,
        value: map.get("value").cloned(),
        ..Case::default()
    };
    if let Some(refused) = map.get("refused") {
        case.refused = Some(refusal_of(hub, listing, &facts, &case, subject, refused)?);
    }
    if let Some(accepted) = map.get("accepted") {
        if let Some(fault) = texts_faults(accepted) {
            return Err(format!("{fault}, in accepted"));
        }
        if listing.answers_whether {
            if !accepted.is_boolean() {
                return Err("accepted is no boolean of a format that answers whether".into());
            }
        } else if !listing.value.is_some_and(|shape| shape(accepted)) {
            return Err(format!("accepted is {}", json::shown(accepted)));
        }
        case.accepted = Some(accepted.clone());
    }
    if listing.answers_whether && case.refused.is_some() && !case.options_refused() {
        return Err("a format that answers whether refuses only options".to_string());
    }
    if let Some(written) = map.get("written") {
        case.written = Some(text_of(written).map_err(|f| format!("{f}, in written"))?);
    }
    if let Some(readme) = &hub.readme {
        let ceiling = readme.length_ceiling(format, case.options.as_ref());
        let set = case.option("max_length").and_then(Json::as_u64);
        if let (Some(ceiling), Some(set), Some(_)) = (ceiling, set, subject) {
            if set > ceiling {
                return Err(format!(
                    "a max_length of {set}, past its ceiling of {ceiling}, beside a subject"
                ));
            }
        }
    }
    Ok(case)
}

/// Whether a length breaks its bound at a count.
pub fn breaks(length: &str, bound: u64, count: u64) -> bool {
    match length {
        "min_length" => count < bound,
        "max_length" => count > bound,
        _ => count != bound,
    }
}

fn refusal_of(
    hub: &Hub,
    listing: &Listing,
    facts: &Facts,
    case: &Case,
    subject: Option<&str>,
    refused: &Json,
) -> Result<Options, String> {
    let value = refused.as_object().ok_or("refused is no object")?;
    let keys: Vec<&str> = REFUSAL_KEYS
        .into_iter()
        .filter(|k| value.contains_key(*k))
        .collect();
    if keys.len() != value.len() {
        let all: Vec<&String> = value.keys().collect();
        return Err(format!(
            "refused holds keys the contract does not name, {all:?}"
        ));
    }
    if value.contains_key("options") {
        if keys != ["options"] {
            return Err(format!("a refusal of options holds {keys:?}"));
        }
        if value["options"] != Value::Bool(true) {
            return Err("options is not true".to_string());
        }
        if subject.is_some() {
            return Err("it refuses its options, and asks something".to_string());
        }
        return Ok(value.clone());
    }
    if subject.is_none() {
        return Err("it asks nothing, and does not refuse its options".to_string());
    }
    if let Some(constraint) = value.get("constraint") {
        let constraint = constraint.as_str().ok_or("the constraint is no string")?;
        if !listing.has_constraint(constraint) && !facts.limits.contains(constraint) {
            return Err(format!("the format has no constraint {constraint:?}"));
        }
        let by_default = constraint == "max_length"
            && hub
                .readme
                .as_ref()
                .and_then(|r| r.length_bound(&case.format, case.options.as_ref(), constraint))
                .is_some();
        let in_force = case.option(constraint).is_some()
            || listing.defaults.contains(&constraint)
            || !listing.has_option(constraint)
            || by_default;
        if !in_force {
            return Err(format!(
                "{constraint} is not in force: the case sets it not, and it has no default"
            ));
        }
        if !LENGTHS.contains(&constraint) {
            if keys != ["constraint"] {
                return Err(format!("a refusal for {constraint} holds {keys:?}"));
            }
            return Ok(value.clone());
        }
        let mut uncounted = false;
        if listing.two_unit_lengths.contains(&constraint) && subject != Some("value") {
            let bound = hub
                .readme
                .as_ref()
                .and_then(|r| r.length_bound(&case.format, case.options.as_ref(), constraint));
            let n = case.code_points().unwrap_or(0) as u64;
            uncounted = bound.is_some_and(|b| !breaks(constraint, b, n));
        }
        if uncounted {
            if keys != ["constraint"] {
                return Err(
                    "a read's refusal of a length of two units the text is within holds a count"
                        .to_string(),
                );
            }
            return Ok(value.clone());
        }
        if keys != ["constraint", "count"] {
            return Err(format!("a refusal for {constraint} holds {keys:?}"));
        }
        if value["count"].as_u64().is_none() {
            return Err(format!("the count is {}", value["count"]));
        }
        return Ok(value.clone());
    }
    if keys != ["reason"] && keys != ["reason", "index"] {
        return Err(format!("refused holds {keys:?}"));
    }
    let reason = value["reason"].as_str().ok_or("the reason is no string")?;
    if subject == Some("value") {
        if listing.reason(reason).is_none() && !facts.writer_reasons.contains(reason) {
            return Err(format!("the format has no reason {reason:?}"));
        }
        if value.contains_key("index") {
            return Err("a value's refusal holds an index".to_string());
        }
        return Ok(value.clone());
    }
    let subject = subject.unwrap_or_default();
    if listing.reason(reason).is_none() && facts.writer_reasons.contains(reason) {
        return Err(format!(
            "the writer's reason {reason} is no reason of a read, beside {subject}"
        ));
    }
    let indexed = listing
        .reason(reason)
        .ok_or_else(|| format!("the format has no reason {reason:?}"))?;
    let index = match value.get("index") {
        None => None,
        Some(index) => Some(
            index
                .as_u64()
                .ok_or_else(|| format!("the index is {index}"))?,
        ),
    };
    if index.is_some() != indexed {
        return Err("its index is missing, or its reason names no position".to_string());
    }
    let size = match (&case.input, &case.octets) {
        (Some(text), _) => text.len(),
        (None, Some(octets)) => octets.len(),
        _ => 0,
    } as u64;
    if index.is_some_and(|i| i > size) {
        return Err("its index is past the end of its text".to_string());
    }
    Ok(value.clone())
}

/// The capabilities a case marks: by its content, as the contract says, and by the adapter's
/// statement of each of the hub's own.
pub fn marks(hub: &Hub, case: &Case) -> BTreeSet<String> {
    let facts = hub.facts(&case.format);
    let mut out = BTreeSet::new();
    if case.octets.is_some() {
        out.insert(OCTETS.to_string());
    }
    let lone = case.input.as_ref().is_some_and(Text::lone)
        || case.written.as_ref().is_some_and(Text::lone)
        || case.value.as_ref().is_some_and(holds_code_points)
        || case.accepted.as_ref().is_some_and(holds_code_points)
        || case
            .options
            .as_ref()
            .is_some_and(|o| o.values().any(holds_code_points));
    if lone {
        out.insert(LONE_SURROGATES.to_string());
    }
    if case.value.is_some() {
        if let Some(reason) = case.refused_str("reason") {
            if facts.writer_reasons.contains(reason) {
                out.insert(reason.to_string());
            }
        }
        let options = case.options.as_ref();
        if options.is_some_and(|o| o.keys().any(|k| !facts.writer_options.contains(k))) {
            out.insert(WRITE_OPTIONS.to_string());
        }
        if case.refused.is_some() {
            out.insert(WRITE_REASONS.to_string());
        }
    }
    if case.refused.as_ref().is_some_and(|r| r.contains_key(COUNT)) {
        out.insert(COUNT.to_string());
    }
    for (name, marked) in &hub.adapter.own {
        if marked(case) {
            out.insert(name.to_string());
        }
    }
    out
}

/// The declaration a case is skipped for: the first in the adapter's order that the case marks,
/// but those of an answer, which skip no case.
pub fn skipped_by(hub: &Hub, case: &Case) -> Option<&'static str> {
    let marked = marks(hub, case);
    hub.adapter
        .declared
        .iter()
        .map(|(name, _)| *name)
        .find(|name| !ANSWERS.contains(name) && marked.contains(*name))
}

fn suite_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    for family in &hub.families {
        let name = family.name.strip_suffix(".json").unwrap_or(&family.name);
        match readme.families.get(name) {
            None => faults.push(format!(
                "the file {} is no family of the README's table",
                family.name
            )),
            Some(n) if family.faults.is_empty() && *n != family.cases.len() as u64 => {
                faults.push(format!(
                    "the family {name} holds {} cases, and the README {n}",
                    family.cases.len()
                ))
            }
            Some(_) => {}
        }
    }
    let files: BTreeSet<&str> = hub
        .families
        .iter()
        .map(|f| f.name.strip_suffix(".json").unwrap_or(&f.name))
        .collect();
    for name in readme.families.keys() {
        if !files.contains(name.as_str()) {
            faults.push(format!("the README's family {name} has no file"));
        }
    }
    let mut marked: BTreeMap<String, u64> = BTreeMap::new();
    for case in hub.cases() {
        for name in marks(hub, case) {
            *marked.entry(name).or_default() += 1;
        }
    }
    if hub.whole() {
        let names: BTreeSet<&String> = marked.keys().chain(readme.capabilities.keys()).collect();
        for name in names {
            let found = marked.get(name).copied().unwrap_or(0);
            let stated = readme.capabilities.get(name);
            if stated == Some(&0) && !ANSWERS.contains(&name.as_str()) {
                faults.push(format!(
                    "the README's table lists the capability {name} at 0 cases: only a \
                     capability of an answer has a row of 0"
                ));
            }
            if stated != Some(&found) && (stated.is_some() || found > 0) {
                let said = stated.map_or("no row".to_string(), |n| n.to_string());
                faults.push(format!(
                    "the capability {name} marks {found} cases, and the README's table {said}"
                ));
            }
        }
    }
    for (name, _) in &hub.adapter.declared {
        if !ANSWERS.contains(name) && marked.get(*name).copied().unwrap_or(0) == 0 {
            faults.push(format!(
                "the port declares {name}, which marks no case of the suite"
            ));
        }
    }
    let mut stated: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for case in hub.cases() {
        // A read's refusal states an index where the listing says its reason names one.
        let names = hub
            .listing(&case.format)
            .zip(case.refused_str("reason"))
            .and_then(|(l, r)| l.reasons.iter().find(|(n, _)| *n == r).copied());
        if let (Some((reason, states)), Some(refused)) = (names, &case.refused) {
            let read = case.value.is_none();
            if read && refused.contains_key("index") != states && hub.on("the index column") {
                let said = if states {
                    "names an index"
                } else {
                    "names none"
                };
                faults.push(format!(
                    "{} is refused for {reason}, which the listing says {said}, and it states \
                     {}",
                    case.id,
                    if states { "none" } else { "one" }
                ));
            }
        }
        for key in ["reason", "constraint"] {
            if let Some(name) = case.refused_str(key) {
                stated.entry(&case.format).or_default().insert(name);
            }
        }
    }
    for f in &hub.adapter.formats {
        let name = f.name();
        let listing = f.listing();
        let facts = hub.facts(name);
        let mut names: BTreeSet<&str> = listing.reasons.iter().map(|(n, _)| *n).collect();
        names.extend(listing.constraints.iter().copied());
        names.extend(facts.limits.iter().map(String::as_str));
        names.extend(
            facts
                .writer_reasons
                .iter()
                .filter(|r| !readme.no_case.contains_key(*r))
                .map(String::as_str),
        );
        let uncased: BTreeSet<&str> = hub
            .adapter
            .uncased
            .iter()
            .filter(|(of, _, _)| *of == name)
            .map(|(_, n, _)| *n)
            .collect();
        let of = stated.get(name).cloned().unwrap_or_default();
        for each in names.difference(&of) {
            if !uncased.contains(each) && hub.whole() {
                faults.push(format!(
                    "the listing gives {name} {each}, which no case of it states"
                ));
            }
        }
        for each in &uncased {
            if of.contains(each) {
                faults.push(format!(
                    "the adapter says no case of {name} states {each}, and one does"
                ));
            } else if !names.contains(each) {
                faults.push(format!(
                    "the adapter says why no case of {name} states {each}, no name of it"
                ));
            }
        }
    }
    faults.extend(super::forms::around_faults(hub));
    faults
}

fn partners_of(hub: &Hub) -> BTreeMap<(String, String, String), Vec<String>> {
    let exact: BTreeSet<&str> = hub
        .readme
        .as_ref()
        .map(|r| r.exact_bounds.iter().map(|row| row.name.as_str()).collect())
        .unwrap_or_default();
    let mut out: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    for case in hub.cases() {
        let Some(constraint) = case.refused_str("constraint") else {
            continue;
        };
        if let (true, Some(text)) = (exact.contains(constraint), case.input_str()) {
            let options = options_key(case.options.as_ref());
            out.entry((case.format.clone(), options, text.to_string()))
                .or_default()
                .push(case.id.clone());
        }
    }
    out
}

/// A case's options as one text, to look a partner up by.
pub fn options_key(options: Option<&Options>) -> String {
    json::json_text(
        &Value::Object(options.cloned().unwrap_or_default()),
        json::Order::Sorted,
    )
}

/// The case of `case`'s format and options whose input is its `written`, refused for `bound`
/// alone: never the case itself.
pub fn partner_of<'h>(hub: &'h Hub, case: &Case, bound: &str) -> Option<&'h Case> {
    let written = case.written.as_ref()?.string.clone()?;
    let key = (
        case.format.clone(),
        options_key(case.options.as_ref()),
        written,
    );
    let ids = hub.partners.get(&key)?;
    hub.cases().find(|c| {
        ids.contains(&c.id)
            && c.id != case.id
            && (!hub.on("partner is refused for the bound")
                || c.refused_str("constraint") == Some(bound))
    })
}
