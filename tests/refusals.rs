//! What is refused, with what words, and that nothing panics or runs long.

mod random;

use std::error::Error;
use std::hash::{DefaultHasher, Hash};
use std::str::FromStr;
use std::time::{Duration, Instant};

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign};
use ltr8_number::{
    BuildError, Constraint, Limit, NumberError, NumberGrammar, NumberParser, NumberParserBuilder,
    Reason,
};
use random::Random;

fn wide(max_length: usize) -> NumberGrammar {
    NumberGrammar::builder()
        .allow_plus_sign(true)
        .allow_leading_point(true)
        .allow_separators(true)
        .allow_radix_prefixes(true)
        .allow_special_values(true)
        .max_length(max_length)
        .build()
        .expect("a grammar")
}

#[test]
fn a_refusal_says_what_is_wrong() {
    let parser = NumberParser::builder(wide(128)).allow_integral_decimals(true);
    let plain = parser.clone().build().expect("a parser");
    let said = |refusal: NumberError| refusal.to_string();
    let integer = |text: &str| said(plain.parse::<BigInt>(text).expect_err("a refusal"));
    assert_eq!(integer("1x"), "the text has a wrong character at byte 1");
    assert_eq!(
        integer("1."),
        "the text ends at byte 2, before its number does"
    );
    assert_eq!(integer("12.5"), "the text is of no integer, from byte 2");
    assert_eq!(
        integer(".nan"),
        "the text is of a value the type has none for"
    );
    assert_eq!(
        integer("1e128"),
        "the value is longer than max_length, 128 digits written out"
    );
    let decimal = plain.parse::<BigDecimal>("1e-128").expect_err("a refusal");
    assert_eq!(said(decimal), integer("1e128"));
    let long = "1".repeat(129);
    assert_eq!(
        integer(&long),
        "the text is longer than max_length, 128 UTF-8 bytes"
    );
    let range = plain.parse::<i64>("1e19").expect_err("a refusal");
    assert_eq!(said(range), "the value is past the range of the type");
    let short = NumberGrammar::builder()
        .min_length(3)
        .build()
        .expect("a grammar");
    let short = short.parse("12").expect_err("a refusal");
    assert_eq!(
        said(short),
        "the text is shorter than min_length, 3 UTF-8 bytes"
    );

    let bounded = |make: fn(NumberParserBuilder) -> NumberParserBuilder| {
        let parser = make(parser.clone()).build().expect("a parser");
        said(parser.parse::<i64>("5").expect_err("a refusal"))
    };
    assert_eq!(bounded(|b| b.min(6)), "the value is below min");
    assert_eq!(
        bounded(|b| b.exclusive_min(5)),
        "the value is not above exclusive_min"
    );
    assert_eq!(bounded(|b| b.max(4)), "the value is above max");
    assert_eq!(
        bounded(|b| b.exclusive_max(5)),
        "the value is not below exclusive_max"
    );
    assert_eq!(
        bounded(|b| b.multiple_of(2)),
        "the value is no multiple of multiple_of"
    );
}

/// The figures the README states.
#[test]
fn a_length_is_128_bytes_by_default_and_1024_at_most() {
    let limit = |refusal| match refusal {
        NumberError::Constraint {
            constraint, limit, ..
        } => (constraint, limit),
        other => panic!("{other:?}"),
    };
    for (grammar, most) in [(NumberGrammar::JSON, 128), (wide(1024), 1024)] {
        let bytes = (Constraint::MaxLength, Some(Limit::Bytes(most)));
        assert!(grammar.parse(&"1".repeat(most)).is_ok());
        assert_eq!(
            grammar.parse(&"1".repeat(most + 1)).map_err(limit),
            Err(bytes)
        );
        assert_eq!(
            grammar.parse(&"x".repeat(most + 1)).map_err(limit),
            Err(bytes)
        );
        let euros = "\u{20ac}".repeat(most / 3 + 1);
        assert_eq!(grammar.parse(&euros).map_err(limit), Err(bytes));

        let digits = (Constraint::MaxLength, Some(Limit::Digits(most)));
        let parser = NumberParser::builder(grammar).allow_integral_decimals(true);
        let parser = parser.build().expect("a parser");
        assert!(parser.parse::<BigInt>(&format!("1e{}", most - 1)).is_ok());
        let longer = parser.parse::<BigInt>(&format!("1e{most}"));
        assert_eq!(longer.map_err(limit), Err(digits));
        for (fits, longer) in [(most - 1, most), (most - 2, usize::MAX)] {
            for sign in ["", "-"] {
                assert!(
                    parser
                        .parse::<BigDecimal>(&format!("1e{sign}{fits}"))
                        .is_ok()
                );
                let longer = parser.parse::<BigDecimal>(&format!("1e{sign}{longer}"));
                assert_eq!(longer.map_err(limit), Err(digits));
            }
        }
    }
    let build = |bytes| NumberGrammar::builder().max_length(bytes).build();
    assert!(build(1024).is_ok());
    assert!(build(1025).is_err() && build(0).is_err() && build(usize::MAX).is_err());
}

#[test]
fn options_that_admit_nothing_make_no_grammar_or_parser() {
    let grammar = |least, most| {
        NumberGrammar::builder()
            .min_length(least)
            .max_length(most)
            .build()
    };
    let said = |refusal: BuildError| refusal.to_string();
    assert_eq!(
        grammar(0, 0).map_err(said),
        Err("max_length is not 1 to 1024 UTF-8 bytes".into())
    );
    assert_eq!(
        grammar(9, 8).map_err(said),
        Err("min_length is above max_length".into())
    );

    let build = |make: fn(NumberParserBuilder) -> NumberParserBuilder| {
        let built = make(NumberParser::builder(NumberGrammar::JSON)).build();
        built.map(|_| ()).map_err(said)
    };
    let refused = |why: &str| Err(why.to_owned());
    assert_eq!(
        build(|b| b.min(1).exclusive_min(1)),
        refused("min and exclusive_min are both set")
    );
    assert_eq!(
        build(|b| b.max(1).exclusive_max(1)),
        refused("max and exclusive_max are both set")
    );
    assert_eq!(
        build(|b| b.min(2).max(1)),
        refused("no value lies between the bounds")
    );
    assert_eq!(
        build(|b| b.min(1).exclusive_max(1)),
        refused("no value lies between the bounds")
    );
    assert_eq!(
        build(|b| b.multiple_of(0)),
        refused("multiple_of is not above zero")
    );
    assert_eq!(
        build(|b| b.multiple_of(-1)),
        refused("multiple_of is not above zero")
    );
    assert_eq!(
        build(|b| b.min(1).max(2).multiple_of(3)),
        refused("no multiple of multiple_of lies between the bounds")
    );
    let decimal = |text: &str| BigDecimal::from_str(text).expect("a decimal");
    let max = |bound: BigDecimal| {
        let built = NumberParser::builder(NumberGrammar::JSON)
            .max(bound)
            .build();
        built.map(|_| ()).map_err(said)
    };
    for exponent in ["1e8192", "1e-8192", "0.1e8193"] {
        assert_eq!(max(decimal(exponent)), Ok(()));
    }
    for exponent in ["1e8193", "1e-8193", "0e8193"] {
        let why = "the power of ten of a bound is not -8192 to 8192";
        assert_eq!(max(decimal(exponent)), refused(why));
    }
    assert!(max(BigDecimal::new(1.into(), i64::MIN)).is_err());
    assert_eq!(max(decimal(&"9".repeat(1024))), Ok(()));
    assert_eq!(
        max(decimal(&"9".repeat(1025))),
        refused("a bound has more than 1024 digits")
    );
}

#[test]
fn a_grammar_and_a_plain_parser_are_constants() {
    const GRAMMAR: NumberGrammar = match NumberGrammar::builder().allow_plus_sign(true).build() {
        Ok(grammar) => grammar,
        Err(_) => panic!("no such grammar"),
    };
    static PARSER: NumberParser = NumberParser::new(GRAMMAR);
    assert_eq!(PARSER.parse::<i64>("+1"), Ok(1));
}

/// `Box<dyn Error + Send + Sync>` is what most programs return.
#[test]
fn the_types_cross_threads() {
    fn crosses<T: Send + Sync + 'static>() {}
    crosses::<NumberGrammar>();
    crosses::<NumberParser>();
    fn is_error<T: Error + Send + Sync + 'static>() {}
    is_error::<NumberError>();
    is_error::<BuildError>();
}

/// Asks every entry point for a text, for the sake of none panicking.
fn ask_all(grammar: &NumberGrammar, parsers: &[NumberParser], text: &[u8]) {
    if let Ok(end) = grammar.scan(text) {
        assert!(end <= text.len());
    }
    let _ = grammar.parse_rational(text);
    let _ = grammar.parse_complex(text);
    if let Ok(form) = grammar.parse(text) {
        let _ = (form.to::<i64>(), form.to::<f64>(), form.to::<f32>());
        let _ = (form.to::<BigInt>(), form.to::<BigDecimal>());
    }
    for parser in parsers {
        let refusals = [
            parser.parse::<i64>(text).err(),
            parser.parse::<f64>(text).err(),
            parser.parse::<f32>(text).err(),
            parser.parse_hex_float(text).err(),
            parser.parse_hex_float32(text).err(),
            parser.parse::<BigInt>(text).err(),
            parser.parse::<BigDecimal>(text).err(),
        ];
        for refusal in refusals.into_iter().flatten() {
            if let NumberError::Syntax { index, .. } = refusal {
                assert!(index <= text.len());
            }
        }
    }
}

fn parsers(grammar: NumberGrammar) -> Vec<NumberParser> {
    let decimal = |text: &str| BigDecimal::from_str(text).expect("a decimal");
    let builder = NumberParser::builder(grammar).allow_integral_decimals(true);
    let built = [
        builder.clone(),
        builder.clone().refuse_overflow(true),
        builder
            .clone()
            .min(-10)
            .max(decimal("1e30"))
            .multiple_of(decimal("0.25")),
        builder
            .exclusive_min(decimal("-1e8192"))
            .multiple_of(decimal("7e-8192")),
    ];
    built
        .map(|builder| builder.build().expect("a parser"))
        .into()
}

#[test]
fn no_text_panics() {
    let pieces: &[&[u8]] = &[
        b"0",
        b"1",
        b"9",
        b"00",
        b"123456789",
        b"_",
        b".",
        b"-",
        b"+",
        b"e",
        b"E",
        b"e-",
        b"0x",
        b"0b1",
        b"0o7",
        b"p",
        b"P-",
        b"f",
        b"i",
        b"j",
        b"/",
        b".inf",
        b".infinity",
        b".nan",
        b" ",
        b"\x00",
        b"\xff",
        b"\xc3\xa9",
        b"9223372036854775807",
        b"e2147483648",
        b"e-2147483648",
        b"99999999999999999999",
    ];
    let mut random = Random(9);
    for grammar in [NumberGrammar::JSON, wide(128), wide(1024)] {
        let parsers = parsers(grammar);
        for _ in 0..100_000 {
            let mut text = Vec::new();
            for _ in 0..random.below(12) {
                text.extend_from_slice(random.one_of(pieces));
            }
            ask_all(&grammar, &parsers, &text);
        }
    }
}

/// A text at the upper bound, and one whose exponent is far, take little time. A read that wrote
/// out the zeros of one of these would take gigabytes.
#[test]
fn no_text_runs_long() {
    let nines = |count: usize| "9".repeat(count);
    let texts = [
        "1e2147483648".into(),
        "-1e-2147483647".into(),
        "1e700000000".into(),
        "0e700000000".into(),
        "1e9223372036854775807".into(),
        "1e-9223372036854775808".into(),
        "0x1p9223372036854775807".into(),
        "0x1p-9223372036854775808".into(),
        "1+1e2147483648i".into(),
        format!("1e{}", nines(1022)),
        format!("1e-{}", nines(1021)),
        format!("0x1p{}", nines(1020)),
        format!("0x1p-{}", nines(1019)),
        nines(1024),
        format!("{}.{}", nines(500), nines(523)),
        format!("{}/{}", nines(500), nines(523)),
        format!("0x{}", "f".repeat(1022)),
        format!("0x{}p1", "f".repeat(1020)),
        format!("0x{}p27000", "f".repeat(1016)),
        format!("0x{}p-27000", "f".repeat(1015)),
        format!("0.{}1", "0".repeat(1021)),
    ];
    let grammar = wide(1024);
    let decimal = |digits: &str, scale| BigDecimal::new(digits.parse().expect("digits"), scale);
    let greatest = NumberParser::builder(grammar)
        .allow_integral_decimals(true)
        .min(decimal(&format!("-{}", nines(1024)), -8192))
        .max(decimal(&nines(1024), -8192))
        .multiple_of(decimal(&"7".repeat(1024), 8192));
    let began = Instant::now();
    let mut parsers = parsers(grammar);
    parsers.push(greatest.build().expect("a parser"));
    for text in &texts {
        assert!(text.len() <= 1024);
        let began = Instant::now();
        ask_all(&grammar, &parsers, text.as_bytes());
        println!("{:?} for {:.40}", began.elapsed(), text);
    }
    let took = began.elapsed();
    assert!(took < Duration::from_secs(2), "{took:?}");
}

/// What a program does with a value read takes little time, as reading it does. `bigdecimal` writes
/// out the zeros of an exponent, and even those of a zero.
#[test]
fn no_value_is_slow_to_compute_with() {
    let nines = |count: usize| "9".repeat(count);
    let parser = NumberParser::new(wide(1024));
    let read = |text: &str| parser.parse::<BigDecimal>(text).expect(text);
    let values = [
        read("1e1023"),
        read("-1e-1023"),
        read(&nines(1024)),
        read(&format!("{}e-1023", nines(1018))),
        read(&format!("{}.{}", nines(1), nines(1022))),
        read("0e-1023"),
        read("0e20000000"),
        read(&format!("0e{}", nines(1022))),
        read("3"),
    ];
    let took = |act: &dyn Fn()| {
        let began = Instant::now();
        act();
        began.elapsed()
    };
    let mut slowest = [Duration::ZERO; 3];
    for a in &values {
        slowest[0] = slowest[0].max(took(&|| {
            a.hash(&mut DefaultHasher::new());
        }));
        slowest[2] = slowest[2].max(took(&|| {
            let _ = (
                a.is_integer(),
                a.round(2),
                a.normalized(),
                a.to_plain_string(),
            );
            let _ = (a.with_scale(0), a.to_string());
        }));
        for b in &values {
            slowest[1] = slowest[1].max(took(&|| {
                let _ = (a + b, a - b);
            }));
            slowest[2] = slowest[2].max(took(&|| {
                let _ = (a * b, a.cmp(b), a == b);
                if b.sign() != Sign::NoSign {
                    let _ = a % b;
                }
            }));
        }
    }
    println!("slowest hash, add and subtract, others: {slowest:?}");
    assert!(
        slowest
            .iter()
            .all(|&took| took < Duration::from_millis(100)),
        "{slowest:?}"
    );
}

/// Bytes that are no UTF-8 are refused as any other wrong character. These three are what UTF-8
/// would give a surrogate.
#[test]
fn bytes_that_are_no_text_are_wrong_characters() {
    let parser = NumberParser::new(wide(128));
    for (text, at) in [(&b"\xed\xa0\x80"[..], 0), (b"12\xed\xa0\x80", 2)] {
        let wrong = NumberGrammar::JSON.parse(text).expect_err("a refusal");
        assert!(matches!(
            wrong,
            NumberError::Syntax { reason: Reason::Character, index, .. } if index == at
        ));
        assert_eq!(parser.parse::<f64>(text), Err(wrong.clone()));
        assert_eq!(parser.parse::<BigInt>(text), Err(wrong));
    }
    let long = [b"\xed\xa0\x80".repeat(42), b"123".to_vec()].concat();
    assert!(matches!(
        parser.parse::<f64>(&long),
        Err(NumberError::Constraint {
            constraint: Constraint::MaxLength,
            ..
        })
    ));
}

#[test]
fn the_order_of_refusals_is_length_form_type_value() {
    let parser = NumberParser::builder(NumberGrammar::JSON).min(10).build();
    let parser = parser.expect("a parser");
    let reason = |text: &str| match parser.parse::<i64>(text) {
        Err(NumberError::Syntax { reason, .. }) => Ok(reason),
        Err(NumberError::Constraint { constraint, .. }) => Err(constraint),
        other => panic!("{other:?}"),
    };
    assert_eq!(reason(&"x".repeat(129)), Err(Constraint::MaxLength));
    assert_eq!(reason("1x"), Ok(Reason::Character));
    assert_eq!(reason("1.5"), Ok(Reason::Decimal));
    assert_eq!(reason("-9223372036854775809"), Ok(Reason::Range));
    assert_eq!(reason("9"), Err(Constraint::Min));

    let build = |refuse| {
        let parser = NumberParser::builder(NumberGrammar::JSON).max(10);
        parser.refuse_overflow(refuse).build().expect("a parser")
    };
    let range = build(true).parse::<f32>("1e39").expect_err("a refusal");
    assert!(matches!(
        range,
        NumberError::Syntax {
            reason: Reason::Range,
            index: 0,
            ..
        }
    ));
    let max = build(false).parse::<f32>("1e39").expect_err("a refusal");
    assert!(matches!(
        max,
        NumberError::Constraint {
            constraint: Constraint::Max,
            ..
        }
    ));
}
