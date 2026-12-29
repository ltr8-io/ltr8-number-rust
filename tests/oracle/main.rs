//! The written float and the float format's step, each against an oracle of exact fractions of
//! this test's own: the hub's words, judged in integers, and no float arithmetic.

#[path = "../random/mod.rs"]
mod random;
mod ties;

use std::cmp::Ordering;
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::{BigInt, Sign};
use ltr8_number::{FloatFormat, NumberGrammar, Width};

use random::Random;
use ties::TIES;

/// The float after a finite one, above or below, which Rust 1.85 has no method for.
fn f64_after(value: f64, up: bool) -> f64 {
    if value == 0.0 {
        let least = f64::from_bits(1);
        return if up { least } else { -least };
    }
    let bits = value.to_bits();
    let away = (value > 0.0) == up;
    f64::from_bits(if away { bits + 1 } else { bits - 1 })
}

fn f32_after(value: f32, up: bool) -> f32 {
    if value == 0.0 {
        let least = f32::from_bits(1);
        return if up { least } else { -least };
    }
    let bits = value.to_bits();
    let away = (value > 0.0) == up;
    f32::from_bits(if away { bits + 1 } else { bits - 1 })
}

fn big(value: u64) -> BigInt {
    BigInt::from(value)
}

fn power_of_two(power: u64) -> BigInt {
    big(1) << power as usize
}

/// The powers of ten from 0 to 400, which every float's digits are within.
fn powers_of_ten() -> Vec<BigInt> {
    let mut powers = vec![big(1)];
    for _ in 0..400 {
        let next = powers.last().expect("one") * 10u8;
        powers.push(next);
    }
    powers
}

/// A finite float of a width: its sign, its significand, its power of two, and the width's
/// significand bits.
struct Float {
    negative: bool,
    significand: u64,
    power: i64,
    /// Whether the significand is the least of its power of two above the least normal, where the
    /// floats below are half as far apart.
    narrow_below: bool,
}

impl Float {
    fn of(width: Width, bits: u64) -> Self {
        let (fraction_bits, exponent_bits, bias) = match width {
            Width::Binary32 => (23, 8, 127),
            _ => (52, 11, 1023),
        };
        let negative = (bits >> (fraction_bits + exponent_bits)) & 1 == 1;
        let exponent = ((bits >> fraction_bits) & ((1 << exponent_bits) - 1)) as i64;
        let fraction = bits & ((1 << fraction_bits) - 1);
        let (significand, power) = if exponent == 0 {
            (fraction, 1 - bias - fraction_bits as i64)
        } else {
            (
                fraction | (1 << fraction_bits),
                exponent - bias - fraction_bits as i64,
            )
        };
        Self {
            negative,
            significand,
            power,
            narrow_below: fraction == 0 && exponent > 1,
        }
    }
}

/// The exact value, and the ends of the reals that round to it, as integers over one
/// denominator: four times the value's.
struct Interval {
    value: BigInt,
    low: BigInt,
    high: BigInt,
    denominator: BigInt,
    /// Whether a real at an end rounds to the float: ties go to the even significand.
    held: bool,
}

impl Interval {
    fn of(float: &Float) -> Self {
        let (numerator, denominator, unit) = if float.power >= 0 {
            (
                big(float.significand) << float.power as usize,
                big(1),
                power_of_two(float.power as u64),
            )
        } else {
            (
                big(float.significand),
                power_of_two(float.power.unsigned_abs()),
                big(1),
            )
        };
        let value = &numerator * 4u8;
        let below = if float.narrow_below {
            &unit * 1u8
        } else {
            &unit * 2u8
        };
        Self {
            low: &value - below,
            high: &value + &unit * 2u8,
            value,
            denominator: denominator * 4u8,
            held: float.significand % 2 == 0,
        }
    }

    /// The order of candidate x 10^unit against an integer over the denominator.
    fn compare(&self, candidate: &BigInt, unit: i64, other: &BigInt, tens: &[BigInt]) -> Ordering {
        if unit >= 0 {
            (candidate * &tens[unit as usize] * &self.denominator).cmp(other)
        } else {
            (candidate * &self.denominator).cmp(&(other * &tens[unit.unsigned_abs() as usize]))
        }
    }

    fn holds(&self, candidate: &BigInt, unit: i64, tens: &[BigInt]) -> bool {
        let low = self.compare(candidate, unit, &self.low, tens);
        let high = self.compare(candidate, unit, &self.high, tens);
        if self.held {
            low.is_ge() && high.is_le()
        } else {
            low.is_gt() && high.is_lt()
        }
    }

    /// The candidates of `count` digits at most that round to the float, nearest first and the
    /// even first of two as near.
    fn candidate(&self, count: i64, magnitude: i64, tens: &[BigInt]) -> Option<(BigInt, i64)> {
        let unit = magnitude - count;
        let floor = if unit >= 0 {
            &self.value / (&self.denominator * &tens[unit as usize])
        } else {
            &self.value * &tens[unit.unsigned_abs() as usize] / &self.denominator
        };
        let mut best: Option<(BigInt, BigInt)> = None;
        for candidate in [floor.clone(), floor + 1u8] {
            if candidate.sign() != Sign::Plus || !self.holds(&candidate, unit, tens) {
                continue;
            }
            // The distance, over the denominator times 10^-unit where unit is below zero.
            let distance = if unit >= 0 {
                (&candidate * &tens[unit as usize] * &self.denominator - &self.value)
                    .magnitude()
                    .clone()
            } else {
                (&candidate * &self.denominator - &self.value * &tens[unit.unsigned_abs() as usize])
                    .magnitude()
                    .clone()
            };
            let better = match &best {
                None => true,
                Some((_, nearest)) => match distance.cmp(nearest.magnitude()) {
                    Ordering::Less => true,
                    Ordering::Equal => &candidate % 2u8 == big(0),
                    Ordering::Greater => false,
                },
            };
            if better {
                best = Some((candidate, BigInt::from(distance)));
            }
        }
        best.map(|(candidate, _)| (candidate, unit))
    }
}

/// The fewest digits that round to the float, the nearest, of two as near the even, and the power
/// n of 0.d1...dk x 10^n.
fn shortest(width: Width, bits: u64, tens: &[BigInt]) -> (bool, String, i64) {
    let float = Float::of(width, bits);
    if float.significand == 0 {
        return (float.negative, "0".to_owned(), 1);
    }
    let interval = Interval::of(&float);
    // The power of ten just above the value: 10^(n-1) <= value < 10^n.
    let mut magnitude = 1i64;
    while interval
        .compare(&big(1), magnitude, &interval.value, tens)
        .is_le()
    {
        magnitude += 1;
    }
    while interval
        .compare(&big(1), magnitude - 1, &interval.value, tens)
        .is_gt()
    {
        magnitude -= 1;
    }
    // A candidate of k digits gives one of every count above, so the least count is searched.
    let (mut fewest, mut most) = (1i64, 17i64);
    while fewest < most {
        let middle = (fewest + most) / 2;
        if interval.candidate(middle, magnitude, tens).is_some() {
            most = middle;
        } else {
            fewest = middle + 1;
        }
    }
    let (candidate, unit) = interval
        .candidate(fewest, magnitude, tens)
        .expect("17 digits round to every float");
    let digits = candidate.to_string();
    let power = unit + digits.len() as i64;
    (
        float.negative,
        digits.trim_end_matches('0').to_owned(),
        power,
    )
}

/// The hub's layout of the digits: ECMAScript's, or plain at every power.
fn layout(negative: bool, digits: &str, power: i64, plain: bool) -> String {
    let mut text = String::from(if negative { "-" } else { "" });
    let count = digits.len() as i64;
    if plain || (-6 < power && power <= 21) {
        if power >= count {
            text += digits;
            text += &"0".repeat((power - count) as usize);
        } else if power > 0 {
            text += &digits[..power as usize];
            text += ".";
            text += &digits[power as usize..];
        } else {
            text += "0.";
            text += &"0".repeat(power.unsigned_abs() as usize);
            text += digits;
        }
        return text;
    }
    text += &digits[..1];
    if count > 1 {
        text += ".";
        text += &digits[1..];
    }
    text + &format!(
        "e{}{}",
        if power > 0 { "+" } else { "-" },
        (power - 1).abs()
    )
}

struct Writers {
    formats: Vec<(Width, bool, FloatFormat)>,
}

impl Writers {
    fn new() -> Self {
        let mut formats = vec![];
        for width in [Width::Binary64, Width::Binary32] {
            for plain in [false, true] {
                let grammar = NumberGrammar::builder()
                    .refuse_exponent(plain)
                    .max_length(1024)
                    .build()
                    .expect("a grammar");
                let format = FloatFormat::builder()
                    .grammar(grammar)
                    .width(width)
                    .build()
                    .expect("a format");
                formats.push((width, plain, format));
            }
        }
        Self { formats }
    }

    /// The oracle's digits of the float of those bits, and the text each format of the width
    /// writes of it, by every entry point that writes one, beside the hub's.
    fn ask(
        &self,
        width: Width,
        bits: u64,
        tens: &[BigInt],
    ) -> ((bool, String, i64), Vec<(String, String)>) {
        let (negative, digits, power) = shortest(width, bits, tens);
        let mut asked = vec![];
        for (of, plain, format) in &self.formats {
            if *of != width {
                continue;
            }
            let want = layout(negative, &digits, power, *plain);
            let mut text = String::new();
            match width {
                Width::Binary32 => {
                    let value = f32::from_bits(bits as u32);
                    format.write_f32(&mut text, value).expect("written");
                    asked.push((text.clone(), want.clone()));
                    text.clear();
                    format.write(&mut text, f64::from(value)).expect("written");
                }
                _ => format
                    .write(&mut text, f64::from_bits(bits))
                    .expect("written"),
            }
            asked.push((text, want));
        }
        ((negative, digits, power), asked)
    }
}

#[test]
fn a_tie_of_the_fewest_digits_is_written_with_the_even_digit() {
    let tens = powers_of_ten();
    let writers = Writers::new();
    let mut asked = 0;
    for (width, bits, text) in TIES {
        let width = if width == 32 {
            Width::Binary32
        } else {
            Width::Binary64
        };
        for (written, want) in writers.ask(width, bits, &tens).1 {
            assert_eq!(written, want, "{bits:x}");
            asked += 1;
        }
        // Every one of them is plain in both layouts.
        let (negative, digits, power) = shortest(width, bits, &tens);
        assert_eq!(layout(negative, &digits, power, false), text, "{bits:x}");
    }
    assert_eq!(asked, 88 * 4 + 93 * 2);
    // The two the assessment gave in its words.
    let mut text = String::new();
    let single = FloatFormat::builder()
        .width(Width::Binary32)
        .build()
        .expect("a format");
    single
        .write_f32(&mut text, f32::from_bits(0x4a00_0001))
        .expect("written");
    FloatFormat::STANDARD
        .write(&mut text, f64::from_bits(0x406d_51f6_4000_0000))
        .expect("written");
    assert_eq!(text, "2097152.2234.56130981445312");
}

/// A float at a tie of its fewest digits, mostly: odd / 2^(t + 1), which is (odd x 5^t) / 2 x
/// 10^-t, halfway between two decimals of t places less one, where the odd value has bits enough
/// that both round to the float, 10^-t at most its unit in the last place, and few enough that the
/// decimals have the width's digits at most.
fn halfway(random: &mut Random, width: Width) -> Option<u64> {
    let (significand_bits, most_digits) = match width {
        Width::Binary32 => (24u32, 2e9f64),
        _ => (53, 2e17),
    };
    let places = 1 + random.below(25) as u32;
    let least = (f64::from(significand_bits + 1) - f64::from(places) * 5f64.log2()).ceil();
    let most = (most_digits / 5f64.powi(places as i32)).log2().floor();
    let (least, most) = (
        least.max(1.0) as u32,
        most.min(f64::from(significand_bits)) as u32,
    );
    if least > most {
        return None;
    }
    let length = least + random.below((most - least + 1) as usize) as u32;
    let odd = (random.next() >> (64 - length)) | 1 | (1 << (length - 1));
    // odd x 2^-(places + 1), exactly: an integer below 2^53 and a power of two.
    let value = odd as f64 * f64::from_bits((1023 - u64::from(places) - 1) << 52);
    Some(match width {
        Width::Binary32 => u64::from((value as f32).to_bits()),
        _ => value.to_bits(),
    })
}

#[test]
fn the_fewest_digits_are_those_of_exact_fractions() {
    let tens = powers_of_ten();
    let writers = Writers::new();
    let mut random = Random(0x7469_6573);
    let (mut pairs, mut ties, mut writes) = (0u64, 0u64, 0u64);
    while pairs < 500_000 {
        let width = if random.below(2) == 0 {
            Width::Binary64
        } else {
            Width::Binary32
        };
        let mut bits = match random.below(8) {
            0..=4 => match halfway(&mut random, width) {
                Some(bits) => bits,
                None => continue,
            },
            5 => random.next(),
            // A subnormal.
            6 => random.next() & (((1 << 52) - 1) >> random.below(52)),
            _ => {
                let edge = [
                    1u64,
                    2,
                    3,
                    (1 << 52) - 1,
                    1 << 52,
                    (1 << 52) + 1,
                    0x7fef_ffff_ffff_ffff,
                ];
                random.one_of(&edge)
            }
        };
        if width == Width::Binary32 {
            bits = match random.below(8) {
                // An f32 of the bits, or of the f64 of these bits rounded to one.
                0 => bits & 0x007f_ffff,
                _ if bits >> 32 != 0 => u64::from((f64::from_bits(bits) as f32).to_bits()),
                _ => bits,
            };
        }
        if random.below(2) == 0 {
            bits |= match width {
                Width::Binary32 => 1 << 31,
                _ => 1 << 63,
            };
        }
        let finite = match width {
            Width::Binary32 => (bits >> 23) & 0xff != 0xff,
            _ => (bits >> 52) & 0x7ff != 0x7ff,
        };
        if !finite {
            continue;
        }
        pairs += 1;
        let (shortest, asked) = writers.ask(width, bits, &tens);
        for (written, want) in asked {
            assert_eq!(written, want, "{width:?} {bits:x}");
            writes += 1;
        }
        if is_tie(width, bits, &shortest, &tens) {
            ties += 1;
        }
    }
    println!("{pairs} pairs of a width and a value, {ties} at a tie, {writes} writes");
    assert!(ties > 100_000, "{ties} ties");
}

/// Whether the float's fewest digits have two candidates as near.
fn is_tie(width: Width, bits: u64, shortest: &(bool, String, i64), tens: &[BigInt]) -> bool {
    let float = Float::of(width, bits);
    if float.significand == 0 {
        return false;
    }
    let (_, digits, power) = shortest;
    let interval = Interval::of(&float);
    let unit = power - digits.len() as i64;
    let candidate = BigInt::from_str(digits).expect("digits");
    [&candidate - 1u8, &candidate + 1u8]
        .iter()
        .any(|neighbour| {
            // As near: the two are twice the value, at the unit.
            neighbour.sign() == Sign::Plus
                && interval.holds(neighbour, unit, tens)
                && interval
                    .compare(
                        &(&candidate + neighbour),
                        unit,
                        &(&interval.value * 2u8),
                        tens,
                    )
                    .is_eq()
        })
}

/// The hub's rule for a step with two bounds, in exact fractions: whether a multiple of the step
/// lies from halfway below the least float to halfway above the greatest, each end held where the
/// float there is even, and past the greatest finite float, up to the point that rounds to the
/// infinity, which is not held.
fn step_holds(width: Width, least: f64, greatest: f64, step: &(BigInt, BigInt)) -> bool {
    // A fraction as (numerator, denominator), the denominator above zero.
    fn exact(value: f64) -> (BigInt, BigInt) {
        let bits = value.to_bits();
        let float = Float::of(Width::Binary64, bits);
        let significand = if float.negative {
            -big(float.significand)
        } else {
            big(float.significand)
        };
        if float.power >= 0 {
            (significand << float.power as usize, big(1))
        } else {
            (significand, power_of_two(float.power.unsigned_abs()))
        }
    }
    fn halfway(a: f64, b: f64) -> (BigInt, BigInt) {
        let (a, b) = (exact(a), exact(b));
        (&a.0 * &b.1 + &b.0 * &a.1, &a.1 * &b.1 * 2u8)
    }
    type Step = fn(f64) -> f64;
    let (next_up, next_down, even, overflow): (Step, Step, fn(f64) -> bool, BigInt) = match width {
        Width::Binary32 => (
            |v| f64::from(f32_after(v as f32, true)),
            |v| f64::from(f32_after(v as f32, false)),
            |v| (v as f32).to_bits() & 1 == 0,
            power_of_two(128) - power_of_two(103),
        ),
        _ => (
            |v| f64_after(v, true),
            |v| f64_after(v, false),
            |v| v.to_bits() & 1 == 0,
            power_of_two(1024) - power_of_two(970),
        ),
    };
    let below = next_down(least);
    let above = next_up(greatest);
    let (low, low_held) = if below.is_infinite() {
        ((-overflow.clone(), big(1)), false)
    } else {
        (halfway(below, least), even(least))
    };
    let (high, high_held) = if above.is_infinite() {
        ((overflow, big(1)), false)
    } else {
        (halfway(greatest, above), even(greatest))
    };
    // The least k with k x step at or above low, and whether it is at or below high.
    let (a_numerator, a_denominator) = (&low.0 * &step.1, &low.1 * &step.0);
    let floor = {
        let quotient = &a_numerator / &a_denominator;
        if (&a_numerator % &a_denominator).sign() == Sign::Minus {
            quotient - 1u8
        } else {
            quotient
        }
    };
    let whole = (&a_numerator % &a_denominator).sign() == Sign::NoSign;
    let k = if whole && low_held {
        floor
    } else {
        floor + 1u8
    };
    let order = (&k * &step.0 * &high.1).cmp(&(&high.0 * &step.1));
    match order {
        Ordering::Less => true,
        Ordering::Equal => high_held,
        Ordering::Greater => false,
    }
}

#[test]
fn a_step_makes_a_float_format_where_a_multiple_rounds_into_the_bounds() {
    // The four of the assessment: a step past the greatest float of either sign.
    for (width, bound, step) in [
        (Width::Binary64, "1.7976931348623157e308", "1e308"),
        (Width::Binary64, "-1.7976931348623157e308", "1e308"),
        (Width::Binary32, "3.4028235e38", "1e38"),
        (Width::Binary32, "-3.4028235e38", "1e38"),
    ] {
        let bound = BigDecimal::from_str(bound).expect("a decimal");
        let made = FloatFormat::builder()
            .width(width)
            .min(bound.clone())
            .max(bound)
            .multiple_of(BigDecimal::from_str(step).expect("a decimal"))
            .build();
        assert!(made.is_err(), "{width:?} {step}");
    }
    // A step of the value that rounds to the infinity, the end of the range past the greatest
    // float, which is not held.
    for (width, bound, step) in [
        (
            Width::Binary64,
            "1.7976931348623157e308",
            power_of_two(1024) - power_of_two(970),
        ),
        (
            Width::Binary32,
            "3.4028235e38",
            power_of_two(128) - power_of_two(103),
        ),
    ] {
        for sign in ["", "-"] {
            let bound = BigDecimal::from_str(&format!("{sign}{bound}")).expect("a decimal");
            let made = FloatFormat::builder()
                .width(width)
                .min(bound.clone())
                .max(bound)
                .multiple_of(step.clone())
                .build();
            assert!(made.is_err(), "{width:?} {sign}");
        }
    }
    // Two bounds ordered as they round: 1e-46 rounds to 0 in binary32.
    let single = FloatFormat::builder()
        .width(Width::Binary32)
        .min(BigDecimal::from_str("1e-46").expect("a decimal"))
        .max(0)
        .build()
        .expect("a format");
    assert_eq!(single.read_f32("0"), Ok(0.0));
    // An exclusive bound that rounds to the one multiple between the bounds excludes it.
    let made = FloatFormat::builder()
        .exclusive_min(BigDecimal::from_str("0.99999999999999999999").expect("a decimal"))
        .max(BigDecimal::from_str("1.5").expect("a decimal"))
        .multiple_of(1)
        .build();
    assert!(made.is_err());
    let mut random = Random(0x7374_6570);
    let (mut asked, mut made) = (0u64, 0u64);
    let ends = |width: Width| -> Vec<f64> {
        let (greatest, least) = match width {
            Width::Binary32 => (f64::from(f32::MAX), f64::from(f32::from_bits(1))),
            _ => (f64::MAX, f64::from_bits(1)),
        };
        let mut ends = vec![];
        for edge in [greatest, least, 1.0, 0.0] {
            let mut value = edge;
            for _ in 0..4 {
                ends.push(value);
                ends.push(-value);
                value = match width {
                    Width::Binary32 => f64::from(f32_after(value as f32, false)),
                    _ => f64_after(value, false),
                };
            }
            let mut value = edge;
            for _ in 0..3 {
                value = match width {
                    Width::Binary32 => f64::from(f32_after(value as f32, true)),
                    _ => f64_after(value, true),
                };
                if value.is_finite() {
                    ends.push(value);
                    ends.push(-value);
                }
            }
        }
        ends
    };
    for width in [Width::Binary64, Width::Binary32] {
        let ends = ends(width);
        for _ in 0..150_000 {
            let (a, b) = (random.one_of(&ends), random.one_of(&ends));
            let (least, greatest) = if a <= b { (a, b) } else { (b, a) };
            if least == 0.0 && greatest == 0.0 {
                continue;
            }
            // A step near a bound's magnitude, or near the least float's, or of any size.
            let magnitude = [greatest.abs(), least.abs()]
                .iter()
                .map(|v| {
                    if *v == 0.0 {
                        0
                    } else {
                        v.log10().floor() as i64
                    }
                })
                .max()
                .unwrap_or(0);
            let power = match random.below(3) {
                0 => magnitude - random.below(4) as i64,
                1 => random.below(700) as i64 - 380,
                _ => magnitude + 1 - random.below(3) as i64,
            };
            let digits = 1 + random.below(9_999) as u64;
            let step = if power >= 0 {
                (big(digits) * BigInt::from(10u8).pow(power as u32), big(1))
            } else {
                (
                    big(digits),
                    BigInt::from(10u8).pow(power.unsigned_abs() as u32),
                )
            };
            let text = |v: f64| match width {
                Width::Binary32 => format!("{:e}", v as f32),
                _ => format!("{v:e}"),
            };
            let built = FloatFormat::builder()
                .width(width)
                .min(BigDecimal::from_str(&text(least)).expect("a decimal"))
                .max(BigDecimal::from_str(&text(greatest)).expect("a decimal"))
                .multiple_of(BigDecimal::from_str(&format!("{digits}e{power}")).expect("a decimal"))
                .build();
            let want = step_holds(width, least, greatest, &step);
            assert_eq!(
                built.is_ok(),
                want,
                "{width:?} min {} max {} step {digits}e{power}: {built:?}",
                text(least),
                text(greatest)
            );
            asked += 1;
            made += u64::from(want);
        }
    }
    println!("{asked} formats of two bounds and a step, {made} made");
}
