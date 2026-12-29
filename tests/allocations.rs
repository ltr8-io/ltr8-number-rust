//! A check makes no error and allocates nothing: `is_valid`, `is_writable` and the `try_` reads of
//! a type with no heap, counted by an allocator of the test's own. The one place a check takes the
//! heap is a step, and a bound or a size judged against an integer in base 16, 8 or 2 of more than
//! 128 bits, which the README states. It is the one place that holds `unsafe`: the allocator of the standard library is
//! wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::str::FromStr;

use ltr8_number::bigdecimal::BigDecimal;
use ltr8_number::bigdecimal::num_bigint::BigInt;
use ltr8_number::{
    ComplexFormat, DecimalFormat, DecimalWriter, FloatFormat, IntegerFormat, IntegerSize,
    NumberGrammar, RationalFormat, Width,
};

/// Counts the allocations of the thread that asks, so that the harness's own are not counted.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The allocations that a call makes, and its answer.
fn counted<T>(call: impl FnOnce() -> T) -> (usize, T) {
    let before = ALLOCATIONS.with(Cell::get);
    let answer = call();
    (ALLOCATIONS.with(Cell::get) - before, answer)
}

#[track_caller]
fn none<T>(what: &str, call: impl FnOnce() -> T) -> T {
    let (count, answer) = counted(call);
    assert_eq!(count, 0, "{what} allocated");

    answer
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

/// Texts of each form, read and refused: for its form, its length, its type, its value's limit
/// and its bounds.
fn texts() -> Vec<Vec<u8>> {
    let mut texts: Vec<Vec<u8>> = [
        "0",
        "-0",
        "42",
        "-7.5",
        "1e3",
        "1.5e-7",
        "+1_000",
        ".5",
        "0xFF",
        "-0b101",
        "0o17",
        ".nan",
        "-.inf",
        ".infinity",
        "1e999",
        "1e-999",
        "1e6145",
        "9223372036854775808",
        "18446744073709551616",
        "-1",
        "1x",
        "1.",
        "",
        "-",
        "0x1.8p3",
        "-0x1p-1074",
        "0x1p1024",
        "3/4",
        "-6/4",
        "1/0",
        "1.5-2i",
        "42",
        "3j",
        "1e6145i",
        "\u{1f600}",
        "1\u{1f600}",
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect();
    texts.push(b"12\xff".to_vec());
    texts.push(b"\xed\xa0\x80".repeat(400));
    texts.push("9".repeat(1025).into_bytes());
    texts.push("9".repeat(300).into_bytes());
    texts.push(format!("0.{}1", "0".repeat(500)).into_bytes());
    texts
}

#[test]
fn a_check_allocates_nothing() {
    let decimal = |text: &str| BigDecimal::from_str(text).expect("a decimal");
    let texts = texts();
    let integers = [
        IntegerFormat::STANDARD,
        IntegerFormat::builder()
            .grammar(wide())
            .allow_integral_decimals(true)
            .size(IntegerSize::signed(64))
            .min(-1000)
            .exclusive_max(decimal("1e18"))
            .build()
            .expect("a format"),
    ];
    let decimals = [
        DecimalFormat::STANDARD,
        DecimalFormat::builder()
            .grammar(wide())
            .exclusive_min(decimal("-1e10"))
            .max(decimal("1e100"))
            .build()
            .expect("a format"),
    ];
    let floats = [
        FloatFormat::STANDARD,
        FloatFormat::builder()
            .grammar(wide())
            .width(Width::Binary32)
            .refuse_overflow(true)
            .min(decimal("-1e30"))
            .max(decimal("1e30"))
            .build()
            .expect("a format"),
        FloatFormat::builder()
            .grammar(wide())
            .build()
            .expect("a format"),
    ];
    let rationals = [RationalFormat::STANDARD, RationalFormat::new(wide())];
    let complexes = [ComplexFormat::STANDARD, ComplexFormat::new(wide())];
    let mut checked = 0;
    for text in &texts {
        for format in &integers {
            let valid = none("is_valid", || format.is_valid(text));
            assert_eq!(valid, format.read(text).is_ok());
            let what = format!("try_read_i64 of {:?}", String::from_utf8_lossy(text));
            none(&what, || format.try_read_i64(text));
            none("try_read_u64", || format.try_read_u64(text));
            none("try_read_str", || format.try_read_str(text));
        }
        for format in &decimals {
            let valid = none("is_valid", || format.is_valid(text));
            assert_eq!(valid, format.read(text).is_ok());
        }
        for format in &floats {
            let valid = none("is_valid", || format.is_valid(text));
            assert_eq!(valid, format.read(text).is_ok());
            none("try_read", || format.try_read(text));
            none("try_read_f32", || format.try_read_f32(text));
            none("try_read_hex_float", || format.try_read_hex_float(text));
            none("try_read_hex_float32", || format.try_read_hex_float32(text));
        }
        for format in &rationals {
            let valid = none("is_valid", || format.is_valid(text));
            assert_eq!(valid, format.read(text).is_ok());
        }
        for format in &complexes {
            let valid = none("is_valid", || format.is_valid(text));
            assert_eq!(valid, format.read(text).is_ok());
        }
        if let Ok(text) = std::str::from_utf8(text) {
            for format in &floats {
                none("is_writable_str", || format.is_writable_str(text));
            }
        }
        checked += 1;
    }
    assert_eq!(checked, texts.len());
    // What takes the heap: a step, and a based integer past 128 bits under a bound.
    let stepped = IntegerFormat::builder()
        .multiple_of(5)
        .build()
        .expect("a format");
    assert!(counted(|| stepped.is_valid("10")).0 > 0);
    let based = IntegerFormat::builder()
        .grammar(wide())
        .min(0)
        .build()
        .expect("a format");
    let (within, past) = (
        format!("0x{}", "f".repeat(32)),
        format!("0x1{}", "0".repeat(32)),
    );
    assert_eq!(counted(|| based.is_valid(&within)).0, 0);
    assert!(counted(|| based.is_valid(&past)).0 > 0);

    let integers_written = [0, -1, 7, i64::MIN, i64::MAX, 1001, -1001];
    let big: Vec<BigInt> = [
        BigInt::from(0),
        BigInt::from(-42),
        BigInt::from(10).pow(127),
        BigInt::from(10).pow(128),
        BigInt::from(7).pow(5000),
    ]
    .into();
    for format in &integers {
        for &value in &integers_written {
            let writable = none("is_writable_i64", || format.is_writable_i64(value));
            assert_eq!(
                writable,
                format.write_i64(&mut String::new(), value).is_ok()
            );
            none("is_writable_u64", || format.is_writable_u64(value as u64));
        }
        for value in &big {
            let writable = none("is_writable", || format.is_writable(value));
            assert_eq!(writable, format.write(&mut String::new(), value).is_ok());
        }
    }
    let values: Vec<BigDecimal> = [
        decimal("0"),
        decimal("1.50"),
        decimal("-1e-7"),
        decimal("1e200"),
        decimal("1e6145"),
        BigDecimal::new(BigInt::from(1), i64::MIN),
        BigDecimal::new(BigInt::from(7).pow(5000), 3),
    ]
    .into();
    for format in &decimals {
        for value in &values {
            let writable = none("is_writable", || format.is_writable(value));
            assert_eq!(writable, format.write(&mut String::new(), value).is_ok());
        }
    }
    for format in &floats {
        for value in [
            0.0,
            -0.0,
            0.1,
            1e300,
            f64::MAX,
            5e-324,
            f64::NAN,
            f64::INFINITY,
        ] {
            let writable = none("is_writable", || format.is_writable(value));
            assert_eq!(writable, format.write(&mut String::new(), value).is_ok());
            none("is_writable_f32", || format.is_writable_f32(value as f32));
        }
    }
    for format in &rationals {
        for (numerator, denominator) in [(&big[1], &big[2]), (&big[0], &big[0]), (&big[4], &big[1])]
        {
            let writable = none("is_writable_parts", || {
                format.is_writable_parts(numerator, denominator)
            });
            let written = format.write_parts(&mut String::new(), numerator, denominator);
            assert_eq!(writable, written.is_ok());
        }
    }
    for format in &complexes {
        for (real, imaginary) in [
            (&values[1], &values[2]),
            (&values[4], &values[0]),
            (&values[6], &values[0]),
        ] {
            let writable = none("is_writable_parts", || {
                format.is_writable_parts(real, imaginary)
            });
            let written = format.write_parts(&mut String::new(), real, imaginary);
            assert_eq!(writable, written.is_ok());
        }
    }
}

/// A write that is refused does not take the heap for the text: it is spelled on the stack. A
/// write into a sink takes what the sink needs for the text, once.
#[test]
fn a_write_reserves_once() {
    let mut text = String::with_capacity(64);
    let (count, answer) = counted(|| FloatFormat::STANDARD.write(&mut text, 0.1));
    assert_eq!((count, answer), (0, Ok(())));
    // A tie of the fewest digits is judged on the stack.
    text.clear();
    let (count, answer) =
        counted(|| FloatFormat::STANDARD.write(&mut text, f64::from_bits(0x406d_51f6_4000_0000)));
    assert_eq!(
        (count, answer, text.as_str()),
        (0, Ok(()), "234.56130981445312")
    );
    let mut text = String::new();
    let (count, answer) = counted(|| IntegerFormat::STANDARD.write_i64(&mut text, -42));
    assert_eq!((count, answer), (1, Ok(())));
    let (count, answer) = counted(|| FloatFormat::STANDARD.write(&mut text, f64::NAN));
    assert!(answer.is_err());
    assert_eq!(count, 0);
    // A value of a million digits past the writer's max_integer_digits is refused unwritten.
    let writer = DecimalWriter::builder()
        .max_integer_digits(12)
        .build()
        .expect("a writer");
    let vast = BigDecimal::new(BigInt::from(1u8) << 3_321_928usize, 999_000);
    let (count, answer) = counted(|| writer.write(&mut text, &vast));
    assert!(answer.is_err());
    assert_eq!(count, 0);
}
