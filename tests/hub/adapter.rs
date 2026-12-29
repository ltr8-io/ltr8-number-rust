//! What ltr8-number states to the shared reader of case format version 3: its fourteen formats,
//! how each is made from a case's options, every entry point of each, its values both ways, its
//! refusals, and the figures of a run of the hub's suite. This is the one file of the suite's
//! reader that names the library.

use std::any::type_name;
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    BuildError, Complex, ComplexForm, ComplexFormat, Constraint, DecimalFormat, DecimalWriter,
    DecimalWriterError, FloatFormat, IntegerFormat, IntegerSize, Limit, NumberForm, NumberGrammar,
    NumberParserError, Rational, RationalForm, RationalFormat, Reason, Rounding, Sign,
    SpecialValue, UnwritableReason, Width, float_text,
};
use serde_json::{Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Options, Pin, PortError, Refusal, Said,
    Section, Shape, Sure, Unstated, WriteEntry, WriteText, any_shape, boolean_shape, integer_shape,
    text_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};
use crate::reader::suite::Case;

// Each format's `STANDARD` is a `const` item, which these compile only where it is.
const _: NumberGrammar = NumberGrammar::JSON;
const _: RationalFormat = RationalFormat::STANDARD;
const _: ComplexFormat = ComplexFormat::STANDARD;
const _: IntegerFormat = IntegerFormat::STANDARD;
const _: DecimalFormat = DecimalFormat::STANDARD;
const _: FloatFormat = FloatFormat::STANDARD;
const _: DecimalWriter = DecimalWriter::STANDARD;

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-number",
        source: &["src"],
        crate_name: "ltr8_number",
        variable: "LTR8_HUB_NUMBER",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![
            number(),
            scan(),
            rational(),
            complex(),
            hex_float(),
            hex_float32(),
            binary32(),
            int64(),
            uint64(),
            integer(),
            binary64(),
            decimal(),
            binary64_text(),
            decimal_text(),
        ],
        declared: vec![(
            "lone_surrogates",
            "a Rust string is UTF-8, which holds no lone surrogate",
        )],
        own: vec![
            ("allow_leading_zeros", |case| {
                case.option("allow_leading_zeros").is_some()
            }),
            ("refuse_exponent", |case| {
                case.option("refuse_exponent").is_some()
            }),
            ("digit_bounds", |case| {
                case.format != "decimal-text"
                    && DIGIT_BOUNDS.iter().any(|(b, _)| case.option(b).is_some())
            }),
            ("decimal_writer", |case| case.format == "decimal-text"),
            ("exponent_past_int32", |case| {
                case.format == "decimal-text"
                    && case
                        .value
                        .as_ref()
                        .and_then(|v| v.get("exponent"))
                        .and_then(Json::as_str)
                        == Some("2147483648")
            }),
            ("size", |case| case.option("size").is_some()),
            ("uint64", |case| case.format == "uint64"),
            ("special_values_switch", |case| {
                matches!(
                    case.format.as_str(),
                    "rational" | "complex" | "hex-float" | "hex-float32"
                ) && case.option("allow_special_values").is_some()
            }),
            ("rational_terms", |case| {
                case.format == "rational"
                    && case
                        .value
                        .as_ref()
                        .and_then(|v| rational_of(v).ok())
                        .is_some_and(|r| !lowest(r.value.numerator(), r.value.denominator()))
            }),
        ],
        sections: vec![
            (
                "The formats",
                Section::Nothing(
                    "its tables and prose state each format, its grammar, its values and its \
                     reasons, which the reader holds through the listing and each case",
                ),
            ),
            (
                "The options",
                Section::Nothing(
                    "its tables and prose state the options and the order of their refusals, \
                     which the reader holds through the listing and each case",
                ),
            ),
            (
                "Writing",
                Section::Nothing(
                    "it states each write's text and its rule, which the cases state as their \
                     answers, and names the spellings out of bounds, which the reader finds",
                ),
            ),
            (
                "Allowed differences",
                Section::Nothing(
                    "it states what a port is held to whose entry in docs/differences.md allows \
                     it, and this port has no such entry",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its table names the cases that rest on a choice of the hub's, each judged \
                     by its stated answer as every case is",
                ),
            ),
            (
                "Disputed cases",
                Section::Nothing(
                    "it names the directory of the cases a port disputes, of which there are \
                     none, and which is no part of the suite",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![
            ("reason END", "The formats"),
            ("reason NAN", "The formats"),
            ("reason INFINITY", "The formats"),
            ("option allow_plus_sign", "The options"),
            ("option allow_leading_point", "The options"),
            ("option allow_separators", "The options"),
            ("option allow_radix_prefixes", "The options"),
            ("option allow_special_values", "The options"),
            ("option allow_leading_zeros", "The options"),
            ("option refuse_exponent", "The options"),
            ("option allow_integral_decimals", "The options"),
            ("option refuse_overflow", "The options"),
            ("option size", "The options"),
            ("constraint size", "The options"),
        ],
        uncased: vec![],
        set_aside: vec![(
            "bigdecimal",
            "the crate whose BigDecimal and BigInt the reads answer with, which this one \
             exports at the version it uses",
        )],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![],
        value_members: vec![],
    }
}

fn reason_name(reason: Reason) -> &'static str {
    match reason {
        Reason::Character => "CHARACTER",
        Reason::End => "END",
        Reason::Decimal => "DECIMAL",
        Reason::SpecialValue => "SPECIAL_VALUE",
        Reason::Nan => "NAN",
        Reason::Infinity => "INFINITY",
        _ => "a reason this adapter does not know",
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::Size => "size",
        Constraint::RefuseOverflow => "refuse_overflow",
        Constraint::Min => "min",
        Constraint::ExclusiveMin => "exclusive_min",
        Constraint::Max => "max",
        Constraint::ExclusiveMax => "exclusive_max",
        Constraint::MultipleOf => "multiple_of",
        Constraint::MaxIntegerDigits => "max_integer_digits",
        _ => "a constraint this adapter does not know",
    }
}

fn limit_name(limit: Limit) -> &'static str {
    match limit {
        Limit::Range => "RANGE",
        Limit::Exponent => "exponent",
        Limit::Width => "WIDTH",
        _ => "a limit this adapter does not know",
    }
}

fn unwritable_name(reason: UnwritableReason) -> &'static str {
    match reason {
        UnwritableReason::Width => "WIDTH",
        _ => "a reason this adapter does not know",
    }
}

impl PortError for NumberParserError {
    fn said(&self) -> Said {
        match *self {
            NumberParserError::Syntax { reason, index, .. } => {
                Said::new(Kind::Syntax, reason_name(reason)).index(index)
            }
            NumberParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(count)
                .bound(json!(bound)),
            NumberParserError::Size { bits, .. } => {
                Said::new(Kind::Constraint, "size").bound(json!(bits))
            }
            NumberParserError::Constraint { constraint, .. } => {
                Said::new(Kind::Constraint, constraint_name(constraint))
            }
            NumberParserError::MaxIntegerDigits { bound, .. } => {
                Said::new(Kind::Constraint, "max_integer_digits").bound(json!(bound))
            }
            NumberParserError::Limit {
                limit,
                bound,
                index,
                ..
            } => {
                let said = Said::new(Kind::Limit, limit_name(limit)).bound(json!(bound));
                match index {
                    Some(index) => said.index(index),
                    None => said,
                }
            }
            NumberParserError::Unwritable { reason, .. } => {
                Said::new(Kind::Unwritable, unwritable_name(reason))
            }
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

impl PortError for DecimalWriterError {
    fn said(&self) -> Said {
        match self {
            DecimalWriterError::Refused(error) => error.said(),
            DecimalWriterError::TooLong { length, .. } => Said::new(Kind::Limit, "LONGEST")
                .count(Some(*length))
                .bound(json!(DecimalWriter::LONGEST)),
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

/// The refusals of the formats, each variant with its kind.
fn refusals() -> Vec<Refusal> {
    let row = |kind, variant| Refusal {
        kind,
        type_name: "NumberParserError",
        variant,
        names: &[],
        stands: false,
    };
    vec![
        row(Kind::Syntax, "Syntax"),
        row(Kind::Constraint, "Length"),
        row(Kind::Constraint, "Size"),
        row(Kind::Constraint, "Constraint"),
        row(Kind::Limit, "Limit"),
        row(Kind::Unwritable, "Unwritable"),
    ]
}

const UNSTATED: Unstated = Unstated::BelowZero { ty: "u64" };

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

/// A figure of the options, or none where it is below 0, which no `u64` holds.
fn figure(name: &str, value: &Json) -> Option<u64> {
    let n = value
        .as_i64()
        .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
    u64::try_from(n).ok()
}

/// The grammar of a case's options: its switches, its lengths and its bounds on digits. The
/// options the grammar takes not are the format's own.
fn grammar_of(options: Option<&Options>) -> Result<Result<NumberGrammar, BuildError>, Unstated> {
    let mut b = NumberGrammar::builder();
    for (name, value) in options.into_iter().flatten() {
        let on = || {
            value
                .as_bool()
                .unwrap_or_else(|| panic!("{name} is {value}, no boolean"))
        };
        b = match name.as_str() {
            "allow_plus_sign" => b.allow_plus_sign(on()),
            "allow_leading_point" => b.allow_leading_point(on()),
            "allow_separators" => b.allow_separators(on()),
            "allow_radix_prefixes" => b.allow_radix_prefixes(on()),
            "allow_special_values" => b.allow_special_values(on()),
            "allow_leading_zeros" => b.allow_leading_zeros(on()),
            "refuse_exponent" => b.refuse_exponent(on()),
            "min_length" => b.min_length(figure(name, value).ok_or(UNSTATED)?),
            "max_length" => b.max_length(figure(name, value).ok_or(UNSTATED)?),
            "max_integer_digits" => b.max_integer_digits(figure(name, value).ok_or(UNSTATED)?),
            "max_decimal_integer_digits" => {
                b.max_decimal_integer_digits(figure(name, value).ok_or(UNSTATED)?)
            }
            "max_fraction_digits" => b.max_fraction_digits(figure(name, value).ok_or(UNSTATED)?),
            _ => b,
        };
    }
    Ok(b.build())
}

/// Each option a case sets that the format takes not.
fn unknown(options: Option<&Options>, known: &[&str]) {
    for name in options.into_iter().flatten().map(|(n, _)| n) {
        if !SWITCHES.contains(&name.as_str())
            && !FIGURES.contains(&name.as_str())
            && !known.contains(&name.as_str())
        {
            panic!("the option {name} is none this adapter knows of the format");
        }
    }
}

fn made<F>(built: Result<F, BuildError>) -> Made<F> {
    match built {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of(&error)),
    }
}

/// The grammar alone of a case's options, as a format that takes no other.
fn make_grammar(options: Option<&Options>) -> Made<NumberGrammar> {
    unknown(options, &[]);
    match grammar_of(options) {
        Ok(built) => made(built),
        Err(cause) => Made::Unstated(cause),
    }
}

fn make_rational(options: Option<&Options>) -> Made<RationalFormat> {
    unknown(options, &[]);
    match grammar_of(options) {
        Ok(built) => made(built.map(RationalFormat::new)),
        Err(cause) => Made::Unstated(cause),
    }
}

fn make_complex(options: Option<&Options>) -> Made<ComplexFormat> {
    unknown(options, &[]);
    match grammar_of(options) {
        Ok(built) => made(built.map(ComplexFormat::new)),
        Err(cause) => Made::Unstated(cause),
    }
}

/// A bound of a case, an exact decimal of RFC 8259's form.
fn bound(options: Option<&Options>, name: &str) -> Option<BigDecimal> {
    let value = options?.get(name)?;
    let text = value
        .as_str()
        .unwrap_or_else(|| panic!("the bound {value} is no text"));
    Some(BigDecimal::from_str(text).unwrap_or_else(|_| panic!("the bound {text} is no number")))
}

/// A case's size, or why no program can give it.
fn size_of(options: Option<&Options>) -> Result<Option<IntegerSize>, Unstated> {
    let Some(given) = options.and_then(|o| o.get("size")) else {
        return Ok(None);
    };
    let bits = figure("bits", &given["bits"]).ok_or(UNSTATED)?;
    let signed = given["signed"]
        .as_bool()
        .unwrap_or_else(|| panic!("signed is {}, no boolean", given["signed"]));
    Ok(Some(IntegerSize { bits, signed }))
}

/// The builder of a format of bounds, given a case's grammar, size and bounds.
macro_rules! bounded {
    ($builder:expr, $grammar:expr, $size:expr, $options:expr) => {{
        let mut b = $builder.grammar($grammar);
        if let Some(size) = $size {
            b = b.size(size);
        }
        if let Some(v) = bound($options, "min") {
            b = b.min(v);
        }
        if let Some(v) = bound($options, "exclusive_min") {
            b = b.exclusive_min(v);
        }
        if let Some(v) = bound($options, "max") {
            b = b.max(v);
        }
        if let Some(v) = bound($options, "exclusive_max") {
            b = b.exclusive_max(v);
        }
        if let Some(v) = bound($options, "multiple_of") {
            b = b.multiple_of(v);
        }
        b
    }};
}

/// The same builder again, from a format's accessors.
macro_rules! rebuilt {
    ($builder:expr, $f:expr) => {{
        let f = $f;
        let mut b = $builder.grammar(f.grammar());
        if let Some(size) = f.size() {
            b = b.size(size);
        }
        if let Some(v) = f.min() {
            b = b.min(v.clone());
        }
        if let Some(v) = f.exclusive_min() {
            b = b.exclusive_min(v.clone());
        }
        if let Some(v) = f.max() {
            b = b.max(v.clone());
        }
        if let Some(v) = f.exclusive_max() {
            b = b.exclusive_max(v.clone());
        }
        if let Some(v) = f.multiple_of() {
            b = b.multiple_of(v.clone());
        }
        b
    }};
}

fn switch(options: Option<&Options>, name: &str) -> bool {
    options
        .and_then(|o| o.get(name))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn make_integer(options: Option<&Options>) -> Made<IntegerFormat> {
    unknown(
        options,
        &[
            "size",
            "allow_integral_decimals",
            "min",
            "exclusive_min",
            "max",
            "exclusive_max",
            "multiple_of",
        ],
    );
    let grammar = match grammar_of(options) {
        Ok(Ok(grammar)) => grammar,
        Ok(Err(error)) => return Made::Refused(MadeRefusal::of(&error)),
        Err(cause) => return Made::Unstated(cause),
    };
    let size = match size_of(options) {
        Ok(size) => size,
        Err(cause) => return Made::Unstated(cause),
    };
    made(
        bounded!(IntegerFormat::builder(), grammar, size, options)
            .allow_integral_decimals(switch(options, "allow_integral_decimals"))
            .build(),
    )
}

fn make_decimal(options: Option<&Options>) -> Made<DecimalFormat> {
    unknown(
        options,
        &[
            "size",
            "min",
            "exclusive_min",
            "max",
            "exclusive_max",
            "multiple_of",
        ],
    );
    let grammar = match grammar_of(options) {
        Ok(Ok(grammar)) => grammar,
        Ok(Err(error)) => return Made::Refused(MadeRefusal::of(&error)),
        Err(cause) => return Made::Unstated(cause),
    };
    let size = match size_of(options) {
        Ok(size) => size,
        Err(cause) => return Made::Unstated(cause),
    };
    made(bounded!(DecimalFormat::builder(), grammar, size, options).build())
}

fn make_float(options: Option<&Options>, width: Width) -> Made<FloatFormat> {
    unknown(
        options,
        &[
            "size",
            "refuse_overflow",
            "min",
            "exclusive_min",
            "max",
            "exclusive_max",
            "multiple_of",
        ],
    );
    let grammar = match grammar_of(options) {
        Ok(Ok(grammar)) => grammar,
        Ok(Err(error)) => return Made::Refused(MadeRefusal::of(&error)),
        Err(cause) => return Made::Unstated(cause),
    };
    let size = match size_of(options) {
        Ok(size) => size,
        Err(cause) => return Made::Unstated(cause),
    };
    made(
        bounded!(FloatFormat::builder(), grammar, size, options)
            .width(width)
            .refuse_overflow(switch(options, "refuse_overflow"))
            .build(),
    )
}

fn make_binary64(options: Option<&Options>) -> Made<FloatFormat> {
    make_float(options, Width::Binary64)
}

fn make_binary32(options: Option<&Options>) -> Made<FloatFormat> {
    make_float(options, Width::Binary32)
}

fn make_writer(options: Option<&Options>) -> Made<DecimalWriter> {
    let mut b = DecimalWriter::builder();
    for (name, value) in options.into_iter().flatten() {
        b = match name.as_str() {
            "rounding" => b.rounding(match value.as_str() {
                Some("half_even") => Rounding::HalfEven,
                Some("half_away_from_zero") => Rounding::HalfAwayFromZero,
                _ => panic!("rounding is {value}, which is none of the two"),
            }),
            "max_fraction_digits" => match figure(name, value) {
                Some(n) => b.max_fraction_digits(n),
                None => return Made::Unstated(UNSTATED),
            },
            "min_fraction_digits" => match figure(name, value) {
                Some(n) => b.min_fraction_digits(n),
                None => return Made::Unstated(UNSTATED),
            },
            "max_integer_digits" => match figure(name, value) {
                Some(n) => b.max_integer_digits(n),
                None => return Made::Unstated(UNSTATED),
            },
            other => panic!("the option {other} is none this adapter knows of the writer"),
        };
    }
    made(b.build())
}

/// A sign as the hub states it.
fn sign(sign: Option<Sign>) -> Option<Value> {
    sign.map(|sign| match sign {
        Sign::Plus => json!("+"),
        Sign::Minus => json!("-"),
    })
}

/// An object of the members that are there.
fn object(members: &[(&str, Option<Value>)]) -> Value {
    let present = members
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), value.clone()?)));
    Value::Object(present.collect())
}

/// A number's form as the hub states it. The integer of an integer form, and the exact value of
/// a float form, are the form's own reads.
fn number_fields(form: &NumberForm<'_>) -> Json {
    match form {
        NumberForm::Integer(form) => object(&[
            ("kind", Some(json!("integer"))),
            ("sign", sign(form.sign())),
            ("digits", Some(json!(form.digits()))),
            (
                "value",
                form.to::<BigInt>().ok().map(|v| json!(v.to_string())),
            ),
        ]),
        NumberForm::BasedInteger(form) => object(&[
            ("kind", Some(json!("based-integer"))),
            ("sign", sign(form.sign())),
            ("radix", Some(json!(form.radix()))),
            ("digits", Some(json!(form.digits()))),
            (
                "value",
                form.to::<BigInt>().ok().map(|v| json!(v.to_string())),
            ),
        ]),
        NumberForm::Float(form) => {
            // The scale of a form is stated however far it is, and the form's exact value is held
            // to decimal128's exponent, so the scale is worked out from the parts; where the form
            // reads to a decimal, the two are held alike.
            let part = |part: Option<&str>| part.unwrap_or("").replace('_', "");
            let fraction = part(form.fraction());
            let minus = |sign| if sign == Some(Sign::Minus) { "-" } else { "" };
            let exponent = format!("{}{}", minus(form.exponent_sign()), part(form.exponent()));
            let digits = BigInt::from_str(&(part(form.integer()) + &fraction)).expect("digits");
            let digits = if minus(form.sign()) == "-" {
                -digits
            } else {
                digits
            };
            let scale = fraction.len() as i64 - exponent.parse::<i64>().unwrap_or(0);
            let mut fields = object(&[
                ("kind", Some(json!("float"))),
                ("sign", sign(form.sign())),
                ("integer", form.integer().map(Value::from)),
                ("fraction", form.fraction().map(Value::from)),
                ("exponent_sign", sign(form.exponent_sign())),
                ("exponent", form.exponent().map(Value::from)),
                ("unscaled", Some(json!(digits.to_string()))),
                ("scale", Some(json!(scale))),
            ]);
            if let Ok(value) = form.to::<BigDecimal>() {
                let (unscaled, read) = value.as_bigint_and_scale();
                let zero = unscaled.sign() == ltr8_number::bigdecimal::num_bigint::Sign::NoSign;
                let want = if zero { scale.max(0) } else { scale };
                if (unscaled.to_string(), read) != (digits.to_string(), want) {
                    fields["value read"] = json!(format!("{unscaled} and {read}"));
                }
            }
            fields
        }
        NumberForm::SpecialValue(form) => object(&[
            ("kind", Some(json!("special-value"))),
            ("sign", sign(form.sign())),
            (
                "special",
                Some(json!(match form.value() {
                    SpecialValue::Nan => "nan",
                    SpecialValue::Infinity => "infinity",
                    _ => "a special value this adapter does not know",
                })),
            ),
        ]),
        _ => json!("a form this adapter does not know"),
    }
}

fn json_fields(v: &Json) -> Json {
    v.clone()
}

fn json_of(v: &Json) -> Result<Json, &'static str> {
    Ok(v.clone())
}

/// The reads of a grammar that answer a form.
fn number() -> Box<dyn Asks> {
    let mut l = listing(&[], READS, &["min_length", "max_length"]);
    l.writes = false;
    l.writes_value = false;
    let mut f = Format::new("number", l, make_grammar, json_of, json_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("JSON", NumberGrammar::JSON));
    f.rebuilt = Some(rebuilt_grammar);
    f.reads = vec![
        asks!(read_str, json_fields => |f, t| f.parse(t).map(|v| number_fields(&v))),
        asks!(read_octets, json_fields => |f, t| f.parse(t).map(|v| number_fields(&v))),
    ];
    f.refusals = refusals();
    f.unasked = grammar_members();
    f.reaches = vec![
        "NumberGrammarBuilder",
        "NumberForm",
        "IntegerForm",
        "BasedIntegerForm",
        "FloatForm",
        "SpecialValueForm",
        "SpecialValue",
        "Sign",
        "BuildError",
        "FromNumber",
        "Reason",
        "Constraint",
    ];
    Box::new(f)
}

/// The members of a grammar that no format of it asks, with why.
fn grammar_members() -> Vec<(&'static str, &'static str)> {
    made_members(&[
        "builder",
        "JSON",
        "allow_plus_sign",
        "allow_leading_point",
        "allow_separators",
        "allow_radix_prefixes",
        "allow_special_values",
        "allow_leading_zeros",
        "refuse_exponent",
        "max_integer_digits",
        "max_decimal_integer_digits",
        "max_fraction_digits",
        "min_length",
        "max_length",
    ])
}

fn rebuilt_grammar(g: &NumberGrammar) -> NumberGrammar {
    let mut b = NumberGrammar::builder()
        .allow_plus_sign(g.allow_plus_sign())
        .allow_leading_point(g.allow_leading_point())
        .allow_separators(g.allow_separators())
        .allow_radix_prefixes(g.allow_radix_prefixes())
        .allow_special_values(g.allow_special_values())
        .allow_leading_zeros(g.allow_leading_zeros())
        .refuse_exponent(g.refuse_exponent())
        .min_length(g.min_length())
        .max_length(g.max_length());
    if let Some(n) = g.max_integer_digits() {
        b = b.max_integer_digits(n);
    }
    if let Some(n) = g.max_decimal_integer_digits() {
        b = b.max_decimal_integer_digits(n);
    }
    if let Some(n) = g.max_fraction_digits() {
        b = b.max_fraction_digits(n);
    }
    b.build().expect("the options of a grammar make it again")
}

fn end_fields(end: &usize) -> Json {
    json!({ "end": end })
}

fn end_of(v: &Json) -> Result<usize, &'static str> {
    v.get("end")
        .and_then(Json::as_u64)
        .map(|n| n as usize)
        .ok_or("no end")
}

fn scan() -> Box<dyn Asks> {
    let mut l = listing(&[], READS, &[]);
    l.writes = false;
    l.writes_value = false;
    let mut f = Format::new("scan", l, make_grammar, end_of, end_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("JSON", NumberGrammar::JSON));
    f.rebuilt = Some(rebuilt_grammar);
    f.reads = vec![
        asks!(read_str, end_fields => |f, t| f.scan(t)),
        asks!(read_octets, end_fields => |f, t| f.scan(t)),
    ];
    f.refusals = refusals();
    f.unasked = grammar_members();
    f.reaches = vec!["NumberGrammarBuilder", "BuildError"];
    Box::new(f)
}

/// A rational read, its form beside its terms, or a rational of a case's value, which has no form.
#[derive(Clone, Debug)]
struct RationalRead {
    form: Option<Json>,
    value: Rational,
}

fn rational_form(form: &RationalForm<'_>) -> Json {
    object(&[
        ("sign", sign(form.sign())),
        ("numerator", Some(json!(form.numerator()))),
        ("denominator", Some(json!(form.denominator()))),
    ])
}

fn terms_fields(numerator: &BigInt, denominator: &BigInt) -> Json {
    json!({ "numerator": numerator.to_string(), "denominator": denominator.to_string() })
}

/// The value the hub's README gives a rational's form: the terms as written, the sign on the
/// numerator, with no separator and no leading zero.
fn rational_value_of_form(form: &Json) -> Json {
    let term = |name: &str| {
        let digits = form
            .get(name)
            .and_then(Json::as_str)
            .unwrap_or("0")
            .replace('_', "");
        BigInt::from_str(&digits).expect("a term of a form is decimal digits")
    };
    let numerator = term("numerator");
    let numerator = if form.get("sign").and_then(Json::as_str) == Some("-") {
        -numerator
    } else {
        numerator
    };
    terms_fields(&numerator, &term("denominator"))
}

/// The value beside a form, which the reader neither writes nor compares.
fn no_rational() -> Rational {
    Rational::new(BigInt::from(0), BigInt::from(1)).expect("0 over 1")
}

/// The value beside a form, which the reader neither writes nor compares.
fn no_complex() -> Complex {
    Complex {
        real: BigDecimal::from(0),
        imaginary: BigDecimal::from(0),
    }
}

fn rational_fields(v: &RationalRead) -> Json {
    v.form
        .clone()
        .unwrap_or_else(|| terms_fields(v.value.numerator(), v.value.denominator()))
}

fn rational_of(v: &Json) -> Result<RationalRead, &'static str> {
    let term = |name: &str| {
        v.get(name)
            .and_then(Json::as_str)
            .and_then(|t| BigInt::from_str(t).ok())
            .ok_or("a term is missing or no integer")
    };
    let value = Rational::new(term("numerator")?, term("denominator")?)
        .ok_or("no rational of the terms")?;
    Ok(RationalRead { form: None, value })
}

fn rational() -> Box<dyn Asks> {
    let mut l = listing(&[], NO_SPECIAL, &["min_length", "max_length"]);
    l.writes = false;
    let mut f = Format::new("rational", l, make_rational, rational_of, rational_fields);
    f.form_value = Some(rational_value_of_form);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", RationalFormat::STANDARD));
    f.rebuilt = Some(|f| RationalFormat::new(rebuilt_grammar(&f.grammar())));
    f.reads = vec![
        asks!(read_str, rational_fields =>
            |f, t| f.read(t).map(|value| RationalRead { form: None, value })
        ),
        asks!(read_octets, rational_fields =>
            |f, t| f.read(t).map(|value| RationalRead { form: None, value })
        ),
        asks!(quiet_str, rational_fields =>
            |f, t| f.try_read(t).map(|value| RationalRead { form: None, value })
        ),
        asks!(quiet_octets, rational_fields =>
            |f, t| f.try_read(t).map(|value| RationalRead { form: None, value })
        ),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
        asks!(by_value_str(Handed::ValueAlone) =>
            |f, t, k| f.read_value(t, |n, d| k(terms_fields(&n, &d)))
        ),
        asks!(by_value_octets(Handed::ValueAlone) =>
            |f, t, k| f.read_value(t, |n, d| k(terms_fields(&n, &d)))
        ),
        asks!(quiet_by_value_str(Handed::ValueAlone) =>
            |f, t, k| f.try_read_value(t, |n, d| k(terms_fields(&n, &d)))
        ),
        asks!(quiet_by_value_octets(Handed::ValueAlone) =>
            |f, t, k| f.try_read_value(t, |n, d| k(terms_fields(&n, &d)))
        ),
        // The form is the grammar's: it answers the case's `accepted` itself, and no value.
        asks!(read_str, rational_fields =>
            |f, t| NumberGrammar::parse_rational(&RationalFormat::grammar(f), t)
                .map(|form| RationalRead { form: Some(rational_form(&form)), value: no_rational() })
        )
        .answers_form()
        .member_of(type_name::<NumberGrammar>()),
        asks!(read_octets, rational_fields =>
            |f, t| NumberGrammar::parse_rational(&RationalFormat::grammar(f), t)
                .map(|form| RationalRead { form: Some(rational_form(&form)), value: no_rational() })
        )
        .answers_form()
        .member_of(type_name::<NumberGrammar>()),
    ];
    let write: WriteEntry<RationalFormat, RationalRead> =
        asks!(write | f, v, s | f.write(s, &v.value));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(&v.value)));
    let parts: fn(&RationalRead) -> Option<(BigInt, BigInt)> =
        |v| Some((v.value.numerator().clone(), v.value.denominator().clone()));
    let write: WriteEntry<RationalFormat, RationalRead> =
        asks!(parts parts => |f, p, s| f.write_parts(s, &p.0, &p.1));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(&p.0, &p.1)));
    let text: WriteText<RationalFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = made_members(&["STANDARD", "new", "grammar"]);
    f.reaches = vec!["Rational", "RationalForm", "Sink"];
    Box::new(f)
}

/// A complex number read, its form beside its parts, or one of a case's value, which has no form.
#[derive(Clone, Debug)]
struct ComplexRead {
    form: Option<Json>,
    value: Complex,
}

fn complex_form(form: &ComplexForm<'_>) -> Json {
    object(&[
        ("real_sign", sign(form.real_sign())),
        ("real", form.real().map(Value::from)),
        ("imaginary_sign", sign(form.imaginary_sign())),
        ("imaginary", form.imaginary().map(Value::from)),
    ])
}

fn decimal_fields(v: &BigDecimal) -> Json {
    let (unscaled, scale) = v.as_bigint_and_scale();
    json!({ "unscaled": unscaled.to_string(), "exponent": (-scale).to_string() })
}

fn parts_fields(real: &BigDecimal, imaginary: &BigDecimal) -> Json {
    json!({ "real": decimal_fields(real), "imaginary": decimal_fields(imaginary) })
}

/// The value the hub's README gives one part of a complex number's form: the magnitude as
/// `decimal` reads it, its digits as written and its sign applied. A zero keeps no power of ten
/// above 0 and none below decimal128's clamp, and has no sign; a part not written is 0 and 0.
fn part_value_of_form(form: &Json, part: &str, sign: &str) -> Json {
    let Some(magnitude) = form.get(part).and_then(Json::as_str) else {
        return json!({ "unscaled": "0", "exponent": "0" });
    };
    let magnitude = magnitude.replace('_', "");
    let (number, power) = match magnitude.find(['e', 'E']) {
        Some(at) => (&magnitude[..at], &magnitude[at + 1..]),
        None => (magnitude.as_str(), "0"),
    };
    let (integer, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits = format!("{integer}{fraction}");
    let unscaled = BigInt::from_str(if digits.is_empty() { "0" } else { &digits })
        .expect("a magnitude of a form is decimal digits");
    let power = BigInt::from_str(power.strip_prefix('+').unwrap_or(power))
        .expect("an exponent of a form is decimal digits");
    let exponent = power - BigInt::from(fraction.len());
    if unscaled.bits() == 0 {
        let exponent = exponent.clamp(BigInt::from(-6_176), BigInt::from(0));
        return json!({ "unscaled": "0", "exponent": exponent.to_string() });
    }
    let unscaled = if form.get(sign).and_then(Json::as_str) == Some("-") {
        -unscaled
    } else {
        unscaled
    };
    json!({ "unscaled": unscaled.to_string(), "exponent": exponent.to_string() })
}

/// The value the hub's README gives a complex number's form: each part as `decimal` reads it.
fn complex_value_of_form(form: &Json) -> Json {
    json!({
        "real": part_value_of_form(form, "real", "real_sign"),
        "imaginary": part_value_of_form(form, "imaginary", "imaginary_sign"),
    })
}

fn complex_fields(v: &ComplexRead) -> Json {
    v.form
        .clone()
        .unwrap_or_else(|| parts_fields(&v.value.real, &v.value.imaginary))
}

fn decimal_of(v: &Json) -> Result<BigDecimal, &'static str> {
    let unscaled = v
        .get("unscaled")
        .and_then(Json::as_str)
        .and_then(|t| BigInt::from_str(t).ok())
        .ok_or("unscaled is missing or no integer")?;
    let exponent = v
        .get("exponent")
        .and_then(Json::as_str)
        .and_then(|t| t.parse::<i64>().ok())
        .ok_or("the exponent is missing or no i64")?;
    Ok(BigDecimal::new(unscaled, -exponent))
}

fn complex_of(v: &Json) -> Result<ComplexRead, &'static str> {
    let real = decimal_of(v.get("real").ok_or("no real part")?)?;
    let imaginary = decimal_of(v.get("imaginary").ok_or("no imaginary part")?)?;
    Ok(ComplexRead {
        form: None,
        value: Complex { real, imaginary },
    })
}

fn complex() -> Box<dyn Asks> {
    let l = listing(&[], NO_SPECIAL, &["min_length", "max_length"]);
    let mut f = Format::new("complex", l, make_complex, complex_of, complex_fields);
    f.form_value = Some(complex_value_of_form);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", ComplexFormat::STANDARD));
    f.rebuilt = Some(|f| ComplexFormat::new(rebuilt_grammar(&f.grammar())));
    f.reads = vec![
        asks!(read_str, complex_fields =>
            |f, t| f.read(t).map(|value| ComplexRead { form: None, value })
        ),
        asks!(read_octets, complex_fields =>
            |f, t| f.read(t).map(|value| ComplexRead { form: None, value })
        ),
        asks!(quiet_str, complex_fields =>
            |f, t| f.try_read(t).map(|value| ComplexRead { form: None, value })
        ),
        asks!(quiet_octets, complex_fields =>
            |f, t| f.try_read(t).map(|value| ComplexRead { form: None, value })
        ),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
        asks!(by_value_str(Handed::ValueAlone) =>
            |f, t, k| f.read_value(t, |r, i| k(parts_fields(&r, &i)))
        ),
        asks!(by_value_octets(Handed::ValueAlone) =>
            |f, t, k| f.read_value(t, |r, i| k(parts_fields(&r, &i)))
        ),
        asks!(quiet_by_value_str(Handed::ValueAlone) =>
            |f, t, k| f.try_read_value(t, |r, i| k(parts_fields(&r, &i)))
        ),
        asks!(quiet_by_value_octets(Handed::ValueAlone) =>
            |f, t, k| f.try_read_value(t, |r, i| k(parts_fields(&r, &i)))
        ),
        // The form is the grammar's: it answers the case's `accepted` itself, and no value.
        asks!(read_str, complex_fields =>
            |f, t| NumberGrammar::parse_complex(&ComplexFormat::grammar(f), t)
                .map(|form| ComplexRead { form: Some(complex_form(&form)), value: no_complex() })
        )
        .answers_form()
        .member_of(type_name::<NumberGrammar>()),
        asks!(read_octets, complex_fields =>
            |f, t| NumberGrammar::parse_complex(&ComplexFormat::grammar(f), t)
                .map(|form| ComplexRead { form: Some(complex_form(&form)), value: no_complex() })
        )
        .answers_form()
        .member_of(type_name::<NumberGrammar>()),
    ];
    let write: WriteEntry<ComplexFormat, ComplexRead> =
        asks!(write | f, v, s | f.write(s, &v.value));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(&v.value)));
    let parts: fn(&ComplexRead) -> Option<(BigDecimal, BigDecimal)> =
        |v| Some((v.value.real.clone(), v.value.imaginary.clone()));
    let write: WriteEntry<ComplexFormat, ComplexRead> =
        asks!(parts parts => |f, p, s| f.write_parts(s, &p.0, &p.1));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(&p.0, &p.1)));
    let text: WriteText<ComplexFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = made_members(&["STANDARD", "new", "grammar"]);
    f.reaches = vec!["Complex", "ComplexForm", "Sink"];
    Box::new(f)
}

fn bits64(v: &f64) -> Json {
    json!(format!("{:016x}", v.to_bits()))
}

fn bits32(v: &f32) -> Json {
    json!(format!("{:08x}", v.to_bits()))
}

fn bits32_of_64(v: &f64) -> Json {
    bits32(&(*v as f32))
}

fn binary64_of(v: &Json) -> Result<f64, &'static str> {
    let text = v.as_str().ok_or("no bits")?;
    u64::from_str_radix(text, 16)
        .map(f64::from_bits)
        .map_err(|_| "no bits")
}

fn binary32_of(v: &Json) -> Result<f32, &'static str> {
    let text = v.as_str().ok_or("no bits")?;
    u32::from_str_radix(text, 16)
        .map(f32::from_bits)
        .map_err(|_| "no bits")
}

/// The options of a read of a float.
fn float_options() -> Vec<(&'static str, Shape)> {
    let mut options: Vec<(&'static str, Shape)> = vec![("refuse_overflow", boolean_shape)];
    options.extend(BOUNDS.iter().map(|b| (*b, text_shape as Shape)));
    options.push(("size", any_shape));
    options
}

fn float_constraints() -> Vec<&'static str> {
    let mut constraints = vec!["min_length", "max_length", "refuse_overflow"];
    constraints.extend(BOUNDS);
    constraints
}

fn float_members() -> Vec<(&'static str, &'static str)> {
    let mut members = made_members(&[
        "builder",
        "STANDARD",
        "grammar",
        "width",
        "refuse_overflow",
        "size",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
    ]);
    members.push((
        "rounded_min",
        "the lower bound rounded to the width, which no case states; \
         every_type_is_send_and_sync_and_compared_by_value of tests/formats.rs holds it",
    ));
    members.push((
        "rounded_max",
        "the upper bound rounded to the width, which no case states; \
         every_type_is_send_and_sync_and_compared_by_value of tests/formats.rs holds it",
    ));
    members
}

fn rebuilt_float(f: &FloatFormat) -> FloatFormat {
    rebuilt!(FloatFormat::builder(), f)
        .width(f.width())
        .refuse_overflow(f.refuse_overflow())
        .build()
        .expect("the options of a format make it again")
}

fn hex_float() -> Box<dyn Asks> {
    let mut l = listing(&float_options(), NO_SPECIAL, &float_constraints());
    l.writes = false;
    l.writes_value = false;
    l.defaults.push("refuse_overflow");
    let mut f = Format::new("hex-float", l, make_binary64, binary64_of, bits64);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", FloatFormat::STANDARD));
    f.rebuilt = Some(rebuilt_float);
    f.reads = vec![
        asks!(read_str, bits64 => |f, t| f.read_hex_float(t)),
        asks!(read_octets, bits64 => |f, t| f.read_hex_float(t)),
        asks!(quiet_str, bits64 => |f, t| f.try_read_hex_float(t)),
        asks!(quiet_octets, bits64 => |f, t| f.try_read_hex_float(t)),
    ];
    f.refusals = refusals();
    f.unasked = float_members();
    f.reaches = vec![
        "FloatFormatBuilder",
        "Width",
        "BuildError",
        "IntegerSize",
        "NumberBound",
    ];
    Box::new(f)
}

fn hex_float32() -> Box<dyn Asks> {
    let mut l = listing(&float_options(), NO_SPECIAL, &float_constraints());
    l.writes = false;
    l.writes_value = false;
    l.defaults.push("refuse_overflow");
    let mut f = Format::new("hex-float32", l, make_binary32, binary32_of, bits32);
    f.options_refusal = "BuildError";
    f.rebuilt = Some(rebuilt_float);
    f.reads = vec![
        asks!(read_str, bits32 => |f, t| f.read_hex_float32(t)),
        asks!(read_octets, bits32 => |f, t| f.read_hex_float32(t)),
        asks!(quiet_str, bits32 => |f, t| f.try_read_hex_float32(t)),
        asks!(quiet_octets, bits32 => |f, t| f.try_read_hex_float32(t)),
        asks!(narrower_str, bits32_of_64 => |f, t| f.read_hex_float(t)),
        asks!(narrower_octets, bits32_of_64 => |f, t| f.read_hex_float(t)),
    ];
    f.refusals = refusals();
    f.unasked = float_members();
    f.reaches = vec!["FloatFormatBuilder", "Width", "BuildError"];
    Box::new(f)
}

fn binary64() -> Box<dyn Asks> {
    let mut l = listing(&float_options(), READS, &float_constraints());
    l.defaults.push("refuse_overflow");
    l.exact_bounds = vec!["multiple_of"];
    l.unbroken = vec!["refuse_overflow"];
    l.text_constraints
        .extend(["refuse_overflow", "multiple_of"]);
    let mut f = Format::new("binary64", l, make_binary64, binary64_of, bits64);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", FloatFormat::STANDARD));
    f.rebuilt = Some(rebuilt_float);
    f.reads = vec![
        asks!(read_str, bits64 => |f, t| f.read(t)),
        asks!(read_octets, bits64 => |f, t| f.read(t)),
        asks!(quiet_str, bits64 => |f, t| f.try_read(t)),
        asks!(quiet_octets, bits64 => |f, t| f.try_read(t)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
    ];
    let write: WriteEntry<FloatFormat, f64> = asks!(write | f, v, s | f.write(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(*v)));
    let text: WriteText<FloatFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = float_members();
    f.digit_run = Some(digit_run);
    f.reaches = vec!["FloatFormatBuilder", "Width", "BuildError", "Sink"];
    Box::new(f)
}

fn binary32() -> Box<dyn Asks> {
    let mut l = listing(&float_options(), READS, &float_constraints());
    l.defaults.push("refuse_overflow");
    l.exact_bounds = vec!["multiple_of"];
    l.unbroken = vec!["refuse_overflow"];
    l.text_constraints
        .extend(["refuse_overflow", "multiple_of"]);
    let mut f = Format::new("binary32", l, make_binary32, binary32_of, bits32);
    f.options_refusal = "BuildError";
    f.rebuilt = Some(rebuilt_float);
    f.reads = vec![
        asks!(read_str, bits32 => |f, t| f.read_f32(t)),
        asks!(read_octets, bits32 => |f, t| f.read_f32(t)),
        asks!(quiet_str, bits32 => |f, t| f.try_read_f32(t)),
        asks!(quiet_octets, bits32 => |f, t| f.try_read_f32(t)),
        asks!(narrower_str, bits32_of_64 => |f, t| f.read(t)),
        asks!(narrower_octets, bits32_of_64 => |f, t| f.read(t)),
        asks!(quiet_str, bits32_of_64 => |f, t| f.try_read(t)),
        asks!(quiet_octets, bits32_of_64 => |f, t| f.try_read(t)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
    ];
    let write: WriteEntry<FloatFormat, f32> = asks!(write | f, v, s | f.write_f32(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable_f32(*v)));
    let parts: fn(&f32) -> Option<f64> = |v| Some(f64::from(*v));
    let write: WriteEntry<FloatFormat, f32> = asks!(parts parts => |f, p, s| f.write(s, *p));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable(*p)));
    let text: WriteText<FloatFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = float_members();
    f.digit_run = Some(digit_run);
    f.reaches = vec![
        "FloatFormatBuilder",
        "Width",
        "BuildError",
        "Sink",
        "UnwritableReason",
    ];
    Box::new(f)
}

/// The options of a read of an integer.
fn integer_options() -> Vec<(&'static str, Shape)> {
    let mut options: Vec<(&'static str, Shape)> = vec![("allow_integral_decimals", boolean_shape)];
    options.extend(BOUNDS.iter().map(|b| (*b, text_shape as Shape)));
    options.push(("size", any_shape));
    options
}

fn integer_constraints() -> Vec<&'static str> {
    let mut constraints = vec!["min_length", "max_length", "size"];
    constraints.extend(BOUNDS);
    constraints
}

fn integer_members() -> Vec<(&'static str, &'static str)> {
    made_members(&[
        "builder",
        "STANDARD",
        "grammar",
        "allow_integral_decimals",
        "size",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
    ])
}

fn rebuilt_integer(f: &IntegerFormat) -> IntegerFormat {
    rebuilt!(IntegerFormat::builder(), f)
        .allow_integral_decimals(f.allow_integral_decimals())
        .build()
        .expect("the options of a format make it again")
}

fn i64_fields(v: &i64) -> Json {
    json!(v.to_string())
}

fn u64_fields(v: &u64) -> Json {
    json!(v.to_string())
}

fn bigint_fields(v: &BigInt) -> Json {
    json!(v.to_string())
}

fn i64_of(v: &Json) -> Result<i64, &'static str> {
    v.as_str()
        .and_then(|t| t.parse().ok())
        .ok_or("no integer of 64 bits")
}

fn u64_of(v: &Json) -> Result<u64, &'static str> {
    v.as_str()
        .and_then(|t| t.parse().ok())
        .ok_or("no unsigned integer of 64 bits")
}

fn bigint_of(v: &Json) -> Result<BigInt, &'static str> {
    v.as_str()
        .and_then(|t| BigInt::from_str(t).ok())
        .ok_or("no integer")
}

fn int64() -> Box<dyn Asks> {
    let mut l = listing(&integer_options(), SIXTY_FOUR, &integer_constraints());
    l.limits = vec!["RANGE"];
    let mut f = Format::new("int64", l, make_integer, i64_of, i64_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", IntegerFormat::STANDARD));
    f.rebuilt = Some(rebuilt_integer);
    f.reads = vec![
        asks!(read_str, i64_fields => |f, t| f.read_i64(t)),
        asks!(read_octets, i64_fields => |f, t| f.read_i64(t)),
        asks!(quiet_str, i64_fields => |f, t| f.try_read_i64(t)),
        asks!(quiet_octets, i64_fields => |f, t| f.try_read_i64(t)),
    ];
    let write: WriteEntry<IntegerFormat, i64> = asks!(write | f, v, s | f.write_i64(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable_i64(*v)));
    let parts: fn(&i64) -> Option<BigInt> = |v| Some(BigInt::from(*v));
    let write: WriteEntry<IntegerFormat, i64> = asks!(parts parts => |f, p, s| f.write(s, p));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable(p)));
    f.refusals = refusals();
    f.unasked = integer_members();
    f.limit_bound = Some(range_bound);
    f.digit_run = Some(digit_run);
    f.reaches = vec![
        "IntegerFormatBuilder",
        "BuildError",
        "Sink",
        "IntegerSize",
        "NumberBound",
        "Limit",
    ];
    Box::new(f)
}

/// The figure of `RANGE`, the end of the type's range the value is past: of `uint64`'s upper end,
/// 2^64 - 1, the raw bits of an `i64`, -1.
fn range_bound(limit: &str, case: &Case) -> Option<Json> {
    if limit != "RANGE" {
        return None;
    }
    let negative = case.input_str().is_some_and(|t| t.starts_with('-'))
        || case
            .octets
            .as_ref()
            .is_some_and(|o| o.first() == Some(&b'-'));
    Some(match (case.format.as_str(), negative) {
        ("uint64", true) => json!(0),
        ("uint64", false) => json!(-1),
        (_, true) => json!(i64::MIN),
        (_, false) => json!(i64::MAX),
    })
}

fn uint64() -> Box<dyn Asks> {
    let mut l = listing(&integer_options(), SIXTY_FOUR, &integer_constraints());
    l.limits = vec!["RANGE"];
    let mut f = Format::new("uint64", l, make_integer, u64_of, u64_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", IntegerFormat::STANDARD));
    f.rebuilt = Some(rebuilt_integer);
    f.reads = vec![
        asks!(read_str, u64_fields => |f, t| f.read_u64(t)),
        asks!(read_octets, u64_fields => |f, t| f.read_u64(t)),
        asks!(quiet_str, u64_fields => |f, t| f.try_read_u64(t)),
        asks!(quiet_octets, u64_fields => |f, t| f.try_read_u64(t)),
    ];
    let write: WriteEntry<IntegerFormat, u64> = asks!(write | f, v, s | f.write_u64(s, *v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable_u64(*v)));
    let parts: fn(&u64) -> Option<BigInt> = |v| Some(BigInt::from(*v));
    let write: WriteEntry<IntegerFormat, u64> = asks!(parts parts => |f, p, s| f.write(s, p));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable(p)));
    f.refusals = refusals();
    f.unasked = integer_members();
    f.limit_bound = Some(range_bound);
    f.digit_run = Some(digit_run);
    f.reaches = vec!["IntegerFormatBuilder", "BuildError", "Sink"];
    Box::new(f)
}

fn integer() -> Box<dyn Asks> {
    let mut l = listing(&integer_options(), ANY_SIZE, &integer_constraints());
    l.two_unit_lengths = vec!["max_length"];
    let mut f = Format::new("integer", l, make_integer, bigint_of, bigint_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", IntegerFormat::STANDARD));
    f.rebuilt = Some(rebuilt_integer);
    f.reads = vec![
        asks!(read_str, bigint_fields => |f, t| f.read(t)),
        asks!(read_octets, bigint_fields => |f, t| f.read(t)),
        asks!(quiet_str, bigint_fields => |f, t| f.try_read(t)),
        asks!(quiet_octets, bigint_fields => |f, t| f.try_read(t)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
    ];
    let write: WriteEntry<IntegerFormat, BigInt> = asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    let text: WriteText<IntegerFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = integer_members();
    f.digit_run = Some(digit_run);
    f.reaches = vec!["IntegerFormatBuilder", "BuildError", "Sink"];
    Box::new(f)
}

fn decimal() -> Box<dyn Asks> {
    let mut options: Vec<(&'static str, Shape)> =
        BOUNDS.iter().map(|b| (*b, text_shape as Shape)).collect();
    options.push(("size", any_shape));
    let mut constraints = vec!["min_length", "max_length", "exponent"];
    constraints.extend(BOUNDS);
    let mut l = listing(&options, NO_SPECIAL, &constraints);
    l.limits = vec!["exponent"];
    let mut f = Format::new("decimal", l, make_decimal, decimal_of, decimal_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", DecimalFormat::STANDARD));
    f.rebuilt = Some(|f| {
        rebuilt!(DecimalFormat::builder(), f)
            .build()
            .expect("the options of a format make it again")
    });
    f.reads = vec![
        asks!(read_str, decimal_fields => |f, t| f.read(t)),
        asks!(read_octets, decimal_fields => |f, t| f.read(t)),
        asks!(quiet_str, decimal_fields => |f, t| f.try_read(t)),
        asks!(quiet_octets, decimal_fields => |f, t| f.try_read(t)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
    ];
    let write: WriteEntry<DecimalFormat, BigDecimal> = asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    let text: WriteText<DecimalFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.unasked = made_members(&[
        "builder",
        "STANDARD",
        "grammar",
        "size",
        "min",
        "exclusive_min",
        "max",
        "exclusive_max",
        "multiple_of",
    ]);
    f.digit_run = Some(digit_run);
    f.limit_bound = Some(|limit, case| {
        // The end of decimal128's range the value is past: the lower where the power of ten of
        // the leading digit is below 0. Of a text it is so where the exponent is negative, as no
        // text within the ceiling passes the range otherwise.
        let low = match (&case.value, case.input_str()) {
            (Some(value), _) => {
                let value = decimal_of(value).ok()?;
                let (unscaled, scale) = value.as_bigint_and_scale();
                let digits = unscaled.magnitude().to_string().len() as i64;
                digits - 1 - scale < 0
            }
            (None, Some(text)) => text
                .find(['e', 'E'])
                .is_some_and(|at| text[at + 1..].starts_with('-')),
            (None, None) => return None,
        };
        (limit == "exponent").then(|| json!(if low { -6_176 } else { 6_144 }))
    });
    f.reaches = vec!["DecimalFormatBuilder", "BuildError", "Sink"];
    Box::new(f)
}

/// The options of `binary64-text`, which takes none: its write is a function of the crate's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoOptions;

fn make_none(options: Option<&Options>) -> Made<NoOptions> {
    if let Some(name) = options.into_iter().flatten().map(|(n, _)| n).next() {
        panic!("the option {name} is none binary64-text takes");
    }
    Made::Format(NoOptions)
}

fn binary64_text() -> Box<dyn Asks> {
    let l = Listing {
        value: Some(text_shape),
        writes_value: true,
        ..Listing::default()
    };
    let mut f = Format::new("binary64-text", l, make_none, binary64_of, bits64);
    f.writes.push(asks!(answers | f, v | float_text(*v).sure()));
    Box::new(f)
}

fn decimal_text() -> Box<dyn Asks> {
    let l = Listing {
        options: vec![
            ("max_fraction_digits", integer_shape),
            ("min_fraction_digits", integer_shape),
            ("rounding", text_shape),
            ("max_integer_digits", integer_shape),
        ],
        constraints: vec!["max_integer_digits"],
        value: Some(any_shape),
        writes_value: true,
        writer_options: vec![
            "max_fraction_digits",
            "min_fraction_digits",
            "rounding",
            "max_integer_digits",
        ],
        ..Listing::default()
    };
    let mut f = Format::new("decimal-text", l, make_writer, decimal_of, decimal_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", DecimalWriter::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = DecimalWriter::builder()
            .min_fraction_digits(f.min_fraction_digits())
            .rounding(f.rounding());
        if let Some(n) = f.max_fraction_digits() {
            b = b.max_fraction_digits(n);
        }
        if let Some(n) = f.max_integer_digits() {
            b = b.max_integer_digits(n);
        }
        b.build().expect("the options of a writer make it again")
    });
    f.writes.push(asks!(write | f, v, s | f.write(s, v)));
    // The writer's one refusal of its options holds the library's refusal for
    // `max_integer_digits`, whose name the variant stands for.
    f.refusals = vec![Refusal {
        kind: Kind::Constraint,
        type_name: "DecimalWriterError",
        variant: "Refused",
        names: &["max_integer_digits"],
        stands: true,
    }];
    f.unasked = made_members(&[
        "builder",
        "STANDARD",
        "max_fraction_digits",
        "min_fraction_digits",
        "rounding",
        "max_integer_digits",
    ]);
    f.unasked.push((
        "LONGEST",
        "the longest text the writer writes, which no case states; \
         the_decimal_writer_rounds_once_and_writes_plain of tests/formats.rs holds it",
    ));
    f.reaches = vec![
        "DecimalWriterBuilder",
        "DecimalWriterError",
        "Rounding",
        "BuildError",
    ];
    Box::new(f)
}

/// The reasons a read of a number may refuse for, each with an index.
const READS: &[&str] = &["CHARACTER", "END", "NAN", "INFINITY"];

/// The same, of a read that holds no special value.
const NO_SPECIAL: &[&str] = &["CHARACTER", "END", "NAN", "INFINITY", "SPECIAL_VALUE"];

/// The same, of a read of an integer of 64 bits.
const SIXTY_FOUR: &[&str] = &[
    "CHARACTER",
    "END",
    "NAN",
    "INFINITY",
    "SPECIAL_VALUE",
    "DECIMAL",
    "RANGE",
];

/// The same, of a read of an integer of any size.
const ANY_SIZE: &[&str] = &[
    "CHARACTER",
    "END",
    "NAN",
    "INFINITY",
    "SPECIAL_VALUE",
    "DECIMAL",
];

/// The bounds of a run of digits, each refused `CHARACTER`.
const DIGIT_BOUNDS: [(&str, &str); 3] = [
    ("max_integer_digits", "CHARACTER"),
    ("max_decimal_integer_digits", "CHARACTER"),
    ("max_fraction_digits", "CHARACTER"),
];

fn listing(
    options: &[(&'static str, Shape)],
    reasons: &[&'static str],
    constraints: &[&'static str],
) -> Listing {
    let mut all: Vec<(&'static str, Shape)> = SWITCHES
        .iter()
        .map(|s| (*s, boolean_shape as Shape))
        .collect();
    all.extend(FIGURES.iter().map(|f| (*f, integer_shape as Shape)));
    all.extend(options.iter().copied());
    Listing {
        options: all,
        reasons: reasons.iter().map(|r| (*r, true)).collect(),
        constraints: constraints.to_vec(),
        value: Some(any_shape),
        defaults: vec!["max_length"],
        writes: true,
        writes_value: true,
        reads_text: true,
        text_constraints: vec!["min_length", "max_length"],
        digit_bounds: DIGIT_BOUNDS.to_vec(),
        ..Listing::default()
    }
}

/// Whether two terms are in their lowest: no common factor, and 0 over 1 alone of a zero.
fn lowest(numerator: &BigInt, denominator: &BigInt) -> bool {
    use ltr8_number::bigdecimal::num_bigint::Sign as BigSign;
    let (mut a, mut b) = (
        numerator.magnitude().clone(),
        denominator.magnitude().clone(),
    );
    while b.bits() > 0 {
        let r = &a % &b;
        a = b;
        b = r;
    }
    let zero = numerator.sign() == BigSign::NoSign;
    if zero {
        denominator.magnitude().bits() == 1
    } else {
        a.bits() == 1
    }
}

/// The digits of the run a bound on digits holds, in a text a format wrote, which has no sign
/// but a leading `-`, no separator and no prefix: the digits before the point or the exponent,
/// and of `max_decimal_integer_digits` only where the text has either; those after the point.
fn digit_run(option: &str, written: &str) -> Option<u64> {
    let text = written.strip_prefix('-').unwrap_or(written);
    if text.starts_with('.') {
        return None;
    }
    let number = text.find(['e', 'E']).map_or(text, |at| &text[..at]);
    let (integer, fraction) = match number.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (number, None),
    };
    let decimal = fraction.is_some() || number.len() < text.len();
    match option {
        "max_integer_digits" => Some(integer.len() as u64),
        "max_decimal_integer_digits" => decimal.then_some(integer.len() as u64),
        "max_fraction_digits" => fraction.map(|f| f.len() as u64),
        _ => None,
    }
}

/// The accessors and the builder of a format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

fn made_members(names: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    names.iter().map(|m| (*m, MADE_BY)).collect()
}
