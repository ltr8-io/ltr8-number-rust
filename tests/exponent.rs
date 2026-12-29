//! An exact decimal is held to IEEE 754 decimal128's exponent range, and not to the digits it has
//! written out.

use std::time::{Duration, Instant};

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    Constraint, DecimalFormat, DecimalFormatBuilder, IntegerFormat, Limit, NumberGrammar,
    NumberParserError, Reason,
};

fn wide() -> NumberGrammar {
    let grammar = NumberGrammar::builder().allow_leading_point(true);
    grammar.max_length(1024).build().expect("a grammar")
}

/// What a read of a decimal refused: an option, or a limit.
#[derive(Debug, PartialEq)]
enum Refused {
    Constraint(Constraint),
    Limit(Limit),
}

/// What a read of a decimal gave: its unscaled digits and its scale, or the constraint refused.
fn read(parser: &DecimalFormat, text: &str) -> Result<(String, i64), Refused> {
    match parser.read(text) {
        Ok(value) => {
            let (digits, scale) = value.into_bigint_and_scale();
            Ok((digits.to_string(), scale))
        }
        Err(refusal) if refusal.constraint().is_some() => Err(Refused::Constraint(
            refusal.constraint().expect("a constraint"),
        )),
        Err(NumberParserError::Limit {
            limit,
            bound,
            index,
            ..
        }) => {
            assert_eq!(index, None, "{text}: a rule of the format has no position");
            assert!([-6176, 6144].contains(&bound), "{text}");
            Err(Refused::Limit(limit))
        }
        Err(other) => panic!("{text}: {other:?}"),
    }
}

fn decimals(grammar: NumberGrammar) -> DecimalFormat {
    DecimalFormat::builder()
        .grammar(grammar)
        .build()
        .expect("a format")
}

fn plain() -> DecimalFormat {
    decimals(wide())
}

#[test]
fn each_end_and_one_past_it_of_either_sign() {
    let parser = plain();
    let nines = "9".repeat(40);
    let read_as = |text: &str, unscaled: &str, scale: i64| {
        assert_eq!(read(&parser, text), Ok((unscaled.into(), scale)), "{text}");
    };
    read_as("1e6144", "1", -6144);
    read_as("-1e6144", "-1", -6144);
    read_as("9.99e6144", "999", -6142);
    read_as("10e6143", "10", -6143);
    read_as("1e-6176", "1", 6176);
    read_as("-1e-6176", "-1", 6176);
    read_as("0.1e-6175", "1", 6176);
    read_as("0.0001e-6172", "1", 6176);
    read_as(&format!("{nines}e-6215"), &nines, 6215);
    for text in [
        "1e6145",
        "-1e6145",
        "10e6144",
        "99.9e6144",
        "1e-6177",
        "-1e-6177",
        "0.1e-6176",
        "0.0001e-6173",
        &format!("{nines}e-6216"),
        &format!("{nines}e6106"),
    ] {
        assert_eq!(
            read(&parser, text),
            Err(Refused::Limit(Limit::Exponent)),
            "{text}"
        );
    }
    // Subnormals are read: every finite decimal128 is.
    read_as("0.000000001e-6167", "1", 6176);
}

/// The text is a short one: the value is judged by its power of ten, never by the digits that it
/// would have written out.
#[test]
fn a_value_of_many_digits_written_out_is_read_at_the_default_length() {
    let parser = DecimalFormat::STANDARD;
    for (text, scale) in [("1e200", -200), ("1e1024", -1024), ("1e4932", -4932)] {
        assert_eq!(read(&parser, text), Ok(("1".into(), scale)), "{text}");
    }
    assert_eq!(read(&parser, "1e-1000"), Ok(("1".into(), 1000)));
    assert_eq!(
        read(&parser, "1e6145"),
        Err(Refused::Limit(Limit::Exponent))
    );
}

#[test]
fn a_zero_is_read_with_its_scale_clamped_to_decimal128s() {
    let parser = plain();
    for (text, scale) in [
        ("0", 0),
        ("0e3", 0),
        ("0e6144", 0),
        ("0e1000000000", 0),
        ("0.00", 2),
        ("0.00e1", 1),
        ("0e-6176", 6176),
        ("0e-6177", 6176),
        ("-0e-9999", 6176),
        ("0.000e-9999", 6176),
        ("0e-9223372036854775808", 6176),
        ("0e-99999999999999999999999999", 6176),
    ] {
        assert_eq!(read(&parser, text), Ok(("0".into(), scale)), "{text}");
    }
}

/// An exponent past an `i64` is far past either end, and is read at no cost.
#[test]
fn an_exponent_is_judged_from_the_text_and_costs_nothing() {
    let parser = plain();
    let nines = "9".repeat(500);
    let texts = [
        "1e1000000000".to_owned(),
        "1e-1000000000".to_owned(),
        "1e9007199254740993".to_owned(),
        "-1e-9007199254740993".to_owned(),
        "1e9223372036854775807".to_owned(),
        "1e-9223372036854775808".to_owned(),
        format!("1e{nines}"),
        format!("1e-{nines}"),
        format!("{nines}e{nines}"),
        format!("0.{}1e{nines}", "0".repeat(400)),
    ];
    let began = Instant::now();
    for _ in 0..2000 {
        for text in &texts {
            assert_eq!(
                read(&parser, text),
                Err(Refused::Limit(Limit::Exponent)),
                "{text:.30}"
            );
        }
    }
    let took = began.elapsed();
    assert!(took < Duration::from_secs(2), "{took:?}");
    // Nor does a value that is read cost more than its digits and its exponent.
    let value = parser.read("9e6144").expect("a decimal");
    let other = parser.read("9e-6176").expect("a decimal");
    let began = Instant::now();
    let _ = (&value + &other, &value * &other, value.to_plain_string());
    assert!(began.elapsed() < Duration::from_millis(500));
}

#[test]
fn the_exponent_is_judged_after_the_length_and_before_the_bounds() {
    let grammar = NumberGrammar::builder().min_length(3).max_length(8);
    let grammar = grammar.build().expect("a grammar");
    let bounded = |make: fn(DecimalFormatBuilder) -> DecimalFormatBuilder| {
        let parser = make(DecimalFormat::builder().grammar(grammar));
        parser.build().expect("a format")
    };
    let parser = bounded(|b| b.min(1).max(100).multiple_of(5));
    // A length refused is refused first, whatever it is.
    assert_eq!(
        read(&parser, "1e100000000"),
        Err(Refused::Constraint(Constraint::MaxLength))
    );
    assert_eq!(
        read(&parser, "1e"),
        Err(Refused::Constraint(Constraint::MinLength))
    );
    // The exponent is refused before the bounds and the step.
    assert_eq!(
        read(&parser, "1e6145"),
        Err(Refused::Limit(Limit::Exponent))
    );
    assert_eq!(
        read(&parser, "1e-6177"),
        Err(Refused::Limit(Limit::Exponent))
    );
    assert_eq!(
        read(&parser, "9e-6176"),
        Err(Refused::Constraint(Constraint::Min))
    );
    assert_eq!(
        read(&parser, "1e6144"),
        Err(Refused::Constraint(Constraint::Max))
    );
    assert_eq!(
        read(&parser, "1.5e0"),
        Err(Refused::Constraint(Constraint::MultipleOf))
    );
    let parser = bounded(|b| b.min(10).multiple_of(5));
    assert_eq!(
        read(&parser, "1e6145"),
        Err(Refused::Limit(Limit::Exponent))
    );
    assert_eq!(
        read(&parser, "1e-6177"),
        Err(Refused::Limit(Limit::Exponent))
    );
    // A zero has no exponent to refuse, and is under the bounds.
    assert_eq!(
        read(&parser, "0e-9999"),
        Err(Refused::Constraint(Constraint::Min))
    );
}

/// A form reads as its text does, and a switch of the grammar changes nothing of the range.
#[test]
fn a_form_and_every_grammar_hold_the_same_range() {
    for grammar in [NumberGrammar::JSON, wide()] {
        let parser = decimals(grammar);
        for text in ["1e6144", "1e6145", "1e-6176", "1e-6177", "0e-9999"] {
            let form = grammar.parse(text).expect("a form");
            assert_eq!(form.to::<BigDecimal>(), parser.read(text));
        }
    }
}

/// An integer keeps its limit on the digits it has written out.
#[test]
fn an_integer_keeps_its_limit_on_its_digits() {
    let parser = IntegerFormat::builder().allow_integral_decimals(true);
    let parser = parser.build().expect("a format");
    assert!(parser.read("1e127").is_ok());
    for text in ["1e128", "1e6145", "1e1000000000"] {
        let refusal = parser.read(text).expect_err(text);
        // The text is within its length, so the refusal counts none.
        assert!(
            matches!(
                refusal,
                NumberParserError::Length {
                    constraint: Constraint::MaxLength,
                    count: None,
                    bound: 128,
                    ..
                }
            ),
            "{text}: {refusal:?}"
        );
    }
    let _: Option<BigInt> = parser.try_read("1e127");
    // A decimal of the same text is read as a decimal.
    assert!(DecimalFormat::STANDARD.read("1e128").is_ok());
}

/// A based integer is judged by its text alone, and a decimal that its form makes is within range.
#[test]
fn a_based_integer_is_not_held_to_the_exponent() {
    let grammar = NumberGrammar::builder().allow_radix_prefixes(true);
    let parser = decimals(grammar.max_length(1024).build().expect("a grammar"));
    let text = format!("0x{}", "f".repeat(1022));
    assert!(parser.read(&text).is_ok());
}

#[test]
fn the_refusal_holds_nothing_of_the_text() {
    let parser = plain();
    let refusal = parser.read("123456789e6145").expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Limit {
            limit: Limit::Exponent,
            bound: 6144,
            index: None,
            ..
        }
    ));
    let said = refusal.to_string();
    assert_eq!(
        said,
        "the decimal's leading digit is past the power of ten 6144"
    );
    assert!(!said.contains("123456789"));
}

/// A text that is no number of the grammar is refused for its form, whatever its exponent.
#[test]
fn the_form_is_judged_before_the_exponent() {
    let parser = DecimalFormat::STANDARD;
    for (text, at) in [("1e6145x", 6), ("+1e6145", 0), ("1e-6177.", 7)] {
        let refusal = parser.read(text).expect_err(text);
        assert!(
            matches!(
                refusal,
                NumberParserError::Syntax { reason: Reason::Character | Reason::End, index, .. }
                    if index == at
            ),
            "{text}: {refusal:?}"
        );
    }
}
