//! Execution, call order and replay of folded values.
use crate::{
    DetailedError, Error, Function, Kind, LimitReason, Program, Value,
    ast::BinaryOp,
    builtin::Builtin,
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    format, higher_order, parse,
    program::{Call, Code, Id, Node, Term},
    value,
};
use std::sync::Arc;

impl Term {
    pub(super) fn enter(
        &self,
        depth: usize,
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(self.error(budget.limit(LimitReason::Depth)));
        }
        budget.spend(1).map_err(|kind| self.error(kind))
    }
}

/// Implements registered calls, including calls made by incoming [Function]
/// values. The evaluator supplies the call site for errors returned here.
pub type Host<'a> = dyn FnMut(&str, &[Value]) -> Result<Value, Kind> + 'a;

pub(super) fn no_host(_: &str, _: &[Value]) -> Result<Value, Kind> {
    Err(Kind::UnknownName)
}

impl Program<'_> {
    /// Fold successful constant scalar calls whose recorded cost is sufficient
    /// to replay them. All candidates share a work budget, separate from each
    /// evaluation. Keep failures and budget-dependent checks lazy.
    pub fn optimized(&self) -> Self {
        let mut copy = self.clone();
        let terms = &mut copy.expr.terms;
        // Even a branch that is never taken can contain many large constants.
        // Stop caching when the pass runs out of work, leaving the code intact.
        let mut budget = EvalState::new(LIMIT);
        for i in 0..terms.len() {
            let before = budget.remaining;
            if before == 0 {
                break;
            }
            let (args, recheck) = match &terms[i].node {
                Node::Call(
                    Call::List | Call::Builtin(Builtin::Range | Builtin::Split),
                    _,
                ) => {
                    continue;
                }
                Node::Format { args, explicit } if *explicit == args.len() => {
                    (args, true)
                }
                Node::Call(Call::Builtin(Builtin::RegexReplace), args) => (args, true),
                Node::Call(_, args) => (args, false),
                Node::ArrayCall(operation, args) if operation.can_fold() => {
                    (args, false)
                }
                _ => continue,
            };
            if args.iter().all(|&a| {
                matches!(terms[a].node, Node::Literal(_)) || terms[a].folded.is_some()
            }) && let Ok(v) = evaluate(terms, i, &mut [], &mut budget, &mut no_host)
            {
                let cost = before - budget.remaining;
                // Precision and capture expansion can require more work up
                // front than is ultimately charged. Cache only if the call
                // also succeeds with the smallest budget that would reuse it.
                if recheck {
                    let mut remaining = EvalState::new(cost);
                    if evaluate(terms, i, &mut [], &mut remaining, &mut no_host).is_err()
                    {
                        continue;
                    }
                }
                Arc::make_mut(terms).record_fold(i, v, cost);
            }
        }
        copy
    }

    /// Pass one value per bound slot, even for [unused inputs](Self::input_indices).
    /// Run the statements in order, then evaluate the optional result expression.
    /// A program of statements alone gives `Ok(None)`. A returned `null` gives
    /// `Ok(Some(Value::Null))`. The first error stops evaluation.
    /// An executed host call returns [Kind::UnknownName] without a callback.
    pub fn eval(&self, inputs: &[Value]) -> Result<Option<Value>, Error> {
        self.eval_with(inputs, &mut no_host)
    }

    /// Like [Self::eval], with a callback for host functions. A later error
    /// does not undo effects of calls that have already run.
    pub fn eval_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        self.eval_in(inputs, host, &mut EvalState::new(LIMIT))
    }

    /// Evaluate once and report the source, call path and known resource limits
    /// on failure. Ordinary [Self::eval] returns the same value or first error.
    pub fn eval_detailed(
        &self,
        inputs: &[Value],
    ) -> Result<Option<Value>, DetailedError> {
        self.eval_detailed_with(inputs, &mut no_host)
    }

    /// Like [Self::eval_detailed], with host calls. No calls are replayed.
    pub fn eval_detailed_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, DetailedError> {
        EvalState::detailed(&self.expr.terms, |state| self.eval_in(inputs, host, state))
    }

    pub(super) fn eval_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Option<Value>, Error> {
        let mut slots = self.eval_statements(inputs, host, state)?;
        self.eval_result(&mut slots, state, host)
    }

    pub(super) fn eval_result(
        &self,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        self.expr
            .result
            .map(|id| evaluate(&self.expr.terms, id, slots, budget, host))
            .transpose()
    }

    #[inline]
    pub(super) fn eval_statements(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        let e = &self.expr;
        if inputs.len() != self.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: e.source_span(),
            });
        }
        self.eval_statements_from(self.arity, |i| &inputs[i], host, budget)
    }

    // Initialize input slots and keep each statement's bindings for later use.
    pub(super) fn eval_statements_from<'a>(
        &self,
        external_slots: usize,
        input: impl Fn(usize) -> &'a Value,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        let e = &self.expr;
        let mut slots = vec![Value::Null; e.locals + self.arity];
        for &i in self.input_indices() {
            let input = input(i);
            // Only the prefix arrives from the host. Session state has already
            // passed the retention check, so loading it just fills a slot.
            if i < external_slots {
                budget.charge(input)
            } else {
                budget.spend(1)
            }
            .map_err(|kind| e.last_term().error(kind))?;
            slots[e.locals + i] = input.clone();
        }

        for &root in &e.statements {
            match e.terms[root].node {
                Node::Lambda(..) => {}
                // Move a statement's result directly into its binding.
                Node::Bind(slot, child) => {
                    slots[slot] = evaluate(&e.terms, child, &mut slots, budget, host)?;
                }
                _ => {
                    evaluate(&e.terms, root, &mut slots, budget, host)?;
                }
            }
        }
        Ok(slots)
    }
}

fn evaluate(
    terms: &Arc<Code>,
    id: Id,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
) -> Result<Value, Error> {
    run(terms, id, slots, budget, host, 0)
}

// Inline leaf reads so a callback's literals and parameters do not each
// allocate a stack frame for the whole evaluator. Keep recursion out of line.
#[inline(always)]
pub(super) fn run(
    terms: &Arc<Code>,
    id: Id,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    let t = &terms[id];
    // Replay the subtree when either limit could fail inside a folded call.
    if let Some((v, cost)) = &t.folded
        && budget.remaining >= *cost
        && depth + t.depth <= MAX_DEPTH
    {
        budget.remaining -= *cost;
        return Ok(v.clone());
    }
    t.enter(depth, budget)?;
    match &t.node {
        Node::Literal(v) => Ok(v.clone()),
        Node::Slot(i) => Ok(slots[*i].clone()),
        _ => {
            let v = run_composite(terms, t, slots, budget, host, depth)?;
            // A callback can add a new layer at every step without recursing.
            budget.check_depth(&v).map_err(|kind| t.error(kind))?;
            Ok(v)
        }
    }
}

// Evaluate eager arguments once in order, preserving the first error and its span.
fn eval_args(
    ids: &[Id],
    mut eval: impl FnMut(Id) -> Result<Value, Error>,
) -> Result<Vec<Value>, Error> {
    let mut values = Vec::with_capacity(ids.len());
    for &id in ids {
        values.push(eval(id)?);
    }
    Ok(values)
}

#[inline(never)]
fn run_composite(
    terms: &Arc<Code>,
    t: &Term,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    use Value::*;
    let mut child = |id| run(terms, id, slots, budget, host, depth + 1);
    let (op, args) = match &t.node {
        Node::Literal(_) | Node::Slot(_) => unreachable!(),
        Node::Bind(slot, id) => {
            let value = child(*id)?;
            slots[*slot] = value.clone();
            return Ok(value);
        }
        Node::Field(base, key) => {
            return value::lookup(&child(*base)?, key, false, budget)
                .map_err(|k| t.error(k));
        }
        Node::Lambda(slot, n, body) => {
            return Function::capture(terms, (*slot, *n, *body), slots, budget)
                .map(Lambda);
        }
        Node::Format { args, explicit } => {
            let values = eval_args(args, child)?;
            let (args, captures) = values.split_at(*explicit);
            return format::render(args, captures, budget).map_err(|k| t.error(k));
        }
        Node::ArrayCall(operation, args) => {
            return higher_order::Call {
                terms,
                site: t,
                operation: *operation,
                depth,
            }
            .eval(args, slots, budget, host);
        }
        Node::Host(name, args) => {
            let values = eval_args(args, child)?;
            let result = host(name, &values).map_err(|kind| t.error(kind))?;
            budget.charge(&result).map_err(|kind| t.error(kind))?;
            return Ok(result);
        }
        Node::Name(_) | Node::QuotedColumn(_) | Node::Column(_) => unreachable!(),
        Node::Call(op, args) => (*op, args),
    };
    let mut arg = |i: usize| child(args[i]);
    match op {
        Call::Unary(op) => value::unary(op, &arg(0)?).map_err(|k| t.error(k)),
        Call::Binary(op @ (BinaryOp::And | BinaryOp::Or)) => {
            let b = value::truthy(&arg(0)?);
            if b == (op == BinaryOp::Or) {
                return Ok(Bool(b));
            }
            Ok(Bool(value::truthy(&arg(1)?)))
        }
        Call::Binary(op) => {
            value::eval_binary(op, &arg(0)?, &arg(1)?, budget).map_err(|k| t.error(k))
        }
        Call::List => {
            let items = eval_args(args, child)?;
            budget.spend(items.len()).map_err(|k| t.error(k))?;
            Ok(List(items.into()))
        }
        Call::Pipe => {
            arg(0)?;
            arg(1)
        }
        Call::If => {
            let condition = arg(0)?;
            arg(if value::truthy(&condition) { 1 } else { 2 })
        }
        Call::Apply | Call::PipeApply => {
            let Node::Lambda(slot, _, body) = terms[args[0]].node else {
                // In a pipe the first argument precedes even the callee.
                // Explicit placeholders already use a separate left binding.
                let mut values = Vec::with_capacity(args.len() - 1);
                if matches!(op, Call::PipeApply) {
                    values.push(arg(1)?);
                }
                let f = Function::from_argument(arg(0)?, args.len() - 1, budget)
                    .map_err(|kind| t.error(kind))?;
                for &id in &args[1 + values.len()..] {
                    values.push(run(terms, id, slots, budget, host, depth + 1)?);
                }
                return f
                    .invoke(values, budget, host, depth)
                    .inspect_err(|_| budget.frame(terms, t, f.code(), None));
            };
            let values = eval_args(&args[1..], child)?;
            for (i, v) in values.into_iter().enumerate() {
                slots[slot + i] = v;
            }
            run(terms, body, slots, budget, host, depth + 1)
                .inspect_err(|_| budget.frame(terms, t, terms, None))
        }
        Call::Builtin(builtin) => {
            if let [id] = args.as_slice()
                && matches!(terms[*id].node, Node::Lambda(..))
                && let Some(result) = builtin.on_known_lambda()
            {
                return Ok(result);
            }
            let values = eval_args(args, child)?;
            builtin
                .apply(values, budget, t.pattern.as_deref())
                .map_err(|k| t.error(k))
        }
    }
}

/// Evaluate one table row, inferring only referenced fields.
/// As with [Program::eval], a program of statements alone gives `Ok(None)`.
/// With `None` the field count determines the width. With `Some(headers)`
/// binding uses the header count, then a different field count returns
/// [Kind::Arity]. For many rows of the same width, bind once with
/// [crate::Expression::bind_row] and reuse [Program::eval_row].
pub fn eval_row(
    source: &str,
    fields: &[&str],
    headers: Option<&[&str]>,
) -> Result<Option<Value>, Error> {
    let expr = parse(source)?;
    let program = match headers {
        Some(names) => expr.bind_row(names, &[])?,
        None => expr.resolve(Some(&[]), fields.len(), &[], false)?,
    };
    program.eval_row(fields)
}

impl Program<'_> {
    /// Supply exactly one field per header to a program bound with
    /// [crate::Expression::bind_row] without extra inputs. Slot zero contains
    /// the tab-joined row. Other layouts or field counts return [Kind::Arity].
    pub fn eval_row(&self, fields: &[&str]) -> Result<Option<Value>, Error> {
        self.eval_row_with(fields, &mut no_host)
    }

    /// Infer referenced fields and dispatch registered calls to the supplied host.
    pub fn eval_row_with(
        &self,
        fields: &[&str],
        host: &mut Host<'_>,
    ) -> Result<Option<Value>, Error> {
        if self.row_width != Some(fields.len()) {
            return Err(Error {
                kind: Kind::Arity,
                span: self.expr.source_span(),
            });
        }
        let mut inputs = vec![Value::Null; self.arity];
        for &index in self.input_indices() {
            inputs[index] = if index == 0 {
                Value::Text(fields.join("\t").into())
            } else {
                Value::parse_field(fields[index - 1])
                    .map_err(|kind| self.input_error(index, kind))?
            };
        }
        self.eval_with(&inputs, host)
    }
}

#[cfg(test)]
mod folding {
    use super::*;
    use test_case::test_case;

    #[test_case("fmt('%(:03)',1)", true; "fixed width")]
    #[test_case("fmt('%(:.42)','a')", false; "precision larger than output")]
    #[test_case("regex_replace('a','a','b')", true; "literal replacement")]
    #[test_case("regex_replace('a','a','$0')", false; "capture expansion bound")]
    #[test_case("fmt(concat('%','()'),1)", true; "constant computed template")]
    #[test_case("'%(:03)' | fmt(1)", true; "piped literal template")]
    #[test_case("fmt('%%(@x)')", true; "escaped capture marker")]
    fn replayable_text_calls(call: &str, fold: bool) {
        let source = format!("len({call})");
        let p = parse(&source).unwrap().bind(&[]).unwrap();
        let opt = p.optimized();
        assert_eq!(opt.expr.last_term().folded.is_some(), fold);
        assert_eq!(p.eval(&[]), opt.eval(&[]));
    }

    #[test]
    fn unused_branches_share_one_folding_budget() {
        let source = "if(@live,[fmt('%(:600000)',0),fmt('%(:600000)',1)],[1])";
        let p = parse(source).unwrap().bind(&["live"]).unwrap();
        let opt = p.optimized();
        for q in [&opt, &opt.optimized()] {
            let cached = q.expr.terms.iter().filter_map(|t| t.folded.as_ref());
            assert_eq!(cached.count(), 1);
            let args = [Value::Bool(false)];
            assert_eq!(q.eval(&args), Ok(Some(Value::List([Value::Int(1)].into()))));
            let args = [Value::Bool(true)];
            let err = q.eval(&args).unwrap_err();
            assert_eq!(err, p.eval(&args).unwrap_err());
            assert_eq!(err.kind, Kind::Limit);
            let at = source.rfind("fmt").unwrap();
            assert_eq!(err.span, at..at + 3);
        }
    }
}
