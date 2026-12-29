//! Asks the library every case of the hub's conformance suite but those of a lone surrogate,
//! through the formats.

mod suite;

use std::collections::BTreeMap;
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign as BigSign};
use ltr8_number::{
    ComplexForm, ComplexFormat, Constraint, DecimalFormat, DecimalWriter, DecimalWriterError,
    FloatFormat, IntegerFormat, IntegerSize, Limit, NumberForm, NumberGrammar, NumberParserError,
    RationalForm, RationalFormat, Reason, Rounding, Sign, SpecialValue, Width, float_text,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// What a read answers, in the suite's terms.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(Value),
    Reason(&'static str, usize),
    /// A refusal of the limit kind: the limit's name in the suite's terms, and its index, which
    /// the exponent has none of.
    Limit(&'static str, Option<usize>),
    Constraint(&'static str),
}

/// A case's grammar and the format of the case's format built from its options.
enum Format {
    Grammar,
    Rational(RationalFormat),
    Complex(ComplexFormat),
    Integer(IntegerFormat),
    Decimal(DecimalFormat),
    Float(FloatFormat),
}

/// How a case's options come out.
enum Made {
    Built(NumberGrammar, Box<Format>),
    Refused,
    /// A figure below zero, which its Rust type holds no value for, so that no program can ask
    /// it.
    Unspeakable(&'static str),
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-number", "LTR8_HUB_NUMBER"));
    let mut failures = Vec::new();
    let mut skipped = 0;
    let mut octets = 0;
    let mut unspeakable: BTreeMap<&str, usize> = BTreeMap::new();
    let mut run: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        if matches!(case.asked, Asked::LoneSurrogates) {
            skipped += 1;
            continue;
        }
        if matches!(case.asked, Asked::Octets(_)) {
            octets += 1;
        }
        *run.entry(&case.format).or_default() += 1;
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable(option)) => *unspeakable.entry(option).or_default() += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let ran: usize = run.values().sum();
    println!(
        "{} files, {ran} cases run, {} passed, {skipped} skipped for lone_surrogates, {} faults; \
         {} of those run give a figure below zero, which a u64 cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len(),
        unspeakable.values().sum::<usize>()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    let formats = [
        ("binary32", 1281),
        ("binary64", 1608),
        ("binary64-text", 3),
        ("complex", 1800),
        ("decimal", 1390),
        ("decimal-text", 884),
        ("hex-float", 1469),
        ("hex-float32", 1431),
        ("int64", 1581),
        ("integer", 1411),
        ("number", 9180),
        ("rational", 1339),
        ("scan", 6251),
        ("uint64", 397),
    ];
    let lone = 7;
    let formats = formats.map(|(format, count)| {
        let lone = suite
            .cases
            .iter()
            .filter(|case| case.format == format && matches!(case.asked, Asked::LoneSurrogates))
            .count();
        (format, count - lone)
    });
    assert_eq!(run, BTreeMap::from(formats));
    assert_eq!((suite.files, ran, skipped), (29, 30025 - lone, lone));
    assert_eq!(
        octets, 779,
        "the cases of octets are run, and none is skipped"
    );
    let negative = [
        ("bits", 24),
        ("max_decimal_integer_digits", 2),
        ("max_fraction_digits", 3),
        ("max_integer_digits", 3),
        ("max_length", 13),
        ("min_fraction_digits", 1),
        ("min_length", 11),
    ];
    assert_eq!(
        unspeakable,
        BTreeMap::from(negative),
        "the cases of a figure below zero"
    );
}

/// An option the reader passed over would leave a case that passes for another reason, as this one
/// does on its `max_length`.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |format: &str, options: Value| {
        judge(&Case {
            id: "a-case".into(),
            format: format.into(),
            options: options.as_object().expect("an object").clone(),
            asked: Asked::Options,
            answer: Answer::Options,
        })
        .map(|_| ())
    };
    assert_eq!(judged("int64", json!({ "max_length": 0 })), Ok(()));
    for (format, options) in [
        ("int64", json!({ "max_length": 0, "allow_commas": true })),
        ("int64", json!({ "max_length": 0, "refuse_overflow": true })),
        (
            "decimal",
            json!({ "max_length": 0, "allow_integral_decimals": true }),
        ),
        ("number", json!({ "max_length": 0, "min": "1" })),
        (
            "rational",
            json!({ "max_length": 0, "size": {"bits": 8, "signed": true} }),
        ),
        ("decimal-text", json!({ "max_length": 3 })),
    ] {
        let refusal = judged(format, options).expect_err("a fault");
        assert!(refusal.contains("does not know"), "{refusal}");
    }
}

enum Asking {
    Asked,
    Unspeakable(&'static str),
}

fn judge(case: &Case) -> Result<Asking, String> {
    check_options(case)?;
    if case.format == "decimal-text" {
        return judge_decimal_text(case, None);
    }
    if let Asked::Value(value) = &case.asked {
        return judge_write(case, value);
    }
    let (grammar, format) = match (make(&case.format, &case.options)?, &case.answer) {
        (Made::Built(..), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Built(grammar, format), _) => (grammar, format),
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable(option), Answer::Options) => return Ok(Asking::Unspeakable(option)),
        _ => return Err("the options are refused".into()),
    };
    let (octets, units): (&[u8], Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes(), Some(text)),
        Asked::Octets(octets) => (octets, None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(value) => Said::Accepted(value.clone()),
        // A case refused for a listed limit passes only if the refusal is of the limit kind.
        Answer::Reason(reason, index) if limits().contains(reason.as_str()) => Said::Limit(
            limit_named(reason)?,
            Some(byte_index(units, octets, *index)?),
        ),
        Answer::Reason(reason, index) => {
            Said::Reason(reason_named(reason)?, byte_index(units, octets, *index)?)
        }
        Answer::Constraint(constraint) if limits().contains(constraint.as_str()) => {
            Said::Limit(limit_named(constraint)?, None)
        }
        Answer::Constraint(constraint) => Said::Constraint(constraint_named(constraint)?),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };
    // A slice of a larger text is read as if it were all there is.
    let mut larger = vec![b'9'];
    larger.extend(octets);
    larger.push(b'9');
    let slice = &larger[1..=octets.len()];
    let mut said = vec![
        ("bytes", ask(case, &grammar, &format, octets)?),
        ("slice of bytes", ask(case, &grammar, &format, slice)?),
    ];
    if let Some(text) = units {
        let larger = format!("9{text}9");
        let slice = &larger[1..=text.len()];
        said.push(("text", ask(case, &grammar, &format, text)?));
        said.push(("slice of text", ask(case, &grammar, &format, slice)?));
    }
    if case.options.is_empty() {
        let standard = standard(&case.format)?;
        let answer = ask(case, &NumberGrammar::JSON, &standard, octets)?;
        said.push(("constant", answer));
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if let Some(text) = units {
        write_back(&format, text, &expected)?;
    }
    Ok(Asking::Asked)
}

/// The suite counts code points, and the library counts the bytes of a text's UTF-8, which are the
/// octets of a case that states some.
fn byte_index(text: Option<&str>, octets: &[u8], index: usize) -> Result<usize, String> {
    match text {
        Some(text) => {
            if index > text.chars().count() {
                return Err(format!(
                    "states the index {index}, past the end of its text"
                ));
            }
            Ok(text.chars().take(index).map(char::len_utf8).sum())
        }
        None if index > octets.len() => Err(format!(
            "states the index {index}, past the end of its octets"
        )),
        None => Ok(index),
    }
}

fn judge_write(case: &Case, value: &Value) -> Result<Asking, String> {
    match case.format.as_str() {
        "binary64-text" => {
            let Answer::Written(written) = &case.answer else {
                return Err("states no text written".into());
            };
            let bits = value.as_str().ok_or("no bits")?;
            let bits = u64::from_str_radix(bits, 16).map_err(|_| "no bits")?;
            let text = float_text(f64::from_bits(bits));
            if text != *written {
                return Err(format!("expected {written}, wrote {text}"));
            }
            Ok(Asking::Asked)
        }
        "decimal-text" => judge_decimal_text(case, Some(value)),
        _ => Err("is no write that this port has".into()),
    }
}

fn judge_decimal_text(case: &Case, value: Option<&Value>) -> Result<Asking, String> {
    let value = match (&case.asked, value) {
        (Asked::Value(value), _) => value,
        (Asked::Options, _) => &Value::Null,
        _ => return Err("asks no value".into()),
    };
    let mut writer = DecimalWriter::builder();
    for (name, option) in &case.options {
        let figure = || -> Result<Option<u64>, String> {
            let figure = option.as_i64().ok_or(format!("{name} is no integer"))?;
            Ok(u64::try_from(figure).ok())
        };
        writer = match name.as_str() {
            "rounding" => writer.rounding(match option.as_str() {
                Some("half_even") => Rounding::HalfEven,
                Some("half_away_from_zero") => Rounding::HalfAwayFromZero,
                _ => return Err(format!("{option} is no rounding this reader knows")),
            }),
            name => {
                let Some(figure) = figure()? else {
                    return judge_unspeakable(case, name);
                };
                match name {
                    "max_fraction_digits" => writer.max_fraction_digits(figure),
                    "min_fraction_digits" => writer.min_fraction_digits(figure),
                    "max_integer_digits" => writer.max_integer_digits(figure),
                    _ => return Err(format!("{name} is no option this reader knows")),
                }
            }
        };
    }
    let writer = match (writer.build(), &case.answer) {
        (Ok(_), Answer::Options) => return Err("the options are not refused".into()),
        (Ok(writer), _) => writer,
        (Err(_), Answer::Options) => return Ok(Asking::Asked),
        (Err(_), _) => return Err("the options are refused".into()),
    };
    let unscaled = value["unscaled"].as_str().ok_or("no unscaled")?;
    let exponent: i64 = value["exponent"]
        .as_str()
        .ok_or("no exponent")?
        .parse()
        .map_err(|_| "no exponent")?;
    let unscaled = BigInt::from_str(unscaled).map_err(|_| "no unscaled")?;
    let decimal = BigDecimal::new(unscaled, -exponent);
    let mut text = String::from("kept");
    let mut octets = b"kept".to_vec();
    let written = writer.write(&mut text, &decimal);
    let octets_written = writer.write(&mut octets, &decimal);
    if written != octets_written {
        return Err(format!(
            "{written:?} into a String, {octets_written:?} into octets"
        ));
    }
    match (&case.answer, written) {
        (Answer::Written(expected), Ok(())) => {
            if text != format!("kept{expected}") || octets != text.as_bytes() {
                return Err(format!("expected {expected}, wrote {text}"));
            }
            // The text is plain: an RFC 8259 `number` of no exponent, of any length.
            let plain = expected.strip_prefix('-').unwrap_or(expected);
            let (integer, fraction) = plain.split_once('.').unwrap_or((plain, "1"));
            let digits = |run: &str| !run.is_empty() && run.bytes().all(|b| b.is_ascii_digit());
            if digits(integer) && digits(fraction) && (integer == "0" || !integer.starts_with('0'))
            {
                Ok(Asking::Asked)
            } else {
                Err(format!("{expected} is no plain text"))
            }
        }
        (Answer::Constraint(constraint), Err(DecimalWriterError::Refused(error)))
            if constraint == "max_integer_digits" =>
        {
            match error {
                NumberParserError::MaxIntegerDigits { bound, .. }
                    if Some(bound) == writer.max_integer_digits() =>
                {
                    if text != "kept" || octets != b"kept" {
                        return Err("a refused write changed the sink".into());
                    }
                    Ok(Asking::Asked)
                }
                other => Err(format!("refused {other:?}")),
            }
        }
        (answer, written) => Err(format!("expected {answer:?}, answered {written:?}")),
    }
}

fn judge_unspeakable(case: &Case, option: &str) -> Result<Asking, String> {
    match (&case.answer, option) {
        (Answer::Options, "max_fraction_digits") => Ok(Asking::Unspeakable("max_fraction_digits")),
        (Answer::Options, "min_fraction_digits") => Ok(Asking::Unspeakable("min_fraction_digits")),
        (Answer::Options, "max_integer_digits") => Ok(Asking::Unspeakable("max_integer_digits")),
        _ => Err(format!(
            "gives {option} below zero, and is not refused for it"
        )),
    }
}

const SWITCHES: [&str; 7] = [
    "allow_plus_sign",
    "allow_leading_point",
    "allow_separators",
    "allow_radix_prefixes",
    "allow_special_values",
    "allow_leading_zeros",
    "refuse_exponent",
];

const FIGURES: [&str; 5] = [
    "min_length",
    "max_length",
    "max_integer_digits",
    "max_decimal_integer_digits",
    "max_fraction_digits",
];

const BOUNDS: [&str; 5] = [
    "min",
    "exclusive_min",
    "max",
    "exclusive_max",
    "multiple_of",
];

/// Refuses a case of an option that this reader does not know, or that the case's format does not
/// take. One passed over would leave the case asking something else than it says.
fn check_options(case: &Case) -> Result<(), String> {
    let format = case.format.as_str();
    let integer = matches!(format, "int64" | "integer" | "uint64");
    let float = matches!(
        format,
        "binary64" | "binary32" | "hex-float" | "hex-float32"
    );
    let reads = !matches!(format, "decimal-text" | "binary64-text");
    for name in case.options.keys() {
        let name = name.as_str();
        let known = if format == "decimal-text" {
            matches!(
                name,
                "max_fraction_digits" | "min_fraction_digits" | "rounding" | "max_integer_digits"
            )
        } else if SWITCHES.contains(&name) || FIGURES.contains(&name) {
            reads
        } else if BOUNDS.contains(&name) || name == "size" {
            integer || float || format == "decimal"
        } else if name == "allow_integral_decimals" {
            integer
        } else if name == "refuse_overflow" {
            float
        } else {
            false
        };
        if !known {
            return Err(format!(
                "has the option {name}, which this reader does not know for {format}"
            ));
        }
    }
    Ok(())
}

fn make(format: &str, options: &Map<String, Value>) -> Result<Made, String> {
    let mut grammar = NumberGrammar::builder();
    for (name, value) in options {
        let on = value.as_bool().ok_or(format!("{name} is no boolean"));
        grammar = match name.as_str() {
            "allow_plus_sign" => grammar.allow_plus_sign(on?),
            "allow_leading_point" => grammar.allow_leading_point(on?),
            "allow_separators" => grammar.allow_separators(on?),
            "allow_radix_prefixes" => grammar.allow_radix_prefixes(on?),
            "allow_special_values" => grammar.allow_special_values(on?),
            "allow_leading_zeros" => grammar.allow_leading_zeros(on?),
            "refuse_exponent" => grammar.refuse_exponent(on?),
            name if FIGURES.contains(&name) => {
                let figure = value.as_i64().ok_or(format!("{name} is no integer"))?;
                let Ok(figure) = u64::try_from(figure) else {
                    return Ok(Made::Unspeakable(
                        FIGURES.into_iter().find(|n| *n == name).unwrap_or(""),
                    ));
                };
                match name {
                    "min_length" => grammar.min_length(figure),
                    "max_length" => grammar.max_length(figure),
                    "max_integer_digits" => grammar.max_integer_digits(figure),
                    "max_decimal_integer_digits" => grammar.max_decimal_integer_digits(figure),
                    _ => grammar.max_fraction_digits(figure),
                }
            }
            _ => grammar,
        };
    }
    let mut size = None;
    if let Some(given) = options.get("size") {
        let bits = given["bits"].as_i64().ok_or("bits is no integer")?;
        let signed = given["signed"].as_bool().ok_or("signed is no boolean")?;
        let Ok(bits) = u64::try_from(bits) else {
            return Ok(Made::Unspeakable("bits"));
        };
        size = Some(IntegerSize { bits, signed });
    }
    let Ok(grammar) = grammar.build() else {
        return Ok(Made::Refused);
    };
    let bound = |name: &str| -> Result<Option<BigDecimal>, String> {
        match options.get(name) {
            None => Ok(None),
            Some(value) => {
                let text = value.as_str().ok_or(format!("{name} is no string"))?;
                BigDecimal::from_str(text)
                    .map(Some)
                    .map_err(|_| format!("{name} is no number"))
            }
        }
    };
    let switch = |name: &str| options.get(name).and_then(Value::as_bool).unwrap_or(false);
    macro_rules! bounded {
        ($builder:expr) => {{
            let mut builder = $builder.grammar(grammar);
            if let Some(size) = size {
                builder = builder.size(size);
            }
            if let Some(bound) = bound("min")? {
                builder = builder.min(bound);
            }
            if let Some(bound) = bound("exclusive_min")? {
                builder = builder.exclusive_min(bound);
            }
            if let Some(bound) = bound("max")? {
                builder = builder.max(bound);
            }
            if let Some(bound) = bound("exclusive_max")? {
                builder = builder.exclusive_max(bound);
            }
            if let Some(bound) = bound("multiple_of")? {
                builder = builder.multiple_of(bound);
            }
            builder
        }};
    }
    let built = match format {
        "number" | "scan" => Some(Format::Grammar),
        "rational" => Some(Format::Rational(RationalFormat::new(grammar))),
        "complex" => Some(Format::Complex(ComplexFormat::new(grammar))),
        "int64" | "integer" | "uint64" => bounded!(IntegerFormat::builder())
            .allow_integral_decimals(switch("allow_integral_decimals"))
            .build()
            .ok()
            .map(Format::Integer),
        "decimal" => bounded!(DecimalFormat::builder())
            .build()
            .ok()
            .map(Format::Decimal),
        "binary64" | "hex-float" | "binary32" | "hex-float32" => {
            let width = if format.contains("32") {
                Width::Binary32
            } else {
                Width::Binary64
            };
            bounded!(FloatFormat::builder())
                .width(width)
                .refuse_overflow(switch("refuse_overflow"))
                .build()
                .ok()
                .map(Format::Float)
        }
        format => {
            return Err(format!(
                "is of the format {format}, which this reader does not know"
            ));
        }
    };
    Ok(built.map_or(Made::Refused, |built| Made::Built(grammar, Box::new(built))))
}

/// The format of no option of a case's format.
fn standard(format: &str) -> Result<Format, String> {
    Ok(match format {
        "number" | "scan" => Format::Grammar,
        "rational" => Format::Rational(RationalFormat::STANDARD),
        "complex" => Format::Complex(ComplexFormat::STANDARD),
        "int64" | "integer" | "uint64" => Format::Integer(IntegerFormat::STANDARD),
        "decimal" => Format::Decimal(DecimalFormat::STANDARD),
        "binary64" | "hex-float" => Format::Float(FloatFormat::STANDARD),
        "binary32" | "hex-float32" => Format::Float(
            FloatFormat::builder()
                .width(Width::Binary32)
                .build()
                .map_err(|error| error.to_string())?,
        ),
        format => return Err(format!("{format} has no format of no option")),
    })
}

/// Asks every read of a case's format, which must agree, and answers what they say.
fn ask<T: AsRef<[u8]> + ?Sized>(
    case: &Case,
    grammar: &NumberGrammar,
    format: &Format,
    text: &T,
) -> Result<Said, String> {
    let bytes = text.as_ref();
    let mut reads: Vec<(&str, Said)> = Vec::new();
    let mut verdicts: Vec<(&str, bool)> = Vec::new();
    match (case.format.as_str(), format) {
        ("number", _) => reads.push(("parse", said(grammar.parse(text), number))),
        ("scan", _) => reads.push((
            "scan",
            said(grammar.scan(text), |end| json!({ "end": end })),
        )),
        ("rational", Format::Rational(format)) => {
            let form = grammar.parse_rational(text);
            let terms = form.map(|form| terms_of(&form));
            reads.push(("parse_rational", said(form, rational)));
            let read = format.read(text);
            if let (Ok(read), Ok(terms)) = (&read, &terms) {
                if (read.numerator(), read.denominator()) != (&terms.0, &terms.1) {
                    return Err(format!("read {read}, and the form says {terms:?}"));
                }
            }
            reads.push(("read", said(read, |_| Value::Null)));
            reads.push((
                "read_value",
                said(format.read_value(text, |n, d| (n, d)), |_| Value::Null),
            ));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push((
                "try_read_value",
                format.try_read_value(text, |_, _| ()).is_some(),
            ));
            verdicts.push(("try_read_str", format.try_read_str(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
        }
        ("complex", Format::Complex(format)) => {
            let form = grammar.parse_complex(text);
            let read = format.read(text);
            if let (Ok(read), Ok(form)) = (&read, &form) {
                check_complex(read, form)?;
            }
            // A form of parts past decimal128 is read, and its value is not.
            reads.push(("read", said(read, |_| Value::Null)));
            reads.push((
                "read_value",
                said(format.read_value(text, |r, i| (r, i)), |_| Value::Null),
            ));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push((
                "try_read_value",
                format.try_read_value(text, |_, _| ()).is_some(),
            ));
            verdicts.push(("try_read_str", format.try_read_str(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
            match &form {
                Ok(_) if matches!(reads[0].1, Said::Limit(..)) => {}
                _ => reads.insert(0, ("parse_complex", said(form, complex))),
            }
        }
        ("int64", Format::Integer(format)) => {
            reads.push((
                "read_i64",
                said(format.read_i64(text), |v| json!(v.to_string())),
            ));
            verdicts.push(("try_read_i64", format.try_read_i64(text).is_some()));
        }
        ("uint64", Format::Integer(format)) => {
            reads.push((
                "read_u64",
                said(format.read_u64(text), |v| json!(v.to_string())),
            ));
            verdicts.push(("try_read_u64", format.try_read_u64(text).is_some()));
        }
        ("integer", Format::Integer(format)) => {
            reads.push(("read", said(format.read(text), |v| json!(v.to_string()))));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push(("try_read_str", format.try_read_str(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
        }
        ("decimal", Format::Decimal(format)) => {
            reads.push(("read", said(format.read(text), decimal_value)));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push(("try_read_str", format.try_read_str(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
        }
        ("binary64", Format::Float(format)) => {
            reads.push(("read", said(format.read(text), bits)));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push(("try_read_str", format.try_read_str(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
        }
        ("binary32", Format::Float(format)) => {
            reads.push(("read_f32", said(format.read_f32(text), bits32)));
            reads.push(("read", said(format.read(text), |v| bits32(v as f32))));
            reads.push(("read_str", said(format.read_str(text), |_| Value::Null)));
            verdicts.push(("try_read_f32", format.try_read_f32(text).is_some()));
            verdicts.push(("try_read", format.try_read(text).is_some()));
            verdicts.push(("is_valid", format.is_valid(text)));
        }
        ("hex-float", Format::Float(format)) => {
            reads.push(("read_hex_float", said(format.read_hex_float(text), bits)));
            verdicts.push((
                "try_read_hex_float",
                format.try_read_hex_float(text).is_some(),
            ));
        }
        ("hex-float32", Format::Float(format)) => {
            reads.push((
                "read_hex_float32",
                said(format.read_hex_float32(text), bits32),
            ));
            reads.push((
                "read_hex_float",
                said(format.read_hex_float(text), |v| bits32(v as f32)),
            ));
            verdicts.push((
                "try_read_hex_float32",
                format.try_read_hex_float32(text).is_some(),
            ));
        }
        (other, _) => {
            return Err(format!(
                "is of the format {other}, which this reader does not ask"
            ));
        }
    }
    let (first, answer) = reads.remove(0);
    let accepted = matches!(answer, Said::Accepted(_));
    for (name, read) in reads {
        let agrees = match (&answer, &read) {
            (Said::Accepted(_), Said::Accepted(_)) => true,
            _ => read == answer,
        };
        if !agrees {
            return Err(format!("{first} says {answer:?}, and {name} {read:?}"));
        }
    }
    for (name, verdict) in verdicts {
        if verdict != accepted {
            return Err(format!("{first} says {answer:?}, and {name} {verdict}"));
        }
    }
    let _ = bytes;
    Ok(answer)
}

/// Of a case whose text the format reads, writes its value read back and reads that, and writes
/// the text as given; of one refused, holds that `write_str` refuses it as the read does and
/// changes nothing.
fn write_back(format: &Format, text: &str, expected: &Said) -> Result<(), String> {
    fn check<V: PartialEq + std::fmt::Debug>(
        read: impl Fn(&str) -> Result<V, NumberParserError>,
        write: impl Fn(&mut String, &V) -> Result<(), NumberParserError>,
        write_octets: impl Fn(&mut Vec<u8>, &V) -> Result<(), NumberParserError>,
        write_str: impl Fn(&mut String, &str) -> Result<(), NumberParserError>,
        writable: impl Fn(&V) -> bool,
        text: &str,
        same: impl Fn(&V, &V) -> bool,
    ) -> Result<(), String> {
        let mut given = String::from("kept");
        let as_given = write_str(&mut given, text);
        let Ok(value) = read(text) else {
            return match as_given {
                Err(_) if given == "kept" => Ok(()),
                other => Err(format!("write_str of a text refused: {other:?}, {given}")),
            };
        };
        if as_given.is_err() || given != format!("kept{text}") {
            return Err(format!("write_str of a text read: {as_given:?}, {given}"));
        }
        let mut written = String::from("kept");
        let answer = write(&mut written, &value);
        let mut octets = b"kept".to_vec();
        let octets_answer = write_octets(&mut octets, &value);
        if answer != octets_answer || octets != written.as_bytes() {
            return Err(format!(
                "{answer:?} into a String, {octets_answer:?} into octets"
            ));
        }
        if writable(&value) != answer.is_ok() {
            return Err(format!(
                "is_writable says {}, write {answer:?}",
                answer.is_err()
            ));
        }
        match answer {
            Ok(()) => {
                let written = &written[4..];
                let again = read(written)
                    .map_err(|error| format!("{written} does not read back: {error:?}"))?;
                if !same(&value, &again) {
                    return Err(format!("{written} reads back as {again:?}, not {value:?}"));
                }
            }
            Err(_) if written != "kept" => return Err("a refused write changed the sink".into()),
            Err(_) => {}
        }
        Ok(())
    }
    let bits_same = |a: &f64, b: &f64| a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan();
    let _ = expected;
    match format {
        Format::Grammar => Ok(()),
        Format::Rational(f) => check(
            |t| f.read(t),
            |s, v| f.write(s, v),
            |s, v| f.write(s, v),
            |s, t| f.write_str(s, t),
            |v| f.is_writable(v),
            text,
            |a, b| (a.numerator(), a.denominator()) == (b.numerator(), b.denominator()),
        ),
        Format::Complex(f) => check(
            |t| f.read(t),
            |s, v| f.write(s, v),
            |s, v| f.write(s, v),
            |s, t| f.write_str(s, t),
            |v| f.is_writable(v),
            text,
            |a, b| same_scale(&a.real, &b.real) && same_scale(&a.imaginary, &b.imaginary),
        ),
        Format::Integer(f) => check(
            |t| f.read(t),
            |s, v| f.write(s, v),
            |s, v| f.write(s, v),
            |s, t| f.write_str(s, t),
            |v| f.is_writable(v),
            text,
            |a, b| a == b,
        ),
        Format::Decimal(f) => check(
            |t| f.read(t),
            |s, v| f.write(s, v),
            |s, v| f.write(s, v),
            |s, t| f.write_str(s, t),
            |v| f.is_writable(v),
            text,
            |a, b| {
                a == b
                    && (a.as_bigint_and_scale().1 == b.as_bigint_and_scale().1
                        || f.grammar().refuse_exponent())
            },
        ),
        Format::Float(f) => check(
            |t| f.read(t),
            |s, v| f.write(s, *v),
            |s, v| f.write(s, *v),
            |s, t| f.write_str(s, t),
            |v| f.is_writable(*v),
            text,
            bits_same,
        ),
    }
}

/// Whether two decimals are the same digits and the same power of ten, but where both are zero.
fn same_scale(a: &BigDecimal, b: &BigDecimal) -> bool {
    a == b
        && (a.sign() == BigSign::NoSign || a.as_bigint_and_scale().1 == b.as_bigint_and_scale().1)
}

fn said<V>(answer: Result<V, NumberParserError>, write: impl FnOnce(V) -> Value) -> Said {
    match answer {
        Ok(value) => Said::Accepted(write(value)),
        Err(NumberParserError::Syntax { reason, index, .. }) => Said::Reason(
            match reason {
                Reason::Character => "CHARACTER",
                Reason::End => "END",
                Reason::Decimal => "DECIMAL",
                Reason::SpecialValue => "SPECIAL_VALUE",
                Reason::Nan => "NAN",
                Reason::Infinity => "INFINITY",
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
        ),
        Err(
            error @ (NumberParserError::Length { .. }
            | NumberParserError::Size { .. }
            | NumberParserError::Constraint { .. }),
        ) => Said::Constraint(match error.constraint() {
            Some(Constraint::MinLength) => "min_length",
            Some(Constraint::MaxLength) => "max_length",
            Some(Constraint::Size) => "size",
            Some(Constraint::RefuseOverflow) => "refuse_overflow",
            Some(Constraint::Min) => "min",
            Some(Constraint::ExclusiveMin) => "exclusive_min",
            Some(Constraint::Max) => "max",
            Some(Constraint::ExclusiveMax) => "exclusive_max",
            Some(Constraint::MultipleOf) => "multiple_of",
            other => panic!("{other:?} is no option of the suite"),
        }),
        Err(NumberParserError::Limit { limit, index, .. }) => Said::Limit(
            match limit {
                Limit::Range => "RANGE",
                Limit::Exponent => "exponent",
                other => panic!("{other:?} is no limit of the suite"),
            },
            index,
        ),
        Err(other) => panic!("{other:?} is no refusal of the suite"),
    }
}

/// The limits that the hub's README lists, which is read once.
fn limits() -> &'static std::collections::BTreeSet<String> {
    static LIMITS: std::sync::OnceLock<std::collections::BTreeSet<String>> =
        std::sync::OnceLock::new();
    LIMITS.get_or_init(|| {
        let directory = suite::directory("ltr8-number", "LTR8_HUB_NUMBER");
        let contract = std::fs::read_to_string(directory.join("README.md")).expect("a README");
        suite::limits_of(&contract)
    })
}

fn limit_named(name: &str) -> Result<&'static str, String> {
    ["RANGE", "exponent"]
        .into_iter()
        .find(|known| *known == name)
        .ok_or_else(|| format!("{name} is no limit this reader knows"))
}

fn reason_named(name: &str) -> Result<&'static str, String> {
    let known = [
        "CHARACTER",
        "END",
        "DECIMAL",
        "SPECIAL_VALUE",
        "NAN",
        "INFINITY",
    ];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the reason {name}, which this reader does not know"
    ))
}

fn constraint_named(name: &str) -> Result<&'static str, String> {
    let known = [
        "min_length",
        "max_length",
        "size",
        "refuse_overflow",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
    ];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the constraint {name}, which this reader does not know"
    ))
}

fn bits(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn bits32(value: f32) -> Value {
    json!(format!("{:08x}", value.to_bits()))
}

/// A decimal's digits, and the power of ten beside them.
fn unscaled(value: &BigDecimal) -> (String, i64) {
    let (digits, scale) = value.as_bigint_and_scale();
    (digits.to_string(), -scale)
}

fn decimal_value(value: BigDecimal) -> Value {
    let (unscaled, exponent) = unscaled(&value);
    json!({ "unscaled": unscaled, "exponent": exponent.to_string() })
}

/// An object of the members that are there.
fn object(members: &[(&str, Option<Value>)]) -> Value {
    let present = members
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), value.clone()?)));
    Value::Object(present.collect())
}

fn sign(sign: Option<Sign>) -> Option<Value> {
    sign.map(|sign| match sign {
        Sign::Plus => json!("+"),
        Sign::Minus => json!("-"),
    })
}

fn integer(read: Result<BigInt, NumberParserError>) -> String {
    read.expect("an integer's form is an integer").to_string()
}

fn number(form: NumberForm<'_>) -> Value {
    match form {
        NumberForm::Integer(form) => object(&[
            ("kind", Some(json!("integer"))),
            ("sign", sign(form.sign())),
            ("digits", Some(json!(form.digits()))),
            ("value", Some(json!(integer(form.to())))),
        ]),
        NumberForm::BasedInteger(form) => object(&[
            ("kind", Some(json!("based-integer"))),
            ("sign", sign(form.sign())),
            ("radix", Some(json!(form.radix()))),
            ("digits", Some(json!(form.digits()))),
            ("value", Some(json!(integer(form.to())))),
        ]),
        NumberForm::Float(form) => {
            // The suite states the scale of a form however far it is, and a value is held to a
            // length, so the scale is worked out from the parts. Where there is a value they agree.
            let part = |part: Option<&str>| part.unwrap_or("").replace('_', "");
            let fraction = part(form.fraction());
            let minus = |sign| if sign == Some(Sign::Minus) { "-" } else { "" };
            let exponent = minus(form.exponent_sign()).to_owned() + &part(form.exponent());
            let digits = part(form.integer()) + &fraction;
            let digits = BigInt::from_str(&digits).expect("digits");
            let digits = if minus(form.sign()) == "-" {
                -digits
            } else {
                digits
            };
            let exponent = exponent.parse().unwrap_or(0) - fraction.len() as i64;
            if let Ok(value) = form.to::<BigDecimal>() {
                let zero = value.sign() == BigSign::NoSign;
                let read = if zero { exponent.min(0) } else { exponent };
                assert_eq!(unscaled(&value), (digits.to_string(), read));
            }
            object(&[
                ("kind", Some(json!("float"))),
                ("sign", sign(form.sign())),
                ("integer", form.integer().map(Value::from)),
                ("fraction", form.fraction().map(Value::from)),
                ("exponent_sign", sign(form.exponent_sign())),
                ("exponent", form.exponent().map(Value::from)),
                ("unscaled", Some(json!(digits.to_string()))),
                ("scale", Some(json!(-exponent))),
            ])
        }
        NumberForm::SpecialValue(form) => {
            let special = match form.value() {
                SpecialValue::Nan => "nan",
                SpecialValue::Infinity => "infinity",
                other => panic!("{other:?} is no special value of the suite"),
            };
            object(&[
                ("kind", Some(json!("special-value"))),
                ("sign", sign(form.sign())),
                ("special", Some(json!(special))),
            ])
        }
        other => panic!("{other:?} is no form of the suite"),
    }
}

fn rational(form: RationalForm<'_>) -> Value {
    object(&[
        ("sign", sign(form.sign())),
        ("numerator", Some(json!(form.numerator()))),
        ("denominator", Some(json!(form.denominator()))),
    ])
}

/// The terms a form writes, worked out from it apart from the library's read.
fn terms_of(form: &RationalForm<'_>) -> (BigInt, BigInt) {
    let digits = |digits: &str| BigInt::from_str(&digits.replace('_', "")).expect("digits");
    let numerator = digits(form.numerator());
    let numerator = if form.sign() == Some(Sign::Minus) {
        -numerator
    } else {
        numerator
    };
    (numerator, digits(form.denominator()))
}

fn complex(form: ComplexForm<'_>) -> Value {
    object(&[
        ("real_sign", sign(form.real_sign())),
        ("real", form.real().map(Value::from)),
        ("imaginary_sign", sign(form.imaginary_sign())),
        ("imaginary", form.imaginary().map(Value::from)),
    ])
}

/// Holds a complex number read to the parts its form writes, each worked out apart.
fn check_complex(read: &ltr8_number::Complex, form: &ComplexForm<'_>) -> Result<(), String> {
    let part = |sign: Option<Sign>, magnitude: Option<&str>| -> BigDecimal {
        let Some(magnitude) = magnitude else {
            return BigDecimal::from(0);
        };
        let magnitude = magnitude.replace('_', "");
        let magnitude = if magnitude.starts_with('.') {
            format!("0{magnitude}")
        } else {
            magnitude
        };
        let value = BigDecimal::from_str(&magnitude).expect("a decimal");
        if sign == Some(Sign::Minus) {
            -value
        } else {
            value
        }
    };
    let real = part(form.real_sign(), form.real());
    let imaginary = part(form.imaginary_sign(), form.imaginary());
    if read.real != real || read.imaginary != imaginary {
        return Err(format!(
            "read {read:?}, and the form says {real} and {imaginary}"
        ));
    }
    Ok(())
}
