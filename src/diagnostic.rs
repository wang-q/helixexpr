//! Optional evaluation diagnostics. Collect frames only while returning an error.
use crate::{
    Value, WorkBudget,
    program::{BoundCode, Term},
    transform::LoopPattern,
};
use std::{ops::Range, sync::Arc};

/// Diagnostic category shared by the parser, evaluator and host callbacks.
/// The core uses floating-point results for division by zero. Hosts may
/// report [Self::DivisionByZero] or [Self::NonFinite] themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Syntax,
    Overflow,
    NonFinite,
    UnknownName,
    Arity,
    DivisionByZero,
    Io,
    Type,
    Domain,
    Duplicate,
    Bounds,
    Limit,
}

/// The first failure and its location in the source that raised it.
/// A [crate::Function] supplied by another program can report a span in its own
/// definition. Keep that source when reporting errors across programs.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: Kind,
    /// Zero-based UTF-8 byte range, excluding the end. May be empty at EOF.
    pub span: Range<usize>,
}

pub(super) const LIMIT: usize = 1_000_000;
/// Maximum nesting depth for syntax, evaluation and values. Scalars have
/// depth zero. Arrays and closures add one level to their deepest child.
pub const MAX_DEPTH: usize = 96;

pub(super) fn retain(value: &Value, budget: &mut usize) -> Result<(), LimitReason> {
    let info = value.info();
    if info.depth > MAX_DEPTH {
        return Err(LimitReason::Depth);
    }
    *budget = budget
        .checked_sub(info.retained)
        .ok_or(LimitReason::Retained)?;
    Ok(())
}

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
    /// A bounded numerical method did not converge.
    Iterations,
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
    /// The type name of a non-function used as a call target or callback.
    NotCallable(&'static str),
    /// A list pattern received a value of this type.
    ExpectedList(&'static str),
    /// A list pattern requires exactly one item per name.
    ListLength {
        expected: usize,
        actual: usize,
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
    /// Label assigned by [crate::Expression::with_source_id], if any.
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

#[derive(Default)]
struct Trace {
    reason: Option<EvaluationReason>,
    source_id: Option<Arc<str>>,
    frames: Vec<CallFrame>,
    truncated: bool,
    limit_reason: Option<LimitReason>,
}

/// A session failure with both a domain-specific cause and source locations.
#[derive(Debug)]
pub struct SessionFailure {
    pub detail: DetailedError,
    pub reason: Option<EvaluationReason>,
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
    pub observation: usize,
    pub profile: Option<Box<crate::eval::Profile>>,
    diagnostics: Diagnostics,
    pub loop_pattern: LoopPattern,
}

impl EvalState {
    pub fn new(remaining: usize) -> Self {
        Self {
            remaining,
            observation: LIMIT,
            profile: None,
            diagnostics: Diagnostics::None,
            loop_pattern: LoopPattern::Inactive,
        }
    }

    pub fn with_reason<T>(
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, EvaluationError> {
        let mut state = Self {
            diagnostics: Diagnostics::Reason(None),
            ..Self::new(LIMIT)
        };
        run(&mut state).map_err(|error| {
            let Diagnostics::Reason(reason) = state.diagnostics else {
                unreachable!();
            };
            EvaluationError { error, reason }
        })
    }

    pub fn detailed<T>(
        code: &BoundCode,
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, DetailedError> {
        Self::detailed_in(code, &mut WorkBudget::default(), run)
    }

    pub fn detailed_in<T>(
        code: &BoundCode,
        work: &mut WorkBudget,
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, DetailedError> {
        Self::session_report(code, work, run).map_err(|report| report.detail)
    }

    pub fn session_report<T>(
        code: &BoundCode,
        work: &mut WorkBudget,
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Box<SessionFailure>> {
        let mut state = Self {
            diagnostics: Diagnostics::Trace(Trace::default()),
            profile: work.profile.take(),
            observation: work.observation,
            ..Self::new(work.remaining)
        };
        let result = run(&mut state);
        work.remaining = state.remaining;
        work.observation = state.observation;
        work.profile = state.profile;
        result.map_err(|error| {
            let Diagnostics::Trace(trace) = state.diagnostics else {
                unreachable!();
            };
            Box::new(SessionFailure {
                reason: trace.reason,
                detail: DetailedError {
                    error,
                    source_id: if trace.frames.is_empty() {
                        code.source_id.clone()
                    } else {
                        trace.source_id
                    },
                    frames: trace.frames,
                    truncated: trace.truncated,
                    limit_reason: trace.limit_reason,
                },
            })
        })
    }

    #[inline]
    pub fn check_depth(&mut self, value: &Value) -> Result<(), Kind> {
        if value.info().depth > MAX_DEPTH {
            return Err(self.limit(LimitReason::Depth));
        }
        Ok(())
    }

    // Check incoming values and full structural scans, never simple reads.
    pub fn charge(&mut self, value: &Value) -> Result<(), Kind> {
        self.check_depth(value)?;
        self.spend(value.info().units)
    }

    // This is the inner loop of every array traversal, across codegen units.
    #[inline]
    pub fn spend(&mut self, cost: usize) -> Result<(), Kind> {
        self.remaining = self
            .remaining
            .checked_sub(cost)
            .ok_or_else(|| self.limit(LimitReason::Work))?;
        Ok(())
    }

    pub fn output(&mut self, text: String) -> Result<Value, Kind> {
        self.spend(text.len())?;
        Ok(Value::Text(text.into()))
    }

    #[inline(always)]
    pub fn append_text(&mut self, output: &mut String, text: &str) -> Result<(), Kind> {
        self.spend(text.len())?;
        output.push_str(text);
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
        match &mut self.diagnostics {
            Diagnostics::Reason(slot) => *slot = Some(reason),
            Diagnostics::Trace(trace) => trace.reason = Some(reason),
            Diagnostics::None => {}
        }
        kind
    }

    #[cold]
    pub fn frame(
        &mut self,
        caller: &BoundCode,
        site: &Term,
        callee: &BoundCode,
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
