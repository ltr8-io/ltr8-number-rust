//! Reads a hub's suite to the contract in its `README.md`, which every ltr8 hub shares. Nothing
//! here knows what a case asks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::{Map, Value};

const VERSION: &str = "The cases are written to version 2 of the case format.";

pub struct Case {
    pub id: String,
    pub format: String,
    pub options: Map<String, Value>,
    pub asked: Asked,
    pub answer: Answer,
}

pub enum Asked {
    /// A text, whose UTF-8 is read.
    Text(String),
    /// A text given as its octets, which are no UTF-8.
    Octets(Vec<u8>),
    /// A text that holds a lone surrogate, which no text of Rust's does.
    LoneSurrogates,
    /// A value to write.
    Value(Value),
    /// Nothing but to make the parser.
    Options,
}

#[derive(Debug)]
pub enum Answer {
    Accepted(Value),
    Written(String),
    Reason(String, usize),
    Constraint(String),
    Options,
}

pub struct Suite {
    pub files: usize,
    pub cases: Vec<Case>,
    /// What breaks the contract, each with its file.
    pub faults: Vec<String>,
}

/// The cases of the hub that the variable names a checkout of, or of the one that
/// `scripts/fetch-references.sh` fetched. One that is not there is a failure and not a skip.
pub fn directory(hub: &str, variable: &str) -> PathBuf {
    let root = env::var_os(variable).map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".references/hubs")
                .join(hub)
        },
        PathBuf::from,
    );
    let cases = root.join("conformance/cases");
    assert!(
        cases.is_dir(),
        "{} is not there: run scripts/fetch-references.sh",
        cases.display()
    );
    cases
}

pub fn read(directory: &Path) -> Suite {
    let contract = fs::read_to_string(directory.join("README.md")).expect("the suite's README");
    assert!(
        contract.lines().any(|line| line == VERSION),
        "the suite is of a version this reader does not read: it reads 2"
    );
    let mut suite = Suite {
        files: 0,
        cases: Vec::new(),
        faults: Vec::new(),
    };
    let mut ids = BTreeSet::new();
    let entries = fs::read_dir(directory).expect("the suite's directory");
    let names: BTreeMap<String, PathBuf> = entries
        .map(|entry| entry.expect("an entry of the suite"))
        .map(|entry| {
            (
                entry.file_name().into_string().expect("a name"),
                entry.path(),
            )
        })
        .filter(|(name, _)| name.ends_with(".json"))
        .collect();
    for (name, path) in names {
        suite.files += 1;
        if let Err(fault) = read_file(&name, &path, &mut ids, &mut suite.cases) {
            suite.faults.push(format!("{name}: {fault}"));
        }
    }
    if suite.cases.is_empty() {
        suite.faults.push("the suite holds no case".into());
    }
    suite
}

fn read_file(
    name: &str,
    path: &Path,
    ids: &mut BTreeSet<String>,
    cases: &mut Vec<Case>,
) -> Result<(), String> {
    if !fs::symlink_metadata(path).is_ok_and(|found| found.is_file()) {
        return Err("is no regular file".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if !bytes
        .iter()
        .all(|&byte| byte == b'\n' || (b' '..=b'~').contains(&byte))
    {
        return Err("holds a byte that is neither printable ASCII nor a line feed".into());
    }
    let mut file = object(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)?;
    let family = string(take(&mut file, "family")?)?;
    if name.strip_suffix(".json") != Some(&family) {
        return Err(format!("is of the family {family}"));
    }
    string(take(&mut file, "about")?)?;
    let Value::Array(stated) = take(&mut file, "cases")? else {
        return Err("`cases` is no array".into());
    };
    nothing_left(&file)?;
    for (at, case) in stated.into_iter().enumerate() {
        let case = read_case(&family, case).map_err(|fault| format!("case {at}: {fault}"))?;
        if !ids.insert(case.id.clone()) {
            return Err(format!("{} appears twice", case.id));
        }
        cases.push(case);
    }
    Ok(())
}

fn read_case(family: &str, case: Value) -> Result<Case, String> {
    if holds_null(&case) {
        return Err("holds null".into());
    }
    let mut case = object(case)?;
    let id = string(take(&mut case, "id")?)?;
    if !id
        .strip_prefix(family)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(is_name)
    {
        return Err(format!("{id} is no id of the family"));
    }
    let format = string(take(&mut case, "format")?)?;
    let options = case.remove("options").map_or(Ok(Map::new()), object)?;
    let asked = match (
        case.remove("input"),
        case.remove("octets"),
        case.remove("value"),
    ) {
        (Some(text), None, None) => match text {
            Value::String(text) => Asked::Text(text),
            points if is_lone(&points) => Asked::LoneSurrogates,
            _ => return Err(format!("{id}: `input` is no text")),
        },
        (None, Some(octets), None) => {
            Asked::Octets(base16(&string(octets)?).map_err(|fault| format!("{id}: {fault}"))?)
        }
        (None, None, Some(value)) => Asked::Value(value),
        (None, None, None) => Asked::Options,
        _ => return Err(format!("{id} asks two things")),
    };
    let answers = (
        case.remove("refused"),
        case.remove("accepted"),
        case.remove("written"),
    );
    let answer = match (answers, &asked) {
        ((Some(refused), None, None), asked) => {
            let answer = read_refusal(refused).map_err(|fault| format!("{id}: {fault}"))?;
            if matches!(asked, Asked::Options) && !matches!(answer, Answer::Options) {
                return Err(format!(
                    "{id} reads nothing and refuses more than its options"
                ));
            }
            answer
        }
        ((None, Some(value), None), Asked::Text(_) | Asked::Octets(_) | Asked::LoneSurrogates) => {
            Answer::Accepted(value)
        }
        ((None, None, Some(text)), Asked::Value(_)) => Answer::Written(string(text)?),
        _ => return Err(format!("{id} states no answer, or too many")),
    };
    nothing_left(&case).map_err(|fault| format!("{id}: {fault}"))?;
    Ok(Case {
        id,
        format,
        options,
        asked,
        answer,
    })
}

fn read_refusal(refused: Value) -> Result<Answer, String> {
    let mut refused = object(refused)?;
    let answer = if let Some(reason) = refused.remove("reason") {
        let index = take(&mut refused, "index")?;
        let index = index.as_u64().ok_or("`index` is no index")?;
        Answer::Reason(string(reason)?, index as usize)
    } else if let Some(constraint) = refused.remove("constraint") {
        Answer::Constraint(string(constraint)?)
    } else if take(&mut refused, "options")? == Value::Bool(true) {
        Answer::Options
    } else {
        return Err("`options` is not true".into());
    };
    nothing_left(&refused)?;
    Ok(answer)
}

/// The octets that lower-case base16 states, two digits each.
fn base16(text: &str) -> Result<Vec<u8>, String> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(format!(
            "`octets` holds {} and is no lower-case base16",
            byte as char
        )),
    };
    if text.len() % 2 != 0 {
        return Err("`octets` has an odd number of digits".into());
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| Ok((digit(pair[0])? << 4) | digit(pair[1])?))
        .collect()
}

fn is_name(name: &str) -> bool {
    name.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn is_lone(points: &Value) -> bool {
    let Value::Array(points) = points else {
        return false;
    };
    let points: Option<Vec<u64>> = points.iter().map(Value::as_u64).collect();
    points.is_some_and(|points| {
        points.iter().all(|&point| point <= 0x10_FFFF)
            && points.iter().any(|point| (0xD800..0xE000).contains(point))
    })
}

fn holds_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(values) => values.iter().any(holds_null),
        Value::Object(values) => values.values().any(holds_null),
        _ => false,
    }
}

fn take(object: &mut Map<String, Value>, key: &str) -> Result<Value, String> {
    object.remove(key).ok_or(format!("has no `{key}`"))
}

fn nothing_left(object: &Map<String, Value>) -> Result<(), String> {
    match object.keys().next() {
        Some(key) => Err(format!(
            "has the key `{key}`, which the contract does not name"
        )),
        None => Ok(()),
    }
}

fn object(value: Value) -> Result<Map<String, Value>, String> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(format!("{other} is no object")),
    }
}

fn string(value: Value) -> Result<String, String> {
    match value {
        Value::String(string) => Ok(string),
        other => Err(format!("{other} is no string")),
    }
}

/// The refusals that the README's `## The limits` lists: the first cell of each row of its table
/// of limits, and none of its table of the ceilings of `max_length`, which are constraints. A
/// refusal case that states one of them passes only if the port's refusal is of its limit kind.
pub fn limits_of(contract: &str) -> BTreeSet<String> {
    let mut limits = BTreeSet::new();
    let mut in_section = false;
    let mut listing = false;
    let mut header = true;
    for line in contract.lines() {
        if line.starts_with("## ") {
            in_section = line == "## The limits";
            listing = false;
            continue;
        }
        if !in_section {
            continue;
        }
        if !line.starts_with('|') {
            listing = false;
            header = true;
            continue;
        }
        let first = line
            .trim_start_matches('|')
            .split('|')
            .next()
            .unwrap_or("")
            .trim();
        if header {
            header = false;
            listing = !first.starts_with("`max_length`");
        } else if listing && !first.starts_with('-') && !first.starts_with(':') {
            limits.insert(first.trim_matches('`').to_owned());
        }
    }
    limits
}
