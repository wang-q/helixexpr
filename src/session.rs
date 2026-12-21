//! Optional ordered evaluation with transactional top-level bindings.
use crate::{
    DetailedError, Error, EvaluationError, EvaluationReason, Expression, Host, Kind,
    Program, Value,
    diagnostic::{EvalState, LIMIT, charge_value},
    eval::no_host,
    program::Node,
};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// One input stream. Each successful evaluation commits all persistent bindings,
/// even when the program contains only statements and returns `Ok(None)`.
/// See [Program::eval] for the distinction between no result and `null`.
pub struct Session<'s> {
    source: Expression<'s>,
    program: Program<'s>,
    names: Vec<String>,
    initial: Vec<Value>,
    state: Vec<Value>,
    exports: Vec<(usize, usize)>,
    optimized: bool,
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
        let mut inputs = vec![Value::Null; session.program.arity];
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
        let mut values = BTreeMap::new();
        let mut budget = LIMIT;
        for &(name, ref value) in initial {
            charge_value(value, 0, &mut budget, true).map_err(|_| Error {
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
        for (id, name, span) in &source.persistent {
            if matches!(*name, "__index" | "__file") {
                return Err(Error {
                    kind: Kind::Duplicate,
                    span: span.clone(),
                });
            }
            if !roots[*id] {
                continue;
            }
            let Node::Bind(slot, _) = source.terms[*id].node else {
                return Err(Error {
                    kind: Kind::Type,
                    span: span.clone(),
                });
            };
            if let std::collections::btree_map::Entry::Vacant(entry) =
                values.entry(*name)
            {
                budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| source.terms[*id].error(Kind::Limit))?;
                entry.insert(Value::Null);
            }
            targets.insert(*name, slot);
        }
        let mut names = vec!["__index".to_owned(), "__file".to_owned()];
        let mut state = Vec::new();
        let mut exports = Vec::new();
        for (name, value) in values {
            if let Some(&slot) = targets.get(name) {
                exports.push((slot, state.len()));
            }
            names.push(name.to_owned());
            state.push(value);
        }
        let program = Self::bind(source, headers, width, &names)?;
        Ok(Self {
            source: source.clone(),
            program,
            names,
            initial: state.clone(),
            state,
            exports,
            optimized: false,
        })
    }

    fn bind(
        source: &Expression<'s>,
        headers: &[&str],
        width: usize,
        names: &[String],
    ) -> Result<Program<'s>, Error> {
        source.resolve(
            Some(headers),
            width,
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            true,
        )
    }

    /// Fold constants for this and subsequent header bindings.
    pub fn optimized(mut self) -> Self {
        self.program = self.program.optimized();
        self.optimized = true;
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
        let p = Self::bind(&self.source, headers, width, &self.names)?;
        self.program = if self.optimized { p.optimized() } else { p };
        Ok(())
    }

    /// Restore the initial values and keep the current input layout.
    pub fn reset(&mut self) {
        self.state.clone_from(&self.initial);
    }

    /// Inspect a committed value by name without the @ prefix.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.names[2..]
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
        EvalState::with_reason(|state| {
            self.eval_fields_in(fields, index, file, parse_field, host, state)
        })
    }

    fn eval_fields_in(
        &mut self,
        fields: &[&[u8]],
        index: i64,
        file: &str,
        mut parse_field: impl FnMut(usize, &str) -> Result<Value, Kind>,
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let p = &self.program;
        if fields.len() + 1 + self.names.len() != p.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: p.expr.source_span(),
            });
        }
        let mut values = vec![Value::Null; fields.len()];
        let mut row = String::new();
        for &i in p.input_indices() {
            if i > fields.len() {
                continue;
            }
            let error = |kind| p.input_error(i, kind);
            let mut decode =
                |field, column| {
                    std::str::from_utf8(field).map_err(|_| {
                        error(state.failure(
                            Kind::Type,
                            EvaluationReason::FieldEncoding { column },
                        ))
                    })
                };
            if i == 0 {
                for (n, field) in fields.iter().enumerate() {
                    if n > 0 {
                        row.push('\t')
                    }
                    row.push_str(decode(field, n + 1)?);
                }
            } else {
                values[i - 1] =
                    parse_field(i, decode(fields[i - 1], i)?).map_err(|kind| {
                        error(state.failure(
                            kind,
                            EvaluationReason::FieldConversion { column: i },
                        ))
                    })?;
            }
        }
        self.eval_in(&row, &values, index, file, host, state)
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
        self.eval_in(row, fields, index, file, host, &mut EvalState::new(LIMIT))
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
        let terms = self.program.expr.terms.clone();
        EvalState::detailed(&terms, |state| {
            self.eval_in(row, fields, index, file, host, state)
        })
    }

    fn eval_in(
        &mut self,
        row: &str,
        fields: &[Value],
        index: i64,
        file: &str,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let p = &self.program;
        let e = &p.expr;
        let base = fields.len() + 1;
        if base + self.names.len() != p.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: e.source_span(),
            });
        }
        let text = |i, s: &str| {
            if p.input_indices().binary_search(&i).is_ok() {
                Value::Text(s.into())
            } else {
                Value::Null
            }
        };
        let raw = text(0, row);
        let index = Value::Int(index);
        let file = text(base + 1, file);
        let mut slots = p.eval_statements_from(
            |i| match i {
                0 => &raw,
                i if i < base => &fields[i - 1],
                i if i == base => &index,
                i if i == base + 1 => &file,
                _ => &self.state[i - base - 2],
            },
            host,
            budget,
        )?;
        let result = p.eval_result(&mut slots, budget, host)?;
        // Exports follow state order. Include unchanged seeds in the same budget.
        let mut retained = LIMIT;
        let mut pending = self.exports.iter().copied().peekable();
        for (i, old) in self.state.iter().enumerate() {
            let value = match pending.next_if(|&(_, index)| index == i) {
                Some((slot, _)) => slots[slot].as_ref(),
                None => old,
            };
            charge_value(value, 0, &mut retained, true)
                .map_err(|reason| e.last_term().error(budget.limit(reason)))?;
        }
        // Move completed locals out before releasing the borrowed input state.
        let updates = self
            .exports
            .iter()
            .map(|&(slot, _)| {
                std::mem::replace(&mut slots[slot], Cow::Owned(Value::Null)).into_owned()
            })
            .collect::<Vec<_>>();
        drop(slots);
        for (&(_, i), value) in self.exports.iter().zip(updates) {
            self.state[i] = value;
        }
        Ok(result)
    }
}
