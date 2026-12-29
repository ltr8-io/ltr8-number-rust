use core::error::Error;
use core::fmt;

/// Why a text is refused as no number of its grammar, or as none its type holds.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A character that no text of the form continues with. A bound on digits refuses so, at the
    /// first character past it.
    Character,
    /// The text ends before its form is complete, as `-`, `1.` and `0x` do.
    End,
    /// A decimal, read to an integer.
    Decimal,
    /// `.nan` or an infinity, read to a type that has none, or a special value whole given to a
    /// read whose grammar holds none, with `allow_special_values`.
    SpecialValue,
    /// `.nan`, where `allow_special_values` is off, or read to a float under a bound or a step. The
    /// index is the value's first character.
    Nan,
    /// `.inf` or `.infinity`, signed or not, where `allow_special_values` is off. The index is the
    /// value's first character, its sign where it has one.
    Infinity,
}

/// The option that a text or its value breaks.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The text is shorter than `min_length`.
    MinLength,
    /// The text is longer than `max_length`, or the integer it names, written out, is.
    MaxLength,
    /// The integer is outside the format's [`IntegerSize`](crate::IntegerSize).
    Size,
    /// A finite text rounds to an infinity, which the float format does not read.
    RefuseOverflow,
    /// The value is below `min`.
    Min,
    /// The value is not above `exclusive_min`.
    ExclusiveMin,
    /// The value is above `max`.
    Max,
    /// The value is not below `exclusive_max`.
    ExclusiveMax,
    /// The value is no multiple of `multiple_of`.
    MultipleOf,
    /// A [`DecimalWriter`](crate::DecimalWriter)'s value has more digits before its point, once
    /// rounded, than its `max_integer_digits`.
    MaxIntegerDigits,
}

/// The limit that a text passes: a bound of the library that no option moves, so that its receiver
/// must store the value another way.
///
/// A minor version may add a limit; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// An integer past the type it is read to. Of an `i64` the bound is `i64::MIN` or
    /// `i64::MAX`, the one it passed; of a `u64` it is 0, or -1 at the upper end, the raw bits of
    /// `u64::MAX`. The index is the number's first byte, 0.
    Range,
    /// A `BigDecimal` whose leading digit's power of ten is outside IEEE 754 decimal128's, -6,176
    /// to 6,144, subnormals included. The bound is -6,176 or 6,144, the one it passed. It has no
    /// index. It is judged after `max_length` and before `min`.
    Exponent,
    /// A value read to an `f32` from a format of binary64 that no `f32` holds exactly. The bound
    /// is 32, and the index the number's first byte, 0. It is judged before the bounds.
    Width,
}

/// Why a write has no text to write for the value it was given.
///
/// A minor version may add a reason; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnwritableReason {
    /// An `f64` that no `f32` holds exactly, given to a format of binary32.
    Width,
}

/// Every refusal of a read or a write: a text that is no number, an option that refuses it or its
/// value, or a limit that it passes.
///
/// It holds nothing of the text or of the value, so it is safe to log: a reason and an index, which
/// option was broken and the option's own figure, or a limit and its figure. A caller that wants an
/// error of its own makes it from this one at the call, with `map_err` or a `From` of its own,
/// where it holds the text and the format.
///
/// The enum and each variant are `#[non_exhaustive]`: a minor version may add a member, so a
/// `match` keeps an arm for the rest, and a program cannot make one.
///
/// ```compile_fail,E0639
/// use ltr8_number::{NumberParserError, Reason};
/// let _ = NumberParserError::Syntax { reason: Reason::End, index: 0 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NumberParserError {
    /// The text is no number of the grammar, or none the type holds.
    ///
    /// A read gives it, and a write, of the text it would have appended: there the index is into
    /// that text.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of the text given.
        index: usize,
    },
    /// The text, or the text a write would append, is shorter than `min_length` or longer than
    /// `max_length`, in code points; or the integer a text names has more digits, written out,
    /// than `max_length`.
    #[non_exhaustive]
    Length {
        /// Which bound: `MinLength` or `MaxLength`.
        constraint: Constraint,
        /// The text's length in code points: of the text read, or of the text a write would have
        /// appended. A read that makes no error counts none. It is `None` where the text is within
        /// `max_length` and the digits of its integer, written out, are not.
        count: Option<u64>,
        /// The bound in force, in code points.
        bound: u64,
    },
    /// The integer is outside the format's [`IntegerSize`](crate::IntegerSize). Its constraint is
    /// [`Constraint::Size`].
    #[non_exhaustive]
    Size {
        /// The size's bits.
        bits: u64,
        /// Whether the size is signed.
        signed: bool,
    },
    /// The value is outside a bound of the format, or no multiple of its step, or a finite text
    /// rounds to an infinity the format does not read. The format holds the bound: a caller asks it
    /// for the figure, as `format.max()`.
    #[non_exhaustive]
    Constraint {
        /// Which: `Min`, `ExclusiveMin`, `Max`, `ExclusiveMax`, `MultipleOf` or
        /// `RefuseOverflow`.
        constraint: Constraint,
    },
    /// A [`DecimalWriter`](crate::DecimalWriter)'s value has more digits before its point, once
    /// rounded, than its `max_integer_digits`. Its constraint is
    /// [`Constraint::MaxIntegerDigits`]. Only the writer gives it.
    #[non_exhaustive]
    MaxIntegerDigits {
        /// The writer's `max_integer_digits`.
        bound: u64,
    },
    /// The text passes a limit that no option moves.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit that the text passed.
        bound: i64,
        /// Where, in bytes from the start of the text given, where the limit has a place.
        index: Option<usize>,
    },
    /// The value given to a write has no text in the format. Only a write gives it.
    #[non_exhaustive]
    Unwritable {
        /// Why.
        reason: UnwritableReason,
    },
}

impl NumberParserError {
    pub(crate) const fn syntax(reason: Reason, index: usize) -> Self {
        Self::Syntax { reason, index }
    }

    pub(crate) const fn value(constraint: Constraint) -> Self {
        Self::Constraint { constraint }
    }

    pub(crate) const fn range(negative: bool) -> Self {
        Self::Limit {
            limit: Limit::Range,
            bound: if negative { i64::MIN } else { i64::MAX },
            index: Some(0),
        }
    }

    pub(crate) const fn unsigned_range(negative: bool) -> Self {
        Self::Limit {
            limit: Limit::Range,
            // The raw bits of `u64::MAX`.
            bound: if negative { 0 } else { -1 },
            index: Some(0),
        }
    }

    pub(crate) const fn exponent(low: bool) -> Self {
        Self::Limit {
            limit: Limit::Exponent,
            bound: if low { -6_176 } else { 6_144 },
            index: None,
        }
    }

    /// The constraint that this refusal names, where it names one: of a length, a size, a bound, a
    /// step, an overflow or a writer's `max_integer_digits`.
    pub const fn constraint(&self) -> Option<Constraint> {
        match self {
            Self::Length { constraint, .. } | Self::Constraint { constraint } => Some(*constraint),
            Self::Size { .. } => Some(Constraint::Size),
            Self::MaxIntegerDigits { .. } => Some(Constraint::MaxIntegerDigits),
            Self::Syntax { .. } | Self::Limit { .. } | Self::Unwritable { .. } => None,
        }
    }
}

/// A refusal made before the code points of a refused text are counted, which only a read that
/// makes an error counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The text read breaks a bound on its length.
    Length { constraint: Constraint, bound: u64 },
    /// Any other refusal, whole.
    Error(NumberParserError),
}

impl Fault {
    /// The error of this fault of a text read.
    pub(crate) fn error(self, text: &[u8]) -> NumberParserError {
        match self {
            Self::Length { constraint, bound } => NumberParserError::Length {
                constraint,
                count: Some(ltr8_unicode_units::code_point_length(text) as u64),
                bound,
            },
            Self::Error(error) => error,
        }
    }
}

impl From<NumberParserError> for Fault {
    fn from(error: NumberParserError) -> Self {
        Self::Error(error)
    }
}

impl fmt::Display for NumberParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => {
                let what = match reason {
                    Reason::Character => "a character that no number has there",
                    Reason::End => "the text ends before the number does",
                    Reason::Decimal => "a decimal, where an integer is read",
                    Reason::SpecialValue => "a special value, which the type has none of",
                    Reason::Nan => "a NaN, which the format does not read",
                    Reason::Infinity => "an infinity, which the format does not read",
                };
                write!(f, "{what}, at byte {index}")
            }
            Self::Length {
                constraint: Constraint::MinLength,
                count: Some(count),
                bound,
            } => write!(
                f,
                "the text is {}, shorter than min_length, {}",
                points(*count),
                points(*bound)
            ),
            Self::Length {
                count: Some(count),
                bound,
                ..
            } => write!(
                f,
                "the text is {}, longer than max_length, {}",
                points(*count),
                points(*bound)
            ),
            Self::Length { bound, .. } => write!(
                f,
                "the integer has more digits than max_length, {}",
                points(*bound)
            ),
            Self::Size { bits, signed } => write!(
                f,
                "the integer is outside the {} size of {bits} bits",
                if *signed { "signed" } else { "unsigned" }
            ),
            Self::Constraint { constraint } => f.write_str(match constraint {
                Constraint::RefuseOverflow => "the text rounds to an infinity",
                Constraint::Min => "the value is below min",
                Constraint::ExclusiveMin => "the value is not above exclusive_min",
                Constraint::Max => "the value is above max",
                Constraint::ExclusiveMax => "the value is not below exclusive_max",
                Constraint::MultipleOf => "the value is no multiple of multiple_of",
                _ => "the value breaks an option",
            }),
            Self::MaxIntegerDigits { bound } => write!(
                f,
                "the value has more digits before its point than max_integer_digits, {bound}"
            ),
            Self::Limit {
                limit: Limit::Range,
                bound,
                ..
            } => write!(f, "the integer is past {bound}, the end of its type"),
            Self::Limit {
                limit: Limit::Exponent,
                bound,
                ..
            } => write!(
                f,
                "the decimal's leading digit is past the power of ten {bound}"
            ),
            Self::Limit { bound, .. } => {
                write!(f, "the value is held by no float of {bound} bits")
            }
            Self::Unwritable { .. } => f.write_str("the value is held by no float of the width"),
        }
    }
}

fn points(count: u64) -> PointCount {
    PointCount(count)
}

/// A count of code points, in the singular where it is one.
struct PointCount(u64);

impl fmt::Display for PointCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            1 => f.write_str("1 code point"),
            count => write!(f, "{count} code points"),
        }
    }
}

impl Error for NumberParserError {}

/// Options that make no grammar, format or writer. It says which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
