//! Optional ordered evaluation with transactional top-level bindings.
use crate::{
    DetailedError, Error, EvaluationError, EvaluationReason, Expression, Host, Kind,
    Program, Value, WorkBudget,
    diagnostic::{EvalState, LIMIT, retain},
    eval::no_host,
    imports::Declaration,
};
use std::{borrow::Cow, collections::BTreeMap};

const MAX_SPARE_SLOTS: usize = 64;

/// A record that can supply text by physical position without first
/// materializing all fields. See [Session::eval_text_with_reason].
pub trait TextRow {
    /// Number of physical fields, including trailing empty fields.
    fn width(&self) -> usize;

    /// Read a one-based position. Return an empty string for an empty field.
    /// For a position within the row, None reports an encoding failure.
    /// Reads must be repeatable when both a field and [Self::as_tsv] are needed.
    fn field(&self, column: usize) -> Option<Cow<'_, str>>;

    /// Optionally borrow the exact tab-joined text of the fields, without a
    /// line terminator. With None, a request for `@0` reads and joins every field.
    fn as_tsv(&self) -> Option<&str> {
        None
    }
}

impl TextRow for [&[u8]] {
    fn width(&self) -> usize {
        self.len()
    }

    fn field(&self, column: usize) -> Option<Cow<'_, str>> {
        let raw = self.get(column.checked_sub(1)?)?;
        std::str::from_utf8(raw).ok().map(Cow::Borrowed)
    }
}

/// One input stream. Each successful evaluation commits all persistent bindings,
/// even when the program contains only statements and returns `Ok(None)`.
/// See [Program::eval] for the distinction between no result and `null`.
pub struct Session<'s> {
    program: Program<'s>,
    names: Vec<String>,
    initial: Vec<Value>,
    imports: Vec<Value>,
    alias_spans: Vec<std::ops::Range<usize>>,
    state: Vec<Value>,
    exports: Vec<(usize, usize)>,
    export_budget: usize,
    spare_slots: Vec<Value>,
}

impl<'s> Session<'s> {
    /// Evaluate once without a record. The row is empty, both stream
    /// identifiers and all top-level persistent targets start at null.
    /// Return the result without committing state for another record.
    pub fn eval_once_with(
        source: &Expression<'s>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        Self::eval_once_in(source, host, &mut EvalState::new(LIMIT))
    }

    /// Evaluate once and report an identified cause with the first error.
    /// The expression and its host calls run only once.
    pub fn eval_once_with_reason(
        source: &Expression<'s>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, EvaluationError> {
        EvalState::with_reason(|state| Self::eval_once_in(source, host, state))
    }

    fn eval_once_in(
        source: &Expression<'s>,
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let session = Self::new(source, &[], &[])?;
        let mut inputs = vec![Value::Null; session.program.code.layout.arity];
        inputs[0] = Value::Text("".into());
        session.program.eval_in(&inputs, host, state)
    }

    /// Bind one field per header. Seed persistent names such as `__sum`
    /// without the `@` prefix. Unseeded top-level targets start at null.
    /// The caller supplies `__index` and `__file` on each row.
    pub fn new(
        source: &Expression<'s>,
        headers: &[&str],
        initial: &[(&str, Value)],
    ) -> Result<Self, Error> {
        Self::new_with_width(source, headers, headers.len(), initial)
    }

    /// Bind the first `width` fields of a row. Fields beyond the supplied
    /// names have positions only. An explicit empty name remains addressable.
    pub fn new_with_width(
        source: &Expression<'s>,
        headers: &[&str],
        width: usize,
        initial: &[(&str, Value)],
    ) -> Result<Self, Error> {
        Self::bind_imports(source, headers, width, initial, &[])
    }

    pub(crate) fn bind_imports(
        source: &Expression<'s>,
        headers: &[&str],
        width: usize,
        initial: &[(&str, Value)],
        imports: &[Declaration],
    ) -> Result<Self, Error> {
        let mut values = BTreeMap::new();
        let mut budget = LIMIT;
        for &(name, ref value) in initial {
            retain(value, &mut budget).map_err(|_| Error {
                kind: Kind::Limit,
                span: source.source_span(),
            })?;
            if !name.starts_with("__") {
                return Err(Error {
                    kind: Kind::UnknownName,
                    span: source.source_span(),
                });
            }
            if matches!(name, "__index" | "__file")
                || values.insert(name, value.clone()).is_some()
            {
                return Err(Error {
                    kind: Kind::Duplicate,
                    span: source.source_span(),
                });
            }
        }
        let mut targets = BTreeMap::new();
        let roots = source.root_mask();
        for (target, name) in source.persistent() {
            if matches!(name, "__index" | "__file") {
                return Err(Error {
                    kind: Kind::Duplicate,
                    span: target.span.clone(),
                });
            }
            if !roots[target.root] {
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = values.entry(name)
            {
                budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| source.terms[target.root].error(Kind::Limit))?;
                entry.insert(Value::Null);
            }
            targets.insert(name, target.slot);
        }
        let mut names = vec!["__index".to_owned(), "__file".to_owned()];
        let mut state = Vec::new();
        let mut exports = Vec::new();
        // The remaining retention budget already excludes every seed. Add
        // back the values that row evaluation can replace.
        let mut export_budget = budget;
        for (name, value) in values {
            if let Some(&slot) = targets.get(name) {
                exports.push((slot, state.len()));
                export_budget += value.info().retained;
            }
            names.push(name.to_owned());
            state.push(value);
        }
        // Imports follow session slots and never participate in commits.
        names.extend(imports.iter().map(|d| d.alias.clone()));
        let program = source.resolve(Some(headers), width, &names, &[], true)?;
        Ok(Self {
            program,
            names,
            imports: Vec::new(),
            alias_spans: imports.iter().map(|d| d.alias_span.clone()).collect(),
            initial: state.clone(),
            state,
            exports,
            export_budget,
            spare_slots: Vec::new(),
        })
    }

    /// Fold constants for this and subsequent header bindings.
    pub fn optimized(mut self) -> Self {
        self.program.optimize();
        self
    }

    /// Change the input schema without resetting the stream.
    pub fn rebind(&mut self, headers: &[&str]) -> Result<(), Error> {
        self.rebind_with_width(headers, headers.len())
    }

    /// Change names and physical row width together, preserving committed state.
    /// A failed rebind leaves the previous layout in effect.
    pub fn rebind_with_width(
        &mut self,
        headers: &[&str],
        width: usize,
    ) -> Result<(), Error> {
        for (alias, span) in self.names[2 + self.state.len()..]
            .iter()
            .zip(&self.alias_spans)
        {
            if headers.contains(&alias.as_str()) {
                return Err(Error {
                    kind: Kind::Duplicate,
                    span: span.clone(),
                });
            }
        }
        self.program.rebind_session(headers, width, &self.names)
    }

    pub(crate) fn install_imports(&mut self, values: Vec<Value>) {
        debug_assert_eq!(values.len(), self.alias_spans.len());
        self.imports = values;
    }

    /// Evaluate a zero-width session once, sharing work with library initialization.
    /// The row is empty, stream identifiers are null and no updates are committed.
    pub fn eval_once_with_budget(
        &self,
        host: &mut Host<'_>,
        work: &mut WorkBudget,
    ) -> Result<Option<Value>, Box<crate::SessionFailure>> {
        EvalState::session_report(&self.program.code, &mut work.remaining, |state| {
            if self.program.code.layout.arity != 1 + self.names.len() {
                return Err(Error {
                    kind: Kind::Arity,
                    span: 0..self.program.source.len(),
                });
            }
            let mut inputs = vec![Value::Text("".into()), Value::Null, Value::Null];
            inputs.extend_from_slice(&self.state);
            inputs.extend_from_slice(&self.imports);
            self.program.eval_in(&inputs, host, state)
        })
    }

    /// Restore the initial values and keep the current input layout.
    pub fn reset(&mut self) {
        self.state.clone_from(&self.initial);
    }

    /// Inspect a committed value by name without the @ prefix.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.names[2..2 + self.state.len()]
            .iter()
            .position(|n| n == name)
            .map(|i| &self.state[i])
    }

    /// Decode referenced byte fields and commit only successful evaluations.
    pub fn eval_fields(
        &mut self,
        fields: &[&[u8]],
        index: i64,
        file: &str,
    ) -> Result<Option<Value>, Error> {
        self.eval_fields_with(fields, index, file, &mut no_host)
    }

    /// Like [Self::eval_fields], with a host callback. Invalid UTF-8 in
    /// a referenced field reports [Kind::Type]. Reading `@0` decodes every
    /// field and joins them with tabs.
    pub fn eval_fields_with(
        &mut self,
        fields: &[&[u8]],
        index: i64,
        file: &str,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        self.eval_fields_with_parser(
            fields,
            index,
            file,
            |_, text| Value::parse_field(text),
            host,
        )
    }

    /// Like [Self::eval_fields_with], choosing how to parse each referenced
    /// field. The parser receives a one-based physical column and UTF-8 text
    /// (including empty fields), once per column in ascending order. Use
    /// [Value::parse_field] for the default conversion. Reading `@0` alone
    /// never calls the parser. A field error precedes any script effects.
    pub fn eval_fields_with_parser(
        &mut self,
        fields: &[&[u8]],
        index: i64,
        file: &str,
        parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        self.eval_fields_in(
            fields,
            index,
            file,
            parse_field,
            host,
            &mut EvalState::new(LIMIT),
        )
    }

    /// Like [Self::eval_fields_with_parser], reporting an identified cause
    /// with the first error. The report retains no field values or call stack.
    pub fn eval_fields_with_reason(
        &mut self,
        fields: &[&[u8]],
        index: i64,
        file: &str,
        parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, EvaluationError> {
        self.eval_text_with_reason(fields, index, file, parse_field, host)
    }

    /// Like [Self::eval_fields_with_reason], reading a [TextRow] on demand.
    /// The width is checked before any reads. All referenced columns, even
    /// in unselected branches, are parsed once in ascending physical order.
    /// A request for `@0` reads the full row first and does not parse fields.
    pub fn eval_text_with_reason(
        &mut self,
        fields: &(impl TextRow + ?Sized),
        index: i64,
        file: &str,
        parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, EvaluationError> {
        EvalState::with_reason(|state| {
            self.eval_fields_in(fields, index, file, parse_field, host, state)
        })
    }

    /// Evaluate a row with both the failure reason and cross-program call frames.
    pub fn eval_text_detailed(
        &mut self,
        fields: &(impl TextRow + ?Sized),
        index: i64,
        file: &str,
        parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Box<crate::SessionFailure>> {
        let code = self.program.code.clone();
        let mut remaining = LIMIT;
        EvalState::session_report(&code, &mut remaining, |state| {
            self.eval_fields_in(fields, index, file, parse_field, host, state)
        })
    }

    fn eval_fields_in(
        &mut self,
        fields: &(impl TextRow + ?Sized),
        index: i64,
        file: &str,
        mut parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let width = fields.width();
        self.eval_in(
            width,
            |i, state| {
                let mut decode = |column: usize| {
                    fields.field(column).ok_or_else(|| {
                        state.failure(
                            Kind::Type,
                            EvaluationReason::FieldEncoding { column },
                        )
                    })
                };
                if i == 0 {
                    if let Some(row) = fields.as_tsv() {
                        return Ok(Value::Text(row.into()));
                    }
                    let mut row = String::new();
                    for n in 1..=width {
                        if n > 1 {
                            row.push('\t')
                        }
                        row.push_str(&decode(n)?);
                    }
                    Ok(Value::Text(row.into()))
                } else {
                    parse_field(i, &decode(i)?).map_err(|kind| {
                        state.failure(
                            kind,
                            EvaluationReason::FieldConversion { column: i },
                        )
                    })
                }
            },
            index,
            file,
            host,
            state,
        )
    }

    /// Evaluate typed fields in physical order. Supply `@0`, `@__index`
    /// and `@__file` separately as `row`, `index` and `file`.
    pub fn eval(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
    ) -> Result<Option<Value>, Error> {
        self.eval_with(row, fields, index, file, &mut no_host)
    }

    /// Like [Self::eval], with a host callback. Failure leaves the previous
    /// state intact. Effects of completed callbacks are outside the session.
    pub fn eval_with(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        self.eval_typed(row, fields, index, file, host, &mut EvalState::new(LIMIT))
    }

    /// Evaluate one typed row with error details, committing on success only.
    pub fn eval_detailed(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
    ) -> Result<Option<Value>, DetailedError> {
        self.eval_detailed_with(row, fields, index, file, &mut no_host)
    }

    /// Like [Self::eval_detailed], with a host callback. An error never replays
    /// the row or rolls back completed host effects.
    pub fn eval_detailed_with(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, DetailedError> {
        let terms = self.program.code.clone();
        EvalState::detailed(&terms, |state| {
            self.eval_typed(row, fields, index, file, host, state)
        })
    }

    fn eval_typed(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        self.eval_in(
            fields.len(),
            |i, _| {
                Ok(if i == 0 {
                    Value::Text(row.into())
                } else {
                    fields[i - 1].clone()
                })
            },
            index,
            file,
            host,
            budget,
        )
    }

    fn eval_in(
        &mut self,
        width: usize,
        mut field: impl FnMut(usize, &mut EvalState) -> Result<Value, Kind>,
        index: i64,
        file: &str,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let p = &self.program;
        // Only the success path returns storage. An aborted row drops it.
        let spare = std::mem::take(&mut self.spare_slots);
        if width != p.code.layout.arity - self.names.len() - 1 {
            return Err(Error {
                kind: Kind::Arity,
                span: 0..p.source.len(),
            });
        }
        let base = width + 1;
        let external_slots = base + 2;
        let mut slots = p.eval_statements_from(
            spare,
            external_slots,
            |i, state| match i {
                i if i < base => field(i, state),
                i if i == base => Ok(Value::Int(index)),
                i if i == base + 1 => Ok(Value::Text(file.into())),
                _ if i < external_slots + self.state.len() => {
                    Ok(self.state[i - external_slots].clone())
                }
                _ => Ok(self.imports[i - external_slots - self.state.len()].clone()),
            },
            host,
            budget,
        )?;
        let result = p.eval_result(&mut slots, budget, host)?;
        // Read-only seeds already use their share of the retention budget.
        let mut retained = self.export_budget;
        for &(slot, _) in &self.exports {
            retain(&slots[slot], &mut retained)
                .map_err(|reason| p.code.last_term().error(budget.limit(reason)))?;
        }
        for &(slot, i) in &self.exports {
            self.state[i] = std::mem::replace(&mut slots[slot], Value::Null);
        }
        if slots.capacity() <= MAX_SPARE_SLOTS {
            slots.clear();
            self.spare_slots = slots;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use std::sync::Arc;

    #[test]
    fn successful_rows_reuse_empty_storage_and_failed_rows_release_it() {
        let expr = parse("1 as @__flag; int(@value)").unwrap();
        let mut s = Session::new(&expr, &["other", "value"], &[]).unwrap();
        assert_eq!(s.eval_fields(&[b"", b"1"], 1, ""), Ok(Some(Value::Int(1))));
        assert!(s.spare_slots.is_empty() && s.spare_slots.capacity() > 0);
        let address = s.spare_slots.as_ptr();
        s.rebind(&["value", "other"]).unwrap();
        assert_eq!(s.eval_fields(&[b"2", b""], 2, ""), Ok(Some(Value::Int(2))));
        assert_eq!(s.spare_slots.as_ptr(), address);
        assert!(s.spare_slots.is_empty());
        assert_eq!(
            s.eval_fields(&[b"bad", b""], 3, "").unwrap_err().kind,
            Kind::Type
        );
        assert_eq!(s.spare_slots.capacity(), 0);
        assert_eq!(s.get("__flag"), Some(&Value::Int(1)));
        assert_eq!(s.eval_fields(&[b"3", b""], 3, ""), Ok(Some(Value::Int(3))));
        assert!(s.spare_slots.capacity() > 0);
        assert_eq!(s.eval_fields(&[b"4"], 4, "").unwrap_err().kind, Kind::Arity);
        assert_eq!(s.spare_slots.capacity(), 0);
    }

    #[test_case::test_case(MAX_SPARE_SLOTS, true; "at the limit")]
    #[test_case::test_case(MAX_SPARE_SLOTS + 1, false; "one slot above")]
    fn large_frames_are_not_kept_between_rows(slots: usize, reuse: bool) {
        let source = "1 as @x;".repeat(slots) + "@x";
        let expr = parse(&source).unwrap();
        let mut s = Session::new(&expr, &[], &[]).unwrap();
        assert_eq!(s.eval_fields(&[], 1, ""), Ok(Some(Value::Int(1))));
        assert!(s.spare_slots.is_empty());
        assert_eq!(s.spare_slots.capacity() != 0, reuse);
    }

    #[test]
    fn optimized_rebind_keeps_prepared_code_even_after_a_failed_bind() {
        let expr = parse("@n+len(upper('abc'))").unwrap();
        let mut session = Session::new(&expr, &["n"], &[]).unwrap().optimized();
        let terms = session.program.code.layout.terms.clone();
        assert!(terms.iter().any(|t| t.folded.get().is_some()));
        assert!(Arc::ptr_eq(&terms, &expr.terms));
        assert_eq!(session.rebind(&[]).unwrap_err().kind, Kind::UnknownName);
        assert_eq!(session.eval_fields(&[b"1"], 1, ""), Ok(Some(Value::Int(4))));
        session.rebind(&["", "n"]).unwrap();
        assert!(Arc::ptr_eq(&terms, &session.program.code.layout.terms));
        assert!(session.program.code.optimized);
        assert_eq!(
            session.eval_fields(&[b"", b"5"], 2, ""),
            Ok(Some(Value::Int(8)))
        );
    }
}
