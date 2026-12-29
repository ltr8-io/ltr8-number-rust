//! A run of the suite: each case judged, the questions it asked held to what its shape asks, the
//! figures held to the adapter's, and the line that reports it all.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use super::adapter::{Adapter, Counts, Section};
use super::judge::HELD_BY_TEST;
use super::leak::NOTES;
use super::suite::{ANSWERS, Case, Hub, marks, skipped_by};

/// What the reader asked: of the case judged, and over the run.
#[derive(Clone, Default, Debug)]
pub struct Tally {
    pub case: BTreeMap<String, u64>,
    pub run: BTreeMap<String, u64>,
}

impl Tally {
    pub fn note(&mut self, name: &str) {
        *self.case.entry(name.to_string()).or_default() += 1;
        *self.run.entry(name.to_string()).or_default() += 1;
    }
}

/// The names the run notes that no shape asks: how the words of each refusal were held.
pub fn run_alone(name: &str) -> bool {
    NOTES.iter().any(|(end, _)| name.ends_with(end)) || name.contains(super::judge::STEP_REFUSED)
}

/// The words of a panic.
pub fn panic_words(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic of no words".to_string()
    }
}

/// Every difference of one case, and every question its shape asks that the reader did not ask,
/// or asked other times: the tally held both ways, by its times.
pub fn judge_case(hub: &Hub, case: &Case) -> Vec<String> {
    let Some(format) = hub.adapter.format(&case.format) else {
        return vec![format!("no format of the adapter is {}", case.format)];
    };
    hub.tally.borrow_mut().case.clear();
    let judged = catch_unwind(AssertUnwindSafe(|| format.judge(hub, case)));
    let mut out = match judged {
        Ok(out) => out,
        Err(payload) => {
            return vec![format!(
                "the judge panicked: {}",
                panic_words(payload.as_ref())
            )];
        }
    };
    let asked: BTreeMap<String, u64> = hub
        .tally
        .borrow()
        .case
        .iter()
        .filter(|(n, _)| !run_alone(n))
        .map(|(n, t)| (n.clone(), *t))
        .collect();
    let shape = match catch_unwind(AssertUnwindSafe(|| format.required(hub, case))) {
        Ok(shape) => shape,
        Err(payload) => {
            out.push(format!(
                "the shape's count panicked: {}",
                panic_words(payload.as_ref())
            ));
            return out;
        }
    };
    if hub.on("the tally is the shape's") {
        for (name, times) in &shape {
            let got = asked.get(name).copied().unwrap_or(0);
            if got < *times {
                out.push(format!(
                    "the shape asks {name} {times} times, and the reader asked it {got}"
                ));
            }
        }
        for (name, got) in &asked {
            let times = shape.get(name).copied().unwrap_or(0);
            if *got > times {
                out.push(format!(
                    "the reader asked {name} {got} times, and the shape asks it {times}"
                ));
            }
        }
    }
    out
}

/// A case judged as the run judges it: against its stated answer, or, where the adapter lists it
/// as a difference, against the port's answer, and then against the case's own, which must fail.
pub fn judged(hub: &Hub, case: &Case) -> Vec<String> {
    let Some(difference) = hub.adapter.differences.iter().find(|d| d.id == case.id) else {
        return judge_case(hub, case);
    };
    if judge_case(hub, case).is_empty() && hub.on("a difference is held both ways") {
        return vec!["listed as a difference, and the port answers as the hub does".to_string()];
    }
    let gives: serde_json::Value = match serde_json::from_str(difference.gives) {
        Ok(gives) => gives,
        Err(error) => return vec![format!("the difference states no JSON: {error}")],
    };
    let mut stated = case.clone();
    stated.refused = gives.get("refused").and_then(|r| r.as_object().cloned());
    stated.accepted = gives.get("accepted").cloned();
    stated.written = gives
        .get("written")
        .and_then(|w| super::json::text_of(w).ok());
    judge_case(hub, &stated)
        .into_iter()
        .map(|d| format!("listed as a difference, and answers otherwise than stated: {d}"))
        .collect()
}

/// A case judged with every declaration of the adapter held as if unmade, its tally left as it
/// was: whether the port answers it as the hub states, all the same.
fn judged_strictly(hub: &Hub, case: &Case) -> Option<Vec<String>> {
    let tally = hub.tally.borrow().clone();
    let consulted = hub.consulted.borrow().clone();
    hub.strict.set(true);
    let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| judged(hub, case)))
        .unwrap_or_else(|_| vec!["the port panicked".to_string()]);
    // A case the port could not be asked, as of a value its types cannot make, is no answer.
    // The value's own writer, not asked of a value case, leaves the case's other asks.
    let unasked = hub.tally.borrow().case.keys().any(|name| {
        [
            "held by no value: ",
            "held by no format: ",
            "declined by ",
            HELD_BY_TEST,
        ]
        .iter()
        .any(|w| name.contains(w))
            && !name.ends_with(super::judge::OF_VALUE)
            && !name.ends_with(super::judge::OF_REFUSAL)
            && !name.ends_with(super::judge::OF_BOUNDS)
    });
    // A case of which the reader asks nothing, as one another declaration skips as well, one
    // the port cannot be asked, as of a value its types cannot make, and one of a format the port
    // has no entry of, are not counted for the declaration.
    let entry = hub
        .adapter
        .format(&case.format)
        .is_some_and(|f| f.has_entry());
    let counted = !unasked && entry && !hub.tally.borrow().case.is_empty();
    hub.strict.set(false);
    *hub.tally.borrow_mut() = tally;
    *hub.consulted.borrow_mut() = consulted;
    counted.then_some(found)
}

/// The suite's line: what the run read and judged, and what it found.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub commit: String,
    pub files: usize,
    pub cases: u64,
    pub run: u64,
    pub passed: u64,
    /// The cases run that ask the port nothing, each by a cause the adapter states.
    pub apart: u64,
    pub failed: BTreeMap<String, Vec<String>>,
    pub differences: u64,
    pub skipped: BTreeMap<String, u64>,
    pub faults: Vec<String>,
    pub asked: BTreeMap<String, u64>,
    pub notes: Vec<String>,
}

impl Line {
    pub fn ok(&self) -> bool {
        self.failed.is_empty() && self.faults.is_empty()
    }

    pub fn text(&self) -> String {
        let skipped = if self.skipped.is_empty() {
            "none".to_string()
        } else {
            self.skipped
                .iter()
                .map(|(n, c)| format!("{n} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut lines = vec![format!(
            "the suite of {}: {} files, {} cases, {} run, {} passed, {} asked nothing by a stated \
             cause, {} failed, {} listed as differences; skipped: {skipped}; {} faults",
            self.commit,
            self.files,
            self.cases,
            self.run,
            self.passed,
            self.apart,
            self.failed.len(),
            self.differences,
            self.faults.len()
        )];
        lines.extend(self.faults.iter().map(|f| format!("fault: {f}")));
        for (id, differs) in &self.failed {
            for d in differs.iter().take(8) {
                lines.push(format!("failed: {id}: {d}"));
            }
            if differs.len() > 8 {
                lines.push(format!("failed: {id}: and {} more", differs.len() - 8));
            }
        }
        lines.extend(self.notes.iter().map(|n| format!("note: {n}")));
        lines.join("\n")
    }

    /// What the adapter leaves out, by cause: each question of its statements that the reader
    /// could not ask, summed over the formats, with the format's name and the entry's left off.
    pub fn left_out(&self) -> BTreeMap<String, u64> {
        let mut out = BTreeMap::new();
        for (name, n) in &self.asked {
            for cause in LEFT_OUT {
                if let Some(at) = name.find(cause) {
                    let mut key = name[at..].to_string();
                    if cause == "declined by " {
                        key = match key.split_once(": ") {
                            Some((_, why)) => format!("declined: {why}"),
                            None => "declined: a write by parts".to_string(),
                        };
                    }
                    *out.entry(key).or_default() += n;
                    break;
                }
            }
        }
        out
    }

    /// The figures of the run as an adapter states them, to paste.
    pub fn counts_text(&self) -> String {
        let mut out = format!(
            "//! The figures of a run of the hub's suite at its pin, as the reader counts them.\n\
             //!\n\
             //! No figure here holds an adapter that answers for the library itself, as an\n\
             //! entry that calls the value function in its own code and not the library's\n\
             //! read: that is the port's assessor's to read in `adapter.rs`.\n\n\
             use crate::reader::adapter::Counts;\n\n\
             /// What the adapter leaves out, by cause, first; then the cases judged, those each\n\
             /// declaration skips, and each question asked.\n\
             pub const COUNTS: Counts = Counts {{\n    run: {},\n    left_out: &[\n",
            self.run
        );
        for (name, n) in &self.left_out() {
            out.push_str(&format!("        ({name:?}, {n}),\n"));
        }
        out.push_str("    ],\n    skipped: &[\n");
        for (name, n) in &self.skipped {
            out.push_str(&format!("        ({name:?}, {n}),\n"));
        }
        out.push_str("    ],\n    asked: &[\n");
        for (name, n) in &self.asked {
            out.push_str(&format!("        ({name:?}, {n}),\n"));
        }
        out.push_str("    ],\n};\n");
        out
    }
}

/// Judges every case of the hub that no declaration skips, and reports. A run of some of the
/// cases alone (`whole` false) holds nothing that only every case could clear: the figures, the
/// surface, the differences listed and the questions of the README's own sections.
pub fn run(hub: &Hub, whole: bool) -> Line {
    run_asking(hub, whole).0
}

/// A run of the port's suite with every hold on and no plant, made once a process and shared by
/// the tests that read it: its line, and the cases, by their place in the suite, that ask each
/// question of the tally.
pub struct Judged {
    pub line: Line,
    pub asked: BTreeMap<String, Vec<usize>>,
}

/// The run of the hub's checkout with no plant, made by the first test that asks it.
pub fn judged_once(hub: &Hub) -> Arc<Judged> {
    static RUNS: Mutex<BTreeMap<PathBuf, Arc<OnceLock<Arc<Judged>>>>> = Mutex::new(BTreeMap::new());
    assert!(
        hub.plant.is_default(),
        "the run made once is of a hub with no plant"
    );
    let cell = RUNS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(hub.root.clone())
        .or_default()
        .clone();
    cell.get_or_init(|| {
        let (line, asked) = run_asking(hub, true);
        Arc::new(Judged { line, asked })
    })
    .clone()
}

/// A run of some cases alone, by their places in the suite: the hub's faults and those of its
/// files, and each case judged; nothing that only every case could clear.
pub fn run_some(hub: &Hub, places: &[usize]) -> Line {
    let mut line = Line {
        commit: hub
            .commit
            .clone()
            .unwrap_or_else(|| "no commit".to_string()),
        files: hub.families.len(),
        faults: hub.faults.clone(),
        ..Line::default()
    };
    for family in &hub.families {
        line.faults.extend(
            family
                .faults
                .iter()
                .map(|f| format!("{}: {f}", family.name)),
        );
    }
    let all: Vec<&Case> = hub.cases().collect();
    for at in places {
        let Some(case) = all.get(*at) else {
            continue;
        };
        line.cases += 1;
        if let Some(skip) = skipped_by(hub, case) {
            *line.skipped.entry(skip.to_string()).or_default() += 1;
            continue;
        }
        line.run += 1;
        let differs = judged(hub, case);
        count_case(hub, case, differs, &mut line);
    }
    line
}

/// A case judged, counted in the line: passed, failed, or apart. A case that asks the port
/// nothing passes not: it is counted apart where the adapter states the cause, and fails where
/// it states none.
fn count_case(hub: &Hub, case: &Case, mut differs: Vec<String>, line: &mut Line) {
    let apart = differs.is_empty() && !asked_the_port(hub, case);
    let caused = hub
        .tally
        .borrow()
        .case
        .keys()
        .any(|k| CAUSES.iter().any(|c| k.contains(c)));
    if apart && !caused {
        differs.push(
            "nothing of the port is asked of the case, and the adapter states no cause".to_string(),
        );
    }
    if apart && caused {
        line.apart += 1;
    } else if differs.is_empty() {
        line.passed += 1;
    } else {
        line.failed.insert(case.id.clone(), differs);
    }
}

/// A run, and the cases that ask each question of the tally.
pub fn run_asking(hub: &Hub, whole: bool) -> (Line, BTreeMap<String, Vec<usize>>) {
    let adapter = hub.adapter;
    let mut asked: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut at = 0;
    let mut line = Line {
        commit: hub
            .commit
            .clone()
            .unwrap_or_else(|| "no commit".to_string()),
        files: hub.families.len(),
        faults: hub.faults.clone(),
        ..Line::default()
    };
    hub.tally.borrow_mut().run.clear();
    // Of each capability declared: the cases it marks, and those the port answers as stated.
    let mut declared: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    // Of each format of no entry, the cases of it that run, which nothing is asked of.
    let mut no_entry: BTreeMap<String, u64> = BTreeMap::new();
    for family in &hub.families {
        line.faults.extend(
            family
                .faults
                .iter()
                .map(|f| format!("{}: {f}", family.name)),
        );
        for case in &family.cases {
            line.cases += 1;
            at += 1;
            if let Some(skip) = skipped_by(hub, case) {
                *line.skipped.entry(skip.to_string()).or_default() += 1;
                if whole {
                    // The case the port declares it cannot answer, asked all the same.
                    if let Some(strict) = judged_strictly(hub, case) {
                        let held = declared.entry(skip).or_default();
                        held.0 += 1;
                        held.1 += u64::from(strict.is_empty());
                    }
                }
                continue;
            }
            line.run += 1;
            if hub
                .adapter
                .format(&case.format)
                .is_some_and(|f| !f.has_entry())
            {
                *no_entry.entry(case.format.clone()).or_default() += 1;
            }
            let differs = judged(hub, case);
            for name in hub.tally.borrow().case.keys() {
                if !run_alone(name) {
                    asked.entry(name.clone()).or_default().push(at - 1);
                }
            }
            if whole {
                // A capability declared that relaxes a figure: the case judged with it held.
                for capability in ANSWERS {
                    if adapter.declares(capability) && marks(hub, case).contains(capability) {
                        if let Some(strict) = judged_strictly(hub, case) {
                            let held = declared.entry(capability).or_default();
                            held.0 += 1;
                            held.1 += u64::from(strict.is_empty());
                        }
                    }
                }
            }
            if adapter.differences.iter().any(|d| d.id == case.id) {
                line.differences += 1;
            }
            count_case(hub, case, differs, &mut line);
        }
    }
    line.asked = hub.tally.borrow().run.clone();
    for (format, run) in &no_entry {
        line.faults.push(format!(
            "the format {format} states no read, write or write of a text, and {run} of its cases \
             run, which nothing is asked of"
        ));
    }
    if hub.on("a declaration is held both ways") {
        for (capability, (marked, answered)) in &declared {
            if marked == answered && *marked > 0 {
                line.faults.push(format!(
                    "the adapter declares the port lacks {capability}, and the port answers \
                     every one of the {marked} cases it marks as the hub states"
                ));
            }
        }
    }
    if whole && hub.readme.is_some() && hub.whole() {
        for difference in &adapter.differences {
            if !hub.cases().any(|c| c.id == difference.id) {
                line.faults.push(format!(
                    "the adapter lists {} as a difference, and the suite has no such case",
                    difference.id
                ));
            }
        }
        line.faults.extend(figure_faults(&adapter.counts, &line));
        line.faults.extend(section_faults(adapter, &line));
        line.faults.extend(standard_faults(adapter, &line));
        line.faults.extend(step_faults(adapter, &line));
        line.faults.extend(super::surface::surface_faults(hub));
    }
    line.notes = notes(hub, &line);
    (line, asked)
}

/// Where the questions the adapter states of a section of the README were asked other times
/// than it states.
pub fn section_faults(adapter: &Adapter, line: &Line) -> Vec<String> {
    let mut faults = Vec::new();
    for (heading, stated) in &adapter.sections {
        if let Section::Asked(asked) = stated {
            for (name, times) in *asked {
                let got = line.asked.get(*name).copied().unwrap_or(0);
                if got != *times {
                    faults.push(format!(
                        "the run asked {name}, of the section {heading}, {got} times, and the \
                         adapter states {times}"
                    ));
                }
            }
        }
    }
    faults
}

/// Each step before the factory the adapter states a refusal of, that refused no case's options.
pub fn step_faults(adapter: &Adapter, line: &Line) -> Vec<String> {
    let mut faults = Vec::new();
    for f in &adapter.formats {
        for (step, ty) in f.step_refusals() {
            let name = format!("{}: {}{step}", f.name(), super::judge::STEP_REFUSED);
            if line.asked.get(&name).is_none_or(|n| *n == 0) {
                faults.push(format!(
                    "the adapter states {ty} of the step {step} of {}, and no case's options \
                     were refused at it",
                    f.name()
                ));
            }
        }
    }
    faults
}

/// Where a format's standard, the format of no option, is asked other than the adapter states:
/// one stated is reached by a case of no option, or named unasked with a cause, and not both.
pub fn standard_faults(adapter: &Adapter, line: &Line) -> Vec<String> {
    let mut faults = Vec::new();
    for f in &adapter.formats {
        let Some(name) = f.standard_name() else {
            continue;
        };
        let reached = line
            .asked
            .get(&format!("{}: {name}", f.name()))
            .is_some_and(|n| *n > 0);
        let unasked = f.members().1.iter().any(|(n, _)| *n == name);
        match (reached, unasked) {
            (false, false) => faults.push(format!(
                "the adapter states {name} of {}, which no case of no option reaches, and names \
                 it not unasked",
                f.name()
            )),
            (true, true) => faults.push(format!(
                "the adapter names {name} of {} unasked, and a case of no option reaches it",
                f.name()
            )),
            _ => {}
        }
    }
    faults
}

/// Where a run's figures are not the adapter's: the cases run, those each declaration skips, and
/// each question asked, exactly.
/// The words of a question the adapter's statements leave unasked.
pub const LEFT_OUT: [&str; 4] = [
    "held by no value: ",
    "held by no format: ",
    "declined by ",
    HELD_BY_TEST,
];

/// The causes a case run is asked nothing of the port by, each stated by the adapter: no value
/// or no format of the host holds it, or a test of the port holds its values declined.
pub const CAUSES: [&str; 3] = ["held by no value: ", "held by no format: ", HELD_BY_TEST];

/// Whether the case just judged asked the port anything: an entry of its format, or the making
/// of options the case refuses. A case of a cause the adapter states asks nothing of the port.
fn asked_the_port(hub: &Hub, case: &Case) -> bool {
    let Some(format) = hub.adapter.format(&case.format) else {
        return true;
    };
    if hub
        .tally
        .borrow()
        .case
        .keys()
        .any(|k| CAUSES.iter().any(|c| k.contains(c)))
    {
        return false;
    }
    let names = format.entry_names();
    let prefix = format!("{}: ", case.format);
    hub.tally.borrow().case.keys().any(|k| {
        let Some(rest) = k.strip_prefix(&prefix) else {
            return false;
        };
        (case.options_refused() && rest == "make")
            || names.iter().any(|n| {
                rest.strip_prefix(n)
                    .is_some_and(|r| r.is_empty() || r.starts_with('('))
            })
    })
}

/// The causes of what is left out whose figure is larger in `now` than in `was`, or new.
pub fn grown(was: &Counts, now: &Line) -> Vec<String> {
    let before: BTreeMap<&str, u64> = was.left_out.iter().copied().collect();
    now.left_out()
        .into_iter()
        .filter(|(cause, n)| before.get(cause.as_str()).is_none_or(|b| n > b))
        .map(|(cause, n)| {
            format!(
                "{cause}: {} to {n}",
                before.get(cause.as_str()).copied().unwrap_or(0)
            )
        })
        .collect()
}

pub fn figure_faults(counts: &Counts, line: &Line) -> Vec<String> {
    let mut faults = Vec::new();
    let left_out: BTreeMap<String, u64> = counts
        .left_out
        .iter()
        .map(|(n, c)| (n.to_string(), *c))
        .collect();
    if left_out != line.left_out() {
        faults.push(format!(
            "the run left out {:?}, and the adapter states {:?}",
            line.left_out(),
            left_out
        ));
    }
    if line.run != counts.run {
        faults.push(format!(
            "the run judged {} cases, and the adapter states {}",
            line.run, counts.run
        ));
    }
    let skipped: BTreeMap<String, u64> = counts
        .skipped
        .iter()
        .map(|(n, c)| (n.to_string(), *c))
        .collect();
    if skipped != line.skipped {
        faults.push(format!(
            "the run skipped {:?}, and the adapter states {:?}",
            line.skipped, skipped
        ));
    }
    let stated: BTreeMap<String, u64> = counts
        .asked
        .iter()
        .map(|(n, c)| (n.to_string(), *c))
        .collect();
    let names: std::collections::BTreeSet<&String> =
        stated.keys().chain(line.asked.keys()).collect();
    for name in names {
        let got = line.asked.get(name).copied().unwrap_or(0);
        let want = stated.get(name).copied().unwrap_or(0);
        if got != want {
            faults.push(format!(
                "the run asked {name} {got} times, and the adapter states {want}"
            ));
        }
    }
    for (name, n) in counts.skipped.iter().chain(counts.asked) {
        if *n == 0 {
            faults.push(format!(
                "the adapter states {name} 0 times: a figure of 0 is no figure, and is left out"
            ));
        }
    }
    faults
}

/// The figures counted from the cases and the adapter's entries alone, asking no question of the
/// library but the reads that give a value read again: what each case's shape asks.
pub fn counted(hub: &Hub) -> BTreeMap<String, u64> {
    let mut out: BTreeMap<String, u64> = BTreeMap::new();
    for case in hub.cases() {
        if skipped_by(hub, case).is_some() {
            continue;
        }
        let Some(format) = hub.adapter.format(&case.format) else {
            continue;
        };
        let mut shapes = vec![format.required(hub, case)];
        if let Some(difference) = hub.adapter.differences.iter().find(|d| d.id == case.id) {
            let gives: serde_json::Value =
                serde_json::from_str(difference.gives).unwrap_or_default();
            let mut stated = case.clone();
            stated.refused = gives.get("refused").and_then(|r| r.as_object().cloned());
            stated.accepted = gives.get("accepted").cloned();
            stated.written = gives
                .get("written")
                .and_then(|w| super::json::text_of(w).ok());
            shapes.push(format.required(hub, &stated));
        }
        for shape in shapes {
            for (name, times) in shape {
                *out.entry(name).or_default() += times;
            }
        }
    }
    out
}

/// What the adapter leaves unset or unasked, each a line a reader of the run can check: first,
/// under `NOT HELD`, what no reader can hold, for the port's assessor to read against the hub's
/// README and its capability declarations.
pub fn notes(hub: &Hub, line: &Line) -> Vec<String> {
    let adapter = hub.adapter;
    let mut claimed: Vec<String> = Vec::new();
    for (heading, section) in &adapter.sections {
        if let Section::Nothing(why) = section {
            claimed.push(format!("NOT HELD: the section {heading}: {why}"));
        }
    }
    for (name, times) in &line.asked {
        let unheld = ["held by no value: ", "held by no format: ", "declined by "]
            .iter()
            .any(|w| name.contains(w));
        if unheld {
            claimed.push(format!("NOT HELD: {name}, {times} times"));
        } else if let Some((at, (end, _))) = NOTES
            .iter()
            .enumerate()
            .find(|(_, (end, unheld))| *unheld && name.ends_with(end))
        {
            let format = &name[..name.len() - end.len()];
            let of = |at: usize| {
                line.asked
                    .get(&format!("{format}{}", NOTES[at].0))
                    .copied()
                    .unwrap_or(0)
            };
            claimed.push(match at {
                1 | 4 => {
                    let asked = if at == 1 { "read" } else { "write" };
                    format!(
                        "NOT HELD: {name}, {times} times, of {} refusals of a {asked}; {} by an \
                         altered {asked}, and {} with nothing to alter",
                        times + of(at - 1) + of(at + 1),
                        of(at - 1),
                        of(at + 1),
                    )
                }
                _ => format!("NOT HELD: {name}, {times} times"),
            });
        }
    }
    for f in &adapter.formats {
        claimed.extend(
            f.notes()
                .into_iter()
                .filter(|n| n.starts_with("NOT HELD: ")),
        );
    }
    for (ty, members) in &adapter.value_members {
        for (name, member) in *members {
            if let super::adapter::Member::Unasked(why) = member {
                claimed.push(format!(
                    "NOT HELD: the member {ty}::{name} of a value a read answers is not asked: \
                     {why}"
                ));
            }
        }
    }
    for (name, why) in &adapter.debug_by_hand {
        claimed.push(format!(
            "NOT HELD: the Debug of {name} is written by hand, so no hold reaches a field it \
             leaves out: {why}"
        ));
    }
    for name in &super::surface::surface(adapter.source).shared_exports {
        claimed.push(format!(
            "NOT HELD: two files of the crate export the name {name}, and the exports are held \
             by name, not by module path: what the run asks of one it counts of each"
        ));
    }
    claimed.push(
        "NOT HELD: a field of a type of another crate within a refusal is read through its own \
         Debug, which the reader does not hold derived"
            .to_string(),
    );
    claimed.push(
        "NOT HELD: a run of three octets or more that the input and a refusal's words share is \
         held through an ask of the input with the run moved; a run of no digit or letter, and \
         one whose every move changes the refusal, is the crate's own or the input's untold, and \
         is counted"
            .to_string(),
    );
    let mut out = Vec::new();
    if !claimed.is_empty() {
        out.push(format!(
            "NOT HELD: {} claims of the adapter and questions the run could not hold; an \
             assessor reads each against the hub's README and its capability declarations:",
            claimed.len()
        ));
        out.extend(claimed);
    }
    for (name, why) in &adapter.declared {
        let answer = if ANSWERS.contains(name) {
            ", a capability of an answer"
        } else {
            ""
        };
        out.push(format!("declared {name}{answer}: {why}"));
    }
    for f in &adapter.formats {
        out.extend(
            f.notes()
                .into_iter()
                .filter(|n| !n.starts_with("NOT HELD: ")),
        );
    }
    for (name, why) in &adapter.set_aside {
        out.push(format!("the item {name} is set aside: {why}"));
    }
    for (key, heading) in &adapter.untabled {
        out.push(format!("the {key} is stated in prose, under {heading}"));
    }
    for (format, name, why) in &adapter.uncased {
        out.push(format!("{format}: no case states {name}: {why}"));
    }
    if let Some(readme) = &hub.readme {
        for (reason, why) in &readme.no_case {
            out.push(format!("the writer's reason {reason} has no case: {why}"));
        }
    }
    for (heading, section) in &adapter.sections {
        if let Section::Asked(asked) = section {
            let asked: Vec<String> = asked
                .iter()
                .map(|(n, t)| format!("{n} {t} times"))
                .collect();
            out.push(format!(
                "the section {heading} is asked through {}",
                asked.join(", ")
            ));
        }
    }
    for (note, test) in &adapter.port_tests {
        out.push(format!("the port's own test {test} holds {note}"));
    }
    out
}
