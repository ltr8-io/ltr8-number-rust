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
    /// A value the type cannot hold, or one that rounds to an infinity where
    /// [`refuse_overflow`](crate::NumberParserBuilder::refuse_overflow) is set.
    Range,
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
    /// A `BigDecimal` read: the value is not zero, and the power of ten of its leading digit is
    /// outside IEEE 754 decimal128's, subnormals included, -6,176 to 6,144.
    ///
    /// It is a limit of the library that no option sets. It is judged after `max_length` and before
    /// `min`.
    Exponent,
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

/// What a `min_length` or a `max_length` counted, and what it was set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// The code points of the text, each maximal subpart of ill-formed UTF-8 counting one.
    CodePoints(usize),
    /// The digits of an integer's value written out, those that an exponent adds among them.
    Digits(usize),
}

/// A text refused.
///
/// It holds nothing of the text, so it is safe to log.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NumberError {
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
        /// The length allowed, where the option is one of length.
        limit: Option<Limit>,
    },
}

impl NumberError {
    pub(crate) const fn syntax(reason: Reason, index: usize) -> Self {
        Self::Syntax { reason, index }
    }

    pub(crate) const fn length(constraint: Constraint, limit: Limit) -> Self {
        Self::Constraint {
            constraint,
            limit: Some(limit),
        }
    }

    pub(crate) const fn value(constraint: Constraint) -> Self {
        Self::Constraint {
            constraint,
            limit: None,
        }
    }
}

impl fmt::Display for NumberError {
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
                Reason::Range => {
                    write!(f, "the value at byte {index} is past the range of the type")
                }
            },
            Self::Constraint { constraint, limit } => {
                f.write_str(match limit {
                    Some(Limit::CodePoints(_)) => "the text is ",
                    Some(Limit::Digits(_)) | None => "the value is ",
                })?;
                f.write_str(match constraint {
                    Constraint::MinLength => "shorter than min_length",
                    Constraint::MaxLength => "longer than max_length",
                    Constraint::Exponent => "outside decimal128's exponent range, -6176 to 6144",
                    Constraint::Min => "below min",
                    Constraint::ExclusiveMin => "not above exclusive_min",
                    Constraint::Max => "above max",
                    Constraint::ExclusiveMax => "not below exclusive_max",
                    Constraint::MultipleOf => "no multiple of multiple_of",
                })?;
                match limit {
                    Some(Limit::CodePoints(n)) => write!(f, ", {n} code points"),
                    Some(Limit::Digits(n)) => write!(f, ", {n} digits written out"),
                    None => Ok(()),
                }
            }
        }
    }
}

impl Error for NumberError {}

/// Options that make no grammar or no parser. Its message says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
