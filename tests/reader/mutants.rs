//! The reader's mutants: each hold turned off, by its name, as a mutant of the reader that does
//! not hold it. A hold is proved where some plant fails with every hold on and passes with that
//! hold off, so that a test which plants it fails where the hold is gone.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use serde_json::Value;

use super::adapter::{Adapter, Answer, Difference, Kind, Port, Section, TOKEN, Wrote};
use super::hub_tests::readme_plants;
use super::run;
use super::suite::{Case, Hub, Plant, Reach, hub_root, open_hub, open_hub_at, skipped_by};
use super::tool::{TempDir, copy_dir, copy_suite};

/// The cases of each hold tried, at most, spread over those that consult it.
const SAMPLE: usize = 24;

type MakePlant = Box<dyn Fn() -> Plant>;

/// A plant of a case, of every name the reader tallies, or of one alone.
type Planting = fn(Option<String>) -> Plant;

fn of(only: &Option<String>, name: &str) -> bool {
    only.as_deref().is_none_or(|o| o == name)
}

fn answers(only: Option<String>, wrong: fn(&mut Answer)) -> Plant {
    Plant {
        answer: Some(Box::new(move |name, answer| {
            if of(&only, name) {
                wrong(answer);
            }
        })),
        ..Plant::default()
    }
}

fn refusals(only: Option<String>, wrong: fn(&mut Port)) -> Plant {
    let also = only.clone();
    Plant {
        answer: Some(Box::new(move |name, answer| {
            if !of(&only, name) {
                return;
            }
            match answer {
                Answer::Refused(port) => wrong(port),
                Answer::Called {
                    answer: Some(Err(port)),
                    ..
                } => wrong(port),
                _ => {}
            }
        })),
        wrote: Some(Box::new(move |name, wrote| {
            if let (true, Err(port)) = (of(&also, name), &mut wrote.answer) {
                wrong(port);
            }
        })),
        ..Plant::default()
    }
}

fn writes(only: Option<String>, wrong: fn(&mut Wrote)) -> Plant {
    Plant {
        wrote: Some(Box::new(move |name, wrote| {
            if of(&only, name) {
                wrong(wrote);
            }
        })),
        ..Plant::default()
    }
}

/// Every plant of a case's answers the mutants try, by its name, each of every name or of one.
fn plants() -> Vec<(&'static str, Planting)> {
    vec![
        ("a value changed", |o| {
            answers(o, |a| {
                if let Answer::Value(v) = a {
                    *a = Answer::Value(Value::Array(vec![Value::from("planted"), v.clone()]));
                }
            })
        }),
        ("a value of another kind", |o| {
            answers(o, |a| {
                if let Answer::Value(_) = a {
                    *a = Answer::Value(Value::Bool(true));
                }
            })
        }),
        ("an answer of another kind", |o| {
            answers(o, |a| {
                if let Answer::Bool(_) | Answer::Absent = a {
                    *a = Answer::Borrowed {
                        same: true,
                        shown: "planted".into(),
                    };
                }
            })
        }),
        ("a refusal read", |o| {
            answers(o, |a| {
                if let Answer::Refused(_) = a {
                    *a = Answer::Value(Value::from("planted"));
                }
            })
        }),
        ("a read refused", |o| {
            answers(o, |a| {
                if let Answer::Value(_) = a {
                    *a = Answer::Refused(Port::planted());
                }
            })
        }),
        ("a quiet read answering", |o| {
            answers(o, |a| {
                if let Answer::Absent = a {
                    *a = Answer::Value(Value::Null);
                }
            })
        }),
        ("a check turned", |o| {
            answers(o, |a| {
                if let Answer::Bool(b) = a {
                    *a = Answer::Bool(!*b);
                }
            })
        }),
        ("a borrow turned", |o| {
            answers(o, |a| {
                if let Answer::Borrowed { same, .. } = a {
                    *same = !*same;
                }
            })
        }),
        ("a function's answer changed", |o| {
            answers(o, |a| {
                if let Answer::Called {
                    answer: Some(Ok(token)),
                    ..
                } = a
                {
                    *token += 1;
                }
            })
        }),
        ("a function called with other parts", |o| {
            answers(o, |a| {
                if let Answer::Called { calls, .. } = a {
                    if let Some(first) = calls.first_mut() {
                        *first = Value::from("planted");
                    }
                }
            })
        }),
        ("a function called after a refusal", |o| {
            answers(o, |a| {
                if let Answer::Called {
                    answer: answer @ Some(Err(_)),
                    calls,
                } = a
                {
                    *answer = Some(Ok(TOKEN));
                    calls.push(Value::from("planted"));
                }
            })
        }),
        ("the kind", |o| {
            refusals(o, |p| {
                p.said.kind = if p.said.kind == Kind::Syntax {
                    Kind::Constraint
                } else {
                    Kind::Syntax
                }
            })
        }),
        ("the kind, and a variant of it", |o| {
            refusals(o, |p| {
                let (kind, variant) = if p.said.kind == Kind::Syntax {
                    (Kind::Constraint, "Length")
                } else {
                    (Kind::Syntax, "Syntax")
                };
                p.said.kind = kind;
                p.variant = variant.into();
            })
        }),
        ("the name", |o| {
            refusals(o, |p| p.said.name.push_str("_PLANTED"))
        }),
        ("the index moved", |o| {
            refusals(o, |p| p.said.index = p.said.index.map(|i| i + 1))
        }),
        ("an index added", |o| {
            refusals(o, |p| p.said.index = Some(p.said.index.unwrap_or(0)))
        }),
        ("an index taken", |o| refusals(o, |p| p.said.index = None)),
        ("the count moved, and its field and words", |o| {
            refusals(o, |p| {
                if let Some(count) = p.said.count {
                    let (was, now) = (count.to_string(), (count + 1).to_string());
                    p.said.count = Some(count + 1);
                    for (name, value) in &mut p.fields {
                        if name == "count" && *value == was {
                            value.clone_from(&now);
                        }
                    }
                    for words in [&mut p.display, &mut p.debug, &mut p.pretty] {
                        *words = words.replace(&was, &now);
                    }
                }
            })
        }),
        ("a count added, and its field", |o| {
            refusals(o, |p| {
                if p.said.count.is_none() {
                    p.said.count = Some(7);
                    p.fields.push(("count".into(), "7".into()));
                }
            })
        }),
        ("a count added", |o| {
            refusals(o, |p| p.said.count = Some(p.said.count.unwrap_or(0)))
        }),
        ("a count taken", |o| refusals(o, |p| p.said.count = None)),
        ("the bound changed", |o| {
            refusals(o, |p| {
                if p.said.bound.is_some() {
                    p.said.bound = Some(Value::from("planted"));
                }
            })
        }),
        ("a bound added", |o| {
            refusals(o, |p| {
                if p.said.bound.is_none() {
                    p.said.bound = Some(Value::from(0));
                }
            })
        }),
        ("a bound taken", |o| refusals(o, |p| p.said.bound = None)),
        ("another crate's of the same name", |o| {
            refusals(o, |p| {
                let short = super::adapter::short_type(p.type_name).to_string();
                p.type_name = Box::leak(format!("other_crate::{short}").into_boxed_str());
            })
        }),
        ("another variant", |o| {
            refusals(o, |p| p.variant = "Planted".into())
        }),
        ("a source", |o| refusals(o, |p| p.sourceless = false)),
        ("a field read otherwise", |o| {
            refusals(o, |p| {
                p.fields.push(("index".into(), "999999".into()));
                p.fields.push(("count".into(), "999999".into()));
                p.fields.push(("bound".into(), "999999".into()));
            })
        }),
        ("a figure added", |o| {
            refusals(o, |p| {
                p.said.figures.insert("planted".into(), Value::from(1));
            })
        }),
        ("a write turned", |o| {
            writes(o, |w| {
                w.answer = match w.answer {
                    Ok(()) => Err(Port::planted()),
                    Err(_) => Ok(()),
                }
            })
        }),
        ("the text written", |o| {
            writes(o, |w| {
                if w.answer.is_ok() {
                    w.after.push(b'x');
                }
            })
        }),
        ("the sink lost", |o| {
            writes(o, |w| w.after = b"planted".to_vec())
        }),
        ("what the sink held changed", |o| {
            writes(o, |w| {
                if let Some(first) = w.after.first_mut().filter(|_| !w.before.is_empty()) {
                    *first ^= 1;
                }
            })
        }),
        ("a refused write wrote", |o| {
            writes(o, |w| {
                if w.answer.is_err() {
                    w.after.push(b'x');
                }
            })
        }),
        ("a refused write grew", |o| {
            writes(o, |w| {
                if w.answer.is_err() {
                    w.capacity.1 += 1;
                }
            })
        }),
    ]
}

/// The plants of a case's run as a whole, of no one name.
fn whole_plants() -> Vec<(&'static str, MakePlant)> {
    let mut out: Vec<(&'static str, MakePlant)> = vec![
        (
            "the text of a refusal",
            Box::new(|| Plant {
                leak: true,
                ..Plant::default()
            }),
        ),
        (
            "the octets of a refusal in hexadecimal",
            Box::new(|| Plant {
                leak_hex: true,
                ..Plant::default()
            }),
        ),
        (
            "words of a figure of the text",
            Box::new(|| Plant {
                words_of_text: true,
                ..Plant::default()
            }),
        ),
        (
            "a read from the start",
            Box::new(|| Plant {
                reach: Some(Reach::FromStart),
                ..Plant::default()
            }),
        ),
        (
            "a read to the end",
            Box::new(|| Plant {
                reach: Some(Reach::ToEnd),
                ..Plant::default()
            }),
        ),
        (
            "a read of octets that checks those before its range",
            Box::new(|| Plant {
                reach: Some(Reach::CheckedBefore),
                ..Plant::default()
            }),
        ),
        (
            "a read of octets that checks those after its range",
            Box::new(|| Plant {
                reach: Some(Reach::CheckedAfter),
                ..Plant::default()
            }),
        ),
        (
            "a format unequal to itself",
            Box::new(|| Plant {
                unequal: true,
                ..Plant::default()
            }),
        ),
        (
            "options refused by another crate",
            Box::new(|| Plant {
                foreign_options: true,
                ..Plant::default()
            }),
        ),
        (
            "a run of the text in a refusal's words",
            Box::new(|| Plant {
                leak_run: true,
                ..Plant::default()
            }),
        ),
        (
            "a ranged read's index counted from the larger text's start",
            Box::new(|| Plant {
                index_from_buffer: true,
                ..Plant::default()
            }),
        ),
        (
            "a value function handed a copy of the text",
            Box::new(|| Plant {
                handed_copy: true,
                ..Plant::default()
            }),
        ),
        (
            "every set of options stated unstated",
            Box::new(|| Plant {
                unstated: true,
                ..Plant::default()
            }),
        ),
        (
            "a read by a value function stating nothing of what it hands",
            Box::new(|| Plant {
                handed_unstated: true,
                ..Plant::default()
            }),
        ),
        (
            "one sink's refusal of a spelling more, which a write's own judgement reads not",
            Box::new(|| Plant {
                // The sink `Vec<u8>` of a value's write or of a text's: its name ends the
                // entry's.
                wrote: Some(Box::new(|tallied, wrote| {
                    if tallied.ends_with("Vec<u8>)") {
                        if let Err(port) = &mut wrote.answer {
                            let planted = Value::from("planted by one sink");
                            port.said.spellings.insert("planted".into(), planted);
                        }
                    }
                })),
                ..Plant::default()
            }),
        ),
    ];
    for step in ["read back", "read again", "write again"] {
        out.push((
            step,
            Box::new(move || Plant {
                skip: BTreeSet::from([step]),
                ..Plant::default()
            }),
        ));
    }
    out
}

/// Whether a plant fails a case with every hold on, and passes it with the hold off.
fn kills(hub: &mut Hub, case: &Case, hold: &'static str, make: &dyn Fn() -> Plant) -> bool {
    hub.plant = make();
    if run::judged(hub, case).is_empty() {
        return false;
    }
    hub.plant = make();
    hub.plant.off.insert(hold);
    run::judged(hub, case).is_empty()
}

/// Whether the case itself, of no plant, fails with the hold off: a hold the suite's answers
/// need, which the suite's own test proves.
fn needed(hub: &mut Hub, case: &Case, hold: &'static str) -> bool {
    hub.plant = Plant::default();
    hub.plant.off.insert(hold);
    let failed = !run::judged(hub, case).is_empty();
    hub.plant = Plant::default();
    failed
}

/// The names a case asks, unplanted.
fn names_of(hub: &mut Hub, case: &Case) -> Vec<String> {
    hub.plant = Plant::default();
    let _ = run::judged(hub, case);
    hub.tally
        .borrow()
        .case
        .keys()
        .filter(|n| !run::run_alone(n))
        .cloned()
        .collect()
}

/// The plant that proves a hold, of the cases given, by what it is: the case's own answer, a
/// plant of every name, or of one name, or a question left out.
fn proof(hub: &mut Hub, cases: &[Case], at: &[usize], hold: &'static str) -> Option<String> {
    // A case of a long text is tried last, as it costs the most to judge: one of thousands of
    // characters only where no other proves the hold, and never in the sample where a short one
    // is there to be sampled. The others keep the suite's order, and the long ones go by size.
    let size = |c: &Case| {
        c.input.as_ref().map_or(0, |t| t.len())
            + c.octets.as_ref().map_or(0, Vec::len)
            + c.value.as_ref().map_or(0, |v| v.to_string().len())
            + c.written.as_ref().map_or(0, |t| t.len())
    };
    let mut at = at.to_vec();
    at.sort_by_key(|&i| {
        let n = size(&cases[i]);
        if n > LONG { (1, n, i) } else { (0, 0, i) }
    });
    let at = &at[..];
    let short = at.partition_point(|&i| size(&cases[i]) <= LONG);
    let sampled = sample(if short > 0 { &at[..short] } else { at });
    for &i in &sampled {
        if needed(hub, &cases[i], hold) {
            return Some(format!("the suite's own answer, of {}", cases[i].id));
        }
    }
    for &i in &sampled {
        for (what, planting) in plants() {
            if kills(hub, &cases[i], hold, &|| planting(None)) {
                return Some(format!("{what}, of {}", cases[i].id));
            }
        }
        for (what, make) in whole_plants() {
            if kills(hub, &cases[i], hold, make.as_ref()) {
                return Some(format!("{what}, of {}", cases[i].id));
            }
        }
    }
    for &i in sampled.iter().take(NARROW) {
        let case = &cases[i];
        for name in names_of(hub, case) {
            for (what, planting) in plants() {
                let only = name.clone();
                if kills(hub, case, hold, &move || planting(Some(only.clone()))) {
                    return Some(format!("{what}, of {name} alone, of {}", case.id));
                }
            }
            let dropped = name.clone();
            let drop = move || Plant {
                drop: BTreeSet::from([dropped.clone()]),
                ..Plant::default()
            };
            if kills(hub, case, hold, &drop) {
                return Some(format!("{name} left unasked, of {}", case.id));
            }
        }
    }
    // A plant of a whole kind, of every case past the sample, until one fails by it: a hold's
    // proof is not left to which cases a suite happens to sample. A long case is tried here only
    // where the hold has no short one, as each costs as much as hundreds under a plant: a hold
    // no short case proves goes to the made-up library's proof.
    let plants = whole_plants();
    let past = if short > 0 { &at[..short] } else { at };
    for &i in past.iter().filter(|i| !sampled.contains(i)) {
        for (what, make) in &plants {
            if kills(hub, &cases[i], hold, make.as_ref()) {
                return Some(format!("{what}, of {}", cases[i].id));
            }
        }
    }
    None
}

/// The cases of each hold whose plants of one name are tried.
const NARROW: usize = 6;

/// The size past which a case is long: its text, octets, value and `written` together.
const LONG: usize = 256;

/// Each hold of a case, and the cases that consult it.
fn consulted(hub: &Hub, cases: &[Case]) -> BTreeMap<&'static str, Vec<usize>> {
    let mut out: BTreeMap<&'static str, Vec<usize>> = BTreeMap::new();
    for (at, case) in cases.iter().enumerate() {
        hub.consulted.borrow_mut().clear();
        let _ = run::judged(hub, case);
        for hold in hub.consulted.borrow().iter() {
            out.entry(hold).or_default().push(at);
        }
    }
    out
}

fn sample(all: &[usize]) -> Vec<usize> {
    let step = (all.len() / SAMPLE).max(1);
    all.iter().step_by(step).copied().take(SAMPLE).collect()
}

/// The holds of a run as a whole, each with a plant of the hub or of the adapter, as the faults
/// it gives: every hold on, and the hold off.
fn whole_holds(make: fn() -> Adapter) -> BTreeMap<&'static str, Option<String>> {
    let adapter = make();
    let root = hub_root(&adapter);
    let mut out: BTreeMap<&'static str, Option<String>> = BTreeMap::new();
    // A plant proves a hold where it adds a fault with every hold on, and with the hold off
    // leaves the faults of the unplanted run with it off: what else stands is no part of it.
    let open_faults = |adapter: &Adapter, text: Option<&str>, off: &[&'static str]| {
        let copy = copy_suite(&root, "mutant");
        if let Some(text) = text {
            fs::write(copy.path.join("conformance/cases/README.md"), text).expect("written");
        }
        let mut plant = Plant::default();
        plant.off.extend(off);
        let hub = open_hub_at(adapter, &copy.path, plant, Some(&root));
        let mut faults = hub.faults.clone();
        faults.sort();
        faults
    };
    let base: BTreeMap<Vec<&'static str>, Vec<String>> = BTreeMap::new();
    let base = std::cell::RefCell::new(base);
    let base_of = |off: &[&'static str]| {
        base.borrow_mut()
            .entry(off.to_vec())
            .or_insert_with(|| open_faults(&adapter, None, off))
            .clone()
    };
    let readme = fs::read_to_string(root.join("conformance/cases/README.md")).expect("README");
    let (mut plants, more) = readme_plants(&readme);
    plants.extend(more);
    // The plants of a table's rows first, which these holds are of; each plant's run with every
    // hold on is opened once, for both.
    plants.sort_by_key(|(what, _)| !what.starts_with("a row of a table"));
    let mut faults_on: Vec<Option<bool>> = vec![None; plants.len()];
    const NAMES: [&str; 3] = [
        "tables of names",
        "rows give formats their names",
        "the names of each kind",
    ];
    for hold in NAMES {
        let mut killed = None;
        let mut shadowed = None;
        for (at, (what, text)) in plants.iter().enumerate() {
            let on = *faults_on[at]
                .get_or_insert_with(|| open_faults(&adapter, Some(text), &[]) != base_of(&[]));
            if !on {
                continue;
            }
            if open_faults(&adapter, Some(text), &[hold]) == base_of(&[hold]) {
                killed = Some(what.clone());
                break;
            }
            // A hold others fully shadow: its plant goes only with them off too, and they are
            // named.
            if shadowed.is_none() && open_faults(&adapter, Some(text), &NAMES) == base_of(&NAMES) {
                let others: Vec<&str> = NAMES.iter().copied().filter(|o| *o != hold).collect();
                shadowed = Some(format!(
                    "{what}, shadowed: it goes only with {} off as well",
                    others.join(" and ")
                ));
            }
        }
        out.insert(hold, killed.or(shadowed));
    }
    let stated = adapter
        .sections
        .iter()
        .position(|(_, s)| matches!(s, Section::Nothing(_)));
    let mut killed = None;
    if let Some(at) = stated {
        let mut fewer = make();
        let (heading, _) = fewer.sections.remove(at);
        if open_faults(&fewer, None, &[]) != base_of(&[])
            && open_faults(&fewer, None, &["sections stated"]) == base_of(&["sections stated"])
        {
            killed = Some(format!("the section {heading} left unstated"));
        }
    }
    out.insert("sections stated", killed);
    let surface = |adapter: &Adapter, off: Option<&'static str>| {
        let mut plant = Plant::default();
        plant.off.extend(off);
        let hub = open_hub_at(adapter, &root, plant, None);
        let mut faults = super::surface::surface_faults(&hub);
        faults.sort();
        faults
    };
    // Of the surface, a plant proves a hold where it adds a fault, and with the hold off leaves
    // those of the unplanted surface with it off.
    let proves = |planted: &Adapter, hold: &'static str| {
        surface(planted, None) != surface(&adapter, None)
            && surface(planted, Some(hold)) == surface(&adapter, Some(hold))
    };
    let mut aside = make();
    aside.set_aside.push(("PlantedExport", "a plant"));
    let killed = proves(&aside, "the surface");
    out.insert(
        "the surface",
        killed.then(|| "an export set aside the crate lacks".to_string()),
    );
    let built = |off: Option<&'static str>| {
        let mut plant = Plant {
            adapter_text: Some("f.reads.push(ReadEntry::check_str(\"is_valid\", |_, t| c(t)));"),
            ..Plant::default()
        };
        plant.off.extend(off);
        super::surface::surface_faults(&open_hub_at(&adapter, &root, plant, None))
    };
    let unbuilt = |off: Option<&'static str>| {
        let mut plant = Plant {
            adapter_text: Some(""),
            ..Plant::default()
        };
        plant.off.extend(off);
        super::surface::surface_faults(&open_hub_at(&adapter, &root, plant, None)).len()
    };
    let killed = built(None).len() > unbuilt(None)
        && built(Some("an entry is asks!'s")).len() == unbuilt(Some("an entry is asks!'s"));
    out.insert(
        "an entry is asks!'s",
        killed.then(|| "an entry built by hand".to_string()),
    );
    let mut unnamed = make();
    let mut killed = None;
    if let Some((ty, members)) = unnamed.value_members.first_mut() {
        let ty = *ty;
        let fewer: Vec<_> = members.iter().skip(1).copied().collect();
        *members = Box::leak(fewer.into_boxed_slice());
        if proves(&unnamed, "the members of a value") {
            killed = Some(format!("a member of {ty} left unstated"));
        }
    }
    out.insert("the members of a value", killed);
    let copy = TempDir::new("by-hand");
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for source in adapter.source {
        copy_dir(&base.join(source), &copy.path.join(source));
    }
    let mut changed = 0;
    for (path, _) in super::surface::sources(&[copy.path.to_str().unwrap_or_default()]) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let by_hand = text.replace(", Debug", "").replace("Debug, ", "");
        if by_hand != text {
            changed += 1;
            fs::write(&path, by_hand).expect("written");
        }
    }
    let roots: Vec<String> = adapter
        .source
        .iter()
        .map(|s| copy.path.join(s).to_string_lossy().into_owned())
        .collect();
    let roots: &'static [&'static str] = Box::leak(
        roots
            .into_iter()
            .map(|r| &*Box::leak(r.into_boxed_str()))
            .collect(),
    );
    let by_hand = Adapter {
        source: roots,
        ..make()
    };
    let killed = changed > 0
        && surface(&by_hand, None) != surface(&adapter, None)
        && surface(&by_hand, Some("the Debug is derived"))
            == surface(&adapter, Some("the Debug is derived"));
    out.insert(
        "the Debug is derived",
        killed.then(|| "every Debug of the source written by hand".to_string()),
    );
    let hub = open_hub(&adapter);
    let passing = hub.cases().find(|c| {
        c.refused.is_some() && skipped_by(&hub, c).is_none() && run::judged(&hub, c).is_empty()
    });
    let mut killed = None;
    if let Some(case) = passing {
        let id: &'static str = Box::leak(case.id.clone().into_boxed_str());
        let gives = serde_json::json!({ "refused": case.refused.clone() }).to_string();
        let gives: &'static str = Box::leak(gives.into_boxed_str());
        let listed = Adapter {
            differences: vec![Difference {
                id,
                gives,
                why: "a plant",
            }],
            ..make()
        };
        let mut hub = open_hub(&listed);
        let case = hub.cases().find(|c| c.id == id).cloned().expect("the case");
        if !run::judged(&hub, &case).is_empty() {
            hub.plant.off.insert("a difference is held both ways");
            if run::judged(&hub, &case).is_empty() {
                killed = Some(format!("{id} listed as the difference it is not"));
            }
        }
    }
    out.insert("a difference is held both ways", killed);
    out
}

/// Each hold the reader consults, turned off, lets some plant pass that fails with it on, or fails
/// a case of the suite itself: the figure of the holds proved, and the holds nothing proves,
/// which fail the test.
pub fn each_hold_turned_off_lets_a_plant_pass(make: fn() -> Adapter) {
    let adapter = &make();
    let mut hub = open_hub(adapter);
    let cases: Vec<Case> = hub
        .cases()
        .filter(|c| skipped_by(&hub, c).is_none())
        .cloned()
        .collect();
    let holds = consulted(&hub, &cases);
    let mut proved: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut unproved: Vec<&'static str> = Vec::new();
    for (hold, at) in &holds {
        match proof(&mut hub, &cases, at, hold) {
            Some(by) => {
                proved.insert(hold, by);
            }
            None => unproved.push(hold),
        }
    }
    hub.plant = Plant::default();
    for (hold, by) in whole_holds(make) {
        match by {
            Some(by) => {
                proved.insert(hold, by);
            }
            None => unproved.push(hold),
        }
    }
    // A hold the port's suite or surface gives nothing to hold by is proved on the made-up
    // library, by a plant there: its proof is not left to what a port happens to hold.
    unproved.retain(|hold| {
        let by = match MADE_UP_PROOFS.iter().find(|(h, _, _)| h == hold) {
            Some((_, by, proof)) if proof() => by.to_string(),
            Some(_) => return true,
            // The plants a port's holds are proved by, of the made-up library's cases.
            None => match made_up_proof(hold) {
                Some(by) => by,
                None => return true,
            },
        };
        println!(
            "NOT HELD: the hold {hold:?} is proved on the made-up library alone, the port's suite \
             and surface giving nothing it holds by"
        );
        proved.insert(hold, format!("{by}, of the made-up library"));
        false
    });
    for (hold, by) in &proved {
        println!("the hold {hold:?} is proved by {by}");
    }
    println!(
        "{} holds turned off, {} proved, {} by nothing",
        proved.len() + unproved.len(),
        proved.len(),
        unproved.len()
    );
    assert!(
        unproved.is_empty(),
        "holds turned off that nothing proves: {unproved:?}"
    );
}

/// A hold proved on the made-up library by the plants a port's holds are proved by: its suite's
/// own answers, each plant of a case, and each question left out.
pub fn made_up_proof(hold: &str) -> Option<String> {
    use super::adapter::Unit;
    use super::made_up::{self, MadeUpHub};
    let made = MadeUpHub::new(None);
    let adapter = made_up::adapter(&made, Unit::Utf16);
    let mut hub = open_hub_at(&adapter, &made.root(), Plant::default(), None);
    let cases: Vec<Case> = hub
        .cases()
        .filter(|c| skipped_by(&hub, c).is_none())
        .cloned()
        .collect();
    let holds = consulted(&hub, &cases);
    let (hold, at) = holds.iter().find(|(h, _)| **h == hold)?;
    proof(&mut hub, &cases, at, hold)
}

/// The holds proved on the made-up library, where a port may have nothing they hold by: each
/// with its plant, which fails with the hold on and passes with it off.
pub const MADE_UP_PROOFS: [(&str, &str, fn() -> bool); 3] = [
    (
        "the members of a value",
        "a member of Octet left unstated",
        made_up_value_member,
    ),
    (
        "partner is refused for the bound",
        "a partner refused for another bound found first",
        made_up_partner,
    ),
    (
        "the Debug is derived",
        "every Debug of the source written by hand",
        made_up_debug,
    ),
];

/// A port whose refusals' types each write their `Debug` by hand gives the hold of a derived
/// `Debug` nothing to hold by: the made-up library's types derive it, and a copy of its source
/// with no derive of `Debug` fails with the hold on and passes with it off.
fn made_up_debug() -> bool {
    use super::adapter::Unit;
    use super::made_up::{self, MadeUpHub};
    let made = MadeUpHub::new(None);
    let adapter = made_up::adapter(&made, Unit::Utf16);
    let copy = TempDir::new("made-up-by-hand");
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for source in adapter.source {
        copy_dir(&base.join(source), &copy.path.join(source));
    }
    for (path, _) in super::surface::sources(&[copy.path.to_str().unwrap_or_default()]) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        fs::write(&path, text.replace(", Debug", "").replace("Debug, ", "")).expect("written");
    }
    let roots: Vec<String> = adapter
        .source
        .iter()
        .map(|s| copy.path.join(s).to_string_lossy().into_owned())
        .collect();
    let roots: &'static [&'static str] = Box::leak(
        roots
            .into_iter()
            .map(|r| &*Box::leak(r.into_boxed_str()))
            .collect(),
    );
    let by_hand = Adapter {
        source: roots,
        ..made_up::adapter(&made, Unit::Utf16)
    };
    let surface = |adapter: &Adapter, off: Option<&'static str>| {
        let mut plant = Plant::default();
        plant.off.extend(off);
        let mut faults =
            super::surface::surface_faults(&open_hub_at(adapter, &made.root(), plant, None));
        faults.sort();
        faults
    };
    let hold = Some("the Debug is derived");
    surface(&by_hand, None) != surface(&adapter, None)
        && surface(&by_hand, hold) == surface(&adapter, hold)
}

fn made_up_value_member() -> bool {
    use super::adapter::Unit;
    use super::made_up::{self, MadeUpHub};
    let hub = MadeUpHub::new(None);
    let faults = |less: bool, off: Option<&'static str>| {
        let mut adapter = made_up::adapter(&hub, Unit::Utf16);
        if less {
            for (_, members) in adapter.value_members.iter_mut() {
                let fewer: Vec<_> = members.iter().skip(1).copied().collect();
                *members = Box::leak(fewer.into_boxed_slice());
            }
        }
        let mut plant = Plant::default();
        plant.off.extend(off);
        let mut out =
            super::surface::surface_faults(&open_hub_at(&adapter, &hub.root(), plant, None));
        out.sort();
        out
    };
    let hold = "the members of a value";
    faults(true, None) != faults(false, None)
        && faults(true, Some(hold)) == faults(false, Some(hold))
}

fn made_up_partner() -> bool {
    use super::adapter::Unit;
    use super::json::Text;
    use super::made_up::{self, MadeUpHub};
    use super::suite::{options_key, partner_of};
    let made = MadeUpHub::new(None);
    let adapter = made_up::adapter(&made, Unit::Utf16);
    let mut hub = open_hub_at(&adapter, &made.root(), Plant::default(), None);
    let refused = |constraint: &str| {
        let mut r = super::adapter::Options::new();
        r.insert("constraint".into(), Value::from(constraint));
        Some(r)
    };
    let case = |id: &str, input: &str, written: Option<&str>, constraint: Option<&str>| Case {
        id: id.into(),
        format: "digit-free".into(),
        input: Some(Text::of(input)),
        written: written.map(Text::of),
        refused: constraint.and_then(refused),
        ..Case::default()
    };
    let asked = case("partner.asked", "aaaa", Some("ab"), None);
    let cases = [
        case("partner.other", "ab", None, Some("min_length")),
        case("partner.bound", "ab", None, Some("max_length")),
    ];
    let key = (
        "digit-free".to_string(),
        options_key(None),
        "ab".to_string(),
    );
    hub.partners
        .insert(key, cases.iter().map(|c| c.id.clone()).collect());
    hub.families[0].cases.extend(cases);
    let found = |hub: &Hub| partner_of(hub, &asked, "max_length").map(|c| c.id.clone());
    let on = found(&hub);
    hub.plant.off.insert("partner is refused for the bound");
    let off = found(&hub);
    on.as_deref() == Some("partner.bound") && off.as_deref() == Some("partner.other")
}
