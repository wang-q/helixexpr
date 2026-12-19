//! Escaping lambdas share immutable code and own only their captured values.
use super::*;
use std::fmt;

#[derive(Clone)]
pub struct Function(Arc<Snapshot>);

struct Snapshot {
    terms: Arc<Vec<Term>>,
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

pub(super) fn captures(
    terms: &[Term],
    body: Id,
    slots: &[Cow<'_, Value>],
    budget: &mut usize,
) -> Result<Vec<(usize, Value)>, Error> {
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
            Node::Slot(i) => {
                keep.insert(*i);
            }
            Node::Call(_, args) | Node::Host(_, args) | Node::Format(args, _) => {
                todo.extend(args)
            }
            Node::Bind(_, child) | Node::Lambda(_, _, child) | Node::Field(child, _) => {
                todo.push(*child)
            }
            Node::Record(fields) => todo.extend(fields.iter().map(|(_, id)| *id)),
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

impl Function {
    pub(super) fn capture(
        terms: &Arc<Vec<Term>>,
        (slot, arity, body): (usize, usize, Id),
        slots: &[Cow<'_, Value>],
        budget: &mut usize,
    ) -> Result<Self, Error> {
        let captures = captures(terms, body, slots, budget)?;
        fn nested(v: &Value) -> usize {
            match v {
                Value::Lambda(f) => f.capture_depth(),
                Value::List(xs) => xs.iter().map(nested).max().unwrap_or(0),
                Value::Record(xs) => xs.values().map(nested).max().unwrap_or(0),
                _ => 0,
            }
        }
        let depth = 1 + captures.iter().map(|(_, v)| nested(v)).max().unwrap_or(0);
        if depth > MAX_DEPTH {
            return Err(terms[body].error(Kind::Limit));
        }
        Ok(Self(Arc::new(Snapshot {
            depth,
            terms: terms.clone(),
            slot,
            arity,
            body,
            width: slots.len(),
            captures,
        })))
    }

    pub(super) fn captured_values(&self) -> impl Iterator<Item = &Value> {
        self.0.captures.iter().map(|(_, v)| v)
    }

    pub(super) fn capture_depth(&self) -> usize {
        self.0.depth
    }

    pub fn arity(&self) -> usize {
        self.0.arity
    }

    pub fn call(&self, args: Vec<Value>) -> Result<Value, Error> {
        self.call_with(args, &mut no_host)
    }

    pub fn call_with(
        &self,
        args: Vec<Value>,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let mut budget = LIMIT;
        for v in &args {
            charge(v, 0, &mut budget).map_err(|k| self.0.terms[self.0.body].error(k))?;
        }
        self.invoke(args, &mut budget, host, 0)
    }

    pub(super) fn invoke(
        &self,
        args: Vec<Value>,
        budget: &mut usize,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let f = &*self.0;
        let t = &f.terms[f.body];
        if args.len() != f.arity {
            return Err(t.error(Kind::Arity));
        }
        *budget = budget
            .checked_sub(f.width)
            .ok_or_else(|| t.error(Kind::Limit))?;
        let mut slots = vec![Cow::Borrowed(&Value::Null); f.width];
        for (i, v) in &f.captures {
            slots[*i] = Cow::Borrowed(v);
        }
        for (i, v) in args.into_iter().enumerate() {
            slots[f.slot + i] = Cow::Owned(v);
        }
        run(&f.terms, f.body, &mut slots, budget, host, depth + 1)
    }
}
