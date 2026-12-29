use helixexpr::{
    DateFormatError, DateWarning, Error, EvaluationError, EvaluationReason, FormatError,
    FormatWarning, Kind, LimitReason, NumericError, NumericTarget,
};
use std::fmt::Write;

pub(super) fn plain(error: Error) -> String {
    format!(
        "{:?} at bytes {}..{}",
        error.kind, error.span.start, error.span.end
    )
}

pub(super) fn evaluation(report: EvaluationError) -> String {
    describe(report.error, report.reason)
}

pub(super) fn format_warning(warning: FormatWarning) -> String {
    describe(
        warning.error,
        Some(EvaluationReason::Format {
            problem: warning.problem,
            template_offset: Some(warning.template_offset),
        }),
    )
}

pub(super) fn date_warning(warning: DateWarning) -> String {
    let reason = match warning.problem {
        DateFormatError::InvalidSpecifier => "Invalid date format specifier",
        DateFormatError::TimezoneName => {
            "date:parse cannot parse time zone names with %Z"
        }
        _ => return plain(warning.error),
    };
    format!("{} ({reason})", plain(warning.error))
}

fn describe(error: Error, reason: Option<EvaluationReason>) -> String {
    let kind = error.kind;
    let mut message = plain(error);
    if let Some(reason) = reason.and_then(|reason| explain(kind, reason)) {
        write!(message, " ({reason})").unwrap();
    }
    message
}

fn explain(kind: Kind, reason: EvaluationReason) -> Option<String> {
    Some(match reason {
        EvaluationReason::Format {
            problem,
            template_offset,
        } => {
            let mut reason = match problem {
                FormatError::TemplateType(actual) => {
                    format!("Expected a text fmt template, got {actual}")
                }
                FormatError::ExpectedDelimiter => {
                    "Expected '(', '[', '{', or '%' after '%'".into()
                }
                FormatError::MissingClose(close) => {
                    format!("Missing '{close}' to close the fmt placeholder")
                }
                FormatError::InvalidPosition => "Invalid fmt argument position".into(),
                FormatError::MissingArgument(position) => {
                    format!("Missing fmt argument {position}")
                }
                FormatError::MissingCapture => {
                    "Column and variable references require a literal fmt template"
                        .into()
                }
                FormatError::MissingPrecision => {
                    "Expected digits after '.' in the fmt specifier".into()
                }
                FormatError::TrailingSpecifier => {
                    "Unexpected characters in the fmt specifier".into()
                }
                FormatError::UnknownTypeCode => "Unknown fmt type code".into(),
                FormatError::UnsupportedSpecifier(actual) => {
                    format!("Unsupported fmt specifier for {actual}")
                }
                FormatError::ArgumentType(actual) => format!("Cannot format a {actual}"),
                _ => return None,
            };
            if let Some(offset) = template_offset {
                write!(reason, " at template byte {offset}").unwrap();
            }
            reason
        }
        EvaluationReason::NumericConversion { target, problem } => {
            let target = match target {
                NumericTarget::Integer => "an integer",
                NumericTarget::Float => "a float",
            };
            match problem {
                NumericError::InvalidText => {
                    format!("Cannot convert the text argument to {target}")
                }
                NumericError::UnsupportedType(actual) => {
                    format!("Cannot convert a {actual} to {target}")
                }
                NumericError::NaN => format!("Cannot convert NaN to {target}"),
                NumericError::Infinite => format!("Cannot convert infinity to {target}"),
                NumericError::OutOfRange => {
                    "Integer conversion exceeds the signed 64-bit range".into()
                }
                _ => return None,
            }
        }
        EvaluationReason::NotCallable(actual) => {
            format!("Cannot call a value of type {actual}")
        }
        EvaluationReason::ExpectedList(actual) => {
            format!("Expected a list, got {actual}")
        }
        EvaluationReason::ListLength { expected, actual } => {
            format!("Expected a list of length {expected}, got length {actual}")
        }
        EvaluationReason::FieldEncoding { column } => {
            format!("Input column {column} is not valid UTF-8")
        }
        EvaluationReason::FieldConversion { column } if kind == Kind::Overflow => {
            // The hxe field parser only rejects integers outside the i64 range.
            format!(
                "Integer in input column {column} is outside the signed 64-bit range"
            )
        }
        EvaluationReason::FieldConversion { column } => {
            format!("Cannot convert input column {column}")
        }
        EvaluationReason::Limit(reason) => match reason {
            LimitReason::Depth => {
                format!("Nesting depth exceeds {}", helixexpr::MAX_DEPTH)
            }
            LimitReason::Work => "Evaluation work budget exceeded".into(),
            LimitReason::Iterations => "Numerical iteration limit exceeded".into(),
            LimitReason::Retained => {
                "Retained session state exceeds the size limit".into()
            }
            LimitReason::RegexSize => {
                "Compiled regular expression exceeds the size limit".into()
            }
            LimitReason::Precision => {
                "Floating-point format precision exceeds the limit".into()
            }
            _ => return None,
        },
        _ => return None,
    })
}

pub(super) fn session(report: helixexpr::SessionFailure) -> String {
    let helixexpr::SessionFailure { detail, reason } = report;
    let mut message = describe(detail.error, reason);
    if let Some(source) = detail.source_id {
        message = format!("{source}: {message}");
    }
    for frame in detail.frames {
        write!(
            message,
            "\n  called from {} at bytes {:?}",
            frame.source_id.as_deref().unwrap_or("<unknown>"),
            frame.span
        )
        .unwrap();
    }
    message
}
