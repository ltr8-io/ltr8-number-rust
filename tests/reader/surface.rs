//! The library's public surface, read from its source, since Rust has no reflection: the items its
//! root exports, the public functions and constants of each format's type, and whether each error
//! type's `Debug` is derived. The names the adapter's entries record are held to it both ways.
//!
//! The source is read as text, its comments and literals blanked first: an `impl` block of a
//! type gives its `pub fn` and `pub const` items, and a macro invoked inside it gives those of the
//! macro's body; a macro invoked at the top of a module gives the `impl $name` blocks of its body
//! to the type its invocation binds to `$name`, by the order of the matcher's `$name:ident`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::adapter::{Adapter, Member, short_type};
use super::suite::Hub;

/// The source of a crate: each file under its roots.
pub fn sources(roots: &[&str]) -> Vec<(PathBuf, String)> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = roots.iter().map(|r| base.join(r)).collect();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            if let Ok(entries) = fs::read_dir(&path) {
                stack.extend(entries.filter_map(Result::ok).map(|e| e.path()));
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(text) = fs::read_to_string(&path) {
                out.push((path, blank(&text)));
            }
        }
    }
    out.sort();
    out
}

/// A source text with its comments, strings and characters blanked to spaces, its lines kept.
pub fn blank(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let keep = |c: char| if c == '\n' { '\n' } else { ' ' };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(keep(chars[i]));
                    i += 1;
                }
            }
        } else if c == 'r' && (next == Some('#') || next == Some('"')) && !ident_before(&chars, i) {
            let mut hashes = 0;
            let mut j = i + 1;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) != Some(&'"') {
                out.push(c);
                i += 1;
                continue;
            }
            out.push_str(&" ".repeat(j + 1 - i));
            i = j + 1;
            while i < chars.len() {
                if chars[i] == '"' && (0..hashes).all(|h| chars.get(i + 1 + h) == Some(&'#')) {
                    out.push_str(&" ".repeat(1 + hashes));
                    i += 1 + hashes;
                    break;
                }
                out.push(keep(chars[i]));
                i += 1;
            }
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    out.push(' ');
                    i += 1;
                }
                if i < chars.len() {
                    out.push(keep(chars[i]));
                    i += 1;
                }
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' {
            let literal = matches!(
                (next, chars.get(i + 2)),
                (Some('\\'), _) | (Some(_), Some('\''))
            );
            if literal {
                out.push(' ');
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    if chars[i] == '\\' {
                        out.push(' ');
                        i += 1;
                    }
                    out.push(' ');
                    i += 1;
                }
                out.push(' ');
                i += 1;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn ident_before(chars: &[char], at: usize) -> bool {
    at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_')
}

/// The index of the delimiter that closes the one at `open`.
fn closing(text: &[u8], open: usize) -> Option<usize> {
    let (o, c) = match text[open] {
        b'{' => (b'{', b'}'),
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0usize;
    for (i, b) in text.iter().enumerate().skip(open) {
        if *b == o {
            depth += 1;
        } else if *b == c {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn word_at(text: &str, at: usize, word: &str) -> bool {
    let bytes = text.as_bytes();
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    text[at..].starts_with(word)
        && (at == 0 || !ident(bytes[at - 1]))
        && bytes.get(at + word.len()).is_none_or(|b| !ident(*b))
}

/// Each occurrence of a word, as an identifier.
fn words(text: &str, word: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(word) {
        let at = from + at;
        if word_at(text, at, word) {
            out.push(at);
        }
        from = at + word.len();
    }
    out
}

fn ident_after(text: &str, at: usize) -> String {
    text[at..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
        .collect()
}

/// The public functions and constants directly in a body, at its own depth, and the macros it
/// invokes there.
fn items_of(body: &str) -> (BTreeSet<String>, Vec<String>) {
    let bytes = body.as_bytes();
    let mut names = BTreeSet::new();
    let mut invoked = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth -= 1,
            _ => {}
        }
        if depth == 0 && word_at(body, i, "pub") {
            let rest = body[i + 3..].trim_start();
            let rest = rest
                .strip_prefix("(crate)")
                .map(str::trim_start)
                .unwrap_or(rest);
            if !body[i + 3..].trim_start().starts_with('(') {
                let mut rest = rest;
                for qualifier in ["const ", "unsafe ", "async ", "extern "] {
                    if rest.starts_with("const fn") || !rest.starts_with(qualifier) {
                        continue;
                    }
                    if qualifier == "const " {
                        break;
                    }
                    rest = rest[qualifier.len()..].trim_start();
                }
                let rest = rest.strip_prefix("const fn ").map(|r| format!("fn {r}"));
                let rest = rest.as_deref().unwrap_or(rest_of(body, i));
                if let Some(name) = rest.strip_prefix("fn ") {
                    let ident = ident_after(name, 0);
                    let signature = &name[..name.find(['{', ';']).unwrap_or(name.len())];
                    for form in text_forms(signature) {
                        names.insert(format!("{ident}({form})"));
                    }
                    let flat: String = signature.split_whitespace().collect();
                    if flat.replace("&mutself", "").contains("&mut") {
                        names.insert(format!("{ident}({SINK_FORM})"));
                    }
                    names.insert(ident);
                } else if let Some(name) = rest.strip_prefix("const ") {
                    names.insert(ident_after(name, 0));
                }
            }
        }
        if depth == 0 && bytes[i] == b'!' && i > 0 {
            let start = body[..i]
                .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                .map_or(0, |p| p + 1);
            let name = &body[start..i];
            let after = body[i + 1..].trim_start();
            if !name.is_empty() && after.starts_with(['(', '{', '[']) && name != "macro_rules" {
                invoked.push(name.to_string());
            }
        }
        i += 1;
    }
    (names, invoked)
}

/// The forms of a text a function's signature takes, each a member of its own that an entry
/// asks or the adapter names unasked: `&str` and octets, of `AsRef<[u8]>`; `&str`, of `&str`
/// or `AsRef<str>`; octets, of `&[u8]`. Only the parameters' own types and bounds are read:
/// not the type returned, and not the arguments of a closure's type.
pub fn text_forms(signature: &str) -> Vec<&'static str> {
    let spaced = signature.split_whitespace().collect::<Vec<_>>().join(" ");
    let flat: String = parameters_of(&spaced).split_whitespace().collect();
    let bytes = flat.contains("AsRef<[u8]>");
    let mut out = Vec::new();
    if bytes || flat.contains("&str") || flat.contains("AsRef<str>") {
        out.push(STR_FORM);
    }
    if bytes || flat.contains("&[u8]") {
        out.push(OCTETS_FORM);
    }
    out
}

/// A signature, its spaces single, with the type it returns and each closure type's arguments
/// and return left out: its generics, its parameters and its `where` clause.
fn parameters_of(flat: &str) -> String {
    let mut text = flat.to_string();
    // The type returned: after the parameters' closing parenthesis, up to a `where`. The
    // parameters open at the first parenthesis outside the generics.
    let mut angle = 0i32;
    let mut open_at = None;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'<' => angle += 1,
            b'>' if i > 0 && text.as_bytes()[i - 1] != b'-' => angle -= 1,
            b'(' if angle == 0 => {
                open_at = Some(i);
                break;
            }
            _ => {}
        }
    }
    if let Some(open) = open_at {
        if let Some(close) = closing(text.as_bytes(), open) {
            let tail = &text[close + 1..];
            let kept = tail.find("where").map_or("", |w| &tail[w..]).to_string();
            text = format!("{}{kept}", &text[..=close]);
        }
    }
    // Each `Fn(..) -> T`, `FnMut`, `FnOnce` and `fn(..) -> T`, by its arguments and return.
    let word_at = |text: &str, word: &str| {
        text.match_indices(word).map(|(at, _)| at).find(|&at| {
            !text[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
    };
    for word in ["FnOnce(", "FnMut(", "Fn(", "fn("] {
        while let Some(at) = word_at(&text, word) {
            let open = at + word.len() - 1;
            let Some(close) = closing(text.as_bytes(), open) else {
                break;
            };
            let mut end = close + 1;
            let after = text[end..].trim_start();
            if after.starts_with("->") {
                let bytes = text.as_bytes();
                let mut depth = 0i32;
                end = text.len() - after.len() + 2;
                while end < bytes.len() {
                    match bytes[end] {
                        b'<' | b'(' | b'[' => depth += 1,
                        b'>' | b')' | b']' if depth == 0 => break,
                        b'>' | b')' | b']' => depth -= 1,
                        b',' | b'+' | b'{' if depth == 0 => break,
                        _ => {}
                    }
                    end += 1;
                }
            }
            text.replace_range(at..end, "closure");
        }
    }
    text
}

/// The forms of a text a read is asked in, as the members' names write them.
pub const STR_FORM: &str = "&str";
pub const OCTETS_FORM: &str = "octets";
/// A function that takes a place to write into: no entry names it, and the adapter may not name
/// it unasked, since the reader asks every write.
pub const SINK_FORM: &str = "a sink";

fn rest_of(body: &str, at: usize) -> &str {
    body[at + 3..].trim_start()
}

/// A macro: its matcher's parameters of `ident`, in order; the items its body gives where it
/// is invoked inside an `impl`; and the `impl $param` blocks of its body.
#[derive(Clone, Debug, Default)]
struct Macro {
    derives: bool,
    params: Vec<String>,
    items: BTreeSet<String>,
    invoked: Vec<String>,
    impls: Vec<(String, BTreeSet<String>, Vec<String>)>,
}

/// The public surface of a crate, as its source states it.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    /// Of each type, its public functions and constants.
    pub members: BTreeMap<String, BTreeSet<String>>,
    /// The names the crate's root exports, and each public module's through public modules.
    /// The functions of a `char` parameter, which a read of a text of one character asks.
    pub takes_char: BTreeSet<String>,
    pub exports: BTreeSet<String>,
    /// The names that two files of the crate export: the exports are held by name, not by
    /// module path, so what the run asks of one it counts of each.
    pub shared_exports: BTreeSet<String>,
    /// The public functions outside any type, each by its name and by each form of a text its
    /// parameters take, as `letters(&str)`.
    pub functions: BTreeSet<String>,
    /// Each type whose `Debug` is derived, and each whose is written by hand.
    pub derived: BTreeSet<String>,
    pub by_hand: BTreeSet<String>,
    /// Each macro whose rules derive `Debug` for a type they declare by a parameter, and the
    /// identifiers each macro's invocations are given.
    pub macro_derives: BTreeSet<String>,
    pub macro_given: BTreeMap<String, BTreeSet<String>>,
}

/// Whether a text derives `Debug` for a struct or enum whose name is a macro's parameter.
fn derives_for_parameter(text: &str) -> bool {
    ["struct", "enum"].iter().any(|kind| {
        words(text, kind).into_iter().any(|at| {
            let name = ident_after(text, at + kind.len());
            let before = &text[..at];
            let start = before.rfind(['}', ';']).map_or(0, |p| p + 1);
            name.starts_with('$')
                && before[start..].contains("derive(")
                && before[start..].contains("Debug")
        })
    })
}

fn impl_target(header: &str) -> Option<String> {
    let header = header.trim();
    if header.contains(" for ") {
        return None;
    }
    let mut rest = header.strip_prefix("impl")?.trim_start();
    if rest.starts_with('<') {
        let bytes = rest.as_bytes();
        let mut depth = 0;
        let mut end = 0;
        for (i, b) in bytes.iter().enumerate() {
            match b {
                b'<' => depth += 1,
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = rest[end..].trim_start();
    }
    let path: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':' || *c == '$')
        .collect();
    Some(path.rsplit("::").next().unwrap_or(&path).to_string())
}

/// Each `impl` block of a text: its target, its items and the macros it invokes.
fn impls_of(text: &str) -> Vec<(String, BTreeSet<String>, Vec<String>)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    for at in words(text, "impl") {
        let Some(open) = text[at..].find('{').map(|o| at + o) else {
            continue;
        };
        let header = &text[at..open];
        if header.contains(';') {
            continue;
        }
        let Some(target) = impl_target(header) else {
            continue;
        };
        let Some(close) = closing(bytes, open) else {
            continue;
        };
        let (items, invoked) = items_of(&text[open + 1..close]);
        out.push((target, items, invoked));
    }
    out
}

fn macros_of(text: &str) -> (BTreeMap<String, Macro>, Vec<(usize, usize)>) {
    let bytes = text.as_bytes();
    let mut out = BTreeMap::new();
    let mut spans = Vec::new();
    for at in words(text, "macro_rules") {
        let after = &text[at + "macro_rules".len()..];
        let Some(rest) = after.trim_start().strip_prefix('!') else {
            continue;
        };
        let name = ident_after(rest, 0);
        let Some(open) = text[at..].find('{').map(|o| at + o) else {
            continue;
        };
        let Some(close) = closing(bytes, open) else {
            continue;
        };
        spans.push((at, close));
        let body = &text[open + 1..close];
        let mut m = Macro {
            derives: derives_for_parameter(body),
            ..Macro::default()
        };
        if let Some(arrow) = body.find("=>") {
            let matcher = &body[..arrow];
            let mut depth_repeat = 0i32;
            let mb = matcher.as_bytes();
            let mut i = 0;
            while i < mb.len() {
                if mb[i] == b'$' && mb.get(i + 1) == Some(&b'(') {
                    depth_repeat += 1;
                    i += 2;
                    continue;
                }
                if mb[i] == b')' && depth_repeat > 0 {
                    depth_repeat -= 1;
                }
                if mb[i] == b'$' {
                    let name = ident_after(&matcher[i + 1..], 0);
                    let tail = &matcher[i + 1 + name.len()..];
                    if depth_repeat == 0 && tail.trim_start().starts_with(":ident") {
                        m.params.push(name);
                    } else if depth_repeat == 0 {
                        m.params.push(String::new());
                    }
                }
                i += 1;
            }
            let rules = &body[arrow + 2..];
            m.impls = impls_of(rules);
            let mut outside = rules.to_string();
            for (target, _, _) in &m.impls {
                let _ = target;
            }
            if let Some(open) = rules.find('{') {
                if let Some(close) = closing(rules.as_bytes(), open) {
                    outside = rules[open + 1..close].to_string();
                }
            }
            let without_impls = strip_impls(&outside);
            let (items, invoked) = items_of(&without_impls);
            m.items = items;
            m.invoked = invoked;
        }
        out.insert(name, m);
    }
    (out, spans)
}

fn strip_impls(text: &str) -> String {
    let mut out = text.to_string();
    let bytes = text.as_bytes();
    for at in words(text, "impl") {
        if let Some(open) = text[at..].find('{').map(|o| at + o) {
            if let Some(close) = closing(bytes, open) {
                let blanked = " ".repeat(close + 1 - at);
                out.replace_range(at..=close, &blanked);
            }
        }
    }
    out
}

fn expand(
    macros: &BTreeMap<String, Macro>,
    names: &[String],
    seen: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for name in names {
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(m) = macros.get(name) {
            out.extend(m.items.iter().cloned());
            out.extend(expand(macros, &m.invoked, seen));
        }
    }
    out
}

/// The surface of the crate whose source is under `roots`.
pub fn surface(roots: &[&str]) -> Surface {
    let files = sources(roots);
    let mut macros = BTreeMap::new();
    for (_, text) in &files {
        macros.extend(macros_of(text).0);
    }
    let mut out = Surface::default();
    let mut outsides: BTreeMap<&Path, String> = BTreeMap::new();
    for (path, text) in &files {
        let (_, spans) = macros_of(text);
        let mut outside = text.clone();
        for (start, end) in &spans {
            let blanked = " ".repeat(end + 1 - start);
            outside.replace_range(*start..=*end, &blanked);
        }
        outsides.insert(path, outside.clone());
        out.functions.extend(items_of(&outside).0);
        for at in words(&outside, "fn") {
            let rest = &outside[at + 2..];
            let name = ident_after(rest, 0);
            let signature = &rest[..rest.find(['{', ';']).unwrap_or(rest.len())];
            let spaced = signature.split_whitespace().collect::<Vec<_>>().join(" ");
            let flat: String = parameters_of(&spaced).split_whitespace().collect();
            if !name.is_empty()
                && flat
                    .split([',', '('])
                    .any(|p| p.trim_end_matches(')').ends_with(":char"))
            {
                out.takes_char.insert(name);
            }
        }
        for (target, items, invoked) in impls_of(&outside) {
            let mut all = items;
            all.extend(expand(&macros, &invoked, &mut BTreeSet::new()));
            out.members.entry(target).or_default().extend(all);
        }
        let bytes = outside.as_bytes();
        for (name, m) in &macros {
            for at in words(&outside, name) {
                let after = outside[at + name.len()..].trim_start();
                let Some(after) = after.strip_prefix('!') else {
                    continue;
                };
                let open = outside.len() - after.trim_start().len();
                if !matches!(bytes.get(open), Some(b'(' | b'{' | b'[')) {
                    continue;
                }
                let Some(close) = closing(bytes, open) else {
                    continue;
                };
                let inside = strip_attributes(&outside[open + 1..close]);
                let given = out.macro_given.entry(name.clone()).or_default();
                for word in inside.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                    if !word.is_empty() {
                        given.insert(word.to_string());
                    }
                }
                let args: Vec<String> = inside.split(',').map(|a| a.trim().to_string()).collect();
                for (target, items, invoked) in &m.impls {
                    let Some(param) = target.strip_prefix('$') else {
                        continue;
                    };
                    let Some(position) = m.params.iter().position(|p| p == param) else {
                        continue;
                    };
                    let Some(bound) = args.get(position) else {
                        continue;
                    };
                    let mut all = items.clone();
                    all.extend(expand(&macros, invoked, &mut BTreeSet::new()));
                    out.members.entry(bound.clone()).or_default().extend(all);
                }
            }
        }
        for kind in ["struct", "enum"] {
            for at in words(text, kind) {
                let name = ident_after(text, at + kind.len());
                if name.is_empty() || name.starts_with('$') {
                    continue;
                }
                let before = &text[..at];
                let start = before.rfind(['}', ';']).map_or(0, |p| p + 1);
                if before[start..].contains("derive(") && before[start..].contains("Debug") {
                    out.derived.insert(name);
                }
            }
        }
        for at in words(text, "impl") {
            let header: String = text[at..].chars().take_while(|c| *c != '{').collect();
            if header.contains("Debug for ") {
                let name = header.rsplit("Debug for ").next().unwrap_or("");
                let name = ident_after(name, 0);
                out.by_hand.insert(short_type(&name).to_string());
            }
        }
    }
    // The crate's exports: the public items of `lib.rs`, and of each public module through
    // public modules, by their own names.
    let mut open: Vec<PathBuf> = files
        .iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n == "lib.rs"))
        .map(|(p, _)| p.clone())
        .collect();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    while let Some(path) = open.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let Some(outside) = outsides.get(path.as_path()) else {
            continue;
        };
        for name in exports_of(outside) {
            if !out.exports.insert(name.clone()) {
                out.shared_exports.insert(name);
            }
        }
        let dir = if path
            .file_name()
            .is_some_and(|n| n == "lib.rs" || n == "mod.rs")
        {
            path.parent().map(Path::to_path_buf).unwrap_or_default()
        } else {
            path.with_extension("")
        };
        for name in public_modules(outside) {
            for file in [
                dir.join(format!("{name}.rs")),
                dir.join(&name).join("mod.rs"),
            ] {
                if outsides.contains_key(file.as_path()) {
                    open.push(file);
                }
            }
        }
    }
    out.macro_derives = macros
        .iter()
        .filter(|(_, m)| m.derives)
        .map(|(n, _)| n.clone())
        .collect();
    out
}

/// The constructors of an entry, each of which `asks!` calls with the name of the call it makes:
/// an adapter that calls one itself names its entry as it likes, which nothing holds.
pub const CONSTRUCTORS: [&str; 3] = ["ReadEntry::", "WriteEntry::", "WriteText::"];

/// Each entry an adapter's files build by hand, outside `asks!`, by file and line.
pub fn hand_built(files: &[(PathBuf, String)]) -> Vec<String> {
    let mut faults = Vec::new();
    for (path, text) in files {
        for (at, line) in text.lines().enumerate() {
            for ctor in CONSTRUCTORS {
                let Some(from) = line.find(ctor) else {
                    continue;
                };
                let rest = &line[from + ctor.len()..];
                let name = ident_after(rest, 0);
                if !name.is_empty() && rest[name.len()..].starts_with('(') {
                    faults.push(format!(
                        "{}:{}: an entry built by hand by {ctor}{name}, whose name nothing holds: \
                         asks! names it for the call it makes",
                        path.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into()),
                        at + 1
                    ));
                }
            }
        }
    }
    faults
}

/// What is wrong with each type an adapter states its macro declares with `Debug` derived: a
/// macro of the crate whose rules derive it, and an invocation of it that names the type.
pub fn macro_debug_faults(surface: &Surface, stated: &[(&str, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    for (ty, mac) in stated {
        // A type the crate declares itself is no macro's, whatever an invocation names.
        if surface.derived.contains(*ty) || surface.by_hand.contains(*ty) {
            faults.push(format!(
                "the adapter states {ty} declared by the macro {mac}, and the crate declares it \
                 outside a macro"
            ));
        } else if !surface.macro_derives.contains(*mac) {
            faults.push(format!(
                "the adapter states {ty} declared by the macro {mac}, whose rules derive no \
                 Debug of a type they declare"
            ));
        } else if !surface
            .macro_given
            .get(*mac)
            .is_some_and(|g| g.contains(*ty))
        {
            faults.push(format!(
                "the adapter states {ty} declared by the macro {mac}, which no invocation of it \
                 names"
            ));
        }
    }
    faults
}

fn strip_attributes(text: &str) -> String {
    let mut out = String::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' && bytes.get(i + 1) == Some(&b'[') {
            if let Some(close) = closing(bytes, i + 1) {
                i = close + 1;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// The depth in braces of each byte of a source.
fn depths(text: &str) -> Vec<usize> {
    let mut depth = vec![0usize; text.len() + 1];
    let mut d = 0usize;
    for (i, b) in text.bytes().enumerate() {
        depth[i] = d;
        match b {
            b'{' => d += 1,
            b'}' => d = d.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

/// The items a source makes public at its own root, as `lib.rs` at the crate's: those outside
/// every brace, so that a method of an `impl` is a member of its type and no export.
fn exports_of(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let depth = depths(text);
    for at in words(text, "pub") {
        if depth[at] > 0 {
            continue;
        }
        let rest = text[at + 3..].trim_start();
        if let Some(rest) = rest.strip_prefix("use ") {
            let end = rest.find(';').unwrap_or(rest.len());
            let item = &rest[..end];
            let names = match (item.find('{'), item.rfind('}')) {
                (Some(open), Some(close)) => item[open + 1..close].to_string(),
                _ => item.rsplit("::").next().unwrap_or(item).to_string(),
            };
            for name in names.split(',') {
                let name = name.trim();
                let name = name.rsplit(" as ").next().unwrap_or(name);
                let name = name.rsplit("::").next().unwrap_or(name).trim();
                if !name.is_empty() && name != "self" {
                    out.insert(name.to_string());
                }
            }
        } else {
            // A function's qualifiers come before `fn`: `pub const fn` is a function.
            let mut rest = rest;
            while let Some(after) = ["const ", "unsafe ", "async "]
                .iter()
                .find_map(|q| rest.strip_prefix(q).map(str::trim_start))
                .filter(|a| a.starts_with("fn ") || a.starts_with("unsafe "))
            {
                rest = after;
            }
            for kind in [
                "struct ", "enum ", "fn ", "const ", "trait ", "type ", "mod ", "static ",
            ] {
                if let Some(name) = rest.strip_prefix(kind) {
                    out.insert(ident_after(name, 0));
                }
            }
        }
    }
    out
}

/// The modules a source declares public outside every brace, each in a file of its own: `pub mod
/// name;`.
fn public_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let depth = depths(text);
    for at in words(text, "pub") {
        if depth[at] > 0 {
            continue;
        }
        let Some(rest) = text[at + 3..].trim_start().strip_prefix("mod ") else {
            continue;
        };
        let rest = rest.trim_start();
        let name = ident_after(rest, 0);
        if !name.is_empty() && rest[name.len()..].trim_start().starts_with(';') {
            out.push(name);
        }
    }
    out
}

/// A receiver is a type of the crate, of a format whose `F` is not, and no format's `F`: else
/// a receiver would take a format type's members from the hold of its own entries.
fn receiver_faults(adapter: &Adapter, crate_root: &str, faults: &mut Vec<String>) {
    let own: BTreeSet<&str> = adapter
        .formats
        .iter()
        .map(|f| f.own_type().trim_start_matches('&'))
        .collect();
    for f in &adapter.formats {
        let Some(receiver) = f.receiver() else {
            continue;
        };
        let name = f.name();
        if !receiver.starts_with(crate_root) {
            faults.push(format!(
                "the format {name} names the receiver {receiver}, which is no type of the crate"
            ));
        }
        if f.own_type().trim_start_matches('&').starts_with(crate_root) {
            faults.push(format!(
                "the format {name} names the receiver {receiver}, and its own type {} is the \
                 crate's",
                f.own_type()
            ));
        }
        if own.contains(receiver) {
            faults.push(format!(
                "the format {name} names the receiver {receiver}, which is a format's own type"
            ));
        }
    }
}

/// The surface held: each export asked or set aside, each member of each format asked or named
/// unasked, both ways, and each error type's `Debug` derived.
pub fn surface_faults(hub: &Hub) -> Vec<String> {
    let adapter = hub.adapter;
    let mut faults = Vec::new();
    let surface = surface(adapter_roots(hub));
    let mut asked: BTreeSet<String> = BTreeSet::new();
    for f in &adapter.formats {
        asked.insert(short_type(f.type_name()).to_string());
        asked.extend(f.refusals().iter().map(|r| r.type_name.to_string()));
        asked.extend(
            f.asked_types()
                .into_iter()
                .map(|t| short_type(t).to_string()),
        );
        asked.extend(f.members().0.iter().map(|m| m.to_string()));
    }
    let set_aside: BTreeMap<&str, &str> = adapter.set_aside.iter().copied().collect();
    if hub.on("the surface") {
        for name in surface.exports.difference(&asked) {
            if !set_aside.contains_key(name.as_str()) {
                faults.push(format!("the export {name} is neither asked nor set aside"));
            }
        }
        for name in set_aside.keys() {
            if !surface.exports.contains(*name) {
                faults.push(format!(
                    "the adapter sets aside {name}, which the crate does not export"
                ));
            } else if asked.contains(*name) {
                faults.push(format!(
                    "the adapter sets aside {name}, which the reader asks"
                ));
            }
        }
        let crate_root = format!("{}::", adapter.crate_name);
        receiver_faults(adapter, &crate_root, &mut faults);
        for f in &adapter.formats {
            for name in f.forms_unvalued() {
                faults.push(format!(
                    "the format {} marks {name} as answering the form, and states no value of a \
                     form",
                    f.name()
                ));
            }
        }
        // A type that serves several formats is asked by them all: its members are those any of
        // them asks or names unasked.
        let mut of_type: BTreeMap<String, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
        for f in &adapter.formats {
            // A format held by reference is the type it refers to.
            let ty = f.type_name().trim_start_matches('&');
            if ty.starts_with(&crate_root) {
                let (entries, unasked) = f.members();
                let held = of_type.entry(short_type(ty).to_string()).or_default();
                held.0.extend(entries);
                held.1.extend(unasked.iter().map(|(n, _)| *n));
            }
            for (other, name) in f.host_entries() {
                if other.starts_with(&crate_root) {
                    faults.push(format!(
                        "the format {} states {name} of {other} the host's, which is a type of \
                         the crate",
                        f.name()
                    ));
                } else if surface.functions.contains(name)
                    || surface.exports.contains(name)
                    || surface.members.values().any(|m| m.contains(name))
                {
                    faults.push(format!(
                        "the format {} states {name} of {other} the host's, and the crate has an \
                         item {name}",
                        f.name()
                    ));
                }
            }
            for (other, name) in f.members_of_others() {
                if !other.starts_with(&crate_root) {
                    faults.push(format!(
                        "the format {} asks {name} of {other}, which is no type of the crate",
                        f.name()
                    ));
                    continue;
                }
                of_type
                    .entry(short_type(other).to_string())
                    .or_default()
                    .0
                    .insert(name);
            }
        }
        for (ty, (entries, unasked)) in &of_type {
            let members = surface.members.get(ty).cloned().unwrap_or_default();
            let sinks = |name: &str| format!("{name}({SINK_FORM})");
            for name in &members {
                if name.ends_with(&format!("({SINK_FORM})")) {
                    continue;
                }
                if !entries.contains(name.as_str()) && !unasked.contains(name.as_str()) {
                    faults.push(format!(
                        "the member {ty}::{name} is neither asked nor named unasked"
                    ));
                }
            }
            // A member that reads a text or writes into a sink is asked of every case: none is
            // unasked, whatever the adapter says of it.
            if hub.on("a cause of an adapter") {
                for name in unasked {
                    let forms = [STR_FORM, OCTETS_FORM].map(|f| format!("{name}({f})"));
                    if members.contains(&sinks(name)) || forms.iter().any(|f| members.contains(f)) {
                        faults.push(format!(
                            "the adapter names {ty}::{name} unasked, which reads a text or \
                             writes into a sink, as every case asks"
                        ));
                    }
                }
            }
            for name in entries.iter().chain(unasked.iter()) {
                // A form of a member the source has is the entry's, whether its signature takes
                // that form or not: a write states the forms of its value both.
                let of_member = name
                    .split_once('(')
                    .is_some_and(|(bare, _)| members.contains(bare));
                if !members.contains(*name) && !of_member {
                    faults.push(format!(
                        "the adapter names {ty}::{name}, which the source of {ty} has not"
                    ));
                }
            }
            for name in entries.intersection(unasked) {
                faults.push(format!(
                    "the adapter names {ty}::{name} unasked, and asks it"
                ));
            }
        }
        for f in &adapter.formats {
            if !f
                .type_name()
                .trim_start_matches('&')
                .starts_with(&crate_root)
            {
                // A format of functions alone, as a library of no formats has: its type is the
                // adapter's, and each entry is a function the crate exports.
                for name in f.members().0 {
                    // A function's forms are its signature's, which no export names.
                    if !name.contains('(') && !surface.exports.contains(name) {
                        faults.push(format!(
                            "the adapter asks {name} of {}, which the crate does not export",
                            f.name()
                        ));
                    }
                }
                // Each read's form is one its function's parameters take.
                if f.receiver().is_none() {
                    for name in f.read_forms() {
                        let bare = name.split('(').next().unwrap_or("");
                        // A function of a `char` is asked by a read of a text of one character.
                        let of_char = name.ends_with(&format!("({STR_FORM})"))
                            && surface.takes_char.contains(bare);
                        if surface.exports.contains(bare)
                            && !surface.functions.contains(&name)
                            && !of_char
                        {
                            faults.push(format!(
                                "the adapter asks {name} of {}, a form of the text the \
                                 function's parameters do not take",
                                f.name()
                            ));
                        }
                    }
                }
            }
        }
    }
    if hub.on("the members of a value") {
        let crate_root = format!("{}::", adapter.crate_name);
        // A value type that is a format's receiver has its members held as the format's.
        let receivers: BTreeSet<&str> = adapter.formats.iter().map(|f| f.type_name()).collect();
        let answered: BTreeSet<String> = adapter
            .formats
            .iter()
            .filter(|f| f.value_type().starts_with(&crate_root))
            .filter(|f| !receivers.contains(f.value_type()))
            .map(|f| short_type(f.value_type()).to_string())
            .collect();
        let stated: BTreeMap<&str, &[(&str, Member)]> =
            adapter.value_members.iter().copied().collect();
        for ty in &answered {
            let members = surface.members.get(ty).cloned().unwrap_or_default();
            let Some(list) = stated.get(ty.as_str()) else {
                if !members.is_empty() {
                    faults.push(format!(
                        "the type {ty}, which a read answers, has public members {members:?}, \
                         which the adapter states not, each asked or unasked"
                    ));
                }
                continue;
            };
            let named: BTreeSet<&str> = list.iter().map(|(n, _)| *n).collect();
            for name in &members {
                if !named.contains(name.as_str()) && !name.contains('(') {
                    faults.push(format!(
                        "the member {ty}::{name} of a value is neither asked nor named unasked"
                    ));
                }
            }
            for name in &named {
                if !members.contains(*name) {
                    faults.push(format!(
                        "the adapter names {ty}::{name}, which the source of {ty} has not"
                    ));
                }
            }
        }
        for ty in stated.keys() {
            if !answered.contains(*ty) {
                faults.push(format!(
                    "the adapter states the members of {ty}, which no read answers"
                ));
            }
        }
    }
    let by_hand: BTreeMap<&str, &str> = adapter.debug_by_hand.iter().copied().collect();
    let errors: BTreeSet<&str> = adapter
        .formats
        .iter()
        .flat_map(|f| f.refusals().iter().map(|r| r.type_name))
        .collect();
    if hub.on("a variant stands for one name") {
        let source: String = sources(adapter.source)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        for f in &adapter.formats {
            let mut taken: BTreeMap<&str, &str> = BTreeMap::new();
            for row in f.refusals().iter().filter(|r| r.stands) {
                let [name] = row.names else {
                    faults.push(format!(
                        "{}: the variant {}::{} stands for {:?}, and stands for one name alone",
                        f.name(),
                        row.type_name,
                        row.variant,
                        row.names
                    ));
                    continue;
                };
                if let Some(other) = taken.insert(name, row.variant) {
                    faults.push(format!(
                        "{}: the variants {other} and {} both stand for {name}",
                        f.name(),
                        row.variant
                    ));
                }
                if words(&source, row.variant).is_empty() {
                    faults.push(format!(
                        "{}: the variant {}::{} stands for {name}, and the source has no {}",
                        f.name(),
                        row.type_name,
                        row.variant,
                        row.variant
                    ));
                }
            }
        }
    }
    // The adapter's own files are the port's `tests/hub`, of an adapter of the port's crate.
    let of_port = adapter.crate_name == env!("CARGO_PKG_NAME").replace('-', "_");
    if hub.on("an entry is asks!'s") && (of_port || hub.plant.adapter_text.is_some()) {
        let files = match hub.plant.adapter_text {
            Some(text) => vec![(PathBuf::from("adapter.rs"), text.to_string())],
            None => sources(&["tests/hub"]),
        };
        faults.extend(hand_built(&files));
    }
    if hub.on("the Debug is derived") {
        faults.extend(macro_debug_faults(&surface, &adapter.debug_in_macro));
        let in_macro: BTreeSet<&str> = adapter.debug_in_macro.iter().map(|(t, _)| *t).collect();
        for name in errors {
            let derived = (surface.derived.contains(name) || in_macro.contains(name))
                && !surface.by_hand.contains(name);
            if !derived && !by_hand.contains_key(name) {
                faults.push(format!(
                    "the Debug of {name} is not derived, so the reader reaches not every field \
                     through it"
                ));
            }
        }
    }
    faults
}

fn adapter_roots<'a>(hub: &Hub<'a>) -> &'a [&'a str] {
    hub.adapter.source
}
