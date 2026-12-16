//! What is refused, with what words, and that nothing panics or runs long.

mod random;

use std::error::Error;
use std::hash::{DefaultHasher, Hash};
use std::str::FromStr;
use std::time::{Duration, Instant};

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign};
use ltr8_number::{
    BuildError, Constraint, Limit, NumberGrammar, NumberParser, NumberParserBuilder,
    NumberParserError, Reason,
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
    let said = |refusal: NumberParserError| refusal.to_string();
    let integer = |text: &str| said(plain.parse::<BigInt>(text).expect_err("a refusal"));
    assert_eq!(integer("1x"), "the text has a wrong character at byte 1");
    assert_eq!(
        integer("1."),
        "the text ends at byte 2, before its number does"
    );
    assert_eq!(integer("12.5"), "the text is of no integer, from byte 2");
    assert_eq!(
        integer(".nan"),
        "the text is of a value the type has none for, at byte 0"
    );
    assert_eq!(
        integer("1e128"),
        "the value is longer than max_length, 128 digits written out"
    );
    assert!(plain.parse::<BigDecimal>("1e-128").is_ok());
    for text in ["1e6145", "-1e-6177", "1e1000000000"] {
        let decimal = plain.parse::<BigDecimal>(text).expect_err("a refusal");
        assert_eq!(
            said(decimal),
            "the value is outside decimal128's exponent range, -6176 to 6144"
        );
    }
    let long = "1".repeat(129);
    assert_eq!(
        integer(&long),
        "the text is longer than max_length, 128 code points"
    );
    let range = plain.parse::<i64>("1e19").expect_err("a refusal");
    assert_eq!(
        said(range),
        "the value at byte 0 is past the range of the type"
    );
    let short = NumberGrammar::builder()
        .min_length(3)
        .build()
        .expect("a grammar");
    let short = short.parse("12").expect_err("a refusal");
    assert_eq!(
        said(short),
        "the text is shorter than min_length, 3 code points"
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
fn a_length_is_128_code_points_by_default_and_1024_at_most() {
    let limit = |refusal| match refusal {
        NumberParserError::Constraint {
            constraint,
            bound,
            digits,
            ..
        } => (constraint, bound, digits),
        other => panic!("{other:?}"),
    };
    for (grammar, most) in [(NumberGrammar::JSON, 128), (wide(1024), 1024)] {
        let code_points = (Constraint::MaxLength, Some(most), false);
        assert!(grammar.parse(&"1".repeat(most)).is_ok());
        assert_eq!(
            grammar.parse(&"1".repeat(most + 1)).map_err(limit),
            Err(code_points)
        );
        assert_eq!(
            grammar.parse(&"x".repeat(most + 1)).map_err(limit),
            Err(code_points)
        );
        // Three octets of UTF-8 a code point are within the limit as long as it is.
        let euros = "\u{20ac}".repeat(most);
        assert!(!matches!(
            grammar.parse(&euros),
            Err(NumberParserError::Constraint { .. })
        ));
        let euros = "\u{20ac}".repeat(most + 1);
        assert_eq!(grammar.parse(&euros).map_err(limit), Err(code_points));

        let digits = (Constraint::MaxLength, Some(most), true);
        let parser = NumberParser::builder(grammar).allow_integral_decimals(true);
        let parser = parser.build().expect("a parser");
        assert!(parser.parse::<BigInt>(&format!("1e{}", most - 1)).is_ok());
        let longer = parser.parse::<BigInt>(&format!("1e{most}"));
        assert_eq!(longer.map_err(limit), Err(digits));
        // A decimal is held to its exponent and not to its digits written out.
        for text in [format!("1e{most}"), format!("1e-{most}")] {
            assert!(parser.parse::<BigDecimal>(&text).is_ok());
        }
    }
    let build = |code_points| NumberGrammar::builder().max_length(code_points).build();
    assert!(build(1024).is_ok());
    assert!(build(1025).is_err() && build(0).is_err() && build(usize::MAX).is_err());
}

/// One of each width in UTF-8, and the octets that are no UTF-8: each ill-formed subpart of
/// section 3.9 is one code point, so `E2 82` is one and not two, and `ED A0 80` is three.
const POINTS: [(&str, &[u8], usize); 8] = [
    ("one octet", b"x", 1),
    ("two octets", "\u{e9}".as_bytes(), 1),
    ("three octets", "\u{20ac}".as_bytes(), 1),
    ("four octets", "\u{1f600}".as_bytes(), 1),
    ("a lead and one continuation", b"\xe2\x82", 1),
    ("a four-octet lead and two", b"\xf0\x9f\x98", 1),
    ("a lead outside Table 3-7", b"\xff", 1),
    ("an encoded surrogate", b"\xed\xa0\x80", 3),
];

/// The limit, one under it and one over it, in code points of every width.
#[test]
fn a_length_counts_code_points_and_a_bad_subpart_is_one() {
    const LIMIT: usize = 5;
    let at_most = NumberGrammar::builder().max_length(LIMIT).build().unwrap();
    let at_least = NumberGrammar::builder().min_length(LIMIT).build().unwrap();
    let constraint = |refusal: Result<(), NumberParserError>| match refusal {
        Err(NumberParserError::Constraint {
            constraint,
            bound,
            digits,
            ..
        }) => Some((constraint, bound, digits)),
        _ => None,
    };
    for (name, point, size) in POINTS {
        for count in [LIMIT - 1, LIMIT, LIMIT + 1] {
            let text = point.repeat(count);
            let points = count * size;
            // A text of these characters is no number, so it is refused for its form unless its
            // length is refused first.
            let longer = constraint(at_most.parse(&text).map(drop));
            let want = (points > LIMIT).then_some((Constraint::MaxLength, Some(LIMIT), false));
            assert_eq!(longer, want, "{name} x {count}, at most {LIMIT}");
            let shorter = constraint(at_least.parse(&text).map(drop));
            let want = (points < LIMIT).then_some((Constraint::MinLength, Some(LIMIT), false));
            assert_eq!(shorter, want, "{name} x {count}, at least {LIMIT}");
            // A text in a larger one is a slice of it, counted alone.
            let larger = [b"\xf0\x9f\x98\xff".as_slice(), &text, b"\xe2\x82"].concat();
            let part = &larger[4..4 + text.len()];
            assert_eq!(
                constraint(at_most.parse(part).map(drop)),
                longer,
                "{name} x {count}, a part"
            );
        }
    }
}

/// The defaults and the greatest, in code points, at four octets a code point.
#[test]
fn the_figures_are_code_points_at_four_octets_each() {
    for most in [128, 1024] {
        let grammar = if most == 128 {
            NumberGrammar::JSON
        } else {
            wide(1024)
        };
        for (_, point, size) in POINTS {
            let at = point.repeat(most / size);
            assert!(
                !matches!(
                    grammar.parse(&at),
                    Err(NumberParserError::Constraint { .. })
                ),
                "{most} of {point:?}"
            );
            let over = point.repeat(most / size + 1);
            assert!(
                matches!(
                    grammar.parse(&over),
                    Err(NumberParserError::Constraint { .. })
                ),
                "{} of {point:?}",
                most + 1
            );
        }
    }
}

/// A refusal holds nothing of the text: its message, its debug form and its source name none of the
/// characters or digits of a text that every way to refuse is given. The digits are a value's,
/// which a bound and a range refuse.
#[test]
fn a_refusal_holds_nothing_of_the_text() {
    let wide = wide(12);
    let short = NumberGrammar::builder().min_length(20).build().unwrap();
    let finite = NumberParser::builder(wide).refuse_overflow(true);
    let finite = finite.build().unwrap();
    let integers = NumberParser::new(wide);
    let bounded = |make: fn(NumberParserBuilder) -> NumberParserBuilder| {
        let parser = make(NumberParser::builder(wide)).build().unwrap();
        parser.parse::<i64>("7654321").unwrap_err()
    };
    let refusals = [
        wide.parse("76QZX\u{e9}\u{20ac}\u{1f600}").unwrap_err(),
        wide.parse("7654321QZX").unwrap_err(),
        wide.parse("7654321e").unwrap_err(),
        wide.parse(b"QZX\xed\xa0\x80").unwrap_err(),
        wide.parse("7654321QZX\u{e9}\u{20ac}\u{1f600}").unwrap_err(),
        short.parse("7654321").unwrap_err(),
        wide.parse_rational("7654321/QZX").unwrap_err(),
        wide.parse_complex("7654321+QZX").unwrap_err(),
        wide.scan("QZX").unwrap_err(),
        integers.parse::<i64>("7654321.5").unwrap_err(),
        integers.parse::<i64>("7654321000000000000000").unwrap_err(),
        finite.parse::<f64>("7654321e999").unwrap_err(),
        integers.parse::<BigInt>("7654321e5000").unwrap_err(),
        integers.parse::<BigDecimal>("-.inf").unwrap_err(),
        bounded(|b| b.min(7654322)),
        bounded(|b| b.exclusive_min(7654321)),
        bounded(|b| b.max(7654320)),
        bounded(|b| b.exclusive_max(7654321)),
        bounded(|b| b.multiple_of(7654322)),
    ];
    for refusal in &refusals {
        for held in [
            refusal.to_string(),
            format!("{refusal:?}"),
            format!("{refusal:#?}"),
        ] {
            for text in [
                "QZX",
                "7654321",
                "76543",
                "\u{e9}",
                "\u{20ac}",
                "\u{1f600}",
                "\u{fffd}",
                "\\x",
            ] {
                assert!(!held.contains(text), "{held:?} holds {text:?}");
            }
        }
        assert!(refusal.source().is_none());
    }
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
        Err("max_length is not 1 to 1024 code points".into())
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
    is_error::<NumberParserError>();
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
            if let NumberParserError::Syntax { index, .. } = refusal {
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
        "1e6144".into(),
        "9e6144".into(),
        "9e-6176".into(),
        "1e-6177".into(),
        "0e-6177".into(),
        "0e-1000000000".into(),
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
        read("9e6144"),
        read("-9e-6176"),
        read("1e-6176"),
        read("0e-9999"),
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
            NumberParserError::Syntax { reason: Reason::Character, index, .. } if index == at
        ));
        assert_eq!(parser.parse::<f64>(text), Err(wrong.clone()));
        assert_eq!(parser.parse::<BigInt>(text), Err(wrong));
    }
    let long = [b"\xed\xa0\x80".repeat(42), b"123".to_vec()].concat();
    assert!(matches!(
        parser.parse::<f64>(&long),
        Err(NumberParserError::Constraint {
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
        Err(NumberParserError::Syntax { reason, .. }) => Ok(Ok(reason)),
        Err(NumberParserError::Constraint { constraint, .. }) => Err(constraint),
        Err(NumberParserError::Limit { limit, bound, .. }) => Ok(Err((limit, bound))),
        other => panic!("{other:?}"),
    };
    assert_eq!(reason(&"x".repeat(129)), Err(Constraint::MaxLength));
    assert_eq!(reason("1x"), Ok(Ok(Reason::Character)));
    assert_eq!(reason("1.5"), Ok(Ok(Reason::Decimal)));
    assert_eq!(
        reason("-9223372036854775809"),
        Ok(Err((Limit::Range, i64::MIN)))
    );
    assert_eq!(
        reason("9223372036854775808"),
        Ok(Err((Limit::Range, i64::MAX)))
    );
    assert_eq!(reason("9"), Err(Constraint::Min));

    let build = |refuse| {
        let parser = NumberParser::builder(NumberGrammar::JSON).max(10);
        parser.refuse_overflow(refuse).build().expect("a parser")
    };
    let range = build(true).parse::<f32>("1e39").expect_err("a refusal");
    assert!(matches!(
        range,
        NumberParserError::Constraint {
            constraint: Constraint::RefuseOverflow,
            bound: None,
            ..
        }
    ));
    let max = build(false).parse::<f32>("1e39").expect_err("a refusal");
    assert!(matches!(
        max,
        NumberParserError::Constraint {
            constraint: Constraint::Max,
            ..
        }
    ));
}
