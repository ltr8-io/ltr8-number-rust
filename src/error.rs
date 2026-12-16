use core::error::Error;
use core::fmt;

/// Why a text is refused as no number of its grammar, or as none its type holds.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A character that no text of the form continues with.
    Character,
    /// The text ends before its form is complete, as `-`, `1.` and `0x` do.
    End,
    /// A decimal, read to an integer.
    Decimal,
    /// `.nan` or an infinity, read to a type that has none.
    SpecialValue,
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
    /// A finite text rounds to an infinity, and
    /// [`refuse_overflow`](crate::NumberParserBuilder::refuse_overflow) is set.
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
}

/// The limit that a text passes: a bound of the library that no option moves, so that its receiver
/// must store the value another way.
///
/// A minor version may add a limit; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// An integer past an `i64`. The bound is `i64::MIN` or `i64::MAX`, the one it passed.
    Range,
    /// A `BigDecimal` whose leading digit's power of ten is outside IEEE 754 decimal128's, -6,176
    /// to 6,144, subnormals included. The bound is -6,176 or 6,144, the one it passed. It has no
    /// index. It is judged after `max_length` and before `min`.
    Exponent,
}

/// Every refusal of a parse: a text that is no number, an option that refuses it, or a limit that
/// it passes.
///
/// It holds nothing of the text, so it is safe to log. A minor version may add a kind; a caller
/// that matches every one keeps a default arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NumberParserError {
    /// The text is no number of the grammar, or none the type holds.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of the text.
        index: usize,
    },
    /// The text is of a length that the grammar refuses, or its value is one the parser refuses.
    #[non_exhaustive]
    Constraint {
        /// The option that refuses it.
        constraint: Constraint,
        /// The figure the length was held to, where the option is one of length: `min_length` or
        /// `max_length`, in code points, or in digits where `digits` is set. `None` for every other
        /// option.
        bound: Option<usize>,
        /// Whether `bound` counts the digits of an integer's value written out, and not the code
        /// points of the text.
        digits: bool,
    },
    /// The text passes a limit that no option moves.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit, on the side the value passed.
        bound: i64,
        /// Where, in bytes from the start of the text, for `Range`; none for `Exponent`.
        index: Option<usize>,
    },
}

impl NumberParserError {
    pub(crate) const fn syntax(reason: Reason, index: usize) -> Self {
        Self::Syntax { reason, index }
    }

    pub(crate) const fn length(constraint: Constraint, bound: usize, digits: bool) -> Self {
        Self::Constraint {
            constraint,
            bound: Some(bound),
            digits,
        }
    }

    pub(crate) const fn value(constraint: Constraint) -> Self {
        Self::Constraint {
            constraint,
            bound: None,
            digits: false,
        }
    }

    /// An integer past an `i64`, by the side it passed.
    pub(crate) const fn range(negative: bool) -> Self {
        Self::Limit {
            limit: Limit::Range,
            bound: if negative { i64::MIN } else { i64::MAX },
            index: Some(0),
        }
    }

    /// A decimal's exponent outside decimal128's, by the side it passed.
    pub(crate) const fn exponent(below: bool) -> Self {
        Self::Limit {
            limit: Limit::Exponent,
            bound: if below { -6176 } else { 6144 },
            index: None,
        }
    }
}

impl fmt::Display for NumberParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => match reason {
                Reason::Character => write!(f, "the text has a wrong character at byte {index}"),
                Reason::End => write!(f, "the text ends at byte {index}, before its number does"),
                Reason::Decimal => write!(f, "the text is of no integer, from byte {index}"),
                Reason::SpecialValue => {
                    write!(
                        f,
                        "the text is of a value the type has none for, at byte {index}"
                    )
                }
            },
            Self::Constraint {
                constraint,
                bound,
                digits,
            } => {
                f.write_str(if bound.is_some() && !digits {
                    "the text is "
                } else {
                    "the value is "
                })?;
                f.write_str(match constraint {
                    Constraint::MinLength => "shorter than min_length",
                    Constraint::MaxLength => "longer than max_length",
                    Constraint::RefuseOverflow => "an infinity, which refuse_overflow refuses",
                    Constraint::Min => "below min",
                    Constraint::ExclusiveMin => "not above exclusive_min",
                    Constraint::Max => "above max",
                    Constraint::ExclusiveMax => "not below exclusive_max",
                    Constraint::MultipleOf => "no multiple of multiple_of",
                })?;
                match bound {
                    Some(n) if *digits => write!(f, ", {n} digits written out"),
                    Some(n) => write!(f, ", {n} code points"),
                    None => Ok(()),
                }
            }
            Self::Limit { limit, index, .. } => match (limit, index) {
                (Limit::Range, Some(index)) => {
                    write!(f, "the value at byte {index} is past the range of the type")
                }
                (Limit::Range, None) => f.write_str("the value is past the range of the type"),
                (Limit::Exponent, _) => {
                    f.write_str("the value is outside decimal128's exponent range, -6176 to 6144")
                }
            },
        }
    }
}

impl Error for NumberParserError {}

/// Options that make no grammar or no parser. Its message says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
