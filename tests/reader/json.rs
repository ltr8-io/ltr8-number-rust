//! A suite's JSON as the contract lays it out, and its text values.
//!
//! The JSON parser keeps the last of a repeated key and sorts no key of its own choosing, so a
//! file is held by writing it back in the contract's layout and comparing the two: a key given
//! twice, a key out of order and a space out of place each make the two differ.

use serde_json::{Map, Value};

/// The JSON of a suite.
pub type Json = Value;

/// The keys of a case, in the contract's order.
pub const CASE_KEYS: [&str; 9] = [
    "id", "format", "options", "input", "octets", "value", "refused", "accepted", "written",
];

/// The keys of a refusal, in the contract's order.
pub const REFUSAL_KEYS: [&str; 5] = ["reason", "index", "constraint", "count", "options"];

/// The greatest magnitude of a number of the suite, 2^53 - 1.
pub const LARGEST: u64 = 9_007_199_254_740_991;

/// A string as Python's `json.dumps` writes it with `ensure_ascii`.
pub fn string_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

/// The order the keys of an object are written in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Ascending, compared as ASCII.
    Sorted,
    /// A case's own: its keys in the contract's order, its refusal in its own.
    Case,
    /// A refusal's.
    Refusal,
}

/// A value as the contract lays it out: `, ` and `: `, the keys in `order`.
pub fn json_text(value: &Json, order: Order) -> String {
    match value {
        Value::Object(map) => {
            let keys = ordered_keys(map, order);
            let inner: Vec<String> = keys
                .iter()
                .map(|key| {
                    let within = if order == Order::Case && key.as_str() == "refused" {
                        Order::Refusal
                    } else {
                        Order::Sorted
                    };
                    format!(
                        "{}: {}",
                        string_text(key),
                        json_text(&map[key.as_str()], within)
                    )
                })
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(|v| json_text(v, Order::Sorted)).collect();
            format!("[{}]", inner.join(", "))
        }
        Value::String(text) => string_text(text),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Null => "null".to_string(),
    }
}

fn ordered_keys(map: &Map<String, Json>, order: Order) -> Vec<String> {
    let fixed: &[&str] = match order {
        Order::Sorted => &[],
        Order::Case => &CASE_KEYS,
        Order::Refusal => &REFUSAL_KEYS,
    };
    let mut keys: Vec<String> = fixed
        .iter()
        .filter(|k| map.contains_key(**k))
        .map(|k| k.to_string())
        .collect();
    let mut rest: Vec<String> = map
        .keys()
        .filter(|k| !fixed.contains(&k.as_str()))
        .cloned()
        .collect();
    rest.sort();
    keys.extend(rest);
    keys
}

/// A file of a suite as the contract lays it out.
pub fn file_text(family: &str, about: &str, cases: &[Json]) -> String {
    let mut out = format!(
        "{{\"family\": {}, \"about\": {}, \"cases\": [\n",
        string_text(family),
        string_text(about)
    );
    for (at, case) in cases.iter().enumerate() {
        out.push_str(&json_text(case, Order::Case));
        if at + 1 < cases.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]}\n");
    out
}

/// Whether a code point is a surrogate.
pub fn is_surrogate(code_point: u64) -> bool {
    (0xD800..=0xDFFF).contains(&code_point)
}

/// A text value: a sequence of code points, which a Rust string holds unless one is a lone
/// surrogate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// The code points.
    pub points: Vec<u32>,
    /// The text as a string, where it holds no lone surrogate.
    pub string: Option<String>,
}

impl Text {
    /// A text of a string.
    pub fn of(text: &str) -> Text {
        Text {
            points: text.chars().map(u32::from).collect(),
            string: Some(text.to_string()),
        }
    }

    /// Its length in code points.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether it holds a lone surrogate.
    pub fn lone(&self) -> bool {
        self.string.is_none()
    }
}

/// A text value read: a string that holds no lone surrogate, or exactly when the text holds one,
/// an array of its code points that holds no surrogate pair.
pub fn text_of(value: &Json) -> Result<Text, String> {
    match value {
        Value::String(text) => Ok(Text::of(text)),
        Value::Array(items) => {
            let mut points = Vec::with_capacity(items.len());
            for item in items {
                match item.as_u64() {
                    Some(n) if n <= 0x10_FFFF => points.push(n as u32),
                    _ => return Err("an array of code points holds what is no code point".into()),
                }
            }
            if !points.iter().any(|p| is_surrogate(u64::from(*p))) {
                return Err("an array of code points holds no lone surrogate".into());
            }
            for pair in points.windows(2) {
                if (0xD800..=0xDBFF).contains(&pair[0]) && (0xDC00..=0xDFFF).contains(&pair[1]) {
                    return Err("an array of code points holds a surrogate pair".into());
                }
            }
            Ok(Text {
                points,
                string: None,
            })
        }
        _ => Err("a text is neither a string nor an array".into()),
    }
}

/// Whether a value holds a text written as an array of code points, anywhere: no shape a hub
/// gives holds an array of integers one of which is a surrogate but a text.
pub fn holds_code_points(value: &Json) -> bool {
    match value {
        Value::Array(items) => {
            let integers = !items.is_empty() && items.iter().all(|v| v.as_u64().is_some());
            (integers && items.iter().any(|v| v.as_u64().is_some_and(is_surrogate)))
                || items.iter().any(holds_code_points)
        }
        Value::Object(map) => map.values().any(holds_code_points),
        _ => false,
    }
}

/// Every text within a value read, each array of code points held as a text value: the fault of
/// the first that is none.
pub fn texts_faults(value: &Json) -> Option<String> {
    match value {
        Value::Array(items) => {
            let integers = !items.is_empty() && items.iter().all(|v| v.as_u64().is_some());
            if integers && items.iter().any(|v| v.as_u64().is_some_and(is_surrogate)) {
                return text_of(value).err();
            }
            items.iter().find_map(texts_faults)
        }
        Value::Object(map) => map.values().find_map(texts_faults),
        _ => None,
    }
}

/// The fault of a value that holds `null`, a number that is no integer, or one past 2^53 - 1.
pub fn number_fault(value: &Json) -> Option<String> {
    match value {
        Value::Null => Some("a null".into()),
        Value::Number(n) => {
            let wide = match (n.as_u64(), n.as_i64()) {
                (Some(u), _) => u > LARGEST,
                (None, Some(i)) => i.unsigned_abs() > LARGEST,
                (None, None) => return Some(format!("the number {n} is no integer")),
            };
            wide.then(|| format!("the number {n} is past 2^53 - 1"))
        }
        Value::Array(items) => items.iter().find_map(number_fault),
        Value::Object(map) => map.values().find_map(number_fault),
        _ => None,
    }
}

/// Whether two values are the same, as the suite states values: a boolean is no number, and a
/// number is the integer it states.
pub fn same_json(a: &Json, b: &Json) -> bool {
    match (a, b) {
        // A number of the same type alone: an integer is no float of its value.
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(x), Some(y)) => x == y,
            _ if x.is_u64() && y.is_u64() => x.as_u64() == y.as_u64(),
            _ if x.is_f64() && y.is_f64() => {
                x.as_f64().map(f64::to_bits) == y.as_f64().map(f64::to_bits)
            }
            _ => false,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same_json(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k.as_str()).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

/// A value shortened for a message: its layout, cut at 120 characters.
pub fn shown(value: &Json) -> String {
    let text = json_text(value, Order::Sorted);
    if text.len() <= 120 {
        text
    } else {
        let cut: String = text.chars().take(117).collect();
        format!("{cut}...")
    }
}

/// The octets a base16 text states: lower-case digits alone, in pairs.
pub fn octets_of_base16(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    text.as_bytes()
        .chunks(2)
        .map(|pair| Some(digit(pair[0])? * 16 + digit(pair[1])?))
        .collect()
}

/// The code points octets decode to, each maximal subpart of an ill-formed sequence counting one,
/// as the Unicode Standard's section 3.9 and Rust's own lossy decoder count them.
pub fn code_points_of_octets(octets: &[u8]) -> usize {
    String::from_utf8_lossy(octets).chars().count()
}
