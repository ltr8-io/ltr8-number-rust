//! A hub's `README.md` read: its version, and the sections outside the contract that a reader
//! reads by their headings, each table as the hub's `ltr8cases.py` reads it. Every other section
//! is the adapter's to state (`Adapter::sections`).

use std::collections::{BTreeMap, BTreeSet};

/// The versions of the case format this reader reads.
pub const VERSIONS: [u32; 1] = [3];
/// The contract's markers.
pub const BEGIN: &str = "<!-- common: begin -->";
/// The contract's end.
pub const END: &str = "<!-- common: end -->";

pub const LIMITS_HEADING: &str = "The limits";
pub const WRITER_REASONS_HEADING: &str = "The writer's reasons";
pub const WRITER_OPTIONS_HEADING: &str = "The writer's options";
pub const DIGIT_BOUNDS_HEADING: &str = "The bounds of a run of digits";
pub const EXACT_BOUNDS_HEADING: &str = "The bounds of a text's exact value";
pub const UNBROKEN_HEADING: &str = "The constraints no write breaks";
pub const CAPABILITIES_HEADING: &str = "The capabilities";
pub const FAMILIES_HEADING: &str = "The families";
pub const NO_LIMIT: &str = "No refusal of this library is a limit.";
pub const NO_WRITER_REASON: &str = "No format of this library has a writer's reason.";
pub const NO_WRITER_OPTION: &str = "No option of this library is a writer's.";
pub const NO_CASE: &str = "no case:";

/// The sections outside the contract that the reader reads by their headings.
pub const READ_HEADINGS: [&str; 8] = [
    LIMITS_HEADING,
    WRITER_REASONS_HEADING,
    WRITER_OPTIONS_HEADING,
    DIGIT_BOUNDS_HEADING,
    EXACT_BOUNDS_HEADING,
    UNBROKEN_HEADING,
    CAPABILITIES_HEADING,
    FAMILIES_HEADING,
];

/// The kinds of name a table of the README states in a column of its own heading.
pub const TABLED_KINDS: [&str; 4] = ["format", "reason", "option", "constraint"];

const NUMBER_WORDS: [&str; 13] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve",
];

/// A row of `## The limits`: the reason or constraint, the formats it is a limit of, and the ends
/// of its `Bound`, the same where it states one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitRow {
    pub refusal: String,
    pub reads: Vec<String>,
    pub ends: Option<(i128, i128)>,
}

/// A row of the table of each `max_length`'s default and ceiling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LengthRow {
    pub formats: Vec<String>,
    pub needs: Vec<String>,
    pub default: u64,
    pub ceiling: u64,
}

/// A row of a table of names and the formats each is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfRow {
    pub name: String,
    pub formats: Vec<String>,
}

/// A row of `## The bounds of a run of digits`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigitRow {
    pub option: String,
    pub formats: Vec<String>,
    pub reason: String,
}

/// Of a row that gives names to formats: the name, and its formats, or none of `every format`
/// and of `all N`, with that count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenRow {
    pub name: String,
    pub formats: Option<Vec<String>>,
    pub all: Option<usize>,
}

/// What the README states outside the contract that a reader reads.
#[derive(Clone, Debug, Default)]
pub struct Readme {
    pub version: u32,
    pub limits: Vec<LimitRow>,
    pub lengths: Vec<LengthRow>,
    pub writer_reasons: Vec<OfRow>,
    pub no_case: BTreeMap<String, String>,
    pub writer_options: Vec<OfRow>,
    pub digit_bounds: Vec<DigitRow>,
    pub exact_bounds: Vec<OfRow>,
    pub unbroken: Vec<OfRow>,
    pub capabilities: BTreeMap<String, u64>,
    pub families: BTreeMap<String, u64>,
    pub total: Option<u64>,
    /// The names each kind of table states, by its column's heading.
    pub tabled: BTreeMap<String, BTreeSet<String>>,
    /// Of each kind but the format, the rows that name their formats, and the names a table
    /// states with no column of formats.
    pub given: BTreeMap<String, (Vec<GivenRow>, BTreeSet<String>)>,
    /// Of each section outside the contract, every name it gives in backquotes.
    pub named: BTreeMap<String, BTreeSet<String>>,
    /// The headings of the sections outside the contract, in their order.
    pub sections: Vec<String>,
    /// Of each reason a table of reasons gives an `index` cell, whether each of its rows says
    /// the refusal names an index: no, where the cell holds the contract's word `absent`, or
    /// `none`, `no index` or `no position`.
    pub indexes: BTreeMap<String, BTreeSet<bool>>,
}

/// The words of an `index` cell that say a refusal names no index.
pub const NO_INDEX: [&str; 4] = ["absent", "none", "no index", "no position"];

/// Of each reason a table with an `index` column gives, whether its rows say it names an index.
fn reason_indexes(lines: &[&str]) -> BTreeMap<String, BTreeSet<bool>> {
    let mut out: BTreeMap<String, BTreeSet<bool>> = BTreeMap::new();
    for (heading, section) in sections_outside(lines) {
        if heading == WRITER_REASONS_HEADING {
            continue;
        }
        for (head, rows) in tables_of(&section) {
            let Some(reason) = head.iter().position(|h| h == "Reason") else {
                continue;
            };
            let Some(index) = head
                .iter()
                .position(|h| h.trim_matches('`').eq_ignore_ascii_case("index"))
            else {
                continue;
            };
            for row in &rows {
                let cell = row
                    .get(index)
                    .map(|c| c.trim().trim_matches('`').to_lowercase());
                let Some(cell) = cell else { continue };
                // The cell's word, before any words that say more of it: `none: ...`.
                let word = cell.split(':').next().unwrap_or("").trim();
                let states = !NO_INDEX.contains(&word);
                for name in leading_names(row.get(reason).map_or("", String::as_str)) {
                    out.entry(name).or_default().insert(states);
                }
            }
        }
    }
    out
}

/// A figure as `ltr8cases.py` reads one: `N` or `N,NNN`, with an optional ` KiB` or ` MiB`.
pub fn figure(cell: &str) -> Option<u64> {
    let (number, unit) = match cell.rsplit_once(' ') {
        Some((n, "KiB")) => (n, 1024),
        Some((n, "MiB")) => (n, 1024 * 1024),
        _ => (cell, 1),
    };
    let groups: Vec<&str> = number.split(',').collect();
    let first = groups[0];
    if first.is_empty() || !first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    for group in &groups[1..] {
        if group.len() != 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let digits: String = groups.concat();
    digits.parse::<u64>().ok()?.checked_mul(unit)
}

/// Each name a cell holds in backquotes.
pub fn names_in(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = cell;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                out.push(after[..close].to_string());
                rest = &after[close + 1..];
            }
            Some(close) => rest = &after[close + 1..],
            None => break,
        }
    }
    out
}

/// The name in backquotes that leads each `, `-separated item of a cell.
pub fn leading_names(cell: &str) -> Vec<String> {
    cell.split(", ")
        .filter_map(|item| {
            let rest = item.strip_prefix('`')?;
            let close = rest.find('`')?;
            (close > 0).then(|| rest[..close].to_string())
        })
        .collect()
}

/// The cells of a line of a table.
pub fn cells_of(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_rule(line: &str) -> bool {
    line.chars().all(|c| "|-: ".contains(c))
}

/// The lines under `## heading`, to the next section or the contract.
pub fn section_of<'a>(lines: &[&'a str], heading: &str) -> Option<Vec<&'a str>> {
    let title = format!("## {heading}");
    let start = lines.iter().position(|l| *l == title)? + 1;
    let end = (start..lines.len())
        .find(|&i| lines[i].starts_with("## ") || lines[i] == BEGIN)
        .unwrap_or(lines.len());
    Some(lines[start..end].to_vec())
}

/// The rows of the first table of a section whose first heading is `header`, but its rules.
pub fn table_rows(section: &[&str], header: &str) -> Option<Vec<Vec<String>>> {
    let mut rows: Option<Vec<Vec<String>>> = None;
    for line in section {
        if !line.starts_with('|') {
            if rows.is_some() {
                break;
            }
            continue;
        }
        let cells = cells_of(line);
        match rows.as_mut() {
            None if cells[0] == header => rows = Some(Vec::new()),
            None => {}
            Some(rows) if !is_rule(line) => rows.push(cells),
            Some(_) => {}
        }
    }
    rows
}

/// Every table of a section: its heading's cells and its rows.
pub fn tables_of(section: &[&str]) -> Vec<(Vec<String>, Vec<Vec<String>>)> {
    let mut out: Vec<(Vec<String>, Vec<Vec<String>>)> = Vec::new();
    let mut open = false;
    for line in section {
        if !line.starts_with('|') {
            open = false;
            continue;
        }
        if !open {
            out.push((cells_of(line), Vec::new()));
            open = true;
        } else if !is_rule(line) {
            if let Some(last) = out.last_mut() {
                last.1.push(cells_of(line));
            }
        }
    }
    out
}

/// The sections outside the contract, each with its heading and lines; the first, before any
/// heading, has none.
pub fn sections_outside<'a>(lines: &[&'a str]) -> Vec<(String, Vec<&'a str>)> {
    let mut out: Vec<(String, Vec<&'a str>)> = vec![(String::new(), Vec::new())];
    let mut inside = false;
    for line in lines {
        if *line == BEGIN {
            inside = true;
        }
        if inside {
            if *line == END {
                inside = false;
            }
            continue;
        }
        if let Some(heading) = line.strip_prefix("## ") {
            out.push((heading.to_string(), Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line);
        }
    }
    out
}

fn digits_of(text: &str) -> Option<i128> {
    let groups: Vec<&str> = text.split(',').collect();
    if groups[0].is_empty() || !groups[0].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if groups[1..]
        .iter()
        .any(|g| g.len() != 3 || !g.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    groups.concat().parse().ok()
}

/// One end of a limit's bound: `N`, `2^N`, `2^N - M`, `2^N + M` or a number's word, with an
/// optional `-` before it and words after it.
fn bound_end(text: &str) -> Option<i128> {
    let text = text.trim();
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut words = text.split(' ');
    let head = words.next()?;
    let rest: Vec<&str> = words.collect();
    let (n, trailing) = if let Some(power) = head.strip_prefix("2^") {
        let exponent: u32 = power.parse().ok().filter(|e| *e < 127)?;
        let base = 2i128.pow(exponent);
        match rest.as_slice() {
            ["-", by, more @ ..] if digits_of(by).is_some() => (base - digits_of(by)?, more),
            ["+", by, more @ ..] if digits_of(by).is_some() => (base + digits_of(by)?, more),
            more => (base, more),
        }
    } else if let Some(n) = digits_of(head) {
        (n, rest.as_slice())
    } else {
        let n = NUMBER_WORDS.iter().position(|w| *w == head)? as i128;
        (n, rest.as_slice())
    };
    let words_after = trailing
        .iter()
        .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()));
    if !words_after {
        return None;
    }
    Some(if negative { -n } else { n })
}

/// A limit's `Bound` cell: one end, or `low to high`.
pub fn bound_of(cell: &str) -> Option<(i128, i128)> {
    let parts: Vec<&str> = cell.split(" to ").collect();
    if parts.len() > 2 {
        return None;
    }
    let low = bound_end(parts[0])?;
    let high = bound_end(parts[parts.len() - 1])?;
    (low <= high).then_some((low, high))
}

/// The version the README states before the contract, or the fault that refuses the suite.
pub fn version_of(text: Option<&str>) -> Result<u32, String> {
    let reads = format!(
        "this reader reads version {}",
        VERSIONS.map(|v| v.to_string()).join(", ")
    );
    let Some(text) = text else {
        return Err(format!(
            "the suite has no README, so it states no version, and {reads}"
        ));
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let before = match lines.iter().position(|l| *l == BEGIN) {
        Some(at) => &lines[..at],
        None => &lines[..],
    };
    let stated: Vec<u32> = before
        .iter()
        .filter_map(|line| {
            let rest = line.strip_prefix("The cases are written to version ")?;
            let number = rest.strip_suffix(" of the case format.")?;
            let lead = number.bytes().next()?;
            let digits = number.bytes().all(|b| b.is_ascii_digit());
            if !digits || lead == b'0' {
                return None;
            }
            number.parse().ok()
        })
        .collect();
    if stated.len() != 1 {
        return Err(format!(
            "the README states {} versions before the contract, and {reads}",
            stated.len()
        ));
    }
    if !VERSIONS.contains(&stated[0]) {
        return Err(format!(
            "the suite is of version {}, and {reads}",
            stated[0]
        ));
    }
    Ok(stated[0])
}

struct OfTable<'a> {
    heading: &'a str,
    header: &'a str,
    none: Option<&'a str>,
    optional: bool,
    single: bool,
    not_empty: bool,
    cells: usize,
}

impl<'a> OfTable<'a> {
    fn new(heading: &'a str, header: &'a str) -> OfTable<'a> {
        OfTable {
            heading,
            header,
            none: None,
            optional: false,
            single: false,
            not_empty: false,
            cells: 2,
        }
    }

    fn read(
        &self,
        lines: &[&str],
        faults: &mut Vec<String>,
        mut row: impl FnMut(&[String], &str, &[String], &mut Vec<String>),
    ) -> Vec<OfRow> {
        let heading = self.heading;
        let Some(section) = section_of(lines, heading) else {
            if !self.optional {
                faults.push(format!("it has no section {heading}"));
            }
            return Vec::new();
        };
        let rows = table_rows(&section, self.header);
        if let Some(none) = self.none {
            if section.contains(&none) {
                if rows.is_some() {
                    faults.push(format!("its section {heading} says none, and lists some"));
                }
                return Vec::new();
            }
        }
        let Some(rows) = rows else {
            faults.push(format!(
                "its section {heading} has no table of {}",
                self.header
            ));
            return Vec::new();
        };
        if self.not_empty && rows.is_empty() {
            faults.push(format!("its section {heading} has a table of no row"));
        }
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for each in &rows {
            let names = names_in(&each[0]);
            if each.len() < self.cells || names.len() != 1 {
                faults.push(format!(
                    "a row of {heading}, {}, names no one name or lacks a cell",
                    each[0]
                ));
                continue;
            }
            let name = names[0].clone();
            let formats = leading_names(&each[1]);
            if self.single {
                if !seen.insert(name.clone()) {
                    faults.push(format!("its {name} has two rows under {heading}"));
                }
                let twice: BTreeSet<&String> = formats
                    .iter()
                    .filter(|f| formats.iter().filter(|g| g == f).count() > 1)
                    .collect();
                for f in twice {
                    faults.push(format!(
                        "its {f} is named twice in the row of {name} under {heading}"
                    ));
                }
            }
            if formats.is_empty() {
                faults.push(format!("its {name} under {heading} is of no format"));
            }
            row(each, &name, &formats, faults);
            out.push(OfRow { name, formats });
        }
        out
    }
}

fn lengths_of(section: &[&str], faults: &mut Vec<String>) -> Vec<LengthRow> {
    let mut out = Vec::new();
    let mut listed = BTreeSet::new();
    for each in table_rows(section, "`max_length` of").unwrap_or_default() {
        let formats = leading_names(&each[0]);
        if each.len() != 3 || formats.is_empty() {
            faults.push(format!(
                "a row of the ceilings of max_length, {}, names no format",
                each[0]
            ));
            continue;
        }
        let (Some(default), Some(ceiling)) = (figure(&each[1]), figure(&each[2])) else {
            faults.push(format!(
                "the row of the ceilings of max_length of {} has no figures",
                formats.join(", ")
            ));
            continue;
        };
        for name in &formats {
            if !listed.insert(name.clone()) {
                faults.push(format!(
                    "its format {name} has two rows of the ceilings of max_length"
                ));
            }
        }
        if Some(ceiling) != default.checked_mul(8) {
            faults.push(format!(
                "the ceiling of max_length of {} is {}, not eight times its default {}",
                formats.join(", "),
                each[2],
                each[1]
            ));
        }
        let needs = each[0]
            .split(", ")
            .filter(|item| item.starts_with("with "))
            .flat_map(names_in)
            .collect();
        out.push(LengthRow {
            formats,
            needs,
            default,
            ceiling,
        });
    }
    out
}

/// The kind of name a column's heading states.
fn kind_of_header(header: &str) -> Option<&'static str> {
    match header {
        "Format" => Some("format"),
        "Reason" => Some("reason"),
        "Option" => Some("option"),
        "Constraint" => Some("constraint"),
        _ => None,
    }
}

const FORMAT_COLUMNS: [&str; 4] = ["Of", "Format", "Formats", "Reads"];

type Given = BTreeMap<String, (Vec<GivenRow>, BTreeSet<String>)>;

fn tabled(
    lines: &[&str],
) -> (
    BTreeMap<String, BTreeSet<String>>,
    Given,
    BTreeMap<String, BTreeSet<String>>,
) {
    let mut tabled: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut given: Given = BTreeMap::new();
    let mut named: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (heading, section) in sections_outside(lines) {
        for line in &section {
            if !line.starts_with("```") {
                named
                    .entry(heading.clone())
                    .or_default()
                    .extend(names_in(line));
            }
        }
        for (head, rows) in tables_of(&section) {
            for (column, header) in head.iter().enumerate() {
                let Some(kind) = kind_of_header(header) else {
                    continue;
                };
                if kind == "format" && column != 0 {
                    continue;
                }
                if kind == "reason" && heading == WRITER_REASONS_HEADING {
                    continue;
                }
                let cell = |row: &Vec<String>, at: usize| row.get(at).cloned().unwrap_or_default();
                let into = tabled.entry(kind.to_string()).or_default();
                for row in &rows {
                    into.extend(leading_names(&cell(row, column)));
                }
                if kind == "format" {
                    continue;
                }
                let of = head
                    .iter()
                    .enumerate()
                    .position(|(at, h)| at != column && FORMAT_COLUMNS.contains(&h.as_str()));
                let held = given.entry(kind.to_string()).or_default();
                let Some(of) = of else {
                    for row in &rows {
                        held.1.extend(leading_names(&cell(row, column)));
                    }
                    continue;
                };
                let mut last: (Option<Vec<String>>, Option<usize>) = (Some(Vec::new()), None);
                for row in &rows {
                    let formats = cell(row, of);
                    let all = formats
                        .strip_prefix("all ")
                        .and_then(|w| NUMBER_WORDS.iter().position(|n| *n == w));
                    let read = if formats.is_empty() {
                        last.clone()
                    } else if formats.starts_with("every format") {
                        (None, None)
                    } else if let Some(n) = all {
                        (None, Some(n))
                    } else {
                        (Some(leading_names(&formats)), None)
                    };
                    last = read.clone();
                    for name in leading_names(&cell(row, column)) {
                        held.0.push(GivenRow {
                            name,
                            formats: read.0.clone(),
                            all: read.1,
                        });
                    }
                }
            }
        }
    }
    (tabled, given, named)
}

fn capability_row(line: &str) -> Option<(String, u64)> {
    let rest = line.strip_prefix("| `")?;
    let (name, rest) = rest.split_once("` | ")?;
    let (number, _) = rest.split_once(" |")?;
    if name.is_empty() || name.contains('`') {
        return None;
    }
    if !number.bytes().all(|b| b.is_ascii_digit() || b == b',') || number.is_empty() {
        return None;
    }
    Some((name.to_string(), number.replace(',', "").parse().ok()?))
}

fn family_row(line: &str) -> Option<(String, String, u64)> {
    let rest = line.strip_prefix("| [`")?;
    let (name, rest) = rest.split_once("`](")?;
    let (link, rest) = rest.split_once(") | ")?;
    let (number, _) = rest.split_once(" |")?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit() || b == b',') {
        return None;
    }
    Some((
        name.to_string(),
        link.to_string(),
        number.replace(',', "").parse().ok()?,
    ))
}

fn total_row(line: &str) -> Option<u64> {
    let rest = line.strip_prefix("| Total | ")?;
    let (number, _) = rest.split_once(" |")?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit() || b == b',') {
        return None;
    }
    number.replace(',', "").parse().ok()
}

/// The README read: its version first, and nothing more where that is no version this reader
/// reads; then each section outside the contract a reader reads. Each fault is the suite's.
pub fn read_readme(text: Option<&str>) -> Result<Readme, Vec<String>> {
    let version = version_of(text).map_err(|fault| vec![fault])?;
    let text = text.unwrap_or_default();
    let mut faults = Vec::new();
    if text.contains('\r') {
        faults.push(
            "it holds a carriage return, where a line ends with a line feed alone".to_string(),
        );
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let begins = lines.iter().filter(|l| **l == BEGIN).count();
    let ends = lines.iter().filter(|l| **l == END).count();
    let ordered = lines.iter().position(|l| *l == BEGIN) < lines.iter().position(|l| *l == END);
    if begins != 1 || ends != 1 || !ordered {
        faults.push("it does not hold the contract once, between its two markers".to_string());
    }
    let mut headings: BTreeMap<&str, usize> = BTreeMap::new();
    for line in &lines {
        if let Some(h) = line.strip_prefix("## ") {
            *headings.entry(h).or_default() += 1;
        }
    }
    for (h, n) in &headings {
        if *n > 1 {
            faults.push(format!("its heading {h} is given {n} times"));
        }
    }
    let mut readme = Readme {
        version,
        ..Readme::default()
    };
    match section_of(&lines, LIMITS_HEADING) {
        None => faults.push(format!("it has no section {LIMITS_HEADING}")),
        Some(section) => {
            let head = tables_of(&section)
                .into_iter()
                .map(|(h, _)| h)
                .find(|h| h.first().map(String::as_str) == Some("Refusal"))
                .unwrap_or_default();
            let at = head.iter().position(|h| h == "Bound");
            let mut limits = Vec::new();
            let mut table = OfTable::new(LIMITS_HEADING, "Refusal");
            table.none = Some(NO_LIMIT);
            table.read(&lines, &mut faults, |each, name, formats, faults| {
                let cell = at.and_then(|at| each.get(at));
                let ends = cell.and_then(|c| bound_of(c));
                if let (Some(cell), None) = (cell, ends) {
                    faults.push(format!(
                        "its limit {name} has the bound {cell}, no figure this reader reads"
                    ));
                }
                limits.push(LimitRow {
                    refusal: name.to_string(),
                    reads: formats.to_vec(),
                    ends,
                });
            });
            readme.limits = limits;
            readme.lengths = lengths_of(&section, &mut faults);
        }
    }
    let mut digit_bounds = Vec::new();
    let mut table = OfTable::new(DIGIT_BOUNDS_HEADING, "Option");
    table.optional = true;
    table.cells = 3;
    table.read(&lines, &mut faults, |each, option, formats, faults| {
        let reasons = names_in(&each[2]);
        if reasons.len() == 1 {
            digit_bounds.push(DigitRow {
                option: option.to_string(),
                formats: formats.to_vec(),
                reason: reasons[0].clone(),
            });
        } else {
            faults.push(format!(
                "its bound of a run of digits {option} names no one reason"
            ));
        }
    });
    readme.digit_bounds = digit_bounds;
    let mut no_case = BTreeMap::new();
    let mut table = OfTable::new(WRITER_REASONS_HEADING, "Reason");
    table.none = Some(NO_WRITER_REASON);
    readme.writer_reasons = table.read(&lines, &mut faults, |each, reason, _, faults| {
        let last = if each.len() > 2 {
            each[each.len() - 1].as_str()
        } else {
            ""
        };
        let why = last.strip_prefix(NO_CASE).map(str::trim).unwrap_or("");
        if !why.is_empty() {
            no_case.insert(reason.to_string(), why.to_string());
        } else if last.starts_with("no case") {
            faults.push(format!(
                "the row of the writer's reason {reason} says no case, and not why"
            ));
        }
    });
    readme.no_case = no_case;
    let mut table = OfTable::new(WRITER_OPTIONS_HEADING, "Option");
    table.none = Some(NO_WRITER_OPTION);
    readme.writer_options = table.read(&lines, &mut faults, |_, _, _, _| {});
    let mut table = OfTable::new(EXACT_BOUNDS_HEADING, "Option");
    table.optional = true;
    table.single = true;
    table.not_empty = true;
    readme.exact_bounds = table.read(&lines, &mut faults, |_, _, _, _| {});
    let mut table = OfTable::new(UNBROKEN_HEADING, "Constraint");
    table.optional = true;
    table.single = true;
    table.not_empty = true;
    table.cells = 3;
    readme.unbroken = table.read(&lines, &mut faults, |each, name, _, faults| {
        if each[each.len() - 1].is_empty() {
            faults.push(format!(
                "its row of {name} under {UNBROKEN_HEADING} says not why"
            ));
        }
    });
    let mut heading = "";
    for line in &lines {
        if let Some(h) = line.strip_prefix("## ") {
            heading = h;
        }
        if heading == CAPABILITIES_HEADING {
            if let Some((name, n)) = capability_row(line) {
                if readme.capabilities.insert(name.clone(), n).is_some() {
                    faults.push(format!("its capability {name} has two rows"));
                }
            }
        }
        if heading == FAMILIES_HEADING {
            if let Some((name, link, n)) = family_row(line) {
                if link != format!("{name}.json") {
                    faults.push(format!("its family {name} links to {link}"));
                }
                readme.families.insert(name, n);
            } else if let Some(total) = total_row(line) {
                readme.total = Some(total);
            }
        }
    }
    if !headings.contains_key(CAPABILITIES_HEADING) {
        faults.push(format!("it has no section {CAPABILITIES_HEADING}"));
    }
    for answer in ["write_reasons", "count"] {
        if !readme.capabilities.contains_key(answer) {
            faults.push(format!("its capabilities have no row of {answer}"));
        }
    }
    let sum: u64 = readme.families.values().sum();
    if !headings.contains_key(FAMILIES_HEADING) || readme.families.is_empty() {
        faults.push(format!("it has no table of {FAMILIES_HEADING}"));
    } else if readme.total != Some(sum) {
        let total = readme.total.map_or("none".to_string(), |t| t.to_string());
        faults.push(format!(
            "its families' total is {total}, and its rows sum to {sum}"
        ));
    }
    let (tabled, given, named) = tabled(&lines);
    readme.indexes = reason_indexes(&lines);
    readme.tabled = tabled;
    readme.given = given;
    readme.named = named;
    readme.sections = sections_outside(&lines)
        .into_iter()
        .map(|(h, _)| h)
        .filter(|h| !h.is_empty())
        .collect();
    if faults.is_empty() {
        Ok(readme)
    } else {
        Err(faults)
    }
}

impl Readme {
    /// The row of the ceilings of `max_length` that names a format.
    pub fn length_row(&self, format: &str) -> Option<&LengthRow> {
        self.lengths
            .iter()
            .find(|row| row.formats.iter().any(|f| f == format))
    }

    /// The figure a length holds a text of the format to: the option as the case sets it, or the
    /// README's default of `max_length`, where the case sets each option its row names after
    /// `with`.
    pub fn length_bound(
        &self,
        format: &str,
        options: Option<&serde_json::Map<String, serde_json::Value>>,
        length: &str,
    ) -> Option<u64> {
        if let Some(set) = options.and_then(|o| o.get(length)) {
            return set.as_u64();
        }
        let row = self.length_row(format)?;
        (length == "max_length" && sets_each(options, &row.needs)).then_some(row.default)
    }

    /// The ceiling of `max_length` of the format under the options, by its row.
    pub fn length_ceiling(
        &self,
        format: &str,
        options: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Option<u64> {
        let row = self.length_row(format)?;
        sets_each(options, &row.needs).then_some(row.ceiling)
    }
}

fn sets_each(
    options: Option<&serde_json::Map<String, serde_json::Value>>,
    needs: &[String],
) -> bool {
    needs.iter().all(|n| {
        options
            .and_then(|o| o.get(n.as_str()))
            .is_some_and(|v| !v.is_null() && *v != serde_json::Value::Bool(false))
    })
}
