//! Escaping lambdas share immutable code and own only their captured values.
use super::*;
use std::fmt;

/// A function value that owns its captures and shares its defining program's
/// code. It can outlive that program and be passed to other expressions.
#[derive(Clone)]
pub struct Function(Arc<Snapshot>);

struct Snapshot {
    terms: Arc<Vec<Term>>,
    frame: Frame,
}

/// A one-argument lambda that borrows its program and owns its captured values.
pub struct Closure<'a> {
    terms: &'a Arc<Vec<Term>>,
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
    budget: &mut usize,
) -> Result<Vec<(usize, Value)>, Error> {
    let parameters = slot..slot + arity;
    let mut keep = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![body];
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| terms[i].error(Kind::Limit))?;
        match &terms[i].node {
            Node::Slot(i) if !parameters.contains(i) => {
                keep.insert(*i);
            }
            Node::Call(_, args) | Node::Host(_, args) | Node::Format(args, _) => {
                todo.extend(args)
            }
            Node::Bind(_, child) | Node::Lambda(_, _, child) | Node::Field(child, _) => {
                todo.push(*child)
            }
            _ => {}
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
            charge(v, 0, budget).map_err(|k| terms[body].error(k))?;
            captured.push((i, v.clone()));
        }
    }
    Ok(captured)
}

impl Program<'_> {
    /// Capture a statically known unary lambda. For a dynamically selected
    /// function, evaluate the program and match [Value::Lambda] instead.
    pub fn capture(&self, inputs: &[Value]) -> Result<Closure<'_>, Error> {
        let (slots, mut budget) = self.prepare(inputs, &mut no_host)?;
        let t = &self.expr.terms[self.expr.result];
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
        self.frame.call_with(self.terms, [arg], host)
    }
}

impl Function {
    pub(super) fn capture(
        terms: &Arc<Vec<Term>>,
        lambda: (usize, usize, Id),
        slots: &[Cow<'_, Value>],
        budget: &mut usize,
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
        self.0.frame.call_with(&self.0.terms, args, host)
    }

    pub(super) fn invoke(
        &self,
        args: Vec<Value>,
        budget: &mut usize,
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
        budget: &mut usize,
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
            return Err(terms[body].error(Kind::Limit));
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
        terms: &Arc<Vec<Term>>,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let mut budget = LIMIT;
        for v in args.as_ref() {
            charge(v, 0, &mut budget).map_err(|k| terms[self.body].error(k))?;
        }
        self.invoke(terms, args, &mut budget, host, 0)
    }

    fn invoke(
        &self,
        terms: &Arc<Vec<Term>>,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        budget: &mut usize,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let t = &terms[self.body];
        if args.as_ref().len() != self.arity {
            return Err(t.error(Kind::Arity));
        }
        *budget = budget
            .checked_sub(self.width)
            .ok_or_else(|| t.error(Kind::Limit))?;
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
