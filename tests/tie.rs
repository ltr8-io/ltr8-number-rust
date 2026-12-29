//! A check answers as its read or its write does, over generated texts and values under formats of
//! many options: `is_valid` and the `try_` reads as `read`, and `is_writable` as `write`. What a
//! format writes it reads back to the value written, and a text written under a switch that is off
//! is the plain one of RFC 8259.

mod random;

use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    Complex, ComplexFormat, DecimalFormat, FloatFormat, IntegerFormat, IntegerSize, NumberGrammar,
    Rational, RationalFormat, Width,
};
use random::Random;

/// Grammars of every switch, alone and together, and of bounds on digits and lengths.
fn grammars(random: &mut Random) -> Vec<NumberGrammar> {
    let mut grammars = vec![NumberGrammar::JSON];
    for _ in 0..40 {
        let on = |random: &mut Random| random.below(2) == 0;
        let mut builder = NumberGrammar::builder()
            .allow_plus_sign(on(random))
            .allow_leading_point(on(random))
            .allow_separators(on(random))
            .allow_radix_prefixes(on(random))
            .allow_special_values(on(random))
            .allow_leading_zeros(on(random))
            .refuse_exponent(random.below(4) == 0);
        if random.below(3) == 0 {
            let most = 1 + random.below(30) as u64;
            builder = builder.max_integer_digits(most);
            if random.below(2) == 0 {
                builder =
                    builder.max_decimal_integer_digits(1 + random.below(most as usize) as u64);
            }
        }
        if random.below(3) == 0 {
            builder = builder.max_fraction_digits(1 + random.below(30) as u64);
        }
        if random.below(3) == 0 {
            builder = builder.max_length(1 + random.below(40) as u64);
        }
        if random.below(5) == 0 {
            builder = builder.min_length(random.below(4) as u64);
        }
        if let Ok(grammar) = builder.build() {
            grammars.push(grammar);
        }
    }
    grammars
}

fn decimal(random: &mut Random) -> BigDecimal {
    let digits: String = (0..1 + random.below(25))
        .map(|_| char::from(b'0' + random.below(10) as u8))
        .collect();
    let scale = match random.below(6) {
        0 => random.below(20) as i64 - 10,
        1 => random.below(13_000) as i64 - 6_500,
        2 => random.one_of(&[i64::MIN, i64::MAX, -6144, 6176, 6177, 6200]),
        _ => random.below(30) as i64 - 3,
    };
    let unscaled = BigInt::from_str(&digits).expect("digits");
    let unscaled = if random.below(2) == 0 {
        -unscaled
    } else {
        unscaled
    };
    BigDecimal::new(unscaled, scale)
}

fn integer(random: &mut Random) -> BigInt {
    match random.below(4) {
        0 => BigInt::from(random.next() as i64),
        1 => BigInt::from(random.below(2000) as i64 - 1000),
        _ => {
            let digits: String = (0..1 + random.below(150))
                .map(|_| char::from(b'0' + random.below(10) as u8))
                .collect();
            let value = BigInt::from_str(&digits).expect("digits");
            if random.below(2) == 0 { -value } else { value }
        }
    }
}

fn float(random: &mut Random) -> f64 {
    match random.below(5) {
        0 => f64::from_bits(random.next()),
        1 => random.one_of(&[
            0.0,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            -f64::INFINITY,
            5e-324,
            f64::MAX,
        ]),
        2 => f64::from(f32::from_bits(random.next() as u32)),
        _ => (random.below(2_000_001) as f64 - 1e6) / 1000.0,
    }
}

/// A text of pieces that open a number, end one or break one.
fn text(random: &mut Random) -> String {
    const PIECES: &[&str] = &[
        "0",
        "1",
        "9",
        "00",
        "12",
        "_",
        ".",
        "-",
        "+",
        "e",
        "E",
        "e-",
        "e+3",
        "0x",
        "0b1",
        "0o7",
        "F",
        "p",
        "p-2",
        "i",
        "j",
        "/",
        ".inf",
        ".nan",
        "\u{1f600}",
        " ",
        "5e400",
        "1e-400",
    ];
    if random.below(3) == 0 {
        return (0..1 + random.below(7))
            .map(|_| random.one_of(PIECES))
            .collect();
    }
    // Mostly a number, so that the bounds and the writes are asked of many read.
    let digits = |random: &mut Random, most: usize| -> String {
        (0..1 + random.below(most))
            .map(|_| char::from(b'0' + random.below(10) as u8))
            .collect()
    };
    let mut text = random.one_of(&["", "", "-", "+"]).to_owned();
    text += &digits(random, 4);
    if random.below(2) == 0 {
        text += ".";
        text += &digits(random, 4);
    }
    if random.below(3) == 0 {
        text += random.one_of(&["e", "E-", "e+"]);
        text += &digits(random, 2);
    }
    match random.below(6) {
        0 => text += random.one_of(&["i", "/7", "/0", "+2j"]),
        1 => {
            text = random
                .one_of(&["0x1Fp3", "-0x.8p-2", "0b101", "0o17", ".inf", ".nan"])
                .into()
        }
        _ => {}
    }
    text
}

fn bound(random: &mut Random) -> BigDecimal {
    let text = format!(
        "{}{}e{}",
        random.one_of(&["", "-"]),
        1 + random.below(999),
        random.below(9) as i64 - 4
    );
    BigDecimal::from_str(&text).expect("a decimal")
}

#[test]
fn a_check_answers_as_its_read_and_its_write() {
    let mut random = Random(21);
    let grammars = grammars(&mut random);
    let (mut read, mut refused, mut written, mut unwritten) = (0, 0, 0, 0);
    for grammar in &grammars {
        for _ in 0..6 {
            let low = random.below(2) == 0;
            let high = random.below(2) == 0;
            let step = random.below(4) == 0;
            macro_rules! options {
                ($builder:expr) => {{
                    let mut builder = $builder.grammar(*grammar);
                    if low {
                        builder = builder.min(bound(&mut random));
                    }
                    if high {
                        builder = builder.exclusive_max(bound(&mut random));
                    }
                    if step {
                        builder = builder.multiple_of(bound(&mut random).abs());
                    }
                    if random.below(4) == 0 {
                        builder = builder.size(IntegerSize::signed(1 + random.below(80) as u64));
                    }
                    builder
                }};
            }
            let integers = options!(IntegerFormat::builder())
                .allow_integral_decimals(random.below(2) == 0)
                .build();
            let decimals = options!(DecimalFormat::builder()).build();
            let width = random.one_of(&[Width::Binary64, Width::Binary32]);
            let floats = options!(FloatFormat::builder())
                .width(width)
                .refuse_overflow(random.below(2) == 0)
                .build();
            let rationals = RationalFormat::new(*grammar);
            let complexes = ComplexFormat::new(*grammar);

            for _ in 0..40 {
                let text = text(&mut random);
                let mut answers = vec![];
                if let Ok(format) = &integers {
                    let answer = format.read(&text);
                    assert_eq!(format.is_valid(&text), answer.is_ok(), "{text}");
                    assert_eq!(format.try_read(&text), answer.clone().ok(), "{text}");
                    assert_eq!(format.try_read_i64(&text), format.read_i64(&text).ok());
                    assert_eq!(format.try_read_u64(&text), format.read_u64(&text).ok());
                    assert_eq!(format.read_str(&text).is_ok(), answer.is_ok());
                    assert_eq!(format.try_read_str(&text).is_some(), answer.is_ok());
                    assert_eq!(format.is_writable_str(&text), answer.is_ok());
                    answers.push(answer.is_ok());
                    if let Ok(value) = answer {
                        let mut again = String::new();
                        // A spelling the grammar admits beyond the plain one, `+12`, may be
                        // longer than the plain one, which a min_length then refuses.
                        if format.write(&mut again, &value).is_ok() {
                            assert_eq!(format.read(&again), Ok(value), "{text} {again}");
                        }
                    }
                }
                if let Ok(format) = &decimals {
                    let answer = format.read(&text);
                    assert_eq!(format.is_valid(&text), answer.is_ok(), "{text}");
                    assert_eq!(format.try_read(&text), answer.clone().ok(), "{text}");
                    answers.push(answer.is_ok());
                    if let Ok(value) = answer {
                        let mut again = String::new();
                        if format.write(&mut again, &value).is_ok() {
                            assert_eq!(format.read(&again), Ok(value), "{text} {again}");
                        }
                    }
                }
                if let Ok(format) = &floats {
                    let answer = format.read(&text);
                    assert_eq!(format.is_valid(&text), answer.is_ok(), "{text}");
                    let same = |a: Option<f64>, b: Option<f64>| {
                        a.map(f64::to_bits) == b.map(f64::to_bits)
                            || a.is_some_and(f64::is_nan) && b.is_some_and(f64::is_nan)
                    };
                    assert!(same(format.try_read(&text), answer.ok()), "{text}");
                    let narrow = format.read_f32(&text);
                    assert_eq!(format.try_read_f32(&text).is_some(), narrow.is_ok());
                    let hex = format.read_hex_float(&text);
                    assert_eq!(format.try_read_hex_float(&text).is_some(), hex.is_ok());
                    let hex32 = format.read_hex_float32(&text);
                    assert_eq!(format.try_read_hex_float32(&text).is_some(), hex32.is_ok());
                    answers.push(answer.is_ok());
                }
                let answer = rationals.read(&text);
                assert_eq!(rationals.is_valid(&text), answer.is_ok(), "{text}");
                assert_eq!(rationals.try_read(&text).is_some(), answer.is_ok());
                if let Ok(value) = answer {
                    let mut again = String::new();
                    if rationals.write(&mut again, &value).is_ok() {
                        let back = rationals.read(&again).expect("a fraction written reads");
                        assert_eq!(back.numerator(), value.numerator());
                        assert_eq!(back.denominator(), value.denominator());
                    }
                }
                let answer = complexes.read(&text);
                assert_eq!(complexes.is_valid(&text), answer.is_ok(), "{text}");
                assert_eq!(complexes.try_read(&text), answer.clone().ok());
                if let Ok(value) = answer {
                    let mut again = String::new();
                    if complexes.write(&mut again, &value).is_ok() {
                        assert_eq!(complexes.read(&again), Ok(value), "{text} {again}");
                    }
                }
                read += answers.iter().filter(|&&ok| ok).count();
                refused += answers.iter().filter(|&&ok| !ok).count();
            }

            for _ in 0..40 {
                let mut tally = |ok: bool| {
                    if ok {
                        written += 1;
                    } else {
                        unwritten += 1;
                    }
                };
                if let Ok(format) = &integers {
                    let value = integer(&mut random);
                    let mut text = String::from("kept");
                    let answer = format.write(&mut text, &value);
                    assert_eq!(format.is_writable(&value), answer.is_ok(), "{value}");
                    match &answer {
                        Ok(()) => {
                            let written = &text[4..];
                            assert_eq!(format.read(written), Ok(value.clone()), "{written}");
                            assert_eq!(written, value.to_string(), "the plain integer");
                        }
                        Err(_) => assert_eq!(text, "kept"),
                    }
                    tally(answer.is_ok());
                    let small = random.next() as i64;
                    assert_eq!(
                        format.is_writable_i64(small),
                        format.write_i64(&mut String::new(), small).is_ok()
                    );
                    let unsigned = random.next();
                    assert_eq!(
                        format.is_writable_u64(unsigned),
                        format.write_u64(&mut String::new(), unsigned).is_ok()
                    );
                }
                if let Ok(format) = &decimals {
                    let value = decimal(&mut random);
                    let mut text = String::from("kept");
                    let answer = format.write(&mut text, &value);
                    assert_eq!(format.is_writable(&value), answer.is_ok(), "{value:?}");
                    match &answer {
                        Ok(()) => {
                            let written = &text[4..];
                            let back = format.read(written).expect("a decimal written reads");
                            assert_eq!(back, value, "{written}");
                        }
                        Err(_) => assert_eq!(text, "kept"),
                    }
                    tally(answer.is_ok());
                }
                if let Ok(format) = &floats {
                    let value = float(&mut random);
                    let mut text = String::from("kept");
                    let answer = format.write(&mut text, value);
                    assert_eq!(format.is_writable(value), answer.is_ok(), "{value:?}");
                    match &answer {
                        Ok(()) => {
                            let written = &text[4..];
                            let back = format.read(written).expect("a float written reads");
                            assert!(
                                back.to_bits() == value.to_bits()
                                    || back.is_nan() && value.is_nan(),
                                "{written}"
                            );
                        }
                        Err(_) => assert_eq!(text, "kept"),
                    }
                    tally(answer.is_ok());
                    let narrow = value as f32;
                    assert_eq!(
                        format.is_writable_f32(narrow),
                        format.write_f32(&mut String::new(), narrow).is_ok()
                    );
                }
                let (numerator, denominator) = (integer(&mut random), integer(&mut random));
                let mut text = String::from("kept");
                let answer = rationals.write_parts(&mut text, &numerator, &denominator);
                let writable = rationals.is_writable_parts(&numerator, &denominator);
                assert_eq!(writable, answer.is_ok());
                if let Some(value) = Rational::new(numerator.clone(), denominator.clone()) {
                    assert_eq!(rationals.is_writable(&value), answer.is_ok());
                } else {
                    assert!(answer.is_err(), "a denominator not above zero is refused");
                }
                if answer.is_err() {
                    assert_eq!(text, "kept");
                }
                tally(answer.is_ok());
                let value = Complex {
                    real: decimal(&mut random),
                    imaginary: decimal(&mut random),
                };
                let mut text = String::from("kept");
                let answer = complexes.write(&mut text, &value);
                assert_eq!(complexes.is_writable(&value), answer.is_ok());
                match &answer {
                    Ok(()) => assert_eq!(complexes.read(&text[4..]), Ok(value)),
                    Err(_) => assert_eq!(text, "kept"),
                }
                tally(answer.is_ok());
            }
        }
    }
    println!("{read} read, {refused} refused, {written} written, {unwritten} refused to write");
    assert!(read > 2_000 && refused > 2_000, "{read} {refused}");
    assert!(
        written > 2_000 && unwritten > 2_000,
        "{written} {unwritten}"
    );
}
