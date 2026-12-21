//! Escaping lambdas share immutable code and own only their captured values.
use crate::{
    DetailedError, Error, EvaluationReason, Host, Kind, LimitReason, Program, Value,
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    eval::{no_host, run},
    program::{Code, Id, Node, Term},
};
use std::{borrow::Cow, fmt, sync::Arc};

/// A function value that owns its captures and shares its defining program's
/// code. It can outlive that program and be passed to other expressions.
#[derive(Clone)]
pub struct Function(Arc<Snapshot>);

struct Snapshot {
    terms: Arc<Code>,
    frame: Frame,
}

/// A one-argument lambda that borrows its program and owns its captured values.
pub struct Closure<'a> {
    terms: &'a Arc<Code>,
    frame: Frame,
}

struct Frame {
    slot: usize,
    arity: usize,
    body: Id,
    width: usize,
    depth: usize,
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

fn captures(
    terms: &[Term],
    (slot, arity, body): (usize, usize, Id),
    slots: &[Cow<'_, Value>],
    budget: &mut EvalState,
) -> Result<Vec<(usize, Value)>, Error> {
    let parameters = slot..slot + arity;
    let mut keep = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![body];
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        budget.spend(1).map_err(|kind| terms[i].error(kind))?;
        let node = &terms[i].node;
        if let Node::Slot(i) = node
            && !parameters.contains(i)
        {
            keep.insert(*i);
        }
        if let Some(children) = node.children() {
            todo.extend(children);
        }
    }
    // Direct calls reuse slots. Bindings and nested parameters are assigned
    // inside the body, so a previous invocation's values are never captures.
    // A reference can be visited before its declaration.
    for i in seen {
        match terms[i].node {
            Node::Bind(slot, _) => {
                keep.remove(&slot);
            }
            Node::Lambda(slot, arity, _) => {
                for param in slot..slot + arity {
                    keep.remove(&param);
                }
            }
            _ => {}
        }
    }
    let mut captured = Vec::new();
    for i in keep {
        let v = slots[i].as_ref();
        if !matches!(v, Value::Null) {
            budget.charge(v).map_err(|k| terms[body].error(k))?;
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
        let t = self.expr.last_term();
        if !self.returns_value() {
            return Err(t.error(Kind::Type));
        }
        let mut budget = EvalState::new(LIMIT);
        let slots = self.eval_statements(inputs, &mut no_host, &mut budget)?;
        let Node::Lambda(slot, 1, body) = t.node else {
            return Err(t.error(Kind::Type));
        };
        // This path bypasses run(), which charges the lambda node for eval().
        t.enter(0, &mut budget)?;
        let terms = &self.expr.terms;
        let frame = Frame::capture(terms, (slot, 1, body), &slots, &mut budget)?;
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
        terms: &Arc<Code>,
        lambda: (usize, usize, Id),
        slots: &[Cow<'_, Value>],
        budget: &mut EvalState,
    ) -> Result<Self, Error> {
        let frame = Frame::capture(terms, lambda, slots, budget)?;
        Ok(Self(Arc::new(Snapshot {
            terms: terms.clone(),
            frame,
        })))
    }

    pub(super) fn captured_values(&self) -> impl Iterator<Item = &Value> {
        self.0.frame.captures.iter().map(|(_, v)| v)
    }

    pub(super) fn capture_depth(&self) -> usize {
        self.0.frame.depth
    }

    pub fn arity(&self) -> usize {
        self.0.frame.arity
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

    pub(super) fn code(&self) -> &Code {
        &self.0.terms
    }

    pub(super) fn invoke(
        &self,
        args: Vec<Value>,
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
        terms: &[Term],
        (slot, arity, body): (usize, usize, Id),
        slots: &[Cow<'_, Value>],
        budget: &mut EvalState,
    ) -> Result<Self, Error> {
        let captures = captures(terms, (slot, arity, body), slots, budget)?;
        fn nested(v: &Value) -> usize {
            match v {
                Value::Lambda(f) => f.capture_depth(),
                Value::List(xs) => xs.iter().map(nested).max().unwrap_or(0),
                _ => 0,
            }
        }
        let depth = 1 + captures.iter().map(|(_, v)| nested(v)).max().unwrap_or(0);
        if depth > MAX_DEPTH {
            return Err(terms[body].error(budget.limit(LimitReason::Depth)));
        }
        Ok(Self {
            depth,
            slot,
            arity,
            body,
            width: slots.len(),
            captures,
        })
    }

    fn call_with(
        &self,
        terms: &Arc<Code>,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Value, Error> {
        for v in args.as_ref() {
            budget.charge(v).map_err(|k| terms[self.body].error(k))?;
        }
        self.invoke(terms, args, budget, host, 0)
    }

    fn invoke(
        &self,
        terms: &Arc<Code>,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let t = &terms[self.body];
        if args.as_ref().len() != self.arity {
            return Err(t.error(Kind::Arity));
        }
        budget.spend(self.width).map_err(|kind| t.error(kind))?;
        let mut slots = vec![Cow::Borrowed(&Value::Null); self.width];
        for (i, v) in &self.captures {
            slots[*i] = Cow::Borrowed(v);
        }
        for (i, v) in args.into_iter().enumerate() {
            slots[self.slot + i] = Cow::Owned(v);
        }
        run(terms, self.body, &mut slots, budget, host, depth + 1)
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
}
