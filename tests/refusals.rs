//! What is refused, with what words, and that nothing panics or runs long.

mod random;

use std::error::Error;
use std::hash::{DefaultHasher, Hash};
use std::str::FromStr;
use std::time::{Duration, Instant};

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign};
use ltr8_number::{
    BuildError, ComplexFormat, Constraint, DecimalFormat, DecimalWriter, DecimalWriterError,
    FloatFormat, FloatFormatBuilder, IntegerFormat, IntegerFormatBuilder, IntegerSize, Limit,
    NumberGrammar, NumberParserError, RationalFormat, Reason, Width,
};
use random::Random;

fn wide(max_length: u64) -> NumberGrammar {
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
    let parser = IntegerFormat::builder()
        .grammar(wide(128))
        .allow_integral_decimals(true);
    let plain = parser.clone().build().expect("a format");
    let said = |refusal: NumberParserError| refusal.to_string();
    let integer = |text: &str| said(plain.read(text).expect_err("a refusal"));
    assert_eq!(
        integer("1x"),
        "a character that no number has there, at byte 1"
    );
    assert_eq!(
        integer("1."),
        "the text ends before the number does, at byte 2"
    );
    assert_eq!(
        integer("12.5"),
        "a decimal, where an integer is read, at byte 2"
    );
    assert_eq!(
        integer(".nan"),
        "a special value, which the type has none of, at byte 0"
    );
    assert_eq!(
        integer("1e128"),
        "the integer has more digits than max_length, 128 code points"
    );
    let decimals = DecimalFormat::builder().grammar(wide(128)).build();
    let decimals = decimals.expect("a format");
    assert!(decimals.read("1e-128").is_ok());
    for (text, bound) in [
        ("1e6145", 6144),
        ("-1e-6177", -6176),
        ("1e1000000000", 6144),
    ] {
        let decimal = decimals.read(text).expect_err("a refusal");
        assert_eq!(
            said(decimal),
            format!("the decimal's leading digit is past the power of ten {bound}")
        );
    }
    let long = "1".repeat(129);
    assert_eq!(
        integer(&long),
        "the text is 129 code points, longer than max_length, 128 code points"
    );
    let range = plain.read_i64("1e19").expect_err("a refusal");
    assert_eq!(
        said(range),
        "the integer is past 9223372036854775807, the end of its type"
    );
    let short = NumberGrammar::builder()
        .min_length(3)
        .build()
        .expect("a grammar");
    let short = short.parse("1").expect_err("a refusal");
    assert_eq!(
        said(short),
        "the text is 1 code point, shorter than min_length, 3 code points"
    );
    let sized = IntegerFormat::builder().size(IntegerSize::unsigned(8));
    let sized = sized.build().expect("a format");
    assert_eq!(
        said(sized.read("256").expect_err("a refusal")),
        "the integer is outside the unsigned size of 8 bits"
    );
    let overflow = FloatFormat::STANDARD.read("1e400").expect_err("a refusal");
    assert_eq!(said(overflow), "the text rounds to an infinity");
    let narrow = FloatFormat::STANDARD
        .read_f32("0.1")
        .expect_err("a refusal");
    assert_eq!(said(narrow), "the value is held by no float of 32 bits");
    let binary32 = FloatFormat::builder().width(Width::Binary32).build();
    let unwritable = binary32
        .expect("a format")
        .write(&mut String::new(), 0.1)
        .expect_err("a refusal");
    assert_eq!(
        said(unwritable),
        "the value is held by no float of the width"
    );
    let nan = FloatFormat::builder().grammar(wide(128)).min(0).build();
    let nan = nan.expect("a format").read(".nan").expect_err("a refusal");
    assert_eq!(
        said(nan),
        "a NaN, which the format does not read, at byte 0"
    );
    let infinity = FloatFormat::STANDARD.read("-.inf").expect_err("a refusal");
    assert_eq!(
        said(infinity),
        "an infinity, which the format does not read, at byte 0"
    );
    let writer = DecimalWriter::builder().max_integer_digits(2).build();
    let refused = writer
        .expect("a writer")
        .write(&mut String::new(), &BigDecimal::from(100))
        .expect_err("a refusal");
    assert_eq!(
        refused.to_string(),
        "the value has more digits before its point than max_integer_digits, 2"
    );
    // A text past the writer's longest is refused before any of it is built.
    let vast = BigDecimal::new(BigInt::from(1), -600_000_000);
    let too_long = DecimalWriter::STANDARD
        .write(&mut String::new(), &vast)
        .expect_err("a refusal");
    assert!(matches!(
        too_long,
        DecimalWriterError::TooLong {
            length: 600_000_001,
            ..
        }
    ));
    assert_eq!(
        too_long.to_string(),
        "the text would be 600000001 code points, longer than the writer's 536870888"
    );

    let bounded = |make: fn(IntegerFormatBuilder) -> IntegerFormatBuilder| {
        let parser = make(parser.clone()).build().expect("a format");
        said(parser.read_i64("5").expect_err("a refusal"))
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
        NumberParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => (constraint, count, bound),
        other => panic!("{other:?}"),
    };
    for (grammar, most) in [(NumberGrammar::JSON, 128_u64), (wide(1024), 1024)] {
        let length = most as usize;
        let code_points = (Constraint::MaxLength, Some(most + 1), most);
        assert!(grammar.parse(&"1".repeat(length)).is_ok());
        assert_eq!(
            grammar.parse(&"1".repeat(length + 1)).map_err(limit),
            Err(code_points)
        );
        assert_eq!(
            grammar.parse(&"x".repeat(length + 1)).map_err(limit),
            Err(code_points)
        );
        // Three octets of UTF-8 a code point are within the limit as long as it is.
        let euros = "\u{20ac}".repeat(length);
        assert!(!matches!(
            grammar.parse(&euros),
            Err(NumberParserError::Length { .. })
        ));
        let euros = "\u{20ac}".repeat(length + 1);
        assert_eq!(grammar.parse(&euros).map_err(limit), Err(code_points));

        // A value of more digits written out than the length is refused with no count.
        let digits = (Constraint::MaxLength, None, most);
        let parser = IntegerFormat::builder()
            .grammar(grammar)
            .allow_integral_decimals(true);
        let parser = parser.build().expect("a format");
        assert!(parser.read(&format!("1e{}", most - 1)).is_ok());
        let longer = parser.read(&format!("1e{most}"));
        assert_eq!(longer.map_err(limit), Err(digits));
        // A decimal is held to its exponent and not to its digits written out.
        let decimals = DecimalFormat::builder().grammar(grammar).build();
        let decimals = decimals.expect("a format");
        for text in [format!("1e{most}"), format!("1e-{most}")] {
            assert!(decimals.read(&text).is_ok());
        }
    }
    let build = |code_points| NumberGrammar::builder().max_length(code_points).build();
    assert!(build(1024).is_ok());
    assert!(build(1025).is_err() && build(0).is_err() && build(u64::MAX).is_err());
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
    const LIMIT: u64 = 5;
    const COUNT: usize = LIMIT as usize;
    let at_most = NumberGrammar::builder().max_length(LIMIT).build().unwrap();
    let at_least = NumberGrammar::builder().min_length(LIMIT).build().unwrap();
    let constraint = |refusal: Result<(), NumberParserError>| match refusal {
        Err(NumberParserError::Length {
            constraint,
            count,
            bound,
            ..
        }) => Some((constraint, count, bound)),
        _ => None,
    };
    for (name, point, size) in POINTS {
        for count in [COUNT - 1, COUNT, COUNT + 1] {
            let text = point.repeat(count);
            let points = (count * size) as u64;
            // A text of these characters is no number, so it is refused for its form unless its
            // length is refused first.
            let longer = constraint(at_most.parse(&text).map(drop));
            let want = (points > LIMIT).then_some((Constraint::MaxLength, Some(points), LIMIT));
            assert_eq!(longer, want, "{name} x {count}, at most {LIMIT}");
            let shorter = constraint(at_least.parse(&text).map(drop));
            let want = (points < LIMIT).then_some((Constraint::MinLength, Some(points), LIMIT));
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
    for most in [128_usize, 1024] {
        let grammar = if most == 128 {
            NumberGrammar::JSON
        } else {
            wide(1024)
        };
        for (_, point, size) in POINTS {
            let at = point.repeat(most / size);
            assert!(
                !matches!(grammar.parse(&at), Err(NumberParserError::Length { .. })),
                "{most} of {point:?}"
            );
            let over = point.repeat(most / size + 1);
            assert!(
                matches!(grammar.parse(&over), Err(NumberParserError::Length { .. })),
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
    let finite = FloatFormat::builder().grammar(wide).refuse_overflow(true);
    let finite = finite.build().unwrap();
    let integers = IntegerFormat::builder().grammar(wide).build().unwrap();
    let wide_integers = IntegerFormat::builder()
        .grammar(super_wide())
        .allow_integral_decimals(true);
    let wide_integers = wide_integers.build().unwrap();
    let decimals = DecimalFormat::builder().grammar(wide).build().unwrap();
    let bounded = |make: fn(IntegerFormatBuilder) -> IntegerFormatBuilder| {
        let parser = make(IntegerFormat::builder().grammar(wide))
            .build()
            .unwrap();
        parser.read_i64("7654321").unwrap_err()
    };
    let narrow = FloatFormat::builder().grammar(wide).width(Width::Binary32);
    let narrow = narrow.build().unwrap();
    let sized = IntegerFormat::builder()
        .size(IntegerSize::signed(16))
        .build();
    let writer = DecimalWriter::builder()
        .max_integer_digits(3)
        .build()
        .unwrap();
    let DecimalWriterError::Refused(written) = writer
        .write(&mut String::new(), &BigDecimal::from(7654321))
        .unwrap_err()
    else {
        panic!("a refusal of the writer's options")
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
        integers.read_i64("7654321.5").unwrap_err(),
        wide_integers.read_i64("76543210000000000000").unwrap_err(),
        integers.read_u64("-7654321").unwrap_err(),
        finite.read("7654321e999").unwrap_err(),
        wide_integers.read("7654321e5000").unwrap_err(),
        decimals.read("-.inf").unwrap_err(),
        decimals.read("7654321e9999").unwrap_err(),
        narrow.write(&mut String::new(), 7654321.1).unwrap_err(),
        FloatFormat::STANDARD.read_f32("7654321.1").unwrap_err(),
        sized.unwrap().read("7654321").unwrap_err(),
        RationalFormat::new(wide).read("7654321/0").unwrap_err(),
        ComplexFormat::new(wide).read("7654321e9999i").unwrap_err(),
        integers
            .write(&mut String::new(), &BigInt::from(7654321).pow(200))
            .unwrap_err(),
        written,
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

fn number(text: &str) -> BigDecimal {
    BigDecimal::from_str(text).expect("a decimal")
}

fn super_wide() -> NumberGrammar {
    wide(1024)
}

#[test]
fn options_that_admit_nothing_make_no_grammar_or_format() {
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

    let build = |make: fn(IntegerFormatBuilder) -> IntegerFormatBuilder| {
        let built = make(IntegerFormat::builder()).build();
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
        let built = DecimalFormat::builder().max(bound).build();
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
    assert_eq!(
        build(|b| b.size(IntegerSize::signed(0))),
        refused("the bits of a size are not 1 to 3401")
    );
    assert_eq!(build(|b| b.size(IntegerSize::unsigned(3401))), Ok(()));
    assert_eq!(
        build(|b| b.size(IntegerSize::signed(3402))),
        refused("the bits of a size are not 1 to 3401")
    );
    assert_eq!(
        build(|b| b.size(IntegerSize::unsigned(8)).max(256)),
        refused("a bound is outside the size")
    );
    assert_eq!(
        build(|b| b.size(IntegerSize::signed(8)).min(-129)),
        refused("a bound is outside the size")
    );
    assert_eq!(
        build(|b| b.size(IntegerSize::signed(8)).min(-128).max(127)),
        Ok(())
    );
    assert_eq!(
        build(|b| b.size(IntegerSize::unsigned(8)).min(1).multiple_of(300)),
        refused("no multiple of multiple_of lies between the bounds")
    );
    let floats = |make: fn(FloatFormatBuilder) -> FloatFormatBuilder| {
        make(FloatFormat::builder())
            .build()
            .map(|_| ())
            .map_err(said)
    };
    assert_eq!(
        floats(|b| b.max(number("1e309"))),
        refused("a bound rounds to an infinity of the width, and a bound is finite")
    );
    assert_eq!(
        floats(|b| b.width(Width::Binary32).max(number("1e39"))),
        refused("a bound rounds to an infinity of the width, and a bound is finite")
    );
    assert_eq!(
        floats(|b| {
            b.exclusive_min(number("1"))
                .exclusive_max(number("1.0000000000000001"))
        }),
        refused("no value lies between the bounds")
    );
    // The float after 1 is 1.0000000000000002220446, which the upper bound rounds to.
    assert_eq!(
        floats(|b| {
            b.exclusive_min(number("1"))
                .exclusive_max(number("1.0000000000000003"))
        }),
        refused("no float of the width lies between the bounds")
    );
    assert_eq!(
        floats(|b| b
            .min(number("1.1"))
            .max(number("1.9"))
            .multiple_of(number("1"))),
        refused("no float that a multiple of multiple_of rounds to lies between the bounds")
    );
    let grammar =
        |make: fn(ltr8_number::NumberGrammarBuilder) -> ltr8_number::NumberGrammarBuilder| {
            make(NumberGrammar::builder())
                .build()
                .map(|_| ())
                .map_err(said)
        };
    let digits = refused("a bound on digits is not 1 to 1024");
    assert_eq!(grammar(|b| b.max_integer_digits(0)), digits);
    assert_eq!(grammar(|b| b.max_fraction_digits(1025)), digits);
    assert_eq!(grammar(|b| b.max_decimal_integer_digits(1025)), digits);
    assert_eq!(
        grammar(|b| b.max_integer_digits(1024).max_fraction_digits(1)),
        Ok(())
    );
    assert!(grammar(|b| b.max_integer_digits(3).max_decimal_integer_digits(4)).is_err());
    let writer =
        |make: fn(ltr8_number::DecimalWriterBuilder) -> ltr8_number::DecimalWriterBuilder| {
            make(DecimalWriter::builder())
                .build()
                .map(|_| ())
                .map_err(said)
        };
    assert_eq!(
        writer(|b| b.max_fraction_digits(1025)),
        refused("max_fraction_digits is not 0 to 1024")
    );
    assert_eq!(writer(|b| b.max_fraction_digits(0)), Ok(()));
    assert_eq!(
        writer(|b| b.max_fraction_digits(2).min_fraction_digits(3)),
        refused("min_fraction_digits is above max_fraction_digits, or above 1024")
    );
    assert_eq!(
        writer(|b| b.min_fraction_digits(1025)),
        refused("min_fraction_digits is above max_fraction_digits, or above 1024")
    );
    assert_eq!(writer(|b| b.min_fraction_digits(1024)), Ok(()));
    assert_eq!(
        writer(|b| b.max_integer_digits(0)),
        refused("max_integer_digits is not 1 to 1024")
    );
    assert_eq!(
        writer(|b| b.max_integer_digits(1025)),
        refused("max_integer_digits is not 1 to 1024")
    );
}

#[test]
fn a_grammar_and_a_plain_format_are_constants() {
    const GRAMMAR: NumberGrammar = match NumberGrammar::builder().allow_plus_sign(true).build() {
        Ok(grammar) => grammar,
        Err(_) => panic!("no such grammar"),
    };
    static RATIONAL: RationalFormat = RationalFormat::new(GRAMMAR);
    static COMPLEX: ComplexFormat = ComplexFormat::new(GRAMMAR);
    static WRITER: DecimalWriter = match DecimalWriter::builder().max_fraction_digits(2).build() {
        Ok(writer) => writer,
        Err(_) => panic!("no such writer"),
    };
    static INTEGER: IntegerFormat = IntegerFormat::STANDARD;
    static DECIMAL: DecimalFormat = DecimalFormat::STANDARD;
    static FLOAT: FloatFormat = FloatFormat::STANDARD;
    assert!(RATIONAL.read("+1/2").is_ok());
    assert!(COMPLEX.read("+1").is_ok());
    assert_eq!(INTEGER.read_i64("1"), Ok(1));
    assert!(DECIMAL.read("1").is_ok() && FLOAT.read("1") == Ok(1.0));
    let mut text = String::new();
    WRITER
        .write(&mut text, &BigDecimal::from(1))
        .expect("a text");
    assert_eq!(text, "1");
}

/// `Box<dyn Error + Send + Sync>` is what most programs return.
#[test]
fn the_types_cross_threads() {
    fn crosses<T: Send + Sync + 'static>() {}
    crosses::<NumberGrammar>();
    fn is_error<T: Error + Send + Sync + 'static>() {}
    is_error::<NumberParserError>();
    is_error::<BuildError>();
    is_error::<DecimalWriterError>();
}

/// The formats of a grammar, of each kind and with each kind of option.
struct Formats {
    integers: Vec<IntegerFormat>,
    decimals: Vec<DecimalFormat>,
    floats: Vec<FloatFormat>,
    rational: RationalFormat,
    complex: ComplexFormat,
}

/// Asks every entry point for a text, for the sake of none panicking.
fn ask_all(grammar: &NumberGrammar, formats: &Formats, text: &[u8]) {
    if let Ok(end) = grammar.scan(text) {
        assert!(end <= text.len());
    }
    let _ = grammar.parse_rational(text);
    let _ = grammar.parse_complex(text);
    if let Ok(form) = grammar.parse(text) {
        let _ = (form.to::<i64>(), form.to::<f64>(), form.to::<f32>());
        let _ = (form.to::<BigInt>(), form.to::<BigDecimal>());
    }
    let mut refusals = vec![
        formats.rational.read(text).err(),
        formats.complex.read(text).err(),
    ];
    for format in &formats.integers {
        refusals.push(format.read(text).err());
        refusals.push(format.read_i64(text).err());
        refusals.push(format.read_u64(text).err());
    }
    for format in &formats.decimals {
        refusals.push(format.read(text).err());
    }
    for format in &formats.floats {
        refusals.push(format.read(text).err());
        refusals.push(format.read_f32(text).err());
        refusals.push(format.read_hex_float(text).err());
        refusals.push(format.read_hex_float32(text).err());
    }
    for refusal in refusals.into_iter().flatten() {
        if let NumberParserError::Syntax { index, .. } = refusal {
            assert!(index <= text.len());
        }
    }
}

fn formats(grammar: NumberGrammar) -> Formats {
    let decimal = |text: &str| BigDecimal::from_str(text).expect("a decimal");
    let integer = IntegerFormat::builder()
        .grammar(grammar)
        .allow_integral_decimals(true);
    let float = FloatFormat::builder().grammar(grammar);
    let decimals = DecimalFormat::builder().grammar(grammar);
    Formats {
        integers: vec![
            integer.clone().build().expect("a format"),
            integer
                .clone()
                .min(-10)
                .max(decimal("1e30"))
                .multiple_of(decimal("0.25"))
                .build()
                .expect("a format"),
            integer
                .clone()
                .size(IntegerSize::signed(100))
                .exclusive_min(decimal("-1e20"))
                .multiple_of(decimal("7"))
                .build()
                .expect("a format"),
        ],
        decimals: vec![
            decimals.clone().build().expect("a format"),
            decimals
                .exclusive_min(decimal("-1e8192"))
                .multiple_of(decimal("7e-8192"))
                .build()
                .expect("a format"),
        ],
        floats: vec![
            float.clone().build().expect("a format"),
            float
                .clone()
                .refuse_overflow(true)
                .build()
                .expect("a format"),
            float
                .clone()
                .width(Width::Binary32)
                .min(-10)
                .max(decimal("1e30"))
                .multiple_of(decimal("0.25"))
                .build()
                .expect("a format"),
            float
                .exclusive_min(decimal("-1e300"))
                .multiple_of(decimal("7e-300"))
                .build()
                .expect("a format"),
        ],
        rational: RationalFormat::new(grammar),
        complex: ComplexFormat::new(grammar),
    }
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
        let formats = formats(grammar);
        for _ in 0..100_000 {
            let mut text = Vec::new();
            for _ in 0..random.below(12) {
                text.extend_from_slice(random.one_of(pieces));
            }
            ask_all(&grammar, &formats, &text);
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
    let greatest = IntegerFormat::builder()
        .grammar(grammar)
        .allow_integral_decimals(true)
        .min(decimal(&format!("-{}", nines(1024)), -8192))
        .max(decimal(&nines(1024), -8192))
        .multiple_of(decimal(&"7".repeat(1024), 8192));
    let greatest_decimal = DecimalFormat::builder()
        .grammar(grammar)
        .min(decimal(&format!("-{}", nines(1024)), -8192))
        .max(decimal(&nines(1024), -8192))
        .multiple_of(decimal(&"7".repeat(1024), 8192));
    let smallest_step = FloatFormat::builder()
        .grammar(grammar)
        .multiple_of(decimal(&"7".repeat(1024), 8192));
    let began = Instant::now();
    let mut formats = formats(grammar);
    formats.integers.push(greatest.build().expect("a format"));
    formats
        .decimals
        .push(greatest_decimal.build().expect("a format"));
    formats
        .floats
        .push(smallest_step.build().expect("a format"));
    for text in &texts {
        assert!(text.len() <= 1024);
        let began = Instant::now();
        ask_all(&grammar, &formats, text.as_bytes());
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
    let parser = DecimalFormat::builder().grammar(wide(1024)).build();
    let parser = parser.expect("a format");
    let read = |text: &str| parser.read(text).expect(text);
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
    let floats = FloatFormat::builder().grammar(wide(128)).build();
    let floats = floats.expect("a format");
    let integers = IntegerFormat::builder().grammar(wide(128)).build();
    let integers = integers.expect("a format");
    for (text, at) in [(&b"\xed\xa0\x80"[..], 0), (b"12\xed\xa0\x80", 2)] {
        let wrong = NumberGrammar::JSON.parse(text).expect_err("a refusal");
        assert!(matches!(
            wrong,
            NumberParserError::Syntax { reason: Reason::Character, index, .. } if index == at
        ));
        assert_eq!(floats.read(text), Err(wrong));
        assert_eq!(integers.read(text), Err(wrong));
    }
    // Each of the 42 encoded surrogates is three code points, and the digits three more.
    let long = [b"\xed\xa0\x80".repeat(42), b"123".to_vec()].concat();
    assert!(matches!(
        floats.read(&long),
        Err(NumberParserError::Length {
            constraint: Constraint::MaxLength,
            count: Some(129),
            bound: 128,
            ..
        })
    ));
}

#[test]
fn the_order_of_refusals_is_length_form_type_value() {
    let parser = IntegerFormat::builder().min(10).build();
    let parser = parser.expect("a format");
    let reason = |text: &str| match parser.read_i64(text) {
        Err(NumberParserError::Syntax { reason, .. }) => Ok(Ok(reason)),
        Err(NumberParserError::Limit { limit, bound, .. }) => Ok(Err((limit, bound))),
        Err(refusal) if refusal.constraint().is_some() => {
            Err(refusal.constraint().expect("a constraint"))
        }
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

    // An overflow is refused before the bounds, where the grammar reads no infinity or the option
    // is set, and an infinity read is judged by the bounds.
    let build = |refuse, special| {
        let grammar = NumberGrammar::builder()
            .allow_special_values(special)
            .build();
        let parser = FloatFormat::builder()
            .grammar(grammar.expect("a grammar"))
            .width(Width::Binary32)
            .max(10);
        parser.refuse_overflow(refuse).build().expect("a format")
    };
    for (refuse, special, constraint) in [
        (true, true, Constraint::RefuseOverflow),
        (true, false, Constraint::RefuseOverflow),
        (false, false, Constraint::RefuseOverflow),
        (false, true, Constraint::Max),
    ] {
        let refusal = build(refuse, special)
            .read_f32("1e39")
            .expect_err("a refusal");
        assert_eq!(refusal.constraint(), Some(constraint), "{refuse} {special}");
    }
}
