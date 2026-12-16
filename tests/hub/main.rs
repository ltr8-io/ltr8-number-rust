//! Asks the library every case of the hub's conformance suite but those of a lone surrogate.

mod suite;

use std::collections::BTreeMap;
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign as BigSign};
use ltr8_number::{
    BuildError, ComplexForm, Constraint, FromNumber, Limit, NumberForm, NumberGrammar,
    NumberParser, NumberParserError, RationalForm, Reason, Sign, SpecialValue, float_text,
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

/// How a case's options come out.
enum Made {
    Both(NumberGrammar, NumberParser),
    Refused,
    /// An option that its Rust type holds no value for, so that no program can ask it.
    Unspeakable,
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-number", "LTR8_HUB_NUMBER"));
    let mut failures = Vec::new();
    let mut skipped = 0;
    let mut octets = 0;
    let mut unspeakable = 0;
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
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let ran: usize = run.values().sum();
    println!(
        "{} files, {ran} cases run, {} passed, {skipped} skipped for lone_surrogates, {} faults; \
         {unspeakable} of those run give a length below zero, which a usize cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    let formats = [
        ("binary32", 749),
        ("binary64", 866),
        ("binary64-text", 3),
        ("complex", 395),
        ("decimal", 890),
        ("hex-float", 707),
        ("hex-float32", 679),
        ("int64", 734),
        ("integer", 776),
        ("number", 1664),
        ("rational", 240),
        ("scan", 292),
    ];
    assert_eq!(run, BTreeMap::from(formats));
    assert_eq!((suite.files, ran, skipped), (23, 7995, 7));
    assert_eq!(
        octets, 779,
        "the cases of octets are run, and none is skipped"
    );
    assert_eq!(unspeakable, 24, "the cases of a negative length");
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
            json!({ "max_length": -1, "allow_integral_decimals": true }),
        ),
        ("number", json!({ "max_length": 0, "min": "1" })),
    ] {
        let refusal = judged(format, options).expect_err("a fault");
        assert!(refusal.contains("does not know"), "{refusal}");
    }
}

enum Asking {
    Asked,
    Unspeakable,
}

fn judge(case: &Case) -> Result<Asking, String> {
    check_options(case)?;
    if let Asked::Value(value) = &case.asked {
        return judge_write(case, value);
    }
    let (grammar, parser) = match (make(&case.options)?, &case.answer) {
        (Made::Both(..), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Both(grammar, parser), _) => (grammar, parser),
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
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
        ("bytes", ask(case, &grammar, &parser, octets)?),
        ("slice of bytes", ask(case, &grammar, &parser, slice)?),
    ];
    if let Some(text) = units {
        let larger = format!("9{text}9");
        let slice = &larger[1..=text.len()];
        said.push(("text", ask(case, &grammar, &parser, text)?));
        said.push(("slice of text", ask(case, &grammar, &parser, slice)?));
    }
    if case.options.is_empty() {
        let plain = NumberParser::new(NumberGrammar::JSON);
        let answer = ask(case, &NumberGrammar::JSON, &plain, octets)?;
        said.push(("constant", answer));
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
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

fn judge_write(case: &Case, bits: &Value) -> Result<Asking, String> {
    let (Answer::Written(written), "binary64-text") = (&case.answer, case.format.as_str()) else {
        return Err("is no write that this port has".into());
    };
    let bits = u64::from_str_radix(bits.as_str().ok_or("no bits")?, 16).map_err(|_| "no bits")?;
    let text = float_text(f64::from_bits(bits));
    if text != *written {
        return Err(format!("expected {written}, wrote {text}"));
    }
    Ok(Asking::Asked)
}

/// Refuses a case of an option that this reader does not know, or that the case's format does not
/// take. One passed over would leave the case asking something else than it says.
fn check_options(case: &Case) -> Result<(), String> {
    let format = case.format.as_str();
    let integer = matches!(format, "int64" | "integer");
    let float = matches!(
        format,
        "binary64" | "binary32" | "hex-float" | "hex-float32"
    );
    for name in case.options.keys() {
        let known = match name.as_str() {
            "allow_plus_sign"
            | "allow_leading_point"
            | "allow_separators"
            | "allow_radix_prefixes"
            | "allow_special_values"
            | "min_length"
            | "max_length" => true,
            "min" | "exclusive_min" | "max" | "exclusive_max" | "multiple_of" => {
                integer || float || format == "decimal"
            }
            "allow_integral_decimals" => integer,
            "refuse_overflow" => float,
            _ => false,
        };
        if !known {
            return Err(format!(
                "has the option {name}, which this reader does not know for {format}"
            ));
        }
    }
    Ok(())
}

fn make(options: &Map<String, Value>) -> Result<Made, String> {
    let mut grammar = NumberGrammar::builder();
    for (name, value) in options {
        let on = value.as_bool().ok_or(format!("{name} is no boolean"));
        let length = value.as_i64().ok_or(format!("{name} is no integer"));
        grammar = match name.as_str() {
            "allow_plus_sign" => grammar.allow_plus_sign(on?),
            "allow_leading_point" => grammar.allow_leading_point(on?),
            "allow_separators" => grammar.allow_separators(on?),
            "allow_radix_prefixes" => grammar.allow_radix_prefixes(on?),
            "allow_special_values" => grammar.allow_special_values(on?),
            "min_length" | "max_length" => match usize::try_from(length?) {
                Ok(bytes) if name == "min_length" => grammar.min_length(bytes),
                Ok(bytes) => grammar.max_length(bytes),
                Err(_) => return Ok(Made::Unspeakable),
            },
            _ => grammar,
        };
    }
    let Ok(grammar) = grammar.build() else {
        return Ok(Made::Refused);
    };
    let mut parser = NumberParser::builder(grammar);
    for (name, value) in options {
        let bound = || {
            let text = value.as_str().ok_or(format!("{name} is no string"))?;
            BigDecimal::from_str(text).map_err(|_| format!("{name} is no number"))
        };
        parser = match name.as_str() {
            "allow_integral_decimals" => {
                parser.allow_integral_decimals(value.as_bool().ok_or("is no boolean")?)
            }
            "refuse_overflow" => parser.refuse_overflow(value.as_bool().ok_or("is no boolean")?),
            "min" => parser.min(bound()?),
            "exclusive_min" => parser.exclusive_min(bound()?),
            "max" => parser.max(bound()?),
            "exclusive_max" => parser.exclusive_max(bound()?),
            "multiple_of" => parser.multiple_of(bound()?),
            "allow_plus_sign"
            | "allow_leading_point"
            | "allow_separators"
            | "allow_radix_prefixes"
            | "allow_special_values"
            | "min_length"
            | "max_length" => parser,
            _ => {
                return Err(format!(
                    "has the option {name}, which this reader does not know"
                ));
            }
        };
    }
    let built: Result<NumberParser, BuildError> = parser.build();
    Ok(built.map_or(Made::Refused, |parser| Made::Both(grammar, parser)))
}

fn ask<T: AsRef<[u8]> + ?Sized>(
    case: &Case,
    grammar: &NumberGrammar,
    parser: &NumberParser,
    text: &T,
) -> Result<Said, String> {
    Ok(match case.format.as_str() {
        "number" => said(grammar.parse(text), number),
        "scan" => said(grammar.scan(text), |end| json!({ "end": end })),
        "rational" => said(grammar.parse_rational(text), rational),
        "complex" => said(grammar.parse_complex(text), complex),
        "hex-float" => said(parser.parse_hex_float(text), bits),
        "hex-float32" => said(parser.parse_hex_float32(text), bits32),
        "binary32" => read::<f32>(parser, text, bits32),
        "int64" => read::<i64>(parser, text, |value| json!(value.to_string())),
        "integer" => read::<BigInt>(parser, text, |value| json!(value.to_string())),
        "binary64" => read::<f64>(parser, text, bits),
        "decimal" => read::<BigDecimal>(parser, text, |value| {
            let (unscaled, exponent) = unscaled(&value);
            json!({ "unscaled": unscaled, "exponent": exponent.to_string() })
        }),
        format => {
            return Err(format!(
                "is of the format {format}, which this reader does not know"
            ));
        }
    })
}

fn read<V: FromNumber>(
    parser: &NumberParser,
    text: &(impl AsRef<[u8]> + ?Sized),
    write: impl FnOnce(V) -> Value,
) -> Said {
    said(parser.parse::<V>(text), write)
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
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
        ),
        Err(NumberParserError::Constraint { constraint, .. }) => {
            Said::Constraint(match constraint {
                Constraint::MinLength => "min_length",
                Constraint::MaxLength => "max_length",
                Constraint::RefuseOverflow => "refuse_overflow",
                Constraint::Min => "min",
                Constraint::ExclusiveMin => "exclusive_min",
                Constraint::Max => "max",
                Constraint::ExclusiveMax => "exclusive_max",
                Constraint::MultipleOf => "multiple_of",
                other => panic!("{other:?} is no option of the suite"),
            })
        }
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
    let known = ["CHARACTER", "END", "DECIMAL", "SPECIAL_VALUE"];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the reason {name}, which this reader does not know"
    ))
}

fn constraint_named(name: &str) -> Result<&'static str, String> {
    let known = [
        "min_length",
        "max_length",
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

fn complex(form: ComplexForm<'_>) -> Value {
    object(&[
        ("real_sign", sign(form.real_sign())),
        ("real", form.real().map(Value::from)),
        ("imaginary_sign", sign(form.imaginary_sign())),
        ("imaginary", Some(json!(form.imaginary()))),
    ])
}
