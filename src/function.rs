//! Escaping lambdas share immutable code and own only their captured values.
use crate::{
    DetailedError, Error, EvaluationReason, Host, Kind, LimitReason, Program, Value,
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    eval::{no_host, run},
    program::{BoundCode, Lambda, Node},
    shared::ValueInfo,
};
use std::{fmt, sync::Arc};

/// A function value that owns its captures and shares its defining program's
/// code. It can outlive that program and be passed to other expressions.
#[derive(Clone)]
pub struct Function(Arc<Snapshot>);

struct Snapshot {
    terms: BoundCode,
    frame: Frame,
}

/// A one-argument lambda that borrows its program and owns its captured values.
pub struct Closure<'a> {
    terms: &'a BoundCode,
    frame: Frame,
}

struct Frame {
    lambda: Lambda,
    info: ValueInfo,
    captures: Vec<(usize, Value)>,
}

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<lambda>")
    }
}

// Rust identity is internal. Expression comparisons reject function values.
impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Depends on the bound layout, never on values from a particular evaluation.
#[derive(Debug)]
pub(super) struct CapturePlan {
    visits: usize,
    slots: Box<[usize]>,
}

fn analyze(
    terms: &BoundCode,
    lambda: Lambda,
    budget: &mut EvalState,
) -> Result<CapturePlan, Error> {
    let parameters = lambda.slot..lambda.slot + lambda.arity;
    let mut keep = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![lambda.body];
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        budget.spend(1).map_err(|kind| terms[i].error(kind))?;
        let node = &terms[i].node;
        match node {
            Node::Slot(i) if !parameters.contains(i) => {
                keep.insert(*i);
            }
            Node::Input(i) => {
                keep.insert(terms.layout.input_slots[*i]);
            }
            _ => {}
        }
        if let Some(children) = node.children() {
            todo.extend(children);
        }
    }
    // Direct calls reuse slots. Bindings and nested parameters are assigned
    // inside the body, so a previous invocation's values are never captures.
    // A reference can be visited before its declaration.
    let visits = seen.len();
    for i in seen {
        match terms[i].node {
            Node::Bind(slot, _) => {
                keep.remove(&slot);
            }
            Node::Lambda(nested) => {
                for param in nested.slot..nested.slot + nested.arity {
                    keep.remove(&param);
                }
            }
            _ => {}
        }
    }
    Ok(CapturePlan {
        visits,
        slots: keep.into_iter().collect(),
    })
}

fn captures(
    terms: &BoundCode,
    lambda: Lambda,
    slots: &[Value],
    budget: &mut EvalState,
) -> Result<Vec<(usize, Value)>, Error> {
    let cache = &terms.layout.captures[lambda.index];
    let plan = if let Some(plan) = cache.get()
        && budget.remaining >= plan.visits
    {
        budget.remaining -= plan.visits;
        plan
    } else {
        // If the walk may fail, visit the nodes in their original order so
        // the first exhausted node keeps its own source span.
        let plan = analyze(terms, lambda, budget)?;
        cache.get_or_init(|| plan)
    };
    let mut captured = Vec::new();
    for &i in &plan.slots {
        let v = &slots[i];
        if !matches!(v, Value::Null) {
            budget.spend(1).map_err(|k| terms[lambda.body].error(k))?;
            captured.push((i, v.clone()));
        }
    }
    Ok(captured)
}

impl Program<'_> {
    /// Capture a statically known unary lambda. For a dynamically selected
    /// function, evaluate the program and match `Some(Value::Lambda(_))`.
    /// A program with no result returns [Kind::Type].
    pub fn capture(&self, inputs: &[Value]) -> Result<Closure<'_>, Error> {
        let t = self.code.last_term();
        if !self.returns_value() {
            return Err(t.error(Kind::Type));
        }
        let mut budget = EvalState::new(LIMIT);
        let slots = self.eval_statements(inputs, &mut no_host, &mut budget)?;
        let Node::Lambda(lambda @ Lambda { arity: 1, .. }) = t.node else {
            return Err(t.error(Kind::Type));
        };
        // This path bypasses run(), which charges the lambda node for eval().
        t.enter(0, &mut budget)?;
        let terms = &self.code;
        let frame = Frame::capture(terms, lambda, &slots, &mut budget)?;
        Ok(Closure { terms, frame })
    }
}

impl Closure<'_> {
    /// Call with the same argument and work limits as [Function::call].
    pub fn call(&self, arg: Value) -> Result<Value, Error> {
        self.call_with(arg, &mut no_host)
    }

    /// Check the argument before invoking any host callback.
    pub fn call_with(&self, arg: Value, host: &mut Host<'_>) -> Result<Value, Error> {
        self.frame
            .call_with(self.terms, [arg], host, &mut EvalState::new(LIMIT))
    }

    /// Like [Self::call], with optional source and callback details on error.
    pub fn call_detailed(&self, arg: Value) -> Result<Value, DetailedError> {
        self.call_detailed_with(arg, &mut no_host)
    }

    /// Like [Self::call_detailed], with a host callback.
    pub fn call_detailed_with(
        &self,
        arg: Value,
        host: &mut Host<'_>,
    ) -> Result<Value, DetailedError> {
        EvalState::detailed(self.terms, |state| {
            self.frame.call_with(self.terms, [arg], host, state)
        })
    }
}

impl Function {
    pub(super) fn from_argument(
        value: Value,
        arity: usize,
        budget: &mut EvalState,
    ) -> Result<Self, Kind> {
        let Value::Lambda(function) = value else {
            return Err(budget
                .failure(Kind::Type, EvaluationReason::NotCallable(value.type_name())));
        };
        if function.arity() != arity {
            return Err(Kind::Arity);
        }
        Ok(function)
    }

    pub(super) fn capture(
        terms: &BoundCode,
        lambda: Lambda,
        slots: &[Value],
        budget: &mut EvalState,
    ) -> Result<Self, Error> {
        let frame = Frame::capture(terms, lambda, slots, budget)?;
        Ok(Self(Arc::new(Snapshot {
            terms: terms.clone(),
            frame,
        })))
    }

    pub(super) fn info(&self) -> ValueInfo {
        self.0.frame.info
    }

    pub fn arity(&self) -> usize {
        self.0.frame.lambda.arity
    }

    /// Start a fresh evaluation, charging all arguments before the call.
    pub fn call(&self, args: Vec<Value>) -> Result<Value, Error> {
        self.call_with(args, &mut no_host)
    }

    /// Like [Self::call], with a host callback for the function body.
    pub fn call_with(
        &self,
        args: Vec<Value>,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.0
            .frame
            .call_with(&self.0.terms, args, host, &mut EvalState::new(LIMIT))
    }

    /// Like [Self::call], retaining the source and call path on failure.
    pub fn call_detailed(&self, args: Vec<Value>) -> Result<Value, DetailedError> {
        self.call_detailed_with(args, &mut no_host)
    }

    /// Like [Self::call_detailed], with a host callback.
    pub fn call_detailed_with(
        &self,
        args: Vec<Value>,
        host: &mut Host<'_>,
    ) -> Result<Value, DetailedError> {
        EvalState::detailed(&self.0.terms, |state| {
            self.0.frame.call_with(&self.0.terms, args, host, state)
        })
    }

    pub(super) fn code(&self) -> &BoundCode {
        &self.0.terms
    }

    pub(super) fn invoke(
        &self,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        self.0
            .frame
            .invoke(&self.0.terms, args, budget, host, depth)
    }
}

impl Frame {
    fn capture(
        terms: &BoundCode,
        lambda: Lambda,
        slots: &[Value],
        budget: &mut EvalState,
    ) -> Result<Self, Error> {
        let captures = captures(terms, lambda, slots, budget)?;
        let info = ValueInfo::closure(captures.iter().map(|(_, value)| value));
        if info.depth > MAX_DEPTH {
            return Err(terms[lambda.body].error(budget.limit(LimitReason::Depth)));
        }
        Ok(Self {
            info,
            lambda,
            captures,
        })
    }

    fn call_with(
        &self,
        terms: &BoundCode,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Value, Error> {
        for v in args.as_ref() {
            budget
                .charge(v)
                .map_err(|k| terms[self.lambda.body].error(k))?;
        }
        self.invoke(terms, args, budget, host, 0)
    }

    fn invoke(
        &self,
        terms: &BoundCode,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let t = &terms[self.lambda.body];
        if args.as_ref().len() != self.lambda.arity {
            return Err(t.error(Kind::Arity));
        }
        // Billing uses the full definition layout, including unused inputs.
        budget
            .spend(terms.locals + terms.layout.arity)
            .map_err(|kind| t.error(kind))?;
        let mut slots = vec![Value::Null; terms.slot_count()];
        for (i, v) in &self.captures {
            slots[*i] = v.clone();
        }
        for (i, v) in args.into_iter().enumerate() {
            slots[self.lambda.slot + i] = v;
        }
        run(terms, self.lambda.body, &mut slots, budget, host, depth + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn stored_closure_keeps_only_referenced_values() {
        let p = parse("@1 as @unused; x=>if(@x,@1000,null)")
            .unwrap()
            .bind_row(&vec![""; 1000], &[])
            .unwrap();
        let mut inputs = vec![Value::Null; 1001];
        inputs[1] = Value::Text("unused".into());
        inputs[1000] = Value::Int(7);
        let c = p.capture(&inputs).unwrap();
        assert_eq!(c.frame.captures.len(), 1);
        assert_eq!(c.call(Value::Bool(true)), Ok(Value::Int(7)));
        assert_eq!(c.call(Value::Bool(false)), Ok(Value::Null));
    }
    #[test]
    fn a_cached_capture_walk_replays_each_limit_at_its_original_term() {
        let source = "x=>[@x,@甲,@乙]";
        let expr = parse(source).unwrap();
        let inputs = [Value::Int(1), Value::Int(2)];
        let warm = expr.bind(&["甲", "乙"]).unwrap();
        assert!(warm.code.layout.captures[0].get().is_none());
        warm.capture(&inputs).unwrap();
        let plan = warm.code.layout.captures[0].get().unwrap();
        assert_eq!(plan.visits, 4);
        assert_eq!(&*plan.slots, &[1, 2]);
        let optimized = warm.optimized();
        assert!(std::ptr::eq(
            plan,
            optimized.code.layout.captures[0].get().unwrap()
        ));
        // Two input charges, one lambda, then list, last item to first,
        // and finally one charge for each non-null capture.
        for (quota, token) in [
            (3, "["),
            (4, "@乙"),
            (5, "@甲"),
            (6, "@x"),
            (7, "["),
            (8, "["),
        ] {
            let start = source.find(token).unwrap();
            let cold = expr.bind(&["甲", "乙"]).unwrap();
            for p in [&cold, &warm, &optimized] {
                let mut state = EvalState::new(quota);
                let error = p.eval_in(&inputs, &mut no_host, &mut state).unwrap_err();
                assert_eq!(
                    error,
                    Error {
                        kind: Kind::Limit,
                        span: start..start + token.len()
                    }
                );
            }
        }
        for (args, quota) in [(inputs, 9), ([Value::Null, Value::Null], 7)] {
            let mut state = EvalState::new(quota);
            let Some(Value::Lambda(f)) =
                warm.eval_in(&args, &mut no_host, &mut state).unwrap()
            else {
                unreachable!()
            };
            assert_eq!(state.remaining, 0);
            let [a, b] = args;
            assert_eq!(
                f.call(vec![Value::Null]),
                Ok(Value::List([Value::Null, a, b].into()))
            );
        }
    }
}
