//! Holds each value to its text, worked out a second way in integers of any size.

mod random;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    BuildError, Constraint, DecimalFormat, FloatFormat, FromNumber, IntegerFormat, NumberForm,
    NumberGrammar, NumberParserError, Reason, Width, float_text,
};
use random::Random;

/// The options of a format of each type: a grammar, the switches of the types, and the bounds.
#[derive(Clone, Debug, Default)]
struct Options {
    grammar: Option<NumberGrammar>,
    integral_decimals: bool,
    refuse_overflow: bool,
    min: Option<BigDecimal>,
    exclusive_min: Option<BigDecimal>,
    max: Option<BigDecimal>,
    exclusive_max: Option<BigDecimal>,
    multiple_of: Option<BigDecimal>,
}

macro_rules! bounded {
    ($builder:expr, $options:expr) => {{
        let options = $options;
        let mut builder = $builder.grammar(options.grammar.unwrap_or(NumberGrammar::JSON));
        if let Some(bound) = &options.min {
            builder = builder.min(bound.clone());
        }
        if let Some(bound) = &options.exclusive_min {
            builder = builder.exclusive_min(bound.clone());
        }
        if let Some(bound) = &options.max {
            builder = builder.max(bound.clone());
        }
        if let Some(bound) = &options.exclusive_max {
            builder = builder.exclusive_max(bound.clone());
        }
        if let Some(step) = &options.multiple_of {
            builder = builder.multiple_of(step.clone());
        }
        builder
    }};
}

/// A format of each type made of the same options.
struct Formats {
    integer: IntegerFormat,
    decimal: DecimalFormat,
    binary64: FloatFormat,
    binary32: FloatFormat,
}

impl Options {
    fn of(grammar: NumberGrammar) -> Self {
        Self {
            grammar: Some(grammar),
            ..Self::default()
        }
    }

    fn bound(text: &str) -> Option<BigDecimal> {
        Some(BigDecimal::from_str(text).expect("a decimal"))
    }

    fn build(&self) -> Result<Formats, BuildError> {
        let integer = bounded!(IntegerFormat::builder(), self);
        let float = bounded!(FloatFormat::builder(), self).refuse_overflow(self.refuse_overflow);
        Ok(Formats {
            integer: integer
                .allow_integral_decimals(self.integral_decimals)
                .build()?,
            decimal: bounded!(DecimalFormat::builder(), self).build()?,
            binary64: float.clone().build()?,
            binary32: float.width(Width::Binary32).build()?,
        })
    }
}

/// A type that a format reads to.
trait Typed: Sized {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError>;
}

impl Typed for i64 {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError> {
        formats.integer.read_i64(text)
    }
}

impl Typed for BigInt {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError> {
        formats.integer.read(text)
    }
}

impl Typed for BigDecimal {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError> {
        formats.decimal.read(text)
    }
}

impl Typed for f64 {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError> {
        formats.binary64.read(text)
    }
}

impl Typed for f32 {
    fn read(formats: &Formats, text: &str) -> Result<Self, NumberParserError> {
        formats.binary32.read_f32(text)
    }
}

impl Formats {
    fn new(grammar: NumberGrammar) -> Self {
        Options::of(grammar).build().expect("formats")
    }

    fn parse<T: Typed>(&self, text: &str) -> Result<T, NumberParserError> {
        T::read(self, text)
    }

    fn parse_hex_float(&self, text: &str) -> Result<f64, NumberParserError> {
        self.binary64.read_hex_float(text)
    }

    fn parse_hex_float32(&self, text: &str) -> Result<f32, NumberParserError> {
        self.binary32.read_hex_float32(text)
    }
}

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
    let parser = Formats::new(wide());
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
        let read = parser.parse_hex_float(&text).expect("a hexadecimal float");
        assert_eq!(read.to_bits(), expected.to_bits(), "{text}");

        let (kept, unit) = nearest(&exact, power, 24, -149);
        let expected = -times_power_of_two(kept as f64, unit) as f32;
        let read = parser.parse_hex_float32(&text);
        if expected.is_infinite() {
            // A hexadecimal float is refused where it rounds to an infinity.
            assert_eq!(said(read), broken(Constraint::RefuseOverflow), "{text}");
        } else {
            let read = read.expect("a hexadecimal float");
            assert_eq!(read.to_bits(), expected.to_bits(), "{text}");
        }
    }
}

#[test]
fn a_based_integer_is_its_value_in_every_type() {
    let mut random = Random(4);
    let parser = Formats::new(wide());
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
        let range = limited(0);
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
            parser.parse::<f32>(&text).map(f32::to_bits),
            Ok(single.to_bits()),
            "{text}"
        );
    }
}

type Said<T> = Result<T, (Option<Reason>, Option<Constraint>, usize)>;

fn said<T>(read: Result<T, NumberParserError>) -> Said<T> {
    read.map_err(|refusal| match refusal {
        NumberParserError::Syntax { reason, index, .. } => (Some(reason), None, index),
        NumberParserError::Limit { index, .. } => (None, None, index.unwrap_or(0)),
        refusal if refusal.constraint().is_some() => (None, refusal.constraint(), 0),
        other => panic!("{other:?}"),
    })
}

fn refused<T>(reason: Reason, index: usize) -> Said<T> {
    Err((Some(reason), None, index))
}

/// A text past a limit, which is neither a reason nor a constraint.
fn limited<T>(index: usize) -> Said<T> {
    Err((None, None, index))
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
    fn read<T: Typed>(parser: &Formats, text: &str) -> Said<()> {
        said(parser.parse::<T>(text).map(|_| ()))
    }
    let mut random = Random(5);
    let mut built = 0;
    let mut accepted = 0;
    for _ in 0..60_000 {
        let mut builder = Options {
            integral_decimals: true,
            ..Options::of(wide())
        };
        let (low_text, low) = small_decimal(&mut random);
        let (high_text, high) = small_decimal(&mut random);
        let (step_text, step) = small_decimal(&mut random);
        let bound = Options::bound;
        let (has_low, open_low) = (random.below(3) > 0, random.below(2) == 0);
        let (has_high, open_high) = (random.below(3) > 0, random.below(2) == 0);
        let has_step = random.below(2) == 0;
        if has_low && open_low {
            builder.exclusive_min = bound(&low_text);
        } else if has_low {
            builder.min = bound(&low_text);
        }
        if has_high && open_high {
            builder.exclusive_max = bound(&high_text);
        } else if has_high {
            builder.max = bound(&high_text);
        }
        if has_step {
            builder.multiple_of = bound(&step_text);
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
            // These decimals are of three digits, which a double and a single tell apart, so that
            // a bound rounded to the width judges them as the exact one does.
            assert_eq!(read::<f64>(&parser, &text), expected, "{text} {options}");
            assert_eq!(read::<f32>(&parser, &text), expected, "{text} {options}");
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
    println!("{built} options made formats, {accepted} texts accepted");
    assert!(built > 10_000 && accepted > 10_000);
}

#[test]
fn a_based_integer_is_judged_as_the_integer_it_is() {
    let parser = |least: i32, most: i32, step: i32| {
        let builder = IntegerFormat::builder()
            .grammar(wide())
            .min(least)
            .max(most);
        builder.multiple_of(step).build().expect("a format")
    };
    let read = |parser: &IntegerFormat, text: &str| said(parser.read_i64(text));
    assert_eq!(read(&parser(-20, -10, 5), "-0xF"), Ok(-15));
    assert_eq!(read(&parser(-20, -10, 5), "0xF"), broken(Constraint::Max));
    assert_eq!(read(&parser(10, 20, 5), "-0b1111"), broken(Constraint::Min));
    assert_eq!(read(&parser(10, 20, 5), "0o17"), Ok(15));
    assert_eq!(
        read(&parser(10, 20, 5), "0x10"),
        broken(Constraint::MultipleOf)
    );
}

/// The exponent of the leading digit is worked out here from the value `bigdecimal` makes of the
/// text, which the library never does: it judges the text before a value is made.
#[test]
fn a_decimal_is_held_to_decimal128s_exponent() {
    let mut random = Random(10);
    let (mut read, mut refused) = (0, 0);
    let grammar = NumberGrammar::builder().allow_leading_point(true);
    let grammar = grammar.build().expect("a grammar");
    let parser = Formats::new(grammar);
    for _ in 0..40_000 {
        let length = 1 + random.below(6);
        let written = digits(&mut random, 10, length);
        let written = random.one_of(&["", "0.", "0.00", "."]).to_owned() + &written;
        // Mostly near the ends, where a refusal turns to a read.
        let exponent = match random.below(3) {
            0 => random.below(60) as i64 - 30,
            1 => 6144 - 6 + random.below(12) as i64 - length as i64,
            _ => -6176 + 6 - random.below(12) as i64,
        };
        let text = format!("{written}e{exponent}");
        let Ok(form) = grammar.parse(&text) else {
            continue;
        };
        let exact = BigDecimal::from_str(&text).expect("a decimal");
        let (unscaled, scale) = exact.as_bigint_and_scale();
        let answer = parser.parse::<BigDecimal>(&text);
        assert_eq!(form.to::<BigDecimal>(), answer, "{text}");
        if *unscaled == BigInt::from(0) {
            // A zero keeps its places, none above 0, and none below decimal128's.
            let kept = answer.expect(&text).into_bigint_and_scale();
            assert_eq!(kept, (BigInt::from(0), scale.clamp(0, 6176)), "{text}");
            read += 1;
            continue;
        }
        let leading = unscaled.magnitude().to_string().len() as i64 - 1 - scale;
        if (-6176..=6144).contains(&leading) {
            let answer = answer.expect(&text).into_bigint_and_scale();
            assert_eq!(answer, exact.into_bigint_and_scale(), "{text}");
            read += 1;
        } else {
            assert_eq!(said(answer), limited(0), "{text}");
            refused += 1;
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
    assert_eq!(by_json.to::<BigDecimal>(), by_wide.to::<BigDecimal>());
    assert!(by_wide.to::<BigDecimal>().is_ok());
}

/// A hexadecimal float is a whole number of units of two to the power of -60 times ten to the power
/// of -60, and so are its bounds, so that all of them are integers here.
#[test]
fn a_hexadecimal_float_is_judged_by_its_exact_value() {
    let ten = BigInt::from(10);
    let unit = ten.pow(60) << 60;
    let units = |value: &BigDecimal| {
        let (digits, scale) = value.clone().into_bigint_and_scale();
        (digits * ten.pow((60 - scale) as u32)) << 60
    };
    let mut random = Random(11);
    let mut counts = [0; 4];
    for _ in 0..60_000 {
        let length = 1 + random.below(4);
        let significand = digits(&mut random, 16, length);
        let exponent = random.below(40) as i64 - 30;
        let minus = random.one_of(&["", "-"]);
        let text = format!("{minus}0x{significand}p{exponent}");
        let exact = BigInt::parse_bytes(format!("{minus}{significand}").as_bytes(), 16);
        let exact = exact.expect("digits");
        let value = if exponent < 0 {
            (&exact * &unit) >> -exponent
        } else {
            (&exact * &unit) << exponent
        };

        // A bound at the value itself, or a unit of the last place of it either way.
        let beside = random.below(3) as i64 - 1;
        let five = BigInt::from(5).pow((-exponent).max(0) as u32);
        let at = ((&exact * five) << exponent.max(0)) * 10 + beside;
        let near = BigDecimal::new(at, (-exponent).max(0) + 1);
        let far = BigDecimal::from_str(&small_decimal(&mut random).0).expect("a decimal");
        let bound = if random.below(2) == 0 { near } else { far };

        // A bound is rounded once to the width, and the float read is judged by it. These values
        // are of 16 bits at most, which both widths hold exactly.
        let float = {
            let magnitude = i64::from_str_radix(&significand, 16).expect("digits") as f64;
            let float = times_power_of_two(magnitude, exponent);
            if minus.is_empty() { float } else { -float }
        };
        let rounded = |bound: &BigDecimal| {
            let text = bound.to_string();
            (
                f64::from_str(&text).expect("a float"),
                f64::from(f32::from_str(&text).expect("a float")),
            )
        };
        let (bound64, bound32) = rounded(&bound);
        let mut builder = Options::of(wide());
        let kind = random.below(5);
        let judge = |held: fn(f64, f64) -> bool, constraint| {
            (held(float, bound64), held(float, bound32), constraint)
        };
        let expected = match kind {
            0 => {
                builder.min = Some(bound);
                judge(|a, b| a >= b, Constraint::Min)
            }
            1 => {
                builder.exclusive_min = Some(bound);
                judge(|a, b| a > b, Constraint::ExclusiveMin)
            }
            2 => {
                builder.max = Some(bound);
                judge(|a, b| a <= b, Constraint::Max)
            }
            3 => {
                builder.exclusive_max = Some(bound);
                judge(|a, b| a < b, Constraint::ExclusiveMax)
            }
            _ => {
                // A step that divides often: small factors, times a power of ten either way.
                let digits = random.one_of(&[1, 2, 3, 4, 5, 8, 25, 48, 625, 1024]);
                let step = BigDecimal::new(digits.into(), random.below(24) as i64 - 4);
                let of = units(&step);
                builder.multiple_of = Some(step);
                // The step judges the exact value, in either width.
                let held = &value % of == BigInt::from(0);
                (held, held, Constraint::MultipleOf)
            }
        };
        let options = format!("{builder:?}");
        let parser = builder.build().expect("formats");
        let judged = |held: bool| if held { Ok(()) } else { broken(expected.2) };
        let double = said(parser.parse_hex_float(&text).map(|_| ()));
        assert_eq!(double, judged(expected.0), "{text} {options}");
        let single = said(parser.parse_hex_float32(&text).map(|_| ()));
        assert_eq!(single, judged(expected.1), "{text} {options}");
        counts[usize::from(kind == 4) * 2 + usize::from(expected.0)] += 1;
    }
    println!("bounds and steps, broken and met: {counts:?}");
    assert!(counts.iter().all(|&count| count > 2_000), "{counts:?}");
}

/// A step judges the exact value of a hexadecimal float however far its exponent; a bound is a
/// float of the width, and a text that rounds to an infinity is refused before either.
#[test]
fn a_hexadecimal_float_is_judged_however_far_its_exponent() {
    let decimal = |text: &str| BigDecimal::from_str(text).expect("a decimal");
    let read = |parser: &FloatFormat, text: &str| said(parser.read_hex_float(text));
    let overflow = broken(Constraint::RefuseOverflow);
    // A bound past the greatest float makes no format.
    for bound in ["1e8192", "1e309", "-1e309"] {
        let built = FloatFormat::builder()
            .grammar(wide())
            .max(decimal(bound))
            .build();
        assert!(built.is_err(), "{bound}");
    }
    let greatest = FloatFormat::builder()
        .grammar(wide())
        .min(decimal("-1e308"))
        .max(decimal("1e308"))
        .build()
        .expect("a format");
    assert!(read(&greatest, "0x1p1023").is_ok());
    assert_eq!(read(&greatest, "0x1p1024"), overflow);
    assert_eq!(read(&greatest, "0x1p99999999999999999999"), overflow);
    assert_eq!(read(&greatest, "-0x1p99999999999999999999"), overflow);
    assert_eq!(
        read(&greatest, "0x1.FFFFFFFFFFFFFp1023"),
        broken(Constraint::Max)
    );
    // A bound of 1e-8192 rounds to zero, and so does every text as small.
    let small = FloatFormat::builder()
        .grammar(wide())
        .exclusive_min(decimal("-1e-8192"))
        .exclusive_max(decimal("1e-8192"));
    assert!(
        small.build().is_err(),
        "no float lies between -0 and 0, each excluded"
    );
    let small = FloatFormat::builder()
        .grammar(wide())
        .min(decimal("-1e-8192"))
        .max(decimal("1e-8192"))
        .build()
        .expect("a format");
    for within in [
        "0x1p-27213",
        "0x1p-99999999999999999999",
        "-0x0p0",
        "-0x1p-1075",
    ] {
        assert!(read(&small, within).is_ok(), "{within}");
    }
    assert_eq!(read(&small, "0x1p-1074"), broken(Constraint::Max));
    assert_eq!(read(&small, "-0x1p-1074"), broken(Constraint::Min));

    let step = |step: &str| {
        let builder = FloatFormat::builder().grammar(wide());
        builder
            .multiple_of(decimal(step))
            .build()
            .expect("a format")
    };
    let not = broken(Constraint::MultipleOf);
    assert_eq!(read(&step("1e-8192"), "0x1p99999999999999999999"), overflow);
    assert_eq!(read(&step("1e-8192"), "0x1p1023"), Ok(2f64.powi(1023)));
    assert_eq!(read(&step("3e-8192"), "0x1p1023"), not);
    assert_eq!(
        read(&step("3e-8192"), "0x3p1000"),
        Ok(3.0 * 2f64.powi(1000))
    );
    assert_eq!(read(&step("1e-8192"), "0x1p-99999999999999999999"), not);
    assert_eq!(read(&step("1e-8192"), "0x1p-8192"), Ok(0.0));
    assert_eq!(read(&step("1e-8192"), "0x1p-8193"), not);
    assert_eq!(read(&step("1e300"), "0x1p1000"), not);
    // 10^3, whose fives the text's digits have to hold.
    assert_eq!(read(&step("1e3"), "0x7Dp3"), Ok(1000.0));
    assert_eq!(read(&step("1e3"), "0x7Dp2"), not);
    assert_eq!(read(&step("1e3"), "0x7Cp3"), not);
}

/// At the point halfway from the greatest float to the next power of two a text is an infinity, and
/// one below it is not.
#[test]
fn an_overflow_is_an_infinity_until_it_is_refused() {
    fn check<F: FromNumber + Typed + PartialEq + std::fmt::Debug + Copy>(
        halfway: &BigInt,
        greatest: [F; 2],
        infinity: [F; 2],
    ) {
        let parser = |refuse| {
            let options = Options {
                refuse_overflow: refuse,
                ..Options::of(wide())
            };
            options.build().expect("formats")
        };
        for (at, sign) in ["", "-"].into_iter().enumerate() {
            for (text, past) in [
                (format!("{sign}{halfway}"), true),
                (format!("{sign}{halfway}.0"), true),
                (format!("{sign}0x{halfway:x}"), true),
                (format!("{sign}1e99999999999999999999"), true),
                (format!("{sign}{}", halfway - 1), false),
                (format!("{sign}{}.9", halfway - 1), false),
                (format!("{sign}0x{:x}", halfway - 1), false),
            ] {
                let nearest = if past { infinity[at] } else { greatest[at] };
                assert_eq!(parser(false).parse::<F>(&text), Ok(nearest), "{text}");
                let refused = if past {
                    broken(Constraint::RefuseOverflow)
                } else {
                    Ok(nearest)
                };
                assert_eq!(said(parser(true).parse::<F>(&text)), refused, "{text}");
                let form = wide().parse(&text).expect("a form");
                assert_eq!(form.to::<F>(), Ok(nearest), "{text}");
            }
            let special = format!("{sign}.inf");
            assert_eq!(parser(true).parse::<F>(&special), Ok(infinity[at]));
        }
    }
    let two = |power: usize| BigInt::from(1) << power;
    check::<f64>(
        &(two(1024) - two(970)),
        [f64::MAX, f64::MIN],
        [f64::INFINITY, f64::NEG_INFINITY],
    );
    check::<f32>(
        &(two(128) - two(103)),
        [f32::MAX, f32::MIN],
        [f32::INFINITY, f32::NEG_INFINITY],
    );

    // A hexadecimal float that rounds to an infinity is refused whatever the option.
    for refuse in [false, true] {
        let options = Options {
            refuse_overflow: refuse,
            ..Options::of(wide())
        };
        let refusing = options.build().expect("formats");
        let double = said(refusing.parse_hex_float("0x1p1024"));
        assert_eq!(double, broken(Constraint::RefuseOverflow));
        let single = said(refusing.parse_hex_float32("-0x1p128"));
        assert_eq!(single, broken(Constraint::RefuseOverflow));
        assert_eq!(refusing.parse_hex_float("0x1p128"), Ok(2f64.powi(128)));
        assert_eq!(refusing.parse_hex_float32("0x1p-999"), Ok(0.0));
    }
    let refusing = Options {
        refuse_overflow: true,
        ..Options::of(wide())
    };
    let refusing = refusing.build().expect("formats");
    // An infinity read is judged by a bound on its side, and by none on the other.
    let ten = Options {
        max: Options::bound("10"),
        ..Options::of(wide())
    };
    let ten = ten.build().expect("formats");
    assert_eq!(ten.parse::<f64>("-1e999"), Ok(f64::NEG_INFINITY));
    assert_eq!(said(ten.parse::<f64>("1e999")), broken(Constraint::Max));
    // Without special values, a text that rounds to an infinity is refused, the option or not.
    let json = Formats::new(NumberGrammar::JSON);
    assert_eq!(
        said(json.parse::<f64>("1e999")),
        broken(Constraint::RefuseOverflow)
    );
    assert_eq!(
        said(json.parse::<f32>("-1e39")),
        broken(Constraint::RefuseOverflow)
    );
    // It changes no other read, and refuses no zero.
    assert!(refusing.parse::<BigDecimal>("1e1000").is_ok());
    assert_eq!(refusing.parse::<f64>("1e-999"), Ok(0.0));
}

/// How `bigdecimal` writes a decimal is its own and moves with its version. What it writes is a number
/// of RFC 8259 that reads back to the same value.
#[test]
fn a_decimal_written_is_the_decimal_read() {
    let parser = Formats::new(wide());
    let read = |text: &str| parser.parse::<BigDecimal>(text).expect(text);
    let json = NumberGrammar::builder().max_length(1024).build();
    let json = Formats::new(json.expect("a grammar"));
    let mut random = Random(12);
    for _ in 0..20_000 {
        let length = 1 + random.below(30);
        let written = digits(&mut random, 10, length);
        let sign = random.one_of(&["", "-"]);
        let value = read(&format!(
            "{sign}.{written}e{}",
            random.below(400) as i64 - 200
        ));
        assert_eq!(json.parse::<BigDecimal>(&value.to_string()), Ok(value));
    }
}

/// A form is read as a parser with no option reads its text.
#[test]
fn a_form_reads_as_its_text_does() {
    fn same<T: FromNumber + Typed + PartialEq + std::fmt::Debug>(text: &str) {
        let form = wide().parse(text).expect("a form");
        assert_eq!(
            form.to::<T>(),
            Formats::new(wide()).parse::<T>(text),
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
        same::<f32>(text);
        let form = wide().parse(text).expect("a form");
        let bits = Formats::new(wide()).parse::<f64>(text).map(f64::to_bits);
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
    let parser = Formats::new(NumberGrammar::JSON);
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
    let parser = Formats::new(wide());
    for value in [f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(parser.parse::<f64>(&float_text(value)), Ok(value));
    }
    assert!(
        parser
            .parse::<f64>(&float_text(-f64::NAN))
            .is_ok_and(f64::is_nan)
    );
}
