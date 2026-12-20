//! Execution, call order and replay of folded values.
use crate::{
    DetailedError, Error, Function, Kind, LimitReason, Program, Value,
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    format, higher_order, parse,
    program::{Code, Id, Node, Term},
    transform, value,
};
use std::{borrow::Cow, sync::Arc};

impl Term {
    // Borrowing a slot skips the value copy, but still evaluates the reference.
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
    /// to replay them. Keep failures and budget-dependent checks lazy.
    pub fn optimized(&self) -> Self {
        let mut copy = self.clone();
        let terms = &mut copy.expr.terms;
        for i in 0..terms.len() {
            let mut budget = EvalState::new(LIMIT);
            let (args, recheck) = match &terms[i].node {
                Node::Call(name, args)
                    if !matches!(name.as_str(), "list" | "range" | "split") =>
                {
                    (args, matches!(name.as_str(), "fmt" | "regex_replace"))
                }
                Node::ArrayCall(operation, args) if operation.can_fold() => {
                    (args, false)
                }
                _ => continue,
            };
            if args.iter().all(|&a| {
                matches!(terms[a].node, Node::Literal(_)) || terms[a].folded.is_some()
            }) && let Ok(v) = evaluate(terms, i, &mut [], &mut budget, &mut no_host)
            {
                let cost = LIMIT - budget.remaining;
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
    /// An executed host call returns [Kind::UnknownName] without a callback.
    pub fn eval(&self, inputs: &[Value]) -> Result<Value, Error> {
        self.eval_with(inputs, &mut no_host)
    }

    /// Like [Self::eval], with a callback for host functions. A later error
    /// does not undo effects of calls that have already run.
    pub fn eval_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.eval_in(inputs, host, &mut EvalState::new(LIMIT))
    }

    /// Evaluate once and report the source, call path and known resource limits
    /// on failure. Ordinary [Self::eval] returns the same value or first error.
    pub fn eval_detailed(&self, inputs: &[Value]) -> Result<Value, DetailedError> {
        self.eval_detailed_with(inputs, &mut no_host)
    }

    /// Like [Self::eval_detailed], with host calls. No calls are replayed.
    pub fn eval_detailed_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Value, DetailedError> {
        EvalState::detailed(&self.expr.terms, |state| self.eval_in(inputs, host, state))
    }

    pub(super) fn eval_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Value, Error> {
        let mut slots = self.prepare(inputs, host, state)?;
        self.eval_result(&mut slots, state, host)
    }

    pub(super) fn eval_result(
        &self,
        slots: &mut [Cow<'_, Value>],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        evaluate(&self.expr.terms, self.expr.result, slots, budget, host)
    }

    #[inline]
    pub(super) fn prepare<'a>(
        &self,
        inputs: &'a [Value],
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Cow<'a, Value>>, Error> {
        let e = &self.expr;
        if inputs.len() != self.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: e.source_span(),
            });
        }
        self.prepare_with(|i| &inputs[i], host, budget)
    }

    pub(super) fn prepare_with<'a>(
        &self,
        input: impl Fn(usize) -> &'a Value,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Cow<'a, Value>>, Error> {
        let e = &self.expr;
        let mut slots = vec![Cow::Owned(Value::Null); e.locals + self.arity];
        for &i in self.input_indices() {
            let input = input(i);
            budget
                .charge(input)
                .map_err(|kind| self.expr.terms[e.result].error(kind))?;
            slots[e.locals + i] = Cow::Borrowed(input);
        }

        for &root in &e.steps {
            match e.terms[root].node {
                Node::Lambda(..) => {}
                // A discarded binding needs no second copy of its value.
                Node::Bind(slot, child) => {
                    slots[slot] =
                        Cow::Owned(evaluate(&e.terms, child, &mut slots, budget, host)?);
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
    slots: &mut [Cow<'_, Value>],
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
    slots: &mut [Cow<'_, Value>],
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
        Node::Slot(i) => {
            let v = slots[*i].as_ref();
            budget.charge(v).map_err(|kind| t.error(kind))?;
            Ok(v.clone())
        }
        _ => run_composite(terms, t, slots, budget, host, depth),
    }
}

#[inline(never)]
fn run_composite(
    terms: &Arc<Code>,
    t: &Term,
    slots: &mut [Cow<'_, Value>],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    use Value::*;
    let (name, args) = match &t.node {
        Node::Literal(_) | Node::Slot(_) => unreachable!(),
        Node::Bind(slot, child) => {
            let value = run(terms, *child, slots, budget, host, depth + 1)?;
            budget.charge(&value).map_err(|k| t.error(k))?;
            slots[*slot] = Cow::Owned(value.clone());
            return Ok(value);
        }
        Node::Field(base, key) => {
            let temporary;
            let row = if let Node::Slot(slot) = terms[*base].node {
                terms[*base].enter(depth + 1, budget)?;
                slots[slot].as_ref()
            } else {
                temporary = run(terms, *base, slots, budget, host, depth + 1)?;
                &temporary
            };
            return value::lookup(row, key, false, budget).map_err(|k| t.error(k));
        }
        Node::Lambda(slot, n, body) => {
            return Function::capture(terms, (*slot, *n, *body), slots, budget)
                .map(Lambda);
        }
        Node::Format(args, explicit) => {
            let values = args
                .iter()
                .map(|&i| run(terms, i, slots, budget, host, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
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
            let values = args
                .iter()
                .map(|&i| run(terms, i, slots, budget, host, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            let result = host(name, &values).map_err(|kind| t.error(kind))?;
            budget.charge(&result).map_err(|kind| t.error(kind))?;
            return Ok(result);
        }
        Node::Name(_) | Node::QuotedColumn(_) | Node::Column(_) => unreachable!(),
        Node::Call(name, args) => (name.as_str(), args),
    };
    if let [arg] = args.as_slice()
        && matches!(terms[*arg].node, Node::Lambda(..))
    {
        match name {
            "type" => return Ok(Text("lambda".into())),
            "is_finite" | "is_nan" | "is_inf" | "is_null" | "is_int" | "is_float"
            | "is_numeric" | "is_string" | "is_list" | "is_bool" => {
                return Ok(Bool(false));
            }
            _ => {}
        }
    }
    // Borrow a bound array and copy just the requested item or pair.
    if matches!(name, "item" | "nth" | "assoc" | "lookup")
        && let Node::Slot(slot) = terms[args[0]].node
    {
        terms[args[0]].enter(depth + 1, budget)?;
        let i = run(terms, args[1], slots, budget, host, depth + 1)?;
        let row = slots[slot].as_ref();
        if matches!(name, "assoc" | "lookup") {
            let Text(key) = i else {
                return Err(t.error(Kind::Type));
            };
            return value::lookup(row, &key, name == "assoc", budget)
                .map_err(|k| t.error(k));
        }
        let Some(selected) =
            value::select_item(row, &i, name == "item").map_err(|kind| t.error(kind))?
        else {
            return Ok(Null);
        };
        budget.charge(selected).map_err(|kind| t.error(kind))?;
        return Ok(selected.clone());
    }
    let mut arg = |i: usize| run(terms, args[i], slots, budget, host, depth + 1);
    match name {
        "+" | "-" | "*" | "/" | "%" | "**" | "==" | "!=" | "<" | ">" | "<=" | ">="
            if args.len() == 2 =>
        {
            value::binary(name, &arg(0)?, &arg(1)?).map_err(|k| t.error(k))
        }
        "pipe" => {
            arg(0)?;
            arg(1)
        }
        "if" | "and" | "or" => {
            let first = arg(0)?;
            let b = value::truthy(&first);
            if name == "if" {
                return arg(if b { 1 } else { 2 });
            }
            if b == (name == "or") {
                return Ok(Bool(b));
            }
            Ok(Bool(value::truthy(&arg(1)?)))
        }
        "apply" | "pipe_apply" => {
            let Node::Lambda(slot, _, body) = terms[args[0]].node else {
                // In a pipe the first argument precedes even the callee.
                // Explicit placeholders already use a separate left binding.
                let mut values = Vec::with_capacity(args.len() - 1);
                if name == "pipe_apply" {
                    values.push(arg(1)?);
                }
                let f = Function::from_argument(arg(0)?, args.len() - 1)
                    .map_err(|kind| t.error(kind))?;
                for i in 1 + values.len()..args.len() {
                    values.push(arg(i)?);
                }
                return f
                    .invoke(values, budget, host, depth)
                    .inspect_err(|_| budget.frame(terms, t, f.code(), None));
            };
            let values = (1..args.len())
                .map(&mut arg)
                .collect::<Result<Vec<_>, _>>()?;
            for (i, v) in values.into_iter().enumerate() {
                slots[slot + i] = Cow::Owned(v);
            }
            run(terms, body, slots, budget, host, depth + 1)
                .inspect_err(|_| budget.frame(terms, t, terms, None))
        }
        _ => {
            let values = (0..args.len())
                .map(&mut arg)
                .collect::<Result<Vec<_>, _>>()?;
            if matches!(name, "regex_match" | "regex_extract" | "regex_replace") {
                return transform::pattern(name, &values, budget, t.pattern.as_deref())
                    .map_err(|k| t.error(k));
            }
            if name == "fmt" {
                return format::render(&values, &[], budget).map_err(|k| t.error(k));
            }
            value::apply(name, values, budget).map_err(|k| t.error(k))
        }
    }
}

/// Evaluate one table row, inferring only referenced fields.
/// With `None` the field count determines the width. With `Some(headers)`
/// binding uses the header count, then a different field count returns
/// [Kind::Arity]. For many rows of the same width, bind once with
/// [crate::Expression::bind_row] and reuse [Program::eval_row].
pub fn eval_row(
    source: &str,
    fields: &[&str],
    headers: Option<&[&str]>,
) -> Result<Value, Error> {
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
    pub fn eval_row(&self, fields: &[&str]) -> Result<Value, Error> {
        self.eval_row_with(fields, &mut no_host)
    }

    /// Infer referenced fields and dispatch registered calls to the supplied host.
    pub fn eval_row_with(
        &self,
        fields: &[&str],
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        if self.row_width != Some(fields.len()) {
            return Err(Error {
                kind: Kind::Arity,
                span: self.expr.source_span(),
            });
        }
        let mut inputs = vec![Value::Null; self.arity];
        for &index in self.input_indices() {
            inputs[index] = if index == 0 {
                Value::Text(fields.join("\t"))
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
    fn replayable_text_calls(call: &str, fold: bool) {
        let source = format!("len({call})");
        let p = parse(&source).unwrap().bind(&[]).unwrap();
        let opt = p.optimized();
        assert_eq!(opt.expr.terms[opt.expr.result].folded.is_some(), fold);
        assert_eq!(p.eval(&[]), opt.eval(&[]));
    }
}
