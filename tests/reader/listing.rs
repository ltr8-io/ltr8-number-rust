//! The README's tables held to the adapter's listing, both ways: a row the listing lacks, and a
//! name the listing gives that no row does.

use std::collections::{BTreeMap, BTreeSet};

use super::adapter::{Listing, Section};
use super::readme::{
    DIGIT_BOUNDS_HEADING, EXACT_BOUNDS_HEADING, LIMITS_HEADING, READ_HEADINGS, TABLED_KINDS,
    UNBROKEN_HEADING, WRITER_OPTIONS_HEADING, WRITER_REASONS_HEADING,
};
use super::suite::Hub;

/// Where the README's tables and the adapter's listing part, both ways.
pub fn readme_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    let known = |name: &str, heading: &str, faults: &mut Vec<String>| -> Option<Listing> {
        let listing = hub.listing(name).cloned();
        if listing.is_none() {
            faults.push(format!(
                "its table {heading} names the format {name}, which the adapter lacks"
            ));
        }
        listing
    };
    for row in &readme.writer_reasons {
        for name in &row.formats {
            known(name, WRITER_REASONS_HEADING, &mut faults);
        }
    }
    for (rows, heading) in [
        (&readme.writer_options, WRITER_OPTIONS_HEADING),
        (&readme.exact_bounds, EXACT_BOUNDS_HEADING),
    ] {
        for row in rows {
            for name in &row.formats {
                if let Some(listing) = known(name, heading, &mut faults) {
                    if !listing.has_option(&row.name) {
                        faults.push(format!(
                            "its {heading} names {}, no option of {name}",
                            row.name
                        ));
                    }
                }
            }
        }
    }
    for digit in &readme.digit_bounds {
        for name in &digit.formats {
            let Some(listing) = known(name, DIGIT_BOUNDS_HEADING, &mut faults) else {
                continue;
            };
            if !listing.has_option(&digit.option) {
                faults.push(format!(
                    "its bound of a run of digits {} is no option of {name}",
                    digit.option
                ));
            }
            if listing.reason(&digit.reason).is_none() {
                faults.push(format!(
                    "its reason of a run of digits {} is no reason of {name}",
                    digit.reason
                ));
            }
        }
    }
    for row in &readme.unbroken {
        for name in &row.formats {
            let Some(listing) = known(name, UNBROKEN_HEADING, &mut faults) else {
                continue;
            };
            if !listing.has_constraint(&row.name) {
                faults.push(format!(
                    "its constraint no write breaks {} is no constraint of {name}",
                    row.name
                ));
            } else if !listing.writes_value && !listing.writes_by_text {
                faults.push(format!(
                    "its format {name} writes no value, and has a row of {UNBROKEN_HEADING}"
                ));
            }
        }
    }
    for limit in &readme.limits {
        for name in &limit.reads {
            let Some(listing) = known(name, LIMITS_HEADING, &mut faults) else {
                continue;
            };
            let reason = listing.reason(&limit.refusal).is_some();
            if !reason && !listing.has_constraint(&limit.refusal) {
                faults.push(format!(
                    "its limit {} is neither a reason nor a constraint of {name}",
                    limit.refusal
                ));
            }
            if !reason && hub.facts(name).writer_reasons.contains(&limit.refusal) {
                faults.push(format!(
                    "its limit {} is a writer's reason of {name} alone",
                    limit.refusal
                ));
            }
        }
    }
    for length in &readme.lengths {
        for name in &length.formats {
            let listing = known(name, LIMITS_HEADING, &mut faults);
            if let Some(listing) = &listing {
                if !listing.has_constraint("max_length") {
                    faults.push(format!(
                        "its format {name} has no max_length, and a row of its ceiling"
                    ));
                }
                for need in &length.needs {
                    if !listing.has_option(need) {
                        faults.push(format!(
                            "its ceiling of {name} goes on with {need}, no option of it"
                        ));
                    }
                }
            }
        }
    }
    for f in &hub.adapter.formats {
        if f.listing().has_constraint("max_length") && readme.length_row(f.name()).is_none() {
            faults.push(format!(
                "its ceilings of max_length have no row of {}",
                f.name()
            ));
        }
    }
    faults.extend(tables_of_names_faults(hub));
    faults.extend(writer_limits_faults(hub));
    faults.extend(tabled_faults(hub));
    faults.extend(sections_faults(hub));
    faults
}

fn held(
    faults: &mut Vec<String>,
    heading: &str,
    what: &str,
    tabled: &BTreeSet<String>,
    listed: &BTreeSet<String>,
    name: &str,
) {
    for each in tabled.difference(listed) {
        faults.push(format!(
            "its table {heading} gives {name} the {what} {each}, which the adapter's listing \
             does not state"
        ));
    }
    for each in listed.difference(tabled) {
        faults.push(format!(
            "the adapter's listing gives {name} the {what} {each}, which no row of its table \
             {heading} does"
        ));
    }
}

fn strings(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn tables_of_names_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    // Each `index` cell of a reason, in every table, against what some format's listing says of
    // it: a cell of one table is held where another table's cell says otherwise.
    if hub.on("the index column") {
        let mut listed: BTreeMap<&str, BTreeSet<bool>> = BTreeMap::new();
        for f in &hub.adapter.formats {
            for (reason, states) in &f.listing().reasons {
                listed.entry(*reason).or_default().insert(*states);
            }
        }
        for (reason, cells) in &readme.indexes {
            let Some(states) = listed.get(reason.as_str()) else {
                continue;
            };
            for cell in cells.difference(states) {
                let said = if *cell {
                    "names an index"
                } else {
                    "names no index"
                };
                faults.push(format!(
                    "a table of reasons says {reason} {said}, and no format's listing says so"
                ));
            }
        }
    }
    for f in &hub.adapter.formats {
        let name = f.name();
        let listing = f.listing();
        // The README's `index` cell of a reason against the listing's word of whether its cases
        // state an index, and so against the cases.
        for (reason, states) in &listing.reasons {
            let Some(cells) = readme.indexes.get(*reason) else {
                continue;
            };
            if cells.len() == 1 && !cells.contains(states) && hub.on("the index column") {
                let said = if *states {
                    "names no index"
                } else {
                    "names an index"
                };
                faults.push(format!(
                    "its table of reasons says {reason} {said}, and the adapter's listing of \
                     {name} says otherwise"
                ));
            }
        }
        let of = |rows: &[super::readme::OfRow]| -> BTreeSet<String> {
            rows.iter()
                .filter(|r| r.formats.iter().any(|x| x == name))
                .map(|r| r.name.clone())
                .collect()
        };
        for (heading, what, tabled, listed) in [
            (
                WRITER_REASONS_HEADING,
                "writer's reason",
                of(&readme.writer_reasons),
                strings(&listing.writer_reasons),
            ),
            (
                WRITER_OPTIONS_HEADING,
                "writer's option",
                of(&readme.writer_options),
                strings(&listing.writer_options),
            ),
            (
                EXACT_BOUNDS_HEADING,
                "bound of exact value",
                of(&readme.exact_bounds),
                strings(&listing.exact_bounds),
            ),
            (
                UNBROKEN_HEADING,
                "constraint no write breaks",
                of(&readme.unbroken),
                strings(&listing.unbroken),
            ),
        ] {
            if hub.on("tables of names") {
                held(&mut faults, heading, what, &tabled, &listed, name);
            }
        }
        let limits: BTreeSet<String> = readme
            .limits
            .iter()
            .filter(|r| r.reads.iter().any(|x| x == name))
            .map(|r| r.refusal.clone())
            .collect();
        held(
            &mut faults,
            LIMITS_HEADING,
            "limit",
            &limits,
            &strings(&listing.limits),
            name,
        );
        let digits: BTreeSet<String> = readme
            .digit_bounds
            .iter()
            .filter(|r| r.formats.iter().any(|x| x == name))
            .map(|r| format!("{} of {}", r.option, r.reason))
            .collect();
        let stated: BTreeSet<String> = listing
            .digit_bounds
            .iter()
            .map(|(o, r)| format!("{o} of {r}"))
            .collect();
        held(
            &mut faults,
            DIGIT_BOUNDS_HEADING,
            "bound of a run of digits",
            &digits,
            &stated,
            name,
        );
    }
    faults
}

fn writer_limits_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    for f in &hub.adapter.formats {
        let name = f.name();
        let facts = hub.facts(name);
        for (reason, limit) in f.writer_limits() {
            let rows: Vec<_> = readme
                .limits
                .iter()
                .filter(|r| r.refusal == *limit && r.reads.iter().any(|x| x == name))
                .collect();
            if !facts.writer_reasons.contains(*reason) {
                faults.push(format!(
                    "the adapter gives {reason} of {name} by a limit, and it is no writer's \
                     reason of {name}"
                ));
            } else if !facts.limits.contains(*limit) {
                faults.push(format!(
                    "the adapter gives {reason} of {name} by the limit {limit}, which {name} \
                     has not"
                ));
            } else if !rows.iter().any(|r| r.ends.is_some()) {
                faults.push(format!(
                    "the adapter gives {reason} of {name} by the limit {limit}, whose figure \
                     the README's table {LIMITS_HEADING} does not state for {name}"
                ));
            }
        }
    }
    faults
}

/// Each writer's reason the adapter gives by the syntax refusal is a writer's reason of the
/// format, and one a case refuses a write of the format with.
pub fn writer_syntax_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    for f in &hub.adapter.formats {
        let name = f.name();
        let facts = hub.facts(name);
        for reason in f.writer_syntax() {
            if !facts.writer_reasons.contains(*reason) {
                faults.push(format!(
                    "the adapter gives {reason} of {name} by its syntax refusal, and it is no \
                     writer's reason of {name}"
                ));
            } else if !hub.cases().any(|c| {
                c.format == name
                    && c.value.is_some()
                    && c.refused_str("reason") == Some(*reason)
                    && super::suite::skipped_by(hub, c).is_none()
            }) {
                // A reason only skipped cases give is stated of nothing the run judges: the port
                // that declares the capability loses nothing by not stating it.
                faults.push(format!(
                    "the adapter gives {reason} of {name} by its syntax refusal, and no case that \
                     runs refuses a write of {name} with it"
                ));
            }
        }
    }
    faults
}

fn sections_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    let own: Vec<&String> = readme
        .sections
        .iter()
        .filter(|h| !READ_HEADINGS.contains(&h.as_str()))
        .collect();
    let stated: BTreeMap<&str, &Section> =
        hub.adapter.sections.iter().map(|(h, s)| (*h, s)).collect();
    for heading in &own {
        if !stated.contains_key(heading.as_str()) && hub.on("sections stated") {
            faults.push(format!(
                "its section {heading} is neither read by the reader nor stated by the adapter"
            ));
        }
    }
    for (heading, section) in &stated {
        if !own.iter().any(|h| h.as_str() == *heading) {
            faults.push(format!(
                "the adapter states the section {heading}, which the README has not"
            ));
        } else {
            match section {
                Section::Nothing("") => faults.push(format!(
                    "the adapter states the section {heading}, and not why it asks nothing"
                )),
                Section::Asked([]) => faults.push(format!(
                    "the adapter states the section {heading} with no question"
                )),
                _ => {}
            }
        }
    }
    faults
}

/// Of each format, the names of a kind its listing gives.
fn listed(hub: &Hub, kind: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for f in &hub.adapter.formats {
        let listing = f.listing();
        let names: BTreeSet<String> = match kind {
            "format" => BTreeSet::from([f.name().to_string()]),
            "reason" => listing.reasons.iter().map(|(n, _)| n.to_string()).collect(),
            "option" => listing.options.iter().map(|(n, _)| n.to_string()).collect(),
            _ => strings(&listing.constraints),
        };
        out.insert(f.name().to_string(), names);
    }
    out
}

fn tabled_faults(hub: &Hub) -> Vec<String> {
    let mut faults = Vec::new();
    let Some(readme) = &hub.readme else {
        return faults;
    };
    if !hub.on("the names of each kind") {
        return faults;
    }
    let untabled: BTreeMap<&str, &str> = hub.adapter.untabled.iter().copied().collect();
    let limits: BTreeSet<String> = readme.limits.iter().map(|r| r.refusal.clone()).collect();
    for kind in TABLED_KINDS {
        let all: BTreeSet<String> = listed(hub, kind).into_values().flatten().collect();
        let mut tabled = readme.tabled.get(kind).cloned();
        if let Some(tabled) = &tabled {
            for name in tabled.difference(&all) {
                faults.push(format!(
                    "its tables state the {kind} {name}, which the adapter's listing lacks"
                ));
            }
        }
        if kind == "constraint" {
            if tabled.is_none() && !readme.tabled.contains_key("option") {
                continue;
            }
            let mut wider = tabled.unwrap_or_default();
            wider.extend(readme.tabled.get("option").cloned().unwrap_or_default());
            wider.extend(limits.iter().cloned());
            tabled = Some(wider);
        }
        let Some(tabled) = tabled else {
            continue;
        };
        for name in all.difference(&tabled) {
            let key = format!("{kind} {name}");
            match untabled.get(key.as_str()) {
                None => faults.push(format!(
                    "the adapter lists the {kind} {name}, which no table of the README states"
                )),
                Some(heading) => {
                    let named = readme
                        .named
                        .get(*heading)
                        .is_some_and(|names| names.contains(name));
                    if !named {
                        faults.push(format!(
                            "the adapter places the {kind} {name} under {heading}, which names \
                             it not"
                        ));
                    }
                }
            }
        }
    }
    let formats_tabled = readme.tabled.get("format").cloned().unwrap_or_default();
    for kind in ["reason", "option", "constraint"] {
        let Some((rows, loose)) = readme.given.get(kind) else {
            continue;
        };
        let listed_of = listed(hub, kind);
        let mut given: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for row in rows {
            if let Some(all) = row.all {
                if all != formats_tabled.len() {
                    faults.push(format!(
                        "its row of {} gives it to all {all}, of {} formats",
                        row.name,
                        formats_tabled.len()
                    ));
                }
            }
            let of: Vec<String> = match &row.formats {
                None => listed_of.keys().cloned().collect(),
                Some(formats) => formats.clone(),
            };
            for format in of {
                let Some(names) = listed_of.get(&format) else {
                    continue;
                };
                given
                    .entry(format.clone())
                    .or_default()
                    .insert(row.name.clone());
                if !names.contains(&row.name) && hub.on("rows give formats their names") {
                    faults.push(format!(
                        "its tables give {format} the {kind} {}, which its listing lacks",
                        row.name
                    ));
                }
            }
        }
        if kind == "constraint" {
            continue;
        }
        for (format, names) in &listed_of {
            for name in names {
                if loose.contains(name) || untabled.contains_key(format!("{kind} {name}").as_str())
                {
                    continue;
                }
                let has = given.get(format).is_some_and(|g| g.contains(name));
                if !has && hub.on("rows give formats their names") {
                    faults.push(format!(
                        "the adapter lists the {kind} {name} of {format}, which no row gives it"
                    ));
                }
            }
        }
    }
    for (key, heading) in &untabled {
        let (kind, name) = key.split_once(' ').unwrap_or((key, ""));
        let all: BTreeSet<String> = if TABLED_KINDS.contains(&kind) {
            listed(hub, kind).into_values().flatten().collect()
        } else {
            BTreeSet::new()
        };
        if !all.contains(name) {
            faults.push(format!(
                "the adapter places {key} under {heading}, and its listing has no such name"
            ));
        } else if readme.tabled.get(kind).is_some_and(|t| t.contains(name)) {
            faults.push(format!(
                "the adapter places {key} under {heading}, and a table states it"
            ));
        }
    }
    faults
}
