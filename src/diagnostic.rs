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

/// Work and optional error details belong to one evaluation, including calls
/// into functions from other programs. Ordinary execution allocates no trace.
pub(super) struct EvalState {
    pub remaining: usize,
    trace: Option<Trace>,
}

impl EvalState {
    pub fn new(remaining: usize) -> Self {
        Self {
            remaining,
            trace: None,
        }
    }

    pub fn detailed<T>(
        code: &Code,
        run: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, DetailedError> {
        let mut state = Self {
            remaining: LIMIT,
            trace: Some(Trace::default()),
        };
        run(&mut state).map_err(|error| {
            let trace = state.trace.unwrap();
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
        if let Some(trace) = &mut self.trace {
            trace.limit_reason = Some(reason);
        }
        Kind::Limit
    }

    #[cold]
    pub fn frame(
        &mut self,
        caller: &Code,
        site: &Term,
        callee: &Code,
        callback: Option<(&str, usize)>,
    ) {
        let Some(trace) = &mut self.trace else { return };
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
