//! What each format writes, and that a write is judged as its text's read: of values a caller
//! makes as it likes, into a sink that keeps what it held, with the read's index of a range.

use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    BuildError, Complex, ComplexFormat, Constraint, DecimalFormat, DecimalFormatBuilder,
    DecimalWriter, DecimalWriterBuilder, DecimalWriterError, FloatFormat, FloatFormatBuilder,
    IntegerFormat, IntegerFormatBuilder, IntegerSize, Limit, NumberBound, NumberGrammar,
    NumberGrammarBuilder, NumberParserError, Rational, RationalFormat, Reason, Rounding,
    UnwritableReason, Width,
};

fn decimal(text: &str) -> BigDecimal {
    BigDecimal::from_str(text).expect("a decimal")
}

fn grammar(make: fn(NumberGrammarBuilder) -> NumberGrammarBuilder) -> NumberGrammar {
    make(NumberGrammar::builder()).build().expect("a grammar")
}

fn special() -> NumberGrammar {
    grammar(|b| b.allow_special_values(true))
}

/// What a write gives, into a `String` and into a `Vec<u8>` that each hold a text already: the
/// text appended, or the refusal and that each sink is as it was.
fn written(
    write: impl Fn(&mut String) -> Result<(), NumberParserError>,
    write_octets: impl Fn(&mut Vec<u8>) -> Result<(), NumberParserError>,
) -> Result<String, NumberParserError> {
    let mut text = String::from("kept \u{1f600} ");
    let before = text.clone();
    let answer = write(&mut text);
    // A sink of octets that are no UTF-8 is kept as it is too.
    let mut octets = b"\xff\xfe kept ".to_vec();
    let octets_before = octets.clone();
    let octets_answer = write_octets(&mut octets);
    assert_eq!(answer, octets_answer, "a String and a Vec<u8> answer alike");
    match answer {
        Ok(()) => {
            let appended = text.strip_prefix(&before).expect("the text held is kept");
            let octets = octets
                .strip_prefix(&octets_before[..])
                .expect("the octets held");
            assert_eq!(appended.as_bytes(), octets);
            Ok(appended.to_owned())
        }
        Err(refusal) => {
            assert_eq!(text, before, "a refused write leaves the sink as given");
            assert_eq!(
                octets, octets_before,
                "a refused write leaves the sink as given"
            );
            Err(refusal)
        }
    }
}

fn integer(format: &IntegerFormat, value: &BigInt) -> Result<String, NumberParserError> {
    let answer = written(|s| format.write(s, value), |s| format.write(s, value));
    assert_eq!(format.is_writable(value), answer.is_ok(), "{value}");
    answer
}

fn integer_i64(format: &IntegerFormat, value: i64) -> Result<String, NumberParserError> {
    let answer = written(
        |s| format.write_i64(s, value),
        |s| format.write_i64(s, value),
    );
    assert_eq!(format.is_writable_i64(value), answer.is_ok(), "{value}");
    // The same integer, of the type of any size, writes the same.
    assert_eq!(integer(format, &BigInt::from(value)), answer);
    answer
}

fn integer_u64(format: &IntegerFormat, value: u64) -> Result<String, NumberParserError> {
    let answer = written(
        |s| format.write_u64(s, value),
        |s| format.write_u64(s, value),
    );
    assert_eq!(format.is_writable_u64(value), answer.is_ok(), "{value}");
    assert_eq!(integer(format, &BigInt::from(value)), answer);
    answer
}

fn decimal_of(format: &DecimalFormat, value: &BigDecimal) -> Result<String, NumberParserError> {
    let answer = written(|s| format.write(s, value), |s| format.write(s, value));
    assert_eq!(format.is_writable(value), answer.is_ok(), "{value:?}");
    answer
}

fn float(format: &FloatFormat, value: f64) -> Result<String, NumberParserError> {
    let answer = written(|s| format.write(s, value), |s| format.write(s, value));
    assert_eq!(format.is_writable(value), answer.is_ok(), "{value:?}");
    answer
}

fn float32(format: &FloatFormat, value: f32) -> Result<String, NumberParserError> {
    let answer = written(
        |s| format.write_f32(s, value),
        |s| format.write_f32(s, value),
    );
    assert_eq!(format.is_writable_f32(value), answer.is_ok(), "{value:?}");
    answer
}

fn rational(
    format: &RationalFormat,
    numerator: i64,
    denominator: i64,
) -> Result<String, NumberParserError> {
    let (n, d) = (BigInt::from(numerator), BigInt::from(denominator));
    let answer = written(
        |s| format.write_parts(s, &n, &d),
        |s| format.write_parts(s, &n, &d),
    );
    assert_eq!(format.is_writable_parts(&n, &d), answer.is_ok());
    if let Some(value) = Rational::new(n.clone(), d.clone()) {
        assert_eq!(
            written(|s| format.write(s, &value), |s| format.write(s, &value)),
            answer
        );
        assert_eq!(format.is_writable(&value), answer.is_ok());
    }
    answer
}

fn complex(
    format: &ComplexFormat,
    real: &str,
    imaginary: &str,
) -> Result<String, NumberParserError> {
    let value = Complex {
        real: decimal(real),
        imaginary: decimal(imaginary),
    };
    let answer = written(|s| format.write(s, &value), |s| format.write(s, &value));
    assert_eq!(format.is_writable(&value), answer.is_ok());
    let parts = written(
        |s| format.write_parts(s, &value.real, &value.imaginary),
        |s| format.write_parts(s, &value.real, &value.imaginary),
    );
    assert_eq!(parts, answer);
    assert_eq!(
        format.is_writable_parts(&value.real, &value.imaginary),
        answer.is_ok()
    );
    answer
}

fn ok(text: &str) -> Result<String, NumberParserError> {
    Ok(text.to_owned())
}

/// A refusal as its fields: a variant of the error is `#[non_exhaustive]`, and is made by the
/// library alone.
fn syntax(reason: Reason, index: usize) -> String {
    format!("Syntax {{ reason: {reason:?}, index: {index} }}")
}

/// Asserts that an answer is this refusal, by its fields.
#[track_caller]
fn refused<T: std::fmt::Debug>(answer: Result<T, NumberParserError>, expected: &str) {
    assert_eq!(format!("{:?}", answer.expect_err(expected)), expected);
}

fn constraint_of<T>(answer: Result<T, NumberParserError>) -> Option<Constraint> {
    answer.err().and_then(|refusal| refusal.constraint())
}

#[test]
fn an_integer_is_written_as_rfc_8259s_int() {
    let format = IntegerFormat::STANDARD;
    assert_eq!(integer_i64(&format, 0), ok("0"));
    assert_eq!(integer_i64(&format, -42), ok("-42"));
    assert_eq!(integer_i64(&format, i64::MIN), ok("-9223372036854775808"));
    assert_eq!(integer_i64(&format, i64::MAX), ok("9223372036854775807"));
    assert_eq!(integer_u64(&format, u64::MAX), ok("18446744073709551615"));
    assert_eq!(integer(&format, &BigInt::default()), ok("0"));
    let wide = BigInt::from(10).pow(127);
    assert_eq!(integer(&format, &wide).map(|text| text.len()), Ok(128));
    // Its sign is of the text, and takes it past the length.
    assert!(matches!(
        integer(&format, &-&wide),
        Err(NumberParserError::Length {
            count: Some(129),
            bound: 128,
            ..
        })
    ));
}

#[test]
fn a_decimal_is_written_with_its_scale_kept() {
    let format = DecimalFormat::STANDARD;
    let write = |text: &str| decimal_of(&format, &decimal(text));
    for (value, text) in [
        ("1.50", "1.50"),
        ("-1.50", "-1.50"),
        ("100.00", "100.00"),
        ("0.000001", "0.000001"),
        ("0.0000001", "1e-7"),
        ("1.23e-7", "1.23e-7"),
        ("1e3", "1e+3"),
        ("1.000e3", "1000"),
        ("12e2", "1.2e+3"),
        ("0", "0"),
        ("-0.00", "0.00"),
        ("0e5", "0"),
        ("0e-7", "0e-7"),
        ("0e-6176", "0e-6176"),
    ] {
        assert_eq!(write(value), ok(text), "{value}");
    }
    // A zero that no read makes is written at the scale a read would give it.
    let far_zero = BigDecimal::new(BigInt::default(), 9000);
    assert_eq!(decimal_of(&format, &far_zero), ok("0e-6176"));
    let high_zero = BigDecimal::new(BigInt::default(), -9000);
    assert_eq!(decimal_of(&format, &high_zero), ok("0"));
    assert_eq!(decimal_of(&format, &BigDecimal::default()), ok("0"));

    // Under refuse_exponent a value is plain, with its zeros.
    let plain = DecimalFormat::builder()
        .grammar(grammar(|b| b.refuse_exponent(true)))
        .build()
        .expect("a format");
    let write = |text: &str| decimal_of(&plain, &decimal(text));
    assert_eq!(write("1e3"), ok("1000"));
    assert_eq!(write("1.23e-7"), ok("0.000000123"));
    assert_eq!(write("0e5"), ok("0"));
    assert_eq!(write("0e-7"), ok("0.0000000"));
    // Past the length of the text it would write, it is refused, with that text's count.
    let refusal = write("1e200").expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Length {
            constraint: Constraint::MaxLength,
            count: Some(201),
            bound: 128,
            ..
        }
    ));
}

#[test]
fn a_float_is_written_in_ecmascripts_layout() {
    let format = FloatFormat::STANDARD;
    for (value, text) in [
        (0.0, "0"),
        (-0.0, "-0"),
        (0.1, "0.1"),
        (-1.5, "-1.5"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (123456789012345680000.0, "123456789012345680000"),
        (0.000001, "0.000001"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (5e-324, "5e-324"),
        (f64::MAX, "1.7976931348623157e+308"),
        (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
    ] {
        assert_eq!(float(&format, value), ok(text), "{value:?}");
        // What it writes reads back to it.
        let read = format.read(text).expect("a float");
        assert_eq!(read.to_bits(), value.to_bits(), "{text}");
    }
    // A grammar of no special value reads none, so writes none.
    refused(float(&format, f64::NAN), &syntax(Reason::Nan, 0));
    refused(float(&format, f64::INFINITY), &syntax(Reason::Infinity, 0));
    refused(
        float(&format, f64::NEG_INFINITY),
        &syntax(Reason::Infinity, 0),
    );
    let yaml = FloatFormat::builder()
        .grammar(special())
        .build()
        .expect("a format");
    assert_eq!(float(&yaml, f64::NAN), ok(".nan"));
    assert_eq!(float(&yaml, -f64::NAN), ok(".nan"));
    assert_eq!(
        float(&yaml, f64::from_bits(0x7ff0_0000_0000_0001)),
        ok(".nan")
    );
    assert_eq!(float(&yaml, f64::INFINITY), ok(".inf"));
    assert_eq!(float(&yaml, f64::NEG_INFINITY), ok("-.inf"));
    // Under a bound a NaN is refused, as its read is.
    let bounded = FloatFormat::builder().grammar(special()).min(0).build();
    let bounded = bounded.expect("a format");
    refused(float(&bounded, f64::NAN), &syntax(Reason::Nan, 0));
    assert_eq!(float(&bounded, f64::INFINITY), ok(".inf"));
    assert_eq!(
        constraint_of(float(&bounded, f64::NEG_INFINITY)),
        Some(Constraint::Min)
    );

    // Under refuse_exponent every float is plain, and one too long for the length is refused.
    let plain = FloatFormat::builder()
        .grammar(grammar(|b| b.refuse_exponent(true)))
        .build()
        .expect("a format");
    assert_eq!(float(&plain, 1e21), ok("1000000000000000000000"));
    assert_eq!(float(&plain, 1.5e-7), ok("0.00000015"));
    assert_eq!(float(&plain, -0.0), ok("-0"));
    let refusal = float(&plain, 1e300).expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Length {
            count: Some(301),
            bound: 128,
            ..
        }
    ));
}

#[test]
fn a_float_is_written_to_its_width() {
    let single = FloatFormat::builder()
        .width(Width::Binary32)
        .build()
        .expect("a format");
    assert_eq!(float32(&single, 0.1), ok("0.1"));
    assert_eq!(float32(&single, f32::MAX), ok("3.4028235e+38"));
    assert_eq!(float32(&single, 1e-45), ok("1e-45"));
    assert_eq!(float(&single, 0.5), ok("0.5"));
    // An f64 that no f32 holds is unwritable to a format of binary32.
    let refusal = float(&single, 0.1).expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Unwritable {
            reason: UnwritableReason::Width,
            ..
        }
    ));
    assert!(float(&single, 1e300).is_err() && float(&single, 5e-324).is_err());
    // A NaN and the infinities are held by both widths.
    let special = FloatFormat::builder()
        .width(Width::Binary32)
        .grammar(
            NumberGrammar::builder()
                .allow_special_values(true)
                .build()
                .expect("a grammar"),
        )
        .build()
        .expect("a format");
    assert_eq!(float(&special, f64::NAN), ok(".nan"));
    assert_eq!(float(&special, f64::NEG_INFINITY), ok("-.inf"));
    assert_eq!(
        FloatFormat::builder()
            .grammar(special.grammar())
            .build()
            .expect("a format")
            .read_f32(".nan")
            .map(f32::is_nan),
        Ok(true)
    );
    // A format of binary64 writes the f64 an f32 widens to.
    assert_eq!(
        float32(&FloatFormat::STANDARD, 0.1),
        ok("0.10000000149011612")
    );
    // And reads to an f32 only what one holds.
    assert_eq!(FloatFormat::STANDARD.read_f32("0.5"), Ok(0.5));
    refused(
        FloatFormat::STANDARD.read_f32("0.1"),
        "Limit { limit: Width, bound: 32, index: Some(0) }",
    );
}

#[test]
fn a_rational_is_written_as_its_terms_and_judged_as_their_text() {
    let format = RationalFormat::STANDARD;
    assert_eq!(rational(&format, 1, 2), ok("1/2"));
    assert_eq!(rational(&format, -6, 4), ok("-6/4"));
    assert_eq!(rational(&format, 0, 1), ok("0/1"));
    // Terms that do not agree are refused as the read of the text they spell.
    refused(rational(&format, 1, 0), &syntax(Reason::Character, 2));
    refused(rational(&format, 1, -2), &syntax(Reason::Character, 2));
    refused(rational(&format, -12, -2), &syntax(Reason::Character, 4));
    assert!(Rational::new(BigInt::from(1), BigInt::from(0)).is_none());
    assert!(Rational::new(BigInt::from(1), BigInt::from(-1)).is_none());
    // A length is of the text the terms spell.
    let short = RationalFormat::new(grammar(|b| b.max_length(4)));
    assert!(matches!(
        rational(&short, 10, 100),
        Err(NumberParserError::Length {
            count: Some(6),
            bound: 4,
            ..
        })
    ));
    // Two fractions of one value are equal, and hash alike.
    let half = Rational::new(BigInt::from(1), BigInt::from(2)).expect("a fraction");
    let two_fourths = Rational::new(BigInt::from(2), BigInt::from(4)).expect("a fraction");
    assert_eq!(half, two_fourths);
    assert_eq!(hash(&half), hash(&two_fourths));
    assert_eq!(two_fourths.to_string(), "2/4");
    assert_ne!(
        half,
        Rational::new(BigInt::from(-1), BigInt::from(2)).expect("a fraction")
    );
    let read = format.read("-6/4").expect("a fraction");
    assert_eq!(
        (read.numerator(), read.denominator()),
        (&BigInt::from(-6), &BigInt::from(4))
    );
}

#[test]
fn a_complex_number_is_written_with_both_parts() {
    let format = ComplexFormat::STANDARD;
    assert_eq!(complex(&format, "42", "0"), ok("42+0i"));
    assert_eq!(complex(&format, "1.5", "-2"), ok("1.5-2i"));
    assert_eq!(complex(&format, "-0.00", "-0"), ok("0.00+0i"));
    assert_eq!(complex(&format, "1e3", "1e-7"), ok("1e+3+1e-7i"));
    assert_eq!(complex(&format, "0", "2.50"), ok("0+2.50i"));
    // A real alone, and an imaginary part alone, read to both parts.
    let read = format.read("42").expect("a complex number");
    assert_eq!(
        read,
        Complex {
            real: decimal("42"),
            imaginary: decimal("0")
        }
    );
    let read = format.read("-2.5j").expect("a complex number");
    assert_eq!(
        read,
        Complex {
            real: decimal("0"),
            imaginary: decimal("-2.5")
        }
    );
    // A part past decimal128's power of ten is refused, as its read would.
    let refusal = complex(&format, "1", "1e6145").expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Limit {
            limit: Limit::Exponent,
            ..
        }
    ));
    let plain = ComplexFormat::new(grammar(|b| b.refuse_exponent(true)));
    assert_eq!(complex(&plain, "1e3", "-1e-2"), ok("1000-0.01i"));
}

fn hash<T: std::hash::Hash>(value: &T) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A write refuses as the read of its text, in the read's order: the length, the form, the type
/// and the bounds.
#[test]
fn a_write_is_refused_as_its_texts_read() {
    let bounded = IntegerFormat::builder()
        .min(10)
        .max(1000)
        .multiple_of(5)
        .build()
        .expect("a format");
    assert_eq!(
        constraint_of(integer_i64(&bounded, 5)),
        Some(Constraint::Min)
    );
    assert_eq!(
        constraint_of(integer_i64(&bounded, 1005)),
        Some(Constraint::Max)
    );
    assert_eq!(
        constraint_of(integer_i64(&bounded, 11)),
        Some(Constraint::MultipleOf)
    );
    assert_eq!(integer_i64(&bounded, 15), ok("15"));
    let sized = IntegerFormat::builder()
        .size(IntegerSize::unsigned(8))
        .build()
        .expect("a format");
    assert!(matches!(
        integer_i64(&sized, 256),
        Err(NumberParserError::Size {
            bits: 8,
            signed: false,
            ..
        })
    ));
    assert!(matches!(
        integer_i64(&sized, -1),
        Err(NumberParserError::Size {
            bits: 8,
            signed: false,
            ..
        })
    ));
    // The length is judged first.
    let short = IntegerFormat::builder()
        .grammar(grammar(|b| b.min_length(3)))
        .min(1000)
        .build()
        .expect("a format");
    assert!(matches!(
        integer_i64(&short, 7),
        Err(NumberParserError::Length {
            constraint: Constraint::MinLength,
            count: Some(1),
            ..
        })
    ));
    // A bound on digits refuses at the first digit past it, of the text written.
    let digits = IntegerFormat::builder()
        .grammar(grammar(|b| b.max_integer_digits(3)))
        .build()
        .expect("a format");
    assert_eq!(integer_i64(&digits, -999), ok("-999"));
    refused(integer_i64(&digits, -1000), &syntax(Reason::Character, 4));
    let fraction = DecimalFormat::builder()
        .grammar(grammar(|b| b.max_fraction_digits(1)))
        .build()
        .expect("a format");
    assert_eq!(decimal_of(&fraction, &decimal("1.5")), ok("1.5"));
    refused(
        decimal_of(&fraction, &decimal("1.25")),
        &syntax(Reason::Character, 3),
    );
    // A decimal's power of ten, after its length.
    let far = BigDecimal::new(BigInt::from(1), -6145);
    let refusal = decimal_of(&DecimalFormat::STANDARD, &far).expect_err("a refusal");
    refused::<()>(
        Err(refusal),
        "Limit { limit: Exponent, bound: 6144, index: None }",
    );
    // A float's bounds are rounded to its width, and its step judges the text written.
    let floats = FloatFormat::builder()
        .exclusive_max(decimal("0.1"))
        .multiple_of(decimal("0.5"))
        .build()
        .expect("a format");
    assert_eq!(
        constraint_of(float(&floats, 0.1)),
        Some(Constraint::ExclusiveMax)
    );
    assert_eq!(
        constraint_of(float(&floats, 0.05)),
        Some(Constraint::MultipleOf)
    );
    assert_eq!(float(&floats, -0.5), ok("-0.5"));
}

/// A value of any size, made as a caller likes, is judged and never panics: of a vast magnitude or
/// a power of ten past an `i64`'s.
#[test]
fn a_value_made_past_the_reads_is_judged() {
    let vast = BigInt::from(7).pow(5000);
    let refusal = integer(&IntegerFormat::STANDARD, &vast).expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Length {
            count: Some(4226),
            bound: 128,
            ..
        }
    ));
    let refusal = integer(&IntegerFormat::STANDARD, &-vast.clone()).expect_err("a refusal");
    assert!(matches!(
        refusal,
        NumberParserError::Length {
            count: Some(4227),
            ..
        }
    ));
    let format = DecimalFormat::STANDARD;
    // Of an exponent of -3 and a leading digit far above, it is plain: the digits and a point.
    let vast_decimal = BigDecimal::new(vast.clone(), 3);
    assert!(matches!(
        decimal_of(&format, &vast_decimal),
        Err(NumberParserError::Length {
            count: Some(4227),
            ..
        })
    ));
    for scale in [i64::MIN, i64::MAX, i64::MIN + 1] {
        let value = BigDecimal::new(BigInt::from(-3), scale);
        let refusal = decimal_of(&format, &value).expect_err("a refusal");
        assert!(
            matches!(
                refusal,
                NumberParserError::Limit {
                    limit: Limit::Exponent,
                    ..
                }
            ),
            "{scale}: {refusal:?}"
        );
        let zero = BigDecimal::new(BigInt::default(), scale);
        assert!(decimal_of(&format, &zero).is_ok(), "{scale}");
    }
    // Plain, a power of ten past an i64's counts every zero, and is refused for its length.
    let plain = DecimalFormat::builder()
        .grammar(grammar(|b| b.refuse_exponent(true)))
        .build()
        .expect("a format");
    let refusal = decimal_of(&plain, &BigDecimal::new(BigInt::from(1), i64::MIN));
    assert!(matches!(
        refusal,
        Err(NumberParserError::Length {
            count: Some(9_223_372_036_854_775_809),
            ..
        })
    ));
    let refusal = decimal_of(&plain, &BigDecimal::new(BigInt::from(1), i64::MAX));
    assert!(matches!(refusal, Err(NumberParserError::Length { .. })));
    let complex_format = ComplexFormat::STANDARD;
    let vast_complex = Complex {
        real: vast_decimal.clone(),
        imaginary: BigDecimal::new(BigInt::from(1), i64::MIN),
    };
    assert!(!complex_format.is_writable(&vast_complex));
    assert!(
        complex_format
            .write(&mut String::new(), &vast_complex)
            .is_err()
    );
    let rational_format = RationalFormat::STANDARD;
    assert!(!rational_format.is_writable_parts(&vast, &BigInt::from(1)));
    assert!(matches!(
        rational_format.write_parts(&mut String::new(), &BigInt::from(1), &vast),
        Err(NumberParserError::Length {
            count: Some(4228),
            ..
        })
    ));
    // A size made past its constructor is judged where the format is made.
    for size in [
        IntegerSize {
            bits: 0,
            signed: true,
        },
        IntegerSize {
            bits: 3402,
            signed: false,
        },
        IntegerSize {
            bits: u64::MAX,
            signed: true,
        },
    ] {
        assert!(
            IntegerFormat::builder().size(size).build().is_err(),
            "{size:?}"
        );
        assert!(
            DecimalFormat::builder().size(size).build().is_err(),
            "{size:?}"
        );
        assert!(
            FloatFormat::builder().size(size).build().is_err(),
            "{size:?}"
        );
    }
    let widest = IntegerFormat::builder()
        .grammar(grammar(|b| b.max_length(1024)))
        .size(IntegerSize {
            bits: 3401,
            signed: false,
        })
        .build()
        .expect("a format");
    let greatest = (BigInt::from(1) << 3401) - 1;
    assert!(integer(&widest, &greatest).is_ok());
    assert!(matches!(
        integer(&widest, &(greatest + 1)),
        Err(NumberParserError::Size { bits: 3401, .. })
    ));
}

/// A write's index is into the text it would write, as the read of that text alone gives, and a
/// read of a range of a larger text gives the index of the range alone.
#[test]
fn an_index_is_of_the_range_and_a_count_of_its_code_points() {
    let format = IntegerFormat::builder()
        .grammar(grammar(|b| b.max_integer_digits(2)))
        .build()
        .expect("a format");
    let larger = "\u{1f600}\u{e9}=-123;";
    let range = &larger[7..11];
    assert_eq!(range, "-123");
    refused(format.read(range), &syntax(Reason::Character, 3));
    refused(format.read(range.as_bytes()), &syntax(Reason::Character, 3));
    refused(integer_i64(&format, -123), &syntax(Reason::Character, 3));
    let mut sink = String::from(larger);
    refused(
        format.write_str(&mut sink, range),
        &syntax(Reason::Character, 3),
    );
    assert_eq!(sink, larger);
    // An index counts bytes: a character beyond U+FFFF is four of them, and a part that is no
    // UTF-8 one each.
    for (text, index) in [
        ("1\u{1f600}".as_bytes(), 1),
        ("\u{1f600}".as_bytes(), 0),
        (b"12\xff", 2),
        (b"\xed\xa0\x80", 0),
        (b"1.\xff", 2),
    ] {
        refused(
            IntegerFormat::STANDARD.read(text),
            &syntax(Reason::Character, index),
        );
        assert!(!IntegerFormat::STANDARD.is_valid(text));
    }
    // A count is of code points: four bytes of one, and three of the ill-formed parts of one
    // encoded surrogate.
    let length = |text: &[u8]| match NumberGrammar::JSON.parse(text) {
        Err(NumberParserError::Length { count, .. }) => count,
        _ => None,
    };
    assert_eq!(length("\u{1f600}".repeat(129).as_bytes()), Some(129));
    assert_eq!(length(&b"\xed\xa0\x80".repeat(43)), Some(129));
    let mixed = [
        b"\xff".repeat(64),
        "\u{1f600}".repeat(64).into_bytes(),
        b"1".to_vec(),
    ]
    .concat();
    assert_eq!(length(&mixed), Some(129));
    let short = NumberGrammar::builder()
        .min_length(5)
        .build()
        .expect("a grammar");
    assert!(matches!(
        short.parse("\u{1f600}\u{1f600}"),
        Err(NumberParserError::Length {
            constraint: Constraint::MinLength,
            count: Some(2),
            ..
        })
    ));
}

/// The types cross threads and are compared as values: a format by its options, a fraction by its
/// value, a refusal by its fields.
#[test]
fn every_type_is_send_and_sync_and_compared_by_value() {
    // The bounds are checked where this compiles; the calls do nothing.
    fn crosses<T: Send + Sync + 'static>() {}
    crosses::<NumberGrammar>();
    crosses::<NumberGrammarBuilder>();
    crosses::<IntegerFormat>();
    crosses::<IntegerFormatBuilder>();
    crosses::<DecimalFormat>();
    crosses::<DecimalFormatBuilder>();
    crosses::<FloatFormat>();
    crosses::<FloatFormatBuilder>();
    crosses::<RationalFormat>();
    crosses::<ComplexFormat>();
    crosses::<DecimalWriter>();
    crosses::<DecimalWriterBuilder>();
    crosses::<NumberParserError>();
    crosses::<DecimalWriterError>();
    crosses::<BuildError>();
    crosses::<Rational>();
    crosses::<Complex>();
    crosses::<NumberBound>();
    crosses::<IntegerSize>();
    crosses::<Width>();
    crosses::<Rounding>();
    let make = || {
        IntegerFormat::builder()
            .min(decimal("1.0"))
            .multiple_of(5)
            .build()
            .expect("a format")
    };
    assert_eq!(make(), make());
    assert_eq!(hash(&make()), hash(&make()));
    assert_ne!(make(), IntegerFormat::STANDARD);
    assert_eq!(IntegerFormat::default(), IntegerFormat::STANDARD);
    assert_eq!(DecimalFormat::default(), DecimalFormat::STANDARD);
    assert_eq!(FloatFormat::default(), FloatFormat::STANDARD);
    assert_eq!(RationalFormat::default(), RationalFormat::STANDARD);
    assert_eq!(ComplexFormat::default(), ComplexFormat::STANDARD);
    assert_eq!(DecimalWriter::default(), DecimalWriter::STANDARD);
    assert_eq!(make().min(), Some(&NumberBound::from(decimal("1.0"))));
    assert_eq!(
        make().multiple_of().map(NumberBound::as_decimal),
        Some(&decimal("5"))
    );
    // A float format's bounds as it judges by them, rounded to its width.
    let single = FloatFormat::builder()
        .width(Width::Binary32)
        .max(decimal("0.1"))
        .build()
        .expect("a format");
    assert_eq!(single.rounded_max(), Some(f64::from(0.1f32)));
    assert_eq!(single.rounded_min(), None);
    let below = FloatFormat::builder()
        .width(Width::Binary32)
        .min(decimal("0.1"))
        .build()
        .expect("a format");
    assert_eq!(below.rounded_min(), Some(f64::from(0.1f32)));
    assert_eq!(below.rounded_max(), None);
    // Equal where the options are, as the accessors answer them, and not where the texts read
    // are: a bound of 1 and of 1.0, a size that narrows nothing and none.
    let bounded = |bound: BigDecimal| FloatFormat::builder().min(bound).build().expect("a format");
    assert_ne!(bounded(decimal("1")), bounded(decimal("1.0")));
    assert_ne!(
        NumberBound::from(decimal("1")),
        NumberBound::from(decimal("1.0"))
    );
    assert_eq!(NumberBound::from(1), NumberBound::from(decimal("1")));
    // Of the digits and the scale as given: neither alone.
    let unequal = [("1", "0.1"), ("10", "1e1"), ("1", "1.0")];
    for (a, b) in unequal {
        assert_ne!(
            NumberBound::from(decimal(a)),
            NumberBound::from(decimal(b)),
            "{a} {b}"
        );
    }
    let (a, b) = (
        NumberBound::from(decimal("1.50")),
        NumberBound::from(decimal("1.50")),
    );
    assert_eq!(a, b);
    assert_eq!(hash(&a), hash(&b));
    assert_ne!(
        FloatFormat::builder()
            .size(IntegerSize::signed(3401))
            .build()
            .expect("a format"),
        FloatFormat::STANDARD
    );
    // A format built again from its accessors equals the first.
    let first = FloatFormat::builder()
        .grammar(special())
        .width(Width::Binary32)
        .refuse_overflow(true)
        .size(IntegerSize::unsigned(20))
        .exclusive_min(decimal("0.50"))
        .max(1000)
        .multiple_of(decimal("0.5"))
        .build()
        .expect("a format");
    let mut again = FloatFormat::builder()
        .grammar(first.grammar())
        .width(first.width())
        .refuse_overflow(first.refuse_overflow());
    if let Some(size) = first.size() {
        again = again.size(size);
    }
    type Set = fn(FloatFormatBuilder, NumberBound) -> FloatFormatBuilder;
    let sets: [(Option<&NumberBound>, Set); 5] = [
        (first.min(), |builder, bound| builder.min(bound)),
        (first.exclusive_min(), |builder, bound| {
            builder.exclusive_min(bound)
        }),
        (first.max(), |builder, bound| builder.max(bound)),
        (first.exclusive_max(), |builder, bound| {
            builder.exclusive_max(bound)
        }),
        (first.multiple_of(), |builder, bound| {
            builder.multiple_of(bound)
        }),
    ];
    for (bound, set) in sets {
        if let Some(bound) = bound {
            again = set(again, bound.clone());
        }
    }
    let again = again.build().expect("a format");
    assert_eq!(again, first);
    assert_eq!(hash(&again), hash(&first));
    let a = NumberGrammar::JSON.parse("1.").expect_err("a refusal");
    let b = a;
    assert_eq!(format!("{a:?}"), syntax(Reason::End, 2));
    assert_eq!(a, b);
    assert_eq!(hash(&a), hash(&b));
}

#[test]
fn an_early_refusal_refuses_no_value_within_the_bound() {
    // 2^13301 is of 13,302 bits and 4,004 digits, since 13,301 log10 2 is 4,003.99999...; at a
    // scale of 3,992 its integer digits are 12. A count of its bits by a factor above log10 2, as
    // 0.30103, would say 4,005 digits at least, and refuse it under 12.
    let witness = BigDecimal::new(BigInt::from(1u8) << 13_301usize, 3992);
    let writer = |most| {
        DecimalWriter::builder()
            .max_integer_digits(most)
            .build()
            .expect("a writer")
    };
    let mut text = String::new();
    writer(12).write(&mut text, &witness).expect("written");
    assert_eq!(text.split('.').next().map(str::len), Some(12));
    let refused = writer(11).write(&mut String::new(), &witness);
    assert!(matches!(
        refused,
        Err(DecimalWriterError::Refused(
            NumberParserError::MaxIntegerDigits { bound: 11, .. }
        ))
    ));
}

#[test]
fn the_decimal_writer_rounds_once_and_writes_plain() {
    let writer = |make: fn(DecimalWriterBuilder) -> DecimalWriterBuilder| {
        make(DecimalWriter::builder()).build().expect("a writer")
    };
    let write = |writer: &DecimalWriter, value: &BigDecimal| {
        let mut text = String::from("kept ");
        let mut octets = b"\xffkept ".to_vec();
        let answer = writer.write(&mut text, value);
        assert_eq!(writer.write(&mut octets, value), answer);
        match answer {
            Ok(()) => {
                assert_eq!(&octets[1..], text.as_bytes());
                Ok(text[5..].to_owned())
            }
            Err(refusal) => {
                assert_eq!((text.as_str(), &octets[..]), ("kept ", &b"\xffkept "[..]));
                Err(refusal)
            }
        }
    };
    let even = writer(|b| b.max_fraction_digits(2));
    let away = writer(|b| {
        b.max_fraction_digits(2)
            .rounding(Rounding::HalfAwayFromZero)
    });
    for (value, half_even, half_away) in [
        ("2.675", "2.68", "2.68"),
        ("2.665", "2.66", "2.67"),
        ("-2.665", "-2.66", "-2.67"),
        ("2.6650000001", "2.67", "2.67"),
        ("0.005", "0", "0.01"),
        ("-0.005", "0", "-0.01"),
        ("-0.004", "0", "0"),
        ("9.995", "10", "10"),
        ("1.10", "1.1", "1.1"),
        ("1e3", "1000", "1000"),
        ("0.00", "0", "0"),
        ("-0", "0", "0"),
        ("1.5e-9000", "0", "0"),
    ] {
        let value = decimal(value);
        assert_eq!(write(&even, &value), Ok(half_even.to_owned()), "{value}");
        assert_eq!(write(&away, &value), Ok(half_away.to_owned()), "{value}");
    }
    let padded = writer(|b| b.min_fraction_digits(3));
    assert_eq!(write(&padded, &decimal("1.5")), Ok("1.500".to_owned()));
    assert_eq!(write(&padded, &decimal("-0")), Ok("0.000".to_owned()));
    assert_eq!(
        write(&padded, &decimal("1.23456")),
        Ok("1.23456".to_owned())
    );
    assert_eq!(
        write(&DecimalWriter::STANDARD, &decimal("1.23e-7")),
        Ok("0.000000123".to_owned())
    );
    let integers = writer(|b| b.max_integer_digits(3).max_fraction_digits(0));
    assert_eq!(write(&integers, &decimal("999.4")), Ok("999".to_owned()));
    // Judged once rounded: 999.5 rounds to 1000, of four digits.
    assert!(matches!(
        write(&integers, &decimal("999.5")),
        Err(DecimalWriterError::Refused(
            NumberParserError::MaxIntegerDigits { bound: 3, .. }
        ))
    ));
    assert_eq!(write(&integers, &decimal("-0.4")), Ok("0".to_owned()));
    // A power of ten past an i64's is judged from its exponent and never written out.
    let vast = BigDecimal::new(BigInt::from(1), i64::MIN);
    assert!(matches!(
        write(&integers, &vast),
        Err(DecimalWriterError::Refused(
            NumberParserError::MaxIntegerDigits { bound: 3, .. }
        ))
    ));
    assert!(matches!(
        write(&DecimalWriter::STANDARD, &vast),
        Err(DecimalWriterError::TooLong {
            length: 9_223_372_036_854_775_809,
            ..
        })
    ));
    let tiny = BigDecimal::new(BigInt::from(1), i64::MAX);
    assert!(matches!(
        write(&DecimalWriter::STANDARD, &tiny),
        Err(DecimalWriterError::TooLong { .. })
    ));
    assert_eq!(write(&even, &tiny), Ok("0".to_owned()));
    // Past the longest it refuses. A text at the longest is half a gigabyte, which no test builds.
    // The longest is this port's own limit, 2^29 - 24, the same as the hub states for the
    // TypeScript's and the Python's writers; no case of the suite reaches it.
    assert_eq!(DecimalWriter::LONGEST, (1 << 29) - 24);
    let longest = DecimalWriter::LONGEST as i64;
    assert!(matches!(
        write(&DecimalWriter::STANDARD, &BigDecimal::new(BigInt::from(-1), 1 - longest)),
        Err(DecimalWriterError::TooLong { length, .. }) if length == DecimalWriter::LONGEST + 1
    ));
}
