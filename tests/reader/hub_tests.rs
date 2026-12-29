//! The tests of the hub that every port runs, by its adapter. Each shows a hold of the reader
//! failing where the port, the suite or the adapter is planted wrong; `own_tests` shows each
//! hold's plant passing where the hold is turned off.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::adapter::{Adapter, Answer, Counts, Difference, Kind, Port, Section, TOKEN, Unit};
use super::made_up::{self, MadeUpHub};
use super::readme::{BEGIN, END};
use super::run::{self, Line};
use super::runner::{Run, Test};
use super::suite::{Hub, Plant, Reach, hub_root, hub_root_of, open_hub, open_hub_at, skipped_by};
use super::tool::{self, TempDir, copy_dir, copy_suite, git};

/// Every test of the hub, by its name.
pub const TESTS: [Test; 18] = [
    // The longest first, so that the others run beside it.
    hub(
        "each_hold_turned_off_lets_a_plant_pass",
        super::mutants::each_hold_turned_off_lets_a_plant_pass,
    ),
    hub("the_suite_passes", the_suite_passes),
    hub("the_line_states_every_figure", the_line_states_every_figure),
    hub(
        "a_checkout_at_another_commit_or_none_is_a_fault",
        a_checkout_at_another_commit_or_none_is_a_fault,
    ),
    hub(
        "a_checkout_changed_from_its_commit_is_a_fault",
        a_checkout_changed_from_its_commit_is_a_fault,
    ),
    hub(
        "the_variable_names_another_checkout",
        the_variable_names_another_checkout,
    ),
    hub(
        "each_plant_of_the_hub_s_tool_fails",
        each_plant_of_the_hub_s_tool_fails,
    ),
    hub(
        "the_hub_s_tool_planting_nothing_is_no_plant",
        the_hub_s_tool_planting_nothing_is_no_plant,
    ),
    hub(
        "each_table_of_the_readme_is_held_both_ways",
        each_table_of_the_readme_is_held_both_ways,
    ),
    hub(
        "each_entry_planted_wrong_fails",
        each_entry_planted_wrong_fails,
    ),
    hub(
        "each_figure_of_a_refusal_planted_wrong_fails",
        each_figure_of_a_refusal_planted_wrong_fails,
    ),
    hub(
        "each_write_planted_wrong_fails",
        each_write_planted_wrong_fails,
    ),
    hub("each_entry_left_out_fails", each_entry_left_out_fails),
    hub(
        "a_refusal_from_a_quiet_read_or_a_check_fails",
        a_refusal_from_a_quiet_read_or_a_check_fails,
    ),
    hub(
        "a_ranged_read_past_its_range_fails",
        a_ranged_read_past_its_range_fails,
    ),
    hub(
        "the_figures_of_the_adapter_are_held",
        the_figures_of_the_adapter_are_held,
    ),
    hub(
        "the_figures_are_counted_from_the_cases",
        the_figures_are_counted_from_the_cases,
    ),
    hub(
        "a_difference_where_the_port_answers_as_the_hub_fails",
        a_difference_where_the_port_answers_as_the_hub_fails,
    ),
];

const fn hub(name: &'static str, run: fn(fn() -> Adapter)) -> Test {
    Test {
        name,
        run: Run::Hub(run),
    }
}

/// Every case of the suite that no declaration skips is judged and passes, and the figures of
/// the run are the adapter's.
pub fn the_suite_passes(make: fn() -> Adapter) {
    let adapter = &make();
    let hub = open_hub(adapter);
    let line = run::judged_once(&hub).line.clone();
    println!("{}", line.text());
    if let Some(path) = std::env::var_os("LTR8_WRITE_COUNTS") {
        let grown = run::grown(&adapter.counts, &line);
        if !grown.is_empty() && std::env::var_os("LTR8_COUNTS_MAY_GROW").is_none() {
            panic!(
                "the counts are not written: what the adapter leaves out grew, which \
                 LTR8_COUNTS_MAY_GROW=1 allows: {grown:?}"
            );
        }
        fs::write(path, line.counts_text()).expect("the counts are written");
    }
    if !line.ok() {
        panic!("{}", line.text());
    }
}

/// The line states every figure of the run, and the notes list under one heading of `NOT HELD`
/// every claim the run could not hold, counted.
pub fn the_line_states_every_figure(make: fn() -> Adapter) {
    let adapter = &make();
    let hub = open_hub(adapter);
    let line = run::judged_once(&hub).line.clone();
    let text = line.text();
    let first = text.lines().next().unwrap_or_default();
    let mut wanted = vec![
        format!("the suite of {}:", line.commit),
        format!(" {} files,", line.files),
        format!(" {} cases,", line.cases),
        format!(" {} run,", line.run),
        format!(" {} passed,", line.passed),
        format!(" {} asked nothing by a stated cause,", line.apart),
        format!(" {} failed,", line.failed.len()),
        format!(" {} listed as differences;", line.differences),
        format!("; {} faults", line.faults.len()),
    ];
    for (name, n) in &line.skipped {
        wanted.push(format!("{name} {n}"));
    }
    for want in &wanted {
        assert!(
            first.contains(want.as_str()),
            "the line {first:?} does not state {want:?}"
        );
    }
    assert_eq!(line.cases, line.run + line.skipped.values().sum::<u64>());
    assert_eq!(
        line.run,
        line.passed + line.apart + line.failed.len() as u64
    );
    let unheld: Vec<&String> = line
        .notes
        .iter()
        .filter(|n| n.starts_with("NOT HELD: "))
        .collect();
    if let Some(head) = unheld.first() {
        let count = format!("NOT HELD: {} claims", unheld.len() - 1);
        assert!(
            head.starts_with(&count),
            "the heading {head:?} counts not {}",
            unheld.len() - 1
        );
        let at = line
            .notes
            .iter()
            .position(|n| n == *head)
            .unwrap_or_default();
        for (i, note) in line.notes.iter().enumerate() {
            let under = i > at && i < at + unheld.len();
            assert_eq!(
                note.starts_with("NOT HELD: "),
                under || i == at,
                "{note} is out of place"
            );
        }
    }
}

fn faults_of(hub: &Hub) -> Vec<String> {
    let line = run::run(hub, true);
    let mut out = line.faults.clone();
    out.extend(line.failed.keys().map(|id| format!("{id} failed")));
    out
}

/// A copy of the suite at no commit of git, and one at another commit than the pin, are each a
/// fault of the run, and skip nothing.
pub fn a_checkout_at_another_commit_or_none_is_a_fault(make: fn() -> Adapter) {
    let adapter = &make();
    let root = hub_root(adapter);
    let copy = copy_suite(&root, "no-commit");
    let hub = open_hub_at(adapter, &copy.path, Plant::default(), None);
    assert!(
        hub.faults
            .iter()
            .any(|f| f.contains("is at no commit of git")),
        "a copy at no commit gave {:?}",
        hub.faults
    );
    git(&copy.path, &["init", "-q"]).expect("a repository");
    git(&copy.path, &["add", "-A"]).expect("the files added");
    git(&copy.path, &["commit", "-q", "-m", "another"]).expect("a commit");
    let hub = open_hub_at(adapter, &copy.path, Plant::default(), None);
    assert!(
        hub.faults.iter().any(|f| f.contains(", and the pin is ")),
        "a checkout at another commit gave {:?}",
        hub.faults
    );
    // The fault is the run's, and skips nothing: every case no declaration skips is judged, of
    // the first family, which fails for the fault the line carries.
    let judged = hub
        .cases()
        .filter(|c| skipped_by(&hub, c).is_none())
        .count() as u64;
    assert_eq!(judged, adapter.counts.run, "the run skipped its cases");
    let first = hub
        .cases()
        .position(|c| skipped_by(&hub, c).is_none())
        .expect("a case judged");
    let line = run::run_some(&hub, &[first]);
    assert!(
        !line.ok() && line.run == 1,
        "the run skipped its cases: {}",
        line.text()
    );
}

/// A checkout at the pin whose suite was changed after it was fetched is a fault of the run.
pub fn a_checkout_changed_from_its_commit_is_a_fault(make: fn() -> Adapter) {
    let adapter = &make();
    let root = hub_root(adapter);
    let copy = TempDir::new("changed");
    copy_dir(&root, &copy.path);
    let hub = open_hub_at(adapter, &copy.path, Plant::default(), None);
    assert!(
        hub.faults.is_empty(),
        "a whole copy of the checkout gave {:?}",
        hub.faults
    );
    let readme = copy.path.join("conformance/cases/README.md");
    let mut text = fs::read_to_string(&readme).expect("the README");
    text.push('\n');
    fs::write(&readme, text).expect("the README written");
    let hub = open_hub_at(adapter, &copy.path, Plant::default(), None);
    assert!(
        hub.faults
            .iter()
            .any(|f| f.contains("differs from its commit")),
        "a changed checkout gave {:?}",
        hub.faults
    );
    // A change git is told to take as unchanged, which `git status` does not show.
    let hidden = TempDir::new("hidden");
    copy_dir(&root, &hidden.path);
    let readme = hidden.path.join("conformance/cases/README.md");
    let mut text = fs::read_to_string(&readme).expect("the README");
    text.push('\n');
    fs::write(&readme, text).expect("the README written");
    git(
        &hidden.path,
        &[
            "update-index",
            "--assume-unchanged",
            "conformance/cases/README.md",
        ],
    )
    .expect("the change hidden");
    let shown = git(
        &hidden.path,
        &["status", "--porcelain", "--", "conformance"],
    )
    .unwrap_or_default();
    assert!(
        shown.trim().is_empty(),
        "git shows the hidden change: {shown}"
    );
    let hub = open_hub_at(adapter, &hidden.path, Plant::default(), None);
    assert!(
        hub.faults
            .iter()
            .any(|f| f.contains("differs from its commit")),
        "a change hidden from git status gave {:?}",
        hub.faults
    );
    // A case file deleted, which `skip-worktree` hides from `git status`.
    let deleted = TempDir::new("deleted");
    copy_dir(&root, &deleted.path);
    let file = fs::read_dir(deleted.path.join("conformance/cases"))
        .expect("the suite")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .min()
        .expect("a case file");
    let path = format!("conformance/cases/{file}");
    git(&deleted.path, &["update-index", "--skip-worktree", &path]).expect("the file hidden");
    fs::remove_file(deleted.path.join(&path)).expect("the file deleted");
    let shown = git(
        &deleted.path,
        &["status", "--porcelain", "--", "conformance"],
    )
    .unwrap_or_default();
    assert!(
        shown.trim().is_empty(),
        "git shows the hidden deletion: {shown}"
    );
    let hub = open_hub_at(adapter, &deleted.path, Plant::default(), None);
    assert!(
        hub.faults
            .iter()
            .any(|f| f.contains("differs from its commit")),
        "a deletion hidden from git status gave {:?}",
        hub.faults
    );
    // A file added to the suite.
    let added = TempDir::new("added");
    copy_dir(&root, &added.path);
    fs::write(added.path.join("conformance/cases/planted.json"), "{}\n").expect("a file added");
    let hub = open_hub_at(adapter, &added.path, Plant::default(), None);
    assert!(
        hub.faults
            .iter()
            .any(|f| f.contains("differs from its commit")),
        "a file added gave {:?}",
        hub.faults
    );
}

/// The adapter's variable names another checkout, which is then the one read; and with none the
/// fetched one is read.
pub fn the_variable_names_another_checkout(make: fn() -> Adapter) {
    let adapter = &make();
    let elsewhere = TempDir::new("elsewhere");
    let named = hub_root_of(adapter, Some(elsewhere.path.clone().into_os_string()));
    assert_eq!(named, elsewhere.path);
    let fetched = hub_root_of(adapter, None);
    assert!(
        fetched.ends_with(Path::new(".references/hubs").join(adapter.hub)),
        "the fetched checkout is {}",
        fetched.display()
    );
    let hub = open_hub_at(adapter, &elsewhere.path, Plant::default(), None);
    assert!(!hub.faults.is_empty(), "an empty checkout gave no fault");
}

/// The line of the file of a case, by its id.
fn line_of<'t>(text: &'t str, id: &str) -> Option<(usize, &'t str)> {
    let head = format!("{{\"id\": \"{id}\",");
    text.split('\n')
        .enumerate()
        .find(|(_, l)| l.starts_with(&head))
}

/// What a note of the hub's tool names: a file of the suite and, of a case, its id.
fn named_by(note: &str, files: &BTreeSet<String>) -> (Option<String>, Option<String>) {
    let first = note.split(": ").next().unwrap_or(note);
    if files.contains(first) {
        return (Some(first.to_string()), None);
    }
    let id = first.to_string();
    let file = files
        .iter()
        .find(|f| id.starts_with(&format!("{}.", f.trim_end_matches(".json"))))
        .cloned();
    (file, Some(id))
}

/// What the hub's tool planted in a suite, each run through the reader: the plants a run failed,
/// those of a case the port skips, those the reader passed, and the tool's notes that it planted
/// nothing of a kind.
pub struct ToolPlants {
    pub held: usize,
    pub unproved: Vec<String>,
    pub failed: Vec<String>,
    pub none: Vec<String>,
}

/// Each plant the hub's tool makes in the suite at `root`, run through the reader by `adapter`.
pub fn tool_plants(adapter: &Adapter, root: &Path) -> ToolPlants {
    let root = root.to_path_buf();
    let original = open_hub_at(adapter, &root, Plant::default(), None);
    let ids: BTreeSet<&str> = original.cases().map(|c| c.id.as_str()).collect();
    let cases = root.join("conformance/cases");
    let files: BTreeSet<String> = fs::read_dir(&cases)
        .expect("the suite")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let mut unproved = Vec::new();
    let mut failed = Vec::new();
    let mut none = Vec::new();
    let mut held = 0;
    for kind in ["answer", "layout", "write"] {
        let planted = TempDir::new(kind);
        let notes = tool::plant(&root, kind, &planted.path).unwrap_or_else(|e| panic!("{e}"));
        if notes.is_empty() {
            println!("the hub's tool plants nothing of the kind {kind} in this suite");
        }
        for note in notes {
            if note.starts_with("the suite: ") {
                // The tool's note that it planted nothing of the kind: no plant to fail.
                none.push(format!("{kind}: {note}"));
                continue;
            }
            let (file, id) = named_by(&note, &files);
            let Some(file) = file else {
                failed.push(format!(
                    "{kind}: the note {note:?} names no file of the suite"
                ));
                continue;
            };
            let skipped = id
                .as_ref()
                .and_then(|id| original.cases().find(|c| &c.id == id));
            if let Some(case) = skipped.filter(|c| skipped_by(&original, c).is_some()) {
                unproved.push(format!("{kind}: {note}: the port skips {}", case.id));
                continue;
            }
            let copy = copy_suite(&root, "one-plant");
            let from = planted.path.join("conformance/cases").join(&file);
            let into = copy.path.join("conformance/cases").join(&file);
            let planted_text = fs::read_to_string(&from).unwrap_or_default();
            let text = fs::read_to_string(&into).unwrap_or_default();
            let one = match &id {
                Some(id) if planted_text.split('\n').count() == text.split('\n').count() => {
                    match (line_of(&text, id), line_of(&planted_text, id)) {
                        (Some((at, _)), Some((_, line))) => {
                            let mut lines: Vec<&str> = text.split('\n').collect();
                            lines[at] = line;
                            lines.join("\n")
                        }
                        _ => planted_text.clone(),
                    }
                }
                _ => planted_text.clone(),
            };
            if one == text {
                failed.push(format!(
                    "{kind}: {note}: the plant changed nothing of {file}"
                ));
                continue;
            }
            fs::write(&into, one).expect("the plant written");
            let hub = open_hub_at(adapter, &copy.path, Plant::default(), Some(&root));
            // The run names the plant: the case planted and no other, or, of a plant of a file
            // or of the README, that file or a case the note names.
            let named: Vec<String> = note
                .split([' ', ',', ':', '(', ')'])
                .filter(|w| ids.contains(*w))
                .map(str::to_string)
                .collect();
            let names = |words: &String| match &id {
                Some(id) => words.contains(id.as_str()),
                None => words.contains(file.as_str()) || named.iter().any(|n| words.contains(n)),
            };
            let places: Vec<usize> = hub
                .families
                .iter()
                .flat_map(|f| f.cases.iter().map(move |c| (f, c)))
                .enumerate()
                .filter(|(_, (f, _))| f.name == file)
                .map(|(at, _)| at)
                .collect();
            let line = run::run_some(&hub, &places);
            let failing: BTreeSet<&String> = line.failed.keys().collect();
            let held_here = hub.faults.iter().any(names)
                || (id.is_none() && file == "README.md" && !hub.faults.is_empty())
                || line.faults.iter().any(names)
                || match &id {
                    Some(id) => failing == BTreeSet::from([id]),
                    None => !failing.is_empty(),
                };
            // A plant that changes which cases a capability marks, and no answer, is named by the
            // README's count of the cases the capability marks, and by no case.
            let by_count = failing.is_empty()
                && line
                    .faults
                    .iter()
                    .chain(&hub.faults)
                    .all(|f| f.starts_with("the capability ") && f.contains(" marks "))
                && !line.faults.is_empty();
            if held_here {
                held += 1;
            } else if by_count {
                unproved.push(format!(
                    "{kind}: {note}: held by the README's count of a capability's cases alone, \
                     which names no case: {:?}",
                    line.faults
                ));
            } else if failing.is_empty() && line.faults.is_empty() && hub.faults.is_empty() {
                failed.push(format!("{kind}: {note}: the run passed"));
            } else {
                failed.push(format!(
                    "{kind}: {note}: the run failed {failing:?} and {:?}, not the plant alone",
                    line.faults
                ));
            }
        }
    }
    ToolPlants {
        held,
        unproved,
        failed,
        none,
    }
}

/// Each plant of the hub's tool, of each of its three kinds, alone in a copy of the suite that
/// carries the pin, fails the run: a fault, or the case it changed failed. A plant of a case the
/// port skips proves nothing, and is reported as not proved.
pub fn each_plant_of_the_hub_s_tool_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let planted = tool_plants(adapter, &hub_root(adapter));
    for note in &planted.none {
        println!("the hub's tool planted nothing: {note}");
    }
    for note in &planted.unproved {
        println!("not proved: {note}");
    }
    assert!(
        planted.failed.is_empty(),
        "plants of the hub's tool the reader passed: {:#?}",
        planted.failed
    );
    assert!(planted.held > 0, "no plant of the hub's tool was held");
}

/// The hub's tool, run on a made-up hub of no write, plants faults of answers and of the layout
/// that the reader fails, and says it plants no write, which is no plant: the tool's note is told
/// from a plant, and a hub of no write is no fault.
pub fn the_hub_s_tool_planting_nothing_is_no_plant(make: fn() -> Adapter) {
    let tool = hub_root(&make()).join("conformance/tools/ltr8cases.py");
    let hub = MadeUpHub::with_tool(None, Some(&tool));
    let adapter = made_up::adapter(&hub, Unit::Utf16);
    let planted = tool_plants(&adapter, &hub.root());
    assert!(
        planted.failed.is_empty(),
        "plants of the hub's tool in the made-up hub the reader passed: {:#?}",
        planted.failed
    );
    assert!(planted.held > 0, "no plant of the made-up hub was held");
    assert!(
        planted
            .none
            .iter()
            .any(|n| n.starts_with("write: the suite: ")),
        "the tool's note of no write was not told from a plant: {:?}",
        planted.none
    );
}

/// A table of the README's lines outside the contract: its section, its rows' line numbers, and
/// its header's cells.
fn tables_outside(text: &str) -> Vec<(String, Vec<usize>, Vec<String>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut inside = false;
    let mut heading = String::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim() == BEGIN {
            inside = true;
        } else if line.trim() == END {
            inside = false;
        } else if let Some(h) = line.strip_prefix("## ") {
            heading = h.to_string();
        }
        // A table's rule is `|---|` or `| --- |`, as the README's reader takes either.
        let rule = |l: &str| {
            l.starts_with('|') && l.contains('-') && l.chars().all(|c| "|-: ".contains(c))
        };
        let header = line.starts_with('|') && lines.get(at + 1).is_some_and(|l| rule(l));
        if !inside && header {
            let cells: Vec<String> = line
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            let mut rows = Vec::new();
            let mut row = at + 2;
            while lines.get(row).is_some_and(|l| l.starts_with('|')) {
                rows.push(row);
                row += 1;
            }
            out.push((heading.clone(), rows, cells));
            at = row;
            continue;
        }
        at += 1;
    }
    out
}

/// The names in backquotes of a row's first cell.
fn names_in_row(line: &str) -> Vec<String> {
    super::readme::names_in(
        super::readme::cells_of(line)
            .first()
            .map_or("", |c| c.as_str()),
    )
}

/// The README planted in a copy, and whether the reader finds a fault of it.
fn readme_planted(adapter: &Adapter, root: &Path, text: &str) -> Vec<String> {
    let copy = copy_suite(root, "readme");
    fs::write(copy.path.join("conformance/cases/README.md"), text).expect("the README written");
    let hub = open_hub_at(adapter, &copy.path, Plant::default(), Some(root));
    if !hub.faults.is_empty() {
        return hub.faults.clone();
    }
    faults_of(&hub)
}

/// A figure of a cell moved by one, keeping its layout: `1,481` to `1,482`.
fn moved_figure(cell: &str) -> Option<String> {
    let digits: String = cell.chars().filter(char::is_ascii_digit).collect();
    let n: u64 = digits.parse().ok()?;
    let more = (n + 1).to_string();
    if cell.contains(',') {
        let mut out = String::new();
        for (i, c) in more.chars().enumerate() {
            if i > 0 && (more.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        Some(out)
    } else {
        Some(more)
    }
}

/// A row with the figure of one of its cells moved by one.
fn row_moved(line: &str, column: usize) -> Option<String> {
    let mut cells: Vec<String> = line
        .trim_matches('|')
        .split('|')
        .map(str::to_string)
        .collect();
    let moved = moved_figure(cells.get(column)?)?;
    cells[column] = format!(" {moved} ");
    Some(format!("|{}|", cells.join("|")))
}

/// The README's plants, each a fault the reader must find, by what it changed: of each table the
/// reader reads, the name of its first row changed, a row whose names no other row gives dropped,
/// and a figure of its first row moved by one (and the total with it, of the families); the
/// families' total alone moved by one; and the contract's version changed. A table the reader
/// reads not is of a section the adapter states. Beside them, the plants a reader may pass where
/// the README states a name again elsewhere: a first row dropped, a row given another's formats,
/// and a row of one format fewer, which the mutants try.
pub fn readme_plants(text: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut mutants = Vec::new();
    let with = |at: usize, line: &str| {
        let mut planted: Vec<&str> = lines.clone();
        planted[at] = line;
        planted.join("\n")
    };
    let kinds = [
        "Format",
        "Reason",
        "Option",
        "Constraint",
        "Refusal",
        "Capability",
        "Family",
    ];
    for (heading, rows, header) in tables_outside(text) {
        let read = header.iter().any(|h| kinds.contains(&h.as_str()))
            || header
                .first()
                .is_some_and(|h| h.starts_with("`max_length` of"));
        let Some(&first) = rows.first().filter(|_| read) else {
            continue;
        };
        let row = lines[first];
        let name = row.split('`').nth(1).unwrap_or_default();
        let renamed = row.replacen(&format!("`{name}`"), "`planted_name`", 1);
        out.push((
            format!("the name {name} of a row of a table of {heading} changed"),
            with(first, &renamed),
        ));
        let unique = rows.iter().copied().find(|r| {
            let names = names_in_row(lines[*r]);
            !lines[*r].starts_with("| Total")
                && !names.is_empty()
                && names.iter().all(|n| {
                    lines.iter().enumerate().all(|(i, l)| {
                        i == *r || !l.starts_with('|') || !names_in_row(l).contains(n)
                    })
                })
        });
        if let Some(at) = unique {
            let mut planted: Vec<&str> = lines.clone();
            planted.remove(at);
            out.push((
                format!("a row of a table of {heading} dropped: {}", lines[at]),
                planted.join("\n"),
            ));
        }
        // Plants a reader may pass, where the README states the name again elsewhere, which the
        // mutants try alone.
        if unique != Some(first) && !row.starts_with("| Total") {
            let mut planted: Vec<&str> = lines.clone();
            planted.remove(first);
            mutants.push((
                format!("the first row of a table of {heading} dropped: {row}"),
                planted.join("\n"),
            ));
        }
        let of = header.iter().enumerate().position(|(at, h)| {
            at > 0 && ["Of", "Format", "Formats", "Reads"].contains(&h.as_str())
        });
        let cells = |line: &str| -> Vec<String> {
            line.trim_matches('|')
                .split('|')
                .map(str::to_string)
                .collect()
        };
        let mover = unique.unwrap_or(first);
        if let Some(of) = of {
            let mine = cells(lines[mover]).get(of).cloned().unwrap_or_default();
            let other = rows
                .iter()
                .map(|r| cells(lines[*r]).get(of).cloned().unwrap_or_default())
                .find(|c| c.trim() != mine.trim() && c.contains('`'));
            if let Some(other) = other {
                let mut moved = cells(lines[mover]);
                moved[of] = other;
                let moved = format!("|{}|", moved.join("|"));
                mutants.push((
                    format!("a row of a table of {heading} given another's formats"),
                    with(mover, &moved),
                ));
            }
            for at in rows.iter().copied() {
                let mut each = cells(lines[at]);
                let Some(cell) = each.get(of).cloned() else {
                    continue;
                };
                let Some(cut) = cell.rfind(", `") else {
                    continue;
                };
                each[of] = format!("{} ", &cell[..cut]);
                let fewer = format!("|{}|", each.join("|"));
                mutants.push((
                    format!("a row of a table of {heading} of one format fewer"),
                    with(at, &fewer),
                ));
                break;
            }
        }
        if header.first().is_some_and(|h| h == "Capability") {
            let added = format!("{row}\n| `planted_capability` | 0 | it plants |");
            out.push((
                format!("a row of 0 cases added to the table of {heading}"),
                with(first, &added),
            ));
        }
        let total = rows
            .iter()
            .copied()
            .find(|r| lines[*r].starts_with("| Total"));
        let column = header.iter().position(|h| h == "Cases" || h == "Ceiling");
        if let Some(moved) = column.and_then(|c| row_moved(row, c)) {
            let mut planted: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
            planted[first] = moved;
            if let (Some(total), "Family") = (total, header[0].as_str()) {
                planted[total] = row_moved(lines[total], 1).unwrap_or_default();
            }
            out.push((
                format!("a figure of a table of {heading} moved by one"),
                planted.join("\n"),
            ));
        }
        if let (Some(total), "Family") = (total, header[0].as_str()) {
            if let Some(moved) = row_moved(lines[total], 1) {
                out.push((
                    "the total of the families moved by one".into(),
                    with(total, &moved),
                ));
            }
        }
    }
    if let Some(at) = lines
        .iter()
        .position(|l| l.starts_with("The cases are written to version "))
    {
        let version = "The cases are written to version 9 of the case format.";
        out.push((
            "the version of the contract changed".into(),
            with(at, version),
        ));
    }
    (out, mutants)
}

/// Each plant of the README the reader reads gives a fault, of every table it reads.
pub fn each_table_of_the_readme_is_held_both_ways(make: fn() -> Adapter) {
    let adapter = &make();
    let root = hub_root(adapter);
    let text = fs::read_to_string(root.join("conformance/cases/README.md")).expect("the README");
    let (plants, _) = readme_plants(&text);
    let mut passed = Vec::new();
    for (what, planted) in &plants {
        if readme_planted(adapter, &root, planted).is_empty() {
            passed.push(what.clone());
        }
    }
    for want in ["dropped", "changed", "moved by one", "the version"] {
        assert!(
            plants.iter().any(|(w, _)| w.contains(want)),
            "no plant of the README {want}"
        );
    }
    assert!(
        passed.is_empty(),
        "plants of the README the reader passed: {passed:#?}"
    );
}

/// Each name the reader tallies, with the cases that ask it, from one run.
fn asked_by(hub: &Hub) -> BTreeMap<String, Vec<usize>> {
    run::judged_once(hub).asked.clone()
}

/// Whether a plant fails one of the cases given, judging them in turn until one does.
fn fails_some(hub: &Hub, cases: &[usize]) -> bool {
    let all: Vec<_> = hub.cases().collect();
    cases
        .iter()
        .any(|at| !run::judged(hub, all[*at]).is_empty())
}

type Wrong = fn(&mut Answer) -> bool;

/// The plants of an answer: each answers whether it changed the answer it was given.
const ANSWER_PLANTS: [(&str, Wrong); 1] = [("the answer changed", |answer| {
    *answer = match answer.clone() {
        Answer::Value(v) => Answer::Value(Value::Array(vec![Value::from("planted"), v])),
        Answer::Refused(_) => Answer::Value(Value::from("planted")),
        Answer::Absent => Answer::Value(Value::Null),
        Answer::Bool(b) => Answer::Bool(!b),
        Answer::Borrowed { same, shown } => Answer::Borrowed { same: !same, shown },
        Answer::Called { answer, mut calls } => match answer {
            Some(Ok(token)) => Answer::Called {
                answer: Some(Ok(token + 1)),
                calls,
            },
            Some(Err(_)) | None => {
                calls.push(Value::from("planted"));
                Answer::Called {
                    answer: Some(Ok(TOKEN)),
                    calls,
                }
            }
        },
    };
    true
})];

fn plant_answers(hub: &mut Hub, name: &str, wrong: Wrong) {
    let name = name.to_string();
    hub.plant = Plant {
        answer: Some(Box::new(move |tallied, answer| {
            if tallied == name {
                wrong(answer);
            }
        })),
        ..Plant::default()
    };
}

/// The names of the tally that are the questions of an entry point, and not the reader's own.
fn entries<'a>(
    adapter: &Adapter,
    asked: &'a BTreeMap<String, Vec<usize>>,
) -> Vec<(&'a String, &'a Vec<usize>)> {
    // The standard format's question, by the name the adapter states it by.
    let standards: Vec<String> = adapter
        .formats
        .iter()
        .filter_map(|f| f.standard_name().map(|s| format!("{}: {s}", f.name())))
        .collect();
    let own = [
        ": make",
        ": rebuilt from its accessors",
        ": read again",
        ": read again, nothing read",
        ": written past the ceiling",
    ];
    asked
        .iter()
        .filter(|(n, _)| !own.iter().any(|o| n.ends_with(o)))
        .filter(|(n, _)| !standards.contains(n))
        .filter(|(n, _)| {
            !["held by no ", "declined by "]
                .iter()
                .any(|w| n.contains(w))
        })
        .filter(|(n, _)| {
            !n.contains("(String")
                && !n.contains("(Vec<u8>")
                && !n.contains(", String")
                && !n.contains(", Vec<u8>")
        })
        .collect()
}

/// Each entry point's answer, planted wrong in turn, fails a case that asks it: every read in
/// every form, every check, the standard format and the read back.
pub fn each_entry_planted_wrong_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let asked = asked_by(&hub);
    let mut passed = Vec::new();
    let mut held = 0;
    for (name, cases) in entries(adapter, &asked) {
        for (what, wrong) in ANSWER_PLANTS {
            plant_answers(&mut hub, name, wrong);
            if fails_some(&hub, cases) {
                held += 1;
            } else {
                passed.push(format!("{name}: {what}"));
            }
        }
    }
    println!("{held} entry points planted wrong, each failed");
    assert!(
        passed.is_empty(),
        "entry points planted wrong that passed: {passed:#?}"
    );
}

/// The plants of a refusal's figures, each of a hold of its own.
/// A count moved to `to` of what it was, in the refusal's figure, its field and its words alike,
/// so that only the figure's own hold can tell it.
fn count_to(p: &mut Port, to: Option<u64>) {
    let was = p.said.count.map(|c| c.to_string());
    p.said.count = to;
    let now = to.map(|c| c.to_string());
    p.fields
        .retain(|(name, value)| name != "count" || Some(value) != was.as_ref());
    if let Some(now) = &now {
        p.fields.push(("count".into(), now.clone()));
    }
    if let (Some(was), Some(now)) = (&was, &now) {
        for words in [&mut p.display, &mut p.debug, &mut p.pretty] {
            *words = words.replace(was.as_str(), now);
        }
    }
}

/// An index moved to `to`, in the refusal's figure, its field and its words alike.
fn index_to(p: &mut Port, to: Option<usize>) {
    let was = p.said.index.map(|i| i.to_string());
    p.said.index = to;
    let now = to.map(|i| i.to_string());
    p.fields
        .retain(|(name, value)| name != "index" || Some(value) != was.as_ref());
    if let Some(now) = &now {
        p.fields.push(("index".into(), now.clone()));
    }
    if let (Some(was), Some(now)) = (&was, &now) {
        for words in [&mut p.display, &mut p.debug, &mut p.pretty] {
            *words = words.replace(was.as_str(), now);
        }
    }
}

/// A bound moved, a number in its figure, its field and its words alike.
fn bound_to(p: &mut Port, to: Option<Value>) {
    let was = p.said.bound.as_ref().map(Value::to_string);
    p.said.bound = to.clone();
    let now = to.as_ref().map(Value::to_string);
    p.fields
        .retain(|(name, value)| name != "bound" || Some(value) != was.as_ref());
    if let Some(now) = &now {
        p.fields.push(("bound".into(), now.clone()));
    }
    if let (Some(was), Some(now)) = (&was, &now) {
        for words in [&mut p.display, &mut p.debug, &mut p.pretty] {
            *words = words.replace(was.as_str(), now);
        }
    }
}

/// Each plant of a figure of a refusal, each one-sided, so that a hold of one side alone fails.
const REFUSAL_PLANTS: [(&str, fn(&mut Port)); 20] = [
    ("the kind", |p| {
        p.said.kind = if p.said.kind == Kind::Syntax {
            Kind::Constraint
        } else {
            Kind::Syntax
        }
    }),
    ("the name", |p| p.said.name.push_str("_PLANTED")),
    ("the index moved up, and its field and words", |p| {
        let to = p.said.index.map(|i| i + 1);
        if to.is_some() {
            index_to(p, to);
        }
    }),
    ("the index moved down, and its field and words", |p| {
        let to = p.said.index.filter(|i| *i > 0).map(|i| i - 1);
        if to.is_some() {
            index_to(p, to);
        }
    }),
    ("an index added where none is, and its field", |p| {
        if p.said.index.is_none() {
            index_to(p, Some(0));
        }
    }),
    ("an index taken, and its field", |p| {
        if p.said.index.is_some() {
            index_to(p, None);
        }
    }),
    ("the count moved up, and its field and words", |p| {
        let to = p.said.count.map(|c| c + 1);
        if to.is_some() {
            count_to(p, to);
        }
    }),
    ("the count moved down, and its field and words", |p| {
        let to = p.said.count.map(|c| c.saturating_sub(1));
        if to.is_some() {
            count_to(p, to);
        }
    }),
    ("the count set to the bound it names, and its field", |p| {
        let to = p.said.bound.as_ref().and_then(Value::as_u64);
        if p.said.count.is_some() && to.is_some() {
            count_to(p, to);
        }
    }),
    ("a count added where none is, and its field", |p| {
        if p.said.count.is_none() {
            count_to(p, Some(7));
        }
    }),
    ("a count taken, and its field", |p| {
        if p.said.count.is_some() {
            count_to(p, None);
        }
    }),
    ("the bound moved, and its field and words", |p| {
        let to = p.said.bound.as_ref().and_then(Value::as_u64).map(|b| b + 1);
        match to {
            Some(to) => bound_to(p, Some(Value::from(to))),
            None if p.said.bound.is_some() => p.said.bound = Some(Value::from("planted")),
            None => {}
        }
    }),
    ("the bound of a length taken, and its field", |p| {
        if p.said.name.ends_with("_length") && p.said.bound.is_some() {
            bound_to(p, None);
        }
    }),
    ("a count that breaks no length, and its field", |p| {
        let bound = p.said.bound.as_ref().and_then(Value::as_u64);
        if p.said.name.ends_with("_length") && p.said.count.is_some() && bound.is_some() {
            count_to(p, bound);
        }
    }),
    ("a bound added where none is", |p| {
        if p.said.bound.is_none() {
            p.said.bound = Some(Value::from(0));
        }
    }),
    ("a bound taken, and its field", |p| {
        if p.said.bound.is_some() {
            bound_to(p, None);
        }
    }),
    ("another crate's type of the same name", |p| {
        let short = super::adapter::short_type(p.type_name).to_string();
        p.type_name = Box::leak(format!("other_crate::{short}").into_boxed_str());
    }),
    ("the type and variant", |p| p.variant = "Planted".into()),
    ("no source", |p| p.sourceless = false),
    ("the adapter reads the error's fields", |p| {
        p.fields.push(("index".into(), "999999".into()));
        p.fields.push(("count".into(), "999999".into()));
    }),
];

/// Each figure of a refusal, planted wrong in every refusal an entry gives, fails some case: its
/// kind, its name, its index, its count, its bound, its type, its variant, its source, the fields
/// its Debug holds, and text of an input in its message.
pub fn each_figure_of_a_refusal_planted_wrong_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let asked = asked_by(&hub);
    let mut passed = Vec::new();
    // A plant that changes no refusal of the port, as of a length no refusal of it counts, is
    // no plant of it, and is not counted.
    fn planted(wrong: fn(&mut Port), port: &mut Port, changed: &AtomicBool) {
        let words = |p: &Port| {
            (
                p.said.clone(),
                p.variant.clone(),
                p.debug.clone(),
                p.fields.clone(),
            )
        };
        let before = words(port);
        let (type_name, sourceless) = (port.type_name, port.sourceless);
        wrong(port);
        if before != words(port) || type_name != port.type_name || sourceless != port.sourceless {
            changed.store(true, Ordering::Relaxed);
        }
    }
    for (what, wrong) in REFUSAL_PLANTS {
        let changed = Arc::new(AtomicBool::new(false));
        let (on_read, on_write) = (changed.clone(), changed.clone());
        hub.plant = Plant {
            answer: Some(Box::new(move |_, answer| {
                if let Answer::Refused(port) = answer {
                    planted(wrong, port, &on_read);
                }
                if let Answer::Called {
                    answer: Some(Err(port)),
                    ..
                } = answer
                {
                    planted(wrong, port, &on_read);
                }
            })),
            wrote: Some(Box::new(move |_, wrote| {
                if let Err(port) = &mut wrote.answer {
                    planted(wrong, port, &on_write);
                }
            })),
            ..Plant::default()
        };
        let mut cases: Vec<usize> = asked.values().flatten().copied().collect();
        cases.sort_unstable();
        cases.dedup();
        // The run first, which tells whether the plant changed a refusal.
        let failed = fails_some(&hub, &cases);
        if !changed.load(Ordering::Relaxed) {
            println!("NOT HELD: the refusal plant {what:?} changed no refusal of the port");
        } else if !failed {
            passed.push(what);
        }
    }
    let mut cases: Vec<usize> = asked.values().flatten().copied().collect();
    cases.sort_unstable();
    cases.dedup();
    for (what, plant) in [
        (
            "the text of a refusal",
            Plant {
                leak: true,
                ..Plant::default()
            },
        ),
        (
            "the octets of a refusal in hexadecimal",
            Plant {
                leak_hex: true,
                ..Plant::default()
            },
        ),
        (
            "words of a figure of the text",
            Plant {
                words_of_text: true,
                ..Plant::default()
            },
        ),
        (
            "a run of the text in a refusal's words",
            Plant {
                leak_run: true,
                ..Plant::default()
            },
        ),
        (
            "a ranged read's index counted from the larger text's start",
            Plant {
                index_from_buffer: true,
                ..Plant::default()
            },
        ),
    ] {
        hub.plant = plant;
        if !fails_some(&hub, &cases) {
            passed.push(what);
        }
    }
    assert!(
        passed.is_empty(),
        "figures of a refusal planted wrong that passed: {passed:?}"
    );
}

/// The plants of a write, each of a hold of its own.
const WRITE_PLANTS: [(&str, fn(&mut super::adapter::Wrote)); 4] = [
    ("the answer turned", |w| {
        w.answer = match w.answer {
            Ok(()) => Err(Port::planted()),
            Err(_) => Ok(()),
        }
    }),
    ("the text written", |w| {
        if w.answer.is_ok() {
            w.after.push(b'x');
        }
    }),
    ("the sink is kept", |w| w.after = b"planted".to_vec()),
    ("a refused write writes nothing", |w| {
        if w.answer.is_err() {
            w.capacity.1 += 1;
        }
    }),
];

/// Each write into each sink, its answer turned, fails a case that asks it; and in every write,
/// its text, what the sink held and the sink of a refused write, each planted wrong, fail.
/// Where the port has no write, the plants are held on the made-up library's.
pub fn each_write_planted_wrong_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let passed = match write_plants_passed(&mut hub) {
        Some(passed) => passed,
        None => {
            println!("{}", no_write_note(adapter));
            let made = MadeUpHub::new(None);
            let adapter = made_up::adapter(&made, Unit::Utf16);
            let mut hub = open_hub_at(&adapter, &made.root(), Plant::default(), None);
            write_plants_passed(&mut hub).expect("the made-up library's write")
        }
    };
    assert!(
        passed.is_empty(),
        "writes planted wrong that passed: {passed:#?}"
    );
}

/// What the run says where no case asks a write: that the port has none, or which writes the
/// adapter states that no case asks.
pub fn no_write_note(adapter: &Adapter) -> String {
    let stated: Vec<String> = adapter
        .formats
        .iter()
        .flat_map(|f| {
            f.write_names()
                .into_iter()
                .map(|n| format!("{}: {n}", f.name()))
                .collect::<Vec<_>>()
        })
        .collect();
    if stated.is_empty() {
        "NOT HELD: the port has no write, so no write of it is planted; the plants are held on \
         the made-up library's write"
            .to_string()
    } else {
        format!(
            "NOT HELD: the adapter states the writes {}, and no case asks one, so no write of the \
             port is planted; the plants are held on the made-up library's write",
            stated.join(", ")
        )
    }
}

/// The write plants that pass, or none where no write is asked.
pub fn write_plants_passed(hub: &mut Hub) -> Option<Vec<String>> {
    hub.plant = Plant::default();
    let asked = asked_by(hub);
    let writes: Vec<(&String, &Vec<usize>)> = asked
        .iter()
        .filter(|(n, _)| {
            n.contains("(String")
                || n.contains("(Vec<u8>")
                || n.contains(", String")
                || n.contains(", Vec<u8>")
        })
        .collect();
    let mut passed = Vec::new();
    for (name, cases) in &writes {
        let name = name.to_string();
        let tallied = name.clone();
        hub.plant = Plant {
            wrote: Some(Box::new(move |at, wrote| {
                if at == tallied {
                    (WRITE_PLANTS[0].1)(wrote);
                }
            })),
            ..Plant::default()
        };
        if !fails_some(hub, cases) {
            passed.push(format!("{name}: {}", WRITE_PLANTS[0].0));
        }
    }
    let mut all: Vec<usize> = writes.iter().flat_map(|(_, c)| c.iter().copied()).collect();
    all.sort_unstable();
    all.dedup();
    if all.is_empty() {
        return None;
    }
    for (what, wrong) in &WRITE_PLANTS[1..] {
        let wrong = *wrong;
        hub.plant = Plant {
            wrote: Some(Box::new(move |_, wrote| wrong(wrote))),
            ..Plant::default()
        };
        if !fails_some(hub, &all) {
            passed.push(what.to_string());
        }
    }
    Some(passed)
}

/// Each question of the tally, left unasked as an adapter that does not ask it, fails the first
/// case that asks it.
pub fn each_entry_left_out_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let asked = asked_by(&hub);
    let mut passed = Vec::new();
    let questions = asked.iter().filter(|(n, _)| {
        !["held by no ", "declined by "]
            .iter()
            .any(|w| n.contains(w))
    });
    for (name, cases) in questions {
        hub.plant = Plant {
            drop: BTreeSet::from([name.clone()]),
            ..Plant::default()
        };
        if !fails_some(&hub, &cases[..1]) {
            passed.push(name.clone());
        }
    }
    assert!(
        passed.is_empty(),
        "questions left out that passed: {passed:#?}"
    );
}

/// A quiet read, or a check, that answers a refusal in place of its own answer fails: no read of
/// Rust's builds an error where it is asked for none.
/// Where the port has none, the plant is held on the made-up library's.
pub fn a_refusal_from_a_quiet_read_or_a_check_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let (held, passed) = match quiet_plants(adapter, &mut hub) {
        Some(found) => found,
        None => {
            println!(
                "NOT HELD: the port has no quiet read and no check, so none of it is planted; the \
                 plant is held on the made-up library's"
            );
            let made = MadeUpHub::new(None);
            let adapter = made_up::adapter(&made, Unit::Utf16);
            let mut hub = open_hub_at(&adapter, &made.root(), Plant::default(), None);
            quiet_plants(&adapter, &mut hub).expect("the made-up library's quiet read")
        }
    };
    println!("{held} quiet reads and checks answered a refusal, each failed");
    assert!(
        passed.is_empty(),
        "quiet reads and checks that refused and passed: {passed:#?}"
    );
    assert!(held > 0, "no quiet read or check was planted");
}

/// The quiet reads and checks planted and held, and those that passed; or none where the adapter
/// states none. They are picked by the kind of their entry, not by their names.
pub fn quiet_plants(adapter: &Adapter, hub: &mut Hub) -> Option<(usize, Vec<String>)> {
    hub.plant = Plant::default();
    let asked = asked_by(hub);
    let mut passed = Vec::new();
    let mut held = 0;
    let named: BTreeSet<String> = adapter
        .formats
        .iter()
        .flat_map(|f| {
            f.quiet_entries()
                .into_iter()
                .map(|e| format!("{}: {e}(", f.name()))
                .collect::<Vec<_>>()
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    let quiet = entries(adapter, &asked)
        .into_iter()
        .filter(|(n, _)| named.iter().any(|q| n.starts_with(q.as_str())));
    for (name, cases) in quiet {
        let fired = std::rc::Rc::new(std::cell::Cell::new(false));
        let (tallied, seen) = (name.clone(), fired.clone());
        hub.plant = Plant {
            answer: Some(Box::new(move |at, answer| {
                if at != tallied {
                    return;
                }
                match answer {
                    Answer::Absent | Answer::Bool(_) => {
                        *answer = Answer::Refused(Port::planted());
                        seen.set(true);
                    }
                    Answer::Called { answer: quiet, .. } if quiet.is_none() => {
                        *quiet = Some(Err(Port::planted()));
                        seen.set(true);
                    }
                    _ => {}
                }
            })),
            ..Plant::default()
        };
        let all: Vec<_> = hub.cases().collect();
        // The refused cases first, where a quiet read answers nothing.
        let mut cases = cases.clone();
        cases.sort_by_key(|at| all[*at].refused.is_none());
        let mut failed = false;
        for at in &cases {
            failed = !run::judged(hub, all[*at]).is_empty();
            if fired.get() {
                break;
            }
        }
        if failed && fired.get() {
            held += 1;
        } else if fired.get() {
            passed.push(name.clone());
        }
    }
    Some((held, passed))
}

/// A ranged read that reads from the larger text's start, or to its end, fails; and so does a
/// read of octets that checks the octets on one side of its range, which are no UTF-8.
pub fn a_ranged_read_past_its_range_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let asked = asked_by(&hub);
    let ranged: Vec<usize> = asked
        .iter()
        .filter(|(n, _)| n.contains("(a range of "))
        .flat_map(|(_, c)| c.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    for reach in [
        Reach::FromStart,
        Reach::ToEnd,
        Reach::CheckedBefore,
        Reach::CheckedAfter,
    ] {
        hub.plant = Plant {
            reach: Some(reach),
            ..Plant::default()
        };
        assert!(fails_some(&hub, &ranged), "a read {reach:?} passed");
    }
}

/// Each figure the adapter states, moved, is a fault: the cases run, those a declaration skips,
/// a question asked, one left out and one added, and a question of a section.
pub fn the_figures_of_the_adapter_are_held(make: fn() -> Adapter) {
    let adapter = &make();
    let hub = open_hub(adapter);
    let line = run::judged_once(&hub).line.clone();
    assert!(
        run::figure_faults(&adapter.counts, &line).is_empty(),
        "{}",
        line.text()
    );
    let leak = |items: Vec<(&'static str, u64)>| -> &'static [(&'static str, u64)] {
        Box::leak(items.into_boxed_slice())
    };
    let skipped: Vec<(&'static str, u64)> = adapter.counts.skipped.to_vec();
    let asked: Vec<(&'static str, u64)> = adapter.counts.asked.to_vec();
    let mut moved = Vec::new();
    moved.push(Counts {
        run: adapter.counts.run + 1,
        ..adapter.counts.clone()
    });
    let mut l: Vec<(&'static str, u64)> = adapter.counts.left_out.to_vec();
    l.push(("a cause no run gives", 1));
    moved.push(Counts {
        left_out: leak(l),
        ..adapter.counts.clone()
    });
    if let Some((name, n)) = skipped.first() {
        let mut s = skipped.clone();
        s[0] = (name, n + 1);
        moved.push(Counts {
            skipped: leak(s),
            ..adapter.counts.clone()
        });
    }
    if let Some((name, n)) = asked.first() {
        let mut a = asked.clone();
        a[0] = (name, n + 1);
        moved.push(Counts {
            asked: leak(a),
            ..adapter.counts.clone()
        });
        let mut a = asked.clone();
        a.remove(0);
        moved.push(Counts {
            asked: leak(a),
            ..adapter.counts.clone()
        });
        let mut a = asked.clone();
        a.push(("a question no run asks", 1));
        moved.push(Counts {
            asked: leak(a),
            ..adapter.counts.clone()
        });
        let mut a = asked.clone();
        a.push(("a question no run asks", 0));
        moved.push(Counts {
            asked: leak(a),
            ..adapter.counts.clone()
        });
    }
    for counts in &moved {
        assert!(
            !run::figure_faults(counts, &line).is_empty(),
            "the figures {counts:?} were held"
        );
    }
    assert!(
        moved.len() == 7,
        "the adapter states too few figures to move each"
    );
    let mut sections = Vec::new();
    for (heading, section) in &adapter.sections {
        if let Section::Asked(asked) = section {
            let mut a: Vec<(&'static str, u64)> = asked.to_vec();
            a[0].1 += 1;
            sections.push((*heading, Section::Asked(leak(a))));
        }
    }
    let other = Adapter { sections, ..make() };
    if !other.sections.is_empty() {
        assert!(
            !run::section_faults(&other, &line).is_empty(),
            "a moved section was held"
        );
    }
}

/// The figures each case's shape asks, counted from the cases and the adapter's entries alone,
/// are those the run asked.
pub fn the_figures_are_counted_from_the_cases(make: fn() -> Adapter) {
    let adapter = &make();
    let hub = open_hub(adapter);
    let line = run::judged_once(&hub).line.clone();
    let asked: BTreeMap<String, u64> = line
        .asked
        .iter()
        .filter(|(n, _)| !run::run_alone(n))
        .map(|(n, t)| (n.clone(), *t))
        .collect();
    let counted = run::counted(&hub);
    let names: BTreeSet<&String> = asked.keys().chain(counted.keys()).collect();
    let mut differ = Vec::new();
    for name in names {
        let (a, c) = (
            asked.get(name).copied().unwrap_or(0),
            counted.get(name).copied().unwrap_or(0),
        );
        if a != c {
            differ.push(format!("{name}: asked {a}, counted {c}"));
        }
    }
    assert!(differ.is_empty(), "the counts part: {differ:#?}");
}

/// A case the adapter lists as a difference, where the port answers as the hub does, fails; the
/// other way, a difference the port answers otherwise than stated, is the reader's own test.
pub fn a_difference_where_the_port_answers_as_the_hub_fails(make: fn() -> Adapter) {
    let adapter = &make();
    let hub = open_hub(adapter);
    let passing = hub
        .cases()
        .find(|c| skipped_by(&hub, c).is_none() && run::judged(&hub, c).is_empty())
        .expect("a case that passes");
    let id: &'static str = Box::leak(passing.id.clone().into_boxed_str());
    let other = Adapter {
        differences: vec![Difference {
            id,
            gives: r#"{"refused": {"reason": "PLANTED"}}"#,
            why: "a difference planted",
        }],
        ..make()
    };
    let hub = open_hub(&other);
    let case = hub.cases().find(|c| c.id == id).expect("the case");
    let differs = run::judged(&hub, case);
    assert!(
        differs
            .iter()
            .any(|d| d.contains("answers as the hub does")),
        "a difference the port answers as the hub gave {differs:?}"
    );
    let _: Option<Line> = None;
}
