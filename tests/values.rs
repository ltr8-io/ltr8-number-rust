//! Holds each value to its text, worked out a second way in integers of any size.

mod random;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    Constraint, FromNumber, NumberError, NumberForm, NumberGrammar, NumberParser, Reason,
    float_text,
};
use random::Random;

fn wide() -> NumberGrammar {
    NumberGrammar::builder()
        .allow_plus_sign(true)
        .allow_leading_point(true)
        .allow_separators(true)
        .allow_radix_prefixes(true)
        .allow_special_values(true)
        .max_length(1024)
        .build()
        .expect("a grammar")
}

fn digits(random: &mut Random, radix: u32, length: usize) -> String {
    let digit = |random: &mut Random| char::from_digit(random.below(radix as usize) as u32, radix);
    (0..length).filter_map(|_| digit(random)).collect()
}

/// `significand` times two to the power of `exponent`, rounded to a format of so many digits whose
/// last bit stands for two to the power of `least` at the least.
fn nearest(significand: &BigInt, exponent: i64, digits: i64, least: i64) -> (u64, i64) {
    let unit = (significand.bits() as i64 + exponent - digits).max(least);
    let two = BigInt::from(2);
    let (above, below) = if exponent >= unit {
        (two.pow((exponent - unit) as u32), BigInt::from(1))
    } else {
        (BigInt::from(1), two.pow((unit - exponent) as u32))
    };
    let exact = significand * above;
    let kept = &exact / &below;
    let twice_the_rest = (exact - &kept * &below) * 2;
    let up = twice_the_rest > below || twice_the_rest == below && kept.bit(0);
    (
        u64::try_from(kept).expect("a significand") + u64::from(up),
        unit,
    )
}

/// A power of two as an `f64`, one step at a time, since 2^1074 is past the greatest.
fn times_power_of_two(mut value: f64, power: i64) -> f64 {
    let step = if power < 0 { 0.5 } else { 2.0 };
    for _ in 0..power.abs() {
        value *= step;
    }
    value
}

#[test]
fn a_hexadecimal_float_is_the_nearest_value() {
    let mut random = Random(3);
    let grammar = wide();
    for _ in 0..30_000 {
        let length = 1 + random.below(20);
        // Digits that end in a run of zeros are those that fall halfway.
        let mut significand = digits(&mut random, 16, length);
        significand.push_str(&"0".repeat(random.below(12)));
        significand.push_str(random.one_of(&["", "1", "8"]));
        let point = random.below(significand.len() + 1);
        let exponent = match random.below(3) {
            0 => random.below(40) as i64 - 20,
            1 => random.below(400) as i64 - 1200,
            _ => random.below(500) as i64 - 200,
        };
        let (integer, fraction) = significand.split_at(point);
        if fraction.is_empty() {
            continue;
        }
        let text = format!("-0x{integer}.{fraction}p{exponent}");
        let exact = BigInt::parse_bytes(significand.as_bytes(), 16).expect("digits");
        let power = exponent - 4 * fraction.len() as i64;
        if exact.bits() as i64 + power > 1000 {
            continue;
        }

        let (kept, unit) = nearest(&exact, power, 53, -1074);
        let expected = -times_power_of_two(kept as f64, unit);
        let read = grammar.parse_hex_float(&text).expect("a hexadecimal float");
        assert_eq!(read.to_bits(), expected.to_bits(), "{text}");

        let (kept, unit) = nearest(&exact, power, 24, -149);
        let expected = -times_power_of_two(kept as f64, unit) as f32;
        let read = grammar.parse_binary32(&text).expect("a hexadecimal float");
        assert_eq!(read.to_bits(), expected.to_bits(), "{text}");
    }
}

#[test]
fn a_based_integer_is_its_value_in_every_type() {
    let mut random = Random(4);
    let grammar = wide();
    let parser = NumberParser::new(grammar);
    for _ in 0..20_000 {
        let (prefix, radix) = random.one_of(&[("0x", 16), ("0o", 8), ("0b", 2)]);
        let length = 1 + random.below(90);
        let written = digits(&mut random, radix, length);
        let text = format!("-{prefix}{written}");
        let exact = -BigInt::parse_bytes(written.as_bytes(), radix).expect("digits");
        assert_eq!(parser.parse::<BigInt>(&text), Ok(exact.clone()), "{text}");
        let decimal = parser.parse::<BigDecimal>(&text).expect("a decimal");
        assert_eq!(
            decimal.into_bigint_and_scale(),
            (exact.clone(), 0),
            "{text}"
        );
        let range = refused(Reason::Range, 0);
        match i64::try_from(&exact) {
            Ok(value) => assert_eq!(parser.parse::<i64>(&text), Ok(value), "{text}"),
            Err(_) => assert_eq!(said(parser.parse::<i64>(&text)), range, "{text}"),
        }
        // The platform's parser reads the same integer in decimal.
        let double = f64::from_str(&format!("-{}", -&exact)).expect("digits");
        assert_eq!(
            parser.parse::<f64>(&text).map(f64::to_bits),
            Ok(double.to_bits()),
            "{text}"
        );
        let single = f32::from_str(&format!("-{}", -&exact)).expect("digits");
        assert_eq!(
            grammar.parse_binary32(&text).map(f32::to_bits),
            Ok(single.to_bits()),
            "{text}"
        );
    }
}

type Said<T> = Result<T, (Option<Reason>, Option<Constraint>, usize)>;

fn said<T>(read: Result<T, NumberError>) -> Said<T> {
    read.map_err(|refusal| match refusal {
        NumberError::Syntax { reason, index, .. } => (Some(reason), None, index),
        NumberError::Constraint { constraint, .. } => (None, Some(constraint), 0),
        other => panic!("{other:?}"),
    })
}

fn refused<T>(reason: Reason, index: usize) -> Said<T> {
    Err((Some(reason), None, index))
}

fn broken<T>(constraint: Constraint) -> Said<T> {
    Err((None, Some(constraint), 0))
}

/// Ten to this power is a unit that every value and bound below is a whole number of.
const UNIT: u32 = 12;

/// A decimal near zero, as its text and as a number of units.
fn small_decimal(random: &mut Random) -> (String, i128) {
    let sign = random.one_of(&["", "-"]);
    let length = 1 + random.below(3);
    let written = digits(random, 10, length);
    let exponent = random.below(9) as i32 - 5;
    let point = random.below(written.len() + 1);
    let (integer, fraction) = written.split_at(point);
    let integer = match integer.trim_start_matches('0') {
        "" => "0",
        rest => rest,
    };
    let dot = if fraction.is_empty() { "" } else { "." };
    let text = format!("{sign}{integer}{dot}{fraction}e{exponent}");
    let power = UNIT as i32 + exponent - fraction.len() as i32;
    let units = written.parse::<i128>().expect("digits") * 10i128.pow(power as u32);
    (text, if sign == "-" { -units } else { units })
}

#[test]
fn a_bound_and_a_step_judge_the_exact_value() {
    fn read<T: FromNumber>(parser: &NumberParser, text: &str) -> Said<()> {
        said(parser.parse::<T>(text).map(|_| ()))
    }
    let mut random = Random(5);
    let mut built = 0;
    let mut accepted = 0;
    for _ in 0..60_000 {
        let mut builder = NumberParser::builder(wide()).allow_integral_decimals(true);
        let (low_text, low) = small_decimal(&mut random);
        let (high_text, high) = small_decimal(&mut random);
        let (step_text, step) = small_decimal(&mut random);
        let bound = |text: &str| BigDecimal::from_str(text).expect("a decimal");
        let (has_low, open_low) = (random.below(3) > 0, random.below(2) == 0);
        let (has_high, open_high) = (random.below(3) > 0, random.below(2) == 0);
        let has_step = random.below(2) == 0;
        if has_low && open_low {
            builder = builder.exclusive_min(bound(&low_text));
        } else if has_low {
            builder = builder.min(bound(&low_text));
        }
        if has_high && open_high {
            builder = builder.exclusive_max(bound(&high_text));
        } else if has_high {
            builder = builder.max(bound(&high_text));
        }
        if has_step {
            builder = builder.multiple_of(bound(&step_text));
        }
        let above = |value: i128| !has_low || if open_low { value > low } else { value >= low };
        let below = |value: i128| {
            !has_high
                || if open_high {
                    value < high
                } else {
                    value <= high
                }
        };

        let coherent = (!has_step || step > 0)
            && (!has_low || !has_high || low < high || low == high && !open_low && !open_high)
            && (!has_low || !has_high || !has_step || {
                let first = low.div_euclid(step) * step;
                (0..3).any(|n| above(first + n * step) && below(first + n * step))
            });
        let options = format!("{low_text} {high_text} {step_text} {builder:?}");
        let Ok(parser) = builder.build() else {
            assert!(!coherent, "{options}");
            continue;
        };
        assert!(coherent, "{options}");
        built += 1;

        for _ in 0..8 {
            let (text, value) = small_decimal(&mut random);
            let expected = if !above(value) {
                broken(if open_low {
                    Constraint::ExclusiveMin
                } else {
                    Constraint::Min
                })
            } else if !below(value) {
                broken(if open_high {
                    Constraint::ExclusiveMax
                } else {
                    Constraint::Max
                })
            } else if has_step && value % step != 0 {
                broken(Constraint::MultipleOf)
            } else {
                Ok(())
            };
            assert_eq!(
                read::<BigDecimal>(&parser, &text),
                expected,
                "{text} {options}"
            );
            assert_eq!(read::<f64>(&parser, &text), expected, "{text} {options}");
            accepted += usize::from(expected.is_ok());

            let one = 10i128.pow(UNIT);
            let point = text.find(['.', 'e']).expect("every one has an exponent");
            let expected = if value % one == 0 {
                expected
            } else {
                refused(Reason::Decimal, point)
            };
            assert_eq!(read::<BigInt>(&parser, &text), expected, "{text} {options}");
            assert_eq!(read::<i64>(&parser, &text), expected, "{text} {options}");
            if expected.is_ok() {
                let whole = (value / one) as i64;
                assert_eq!(parser.parse::<i64>(&text), Ok(whole), "{text}");
                assert_eq!(parser.parse::<BigInt>(&text), Ok(whole.into()), "{text}");
            }
        }
    }
    println!("{built} parsers, {accepted} texts accepted");
    assert!(built > 10_000 && accepted > 10_000);
}

#[test]
fn a_based_integer_is_judged_as_the_integer_it_is() {
    let parser = |least: i32, most: i32, step: i32| {
        let builder = NumberParser::builder(wide()).min(least).max(most);
        builder.multiple_of(step).build().expect("a parser")
    };
    let read = |parser: &NumberParser, text: &str| said(parser.parse::<i64>(text));
    assert_eq!(read(&parser(-20, -10, 5), "-0xF"), Ok(-15));
    assert_eq!(read(&parser(-20, -10, 5), "0xF"), broken(Constraint::Max));
    assert_eq!(read(&parser(10, 20, 5), "-0b1111"), broken(Constraint::Min));
    assert_eq!(read(&parser(10, 20, 5), "0o17"), Ok(15));
    assert_eq!(
        read(&parser(10, 20, 5), "0x10"),
        broken(Constraint::MultipleOf)
    );
}

/// The digits are counted here in the value written out, which the library never does.
#[test]
fn a_decimal_is_held_to_the_digits_it_is_written_out_in() {
    let mut random = Random(10);
    let (mut read, mut refused) = (0, 0);
    for _ in 0..40_000 {
        let most = 1 + random.below(40);
        let grammar = NumberGrammar::builder()
            .max_length(most)
            .allow_leading_point(true);
        let grammar = grammar.build().expect("a grammar");
        let length = 1 + random.below(6);
        let written = digits(&mut random, 10, length);
        let written = random.one_of(&["", "0.", "0.00", "."]).to_owned() + &written;
        let text = format!("{written}e{}", random.below(60) as i64 - 30);
        let Ok(form) = grammar.parse(&text) else {
            continue;
        };

        let exact = BigDecimal::from_str(&text).expect("a decimal");
        let (unscaled, scale) = exact.as_bigint_and_scale();
        let zero = *unscaled == BigInt::from(0);
        // A zero is written out as one, whatever is above it.
        let exact = if zero {
            BigDecimal::new(0.into(), scale.max(0))
        } else {
            exact.clone()
        };
        let plain = exact.to_plain_string();
        let count = plain.bytes().filter(u8::is_ascii_digit).count();

        let answer = NumberParser::new(grammar).parse::<BigDecimal>(&text);
        assert_eq!(form.to::<BigDecimal>(), answer, "{text}");
        if count > most {
            assert_eq!(
                said(answer),
                broken(Constraint::MaxLength),
                "{text} in {most}"
            );
            refused += 1;
        } else {
            let answer = answer.expect(&text).into_bigint_and_scale();
            assert_eq!(answer, exact.into_bigint_and_scale(), "{text} in {most}");
            read += 1;
        }
    }
    println!("{read} read, {refused} refused");
    assert!(read > 5_000 && refused > 5_000);
}

/// A form is equal to another of the same parts, whichever grammar read it.
#[test]
fn a_form_is_what_is_written_and_no_more() {
    let [by_json, by_wide] = [NumberGrammar::JSON, wide()].map(|grammar| grammar.parse("1e200"));
    assert_eq!(by_json, by_wide);
    let (by_json, by_wide) = (by_json.expect("a form"), by_wide.expect("a form"));
    let hash = |form: &NumberForm<'_>| {
        let mut hasher = DefaultHasher::new();
        form.hash(&mut hasher);
        hasher.finish()
    };
    assert_eq!(hash(&by_json), hash(&by_wide));
    assert_eq!(
        said(by_json.to::<BigDecimal>()),
        broken(Constraint::MaxLength)
    );
    assert!(by_wide.to::<BigDecimal>().is_ok());
}

/// A form is read as a parser with no option reads its text.
#[test]
fn a_form_reads_as_its_text_does() {
    fn same<T: FromNumber + PartialEq + std::fmt::Debug>(text: &str) {
        let form = wide().parse(text).expect("a form");
        assert_eq!(
            form.to::<T>(),
            NumberParser::new(wide()).parse::<T>(text),
            "{text}"
        );
    }
    let mut random = Random(7);
    let drawn: Vec<String> = (0..5_000).map(|_| small_decimal(&mut random).0).collect();
    let stated = [
        "0",
        "-0",
        "-1_000",
        "+9223372036854775808",
        "0xF_F",
        "-0b101",
        "0o17",
        "+.5",
        "-.5e+1_0",
        "1_2.3_4E-5",
        "1E400",
        "-1e-400",
        "1e2147483648",
        "1e2147483649",
        ".inf",
        "-.infinity",
    ];
    for text in stated.into_iter().chain(drawn.iter().map(String::as_str)) {
        same::<i64>(text);
        same::<BigInt>(text);
        same::<BigDecimal>(text);
        same::<f64>(text);
        let form = wide().parse(text).expect("a form");
        let bits = NumberParser::new(wide())
            .parse::<f64>(text)
            .map(f64::to_bits);
        assert_eq!(form.to::<f64>().map(f64::to_bits), bits, "{text}");
        let part = match form {
            NumberForm::Integer(form) => form.to::<BigDecimal>(),
            NumberForm::BasedInteger(form) => form.to::<BigDecimal>(),
            NumberForm::Float(form) => form.to::<BigDecimal>(),
            _ => continue,
        };
        let scale = |read: BigDecimal| read.into_bigint_and_scale();
        assert_eq!(
            part.map(scale),
            form.to::<BigDecimal>().map(scale),
            "{text}"
        );
    }
    assert!(
        wide()
            .parse(".nan")
            .expect("a form")
            .to::<f64>()
            .is_ok_and(f64::is_nan)
    );
}

#[test]
fn a_double_written_is_the_double_read() {
    let mut random = Random(8);
    let parser = NumberParser::new(NumberGrammar::JSON);
    let edges = [
        0.0,
        -0.0,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        5e-324,
        1e16,
        1e-7,
        123456.0,
    ];
    let drawn = (0..100_000).map(|_| f64::from_bits(random.next()));
    for value in edges
        .into_iter()
        .chain(drawn)
        .filter(|value| value.is_finite())
    {
        let text = float_text(value);
        assert_eq!(
            parser.parse::<f64>(&text).map(f64::to_bits),
            Ok(value.to_bits()),
            "{text}"
        );
    }
    let parser = NumberParser::new(wide());
    for value in [f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(parser.parse::<f64>(&float_text(value)), Ok(value));
    }
    assert!(
        parser
            .parse::<f64>(&float_text(-f64::NAN))
            .is_ok_and(f64::is_nan)
    );
}
