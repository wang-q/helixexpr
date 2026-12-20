//! Optional evaluation diagnostics. Collect frames only while returning an error.
use crate::{Code, Error, Expression, Kind, LIMIT, Term};
use std::{ops::Range, sync::Arc};

/// A resource limit identified by the evaluator. A host returning [Kind::Limit]
/// supplies no reason, so [DetailedError::limit_reason] remains empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LimitReason {
    /// Evaluation, value or closure nesting.
    Depth,
    /// The work budget shared by one evaluation.
    Work,
    /// State retained at the end of a [crate::Session] row.
    Retained,
    /// The compiled regular expression would be too large.
    RegexSize,
    /// Floating-point formatting precision exceeds the implementation limit.
    Precision,
}

/// The target of an explicit numeric conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericTarget {
    Integer,
    Float,
}

/// Why a numeric conversion failed, without retaining its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NumericError {
    InvalidText,
    UnsupportedType(&'static str),
    NaN,
    Infinite,
    OutOfRange,
}

/// A problem in a format template or its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormatError {
    TemplateType(&'static str),
    ExpectedDelimiter,
    MissingClose(char),
    InvalidPosition,
    /// The missing argument's one-based position after the template.
    MissingArgument(usize),
    MissingCapture,
    MissingPrecision,
    TrailingSpecifier,
    /// Inspection found a type code that no argument type accepts.
    UnknownTypeCode,
    UnsupportedSpecifier(&'static str),
    ArgumentType(&'static str),
}

/// An identified cause. A report contains no input values or template text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EvaluationReason {
    Format {
        problem: FormatError,
        /// Zero-based byte offset of the percent in the evaluated template.
        /// Absent if the template argument was not text.
        template_offset: Option<usize>,
    },
    NumericConversion {
        target: NumericTarget,
        problem: NumericError,
    },
    /// A referenced byte field at a one-based physical column was not valid UTF-8.
    FieldEncoding {
        column: usize,
    },
    /// The host's field parser rejected a field at a one-based physical column.
    FieldConversion {
        column: usize,
    },
    Limit(LimitReason),
}

/// The ordinary error and a cause if the failing operation identified one.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EvaluationError {
    pub error: Error,
    pub reason: Option<EvaluationReason>,
}

/// The array operation and zero-based input position being processed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callback {
    pub name: String,
    pub index: usize,
}

/// A call site in the caller's source. No arguments or field values are saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFrame {
    /// Label assigned by [Expression::with_source_id], if any.
    pub source_id: Option<Arc<str>>,
    /// Zero-based UTF-8 byte range, excluding the end.
    pub span: Range<usize>,
    /// Present for an array callback. Absent for a direct function call.
    pub callback: Option<Callback>,
}

/// An evaluation failure with its source and innermost call sites.
/// Use [crate::Program::eval_detailed] to request this information.
#[derive(Debug, PartialEq, Eq)]
pub struct DetailedError {
    /// The exact error returned by the ordinary entry point.
    pub error: Error,
    /// The source containing `error.span`, potentially a different program.
    /// This stays empty for an unlabeled definition even if the caller is labeled.
    pub source_id: Option<Arc<str>>,
    /// Up to 16 function calls or array iterations, innermost first.
    pub frames: Vec<CallFrame>,
    /// True if additional outer frames were omitted.
    pub truncated: bool,
    /// Present only when the evaluator knows which resource ran out.
    pub limit_reason: Option<LimitReason>,
}

impl Expression<'_> {
    /// Label this source before binding. Escaping functions retain the label
    /// without keeping the source text alive. Labels need only be unique
    /// within the host's own source collection.
    pub fn with_source_id(mut self, id: impl Into<Arc<str>>) -> Self {
        Arc::make_mut(&mut self.terms).source_id = Some(id.into());
        self
    }
}

#[derive(Default)]
struct Trace {
    source_id: Option<Arc<str>>,
    frames: Vec<CallFrame>,
    truncated: bool,
    limit_reason: Option<LimitReason>,
}

enum Diagnostics {
    None,
    Reason(Option<EvaluationReason>),
    Trace(Trace),
}

/// Work and optional error details belong to one evaluation, including calls
/// into functions from other programs. Ordinary execution allocates no trace.
pub(super) struct EvalState {
    pub remaining: usize,
    diagnostics: Diagnostics,
}

impl EvalState {
    pub fn new(remaining: usize) -> Self {
        Self {
            remaining,
            diagnostics: Diagnostics::None,
        }
    }

    pub fn with_reason<T>(
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, EvaluationError> {
        let mut state = Self {
            remaining: LIMIT,
            diagnostics: Diagnostics::Reason(None),
        };
        run(&mut state).map_err(|error| {
            let Diagnostics::Reason(reason) = state.diagnostics else {
                unreachable!();
            };
            EvaluationError { error, reason }
        })
    }

    pub fn detailed<T>(
        code: &Code,
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, DetailedError> {
        let mut state = Self {
            remaining: LIMIT,
            diagnostics: Diagnostics::Trace(Trace::default()),
        };
        run(&mut state).map_err(|error| {
            let Diagnostics::Trace(trace) = state.diagnostics else {
                unreachable!();
            };
            DetailedError {
                error,
                source_id: if trace.frames.is_empty() {
                    code.source_id.clone()
                } else {
                    trace.source_id
                },
                frames: trace.frames,
                truncated: trace.truncated,
                limit_reason: trace.limit_reason,
            }
        })
    }

    #[inline]
    pub fn charge(&mut self, value: &crate::Value) -> Result<(), Kind> {
        crate::charge_value(value, 0, &mut self.remaining, false)
            .map_err(|reason| self.limit(reason))
    }

    pub fn spend(&mut self, cost: usize) -> Result<(), Kind> {
        self.remaining = self
            .remaining
            .checked_sub(cost)
            .ok_or_else(|| self.limit(LimitReason::Work))?;
        Ok(())
    }

    #[cold]
    pub fn limit(&mut self, reason: LimitReason) -> Kind {
        if let Diagnostics::Trace(trace) = &mut self.diagnostics {
            trace.limit_reason = Some(reason);
        }
        self.failure(Kind::Limit, EvaluationReason::Limit(reason))
    }

    #[cold]
    pub fn failure(&mut self, kind: Kind, reason: EvaluationReason) -> Kind {
        if let Diagnostics::Reason(slot) = &mut self.diagnostics {
            *slot = Some(reason);
        }
        kind
    }

    #[cold]
    pub fn frame(
        &mut self,
        caller: &Code,
        site: &Term,
        callee: &Code,
        callback: Option<(&str, usize)>,
    ) {
        let Diagnostics::Trace(trace) = &mut self.diagnostics else {
            return;
        };
        if trace.frames.len() == 16 {
            trace.truncated = true;
            return;
        }
        if trace.frames.is_empty() {
            trace.source_id = callee.source_id.clone();
        }
        trace.frames.push(CallFrame {
            source_id: caller.source_id.clone(),
            span: site.span.clone(),
            callback: callback.map(|(name, index)| Callback {
                name: name.into(),
                index,
            }),
        });
    }
}
