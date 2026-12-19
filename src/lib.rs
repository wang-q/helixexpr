//! Expressions with UTF-8 byte ranges and reusable positional bindings.
//!
//! Bind with `as @name` and read with `@name`. Pass input names
//! without the prefix to [Expression::bind] in the order used by [Program::eval].
//!
//! ```
//! use helix_expr::{parse, Value::Int};
//! let tree = parse("{x:@start} as @row; reduce([2,3],@row:x,(s,x)=>@s+@x)").unwrap();
//! let program = tree.bind(&["start"]).unwrap();
//! assert_eq!(program.eval(&[Int(10)]), Ok(Int(15)));
//! ```
#![forbid(unsafe_code)]
use std::borrow::Cow;
use std::sync::Arc;
mod function;
pub use function::Function;
use std::ops::Range;
pub mod ast;
mod format;
mod parser;
mod session;
pub use session::Session;
pub mod standard;
mod transform;
mod value;
pub use parser::{
    ParseCache, builtin_arity, parse, parse_with_functions, parse_with_registry,
};
pub use value::Value;
pub use value::Value as Number;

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
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: Kind,
    pub span: Range<usize>,
}

type Id = usize;
#[derive(Clone, Debug)]
enum Node {
    Literal(Value),
    Name(String),
    QuotedColumn(String),
    Column(usize),
    Slot(usize),
    Bind(usize, Id),
    Record(Vec<(String, Id)>),
    Field(Id, String),
    Call(String, Vec<Id>),
    Host(String, Vec<Id>),
    Format(Vec<Id>, usize),
    Lambda(usize, usize, Id),
}

#[derive(Clone, Debug)]
struct Term {
    node: Node,
    span: Range<usize>,
    depth: usize,
    folded: Option<(Value, usize)>,
    pattern: Option<Box<transform::Pattern>>,
}
impl Term {
    fn error(&self, kind: Kind) -> Error {
        Error {
            kind,
            span: self.span.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Expression<'s> {
    terms: Arc<Vec<Term>>,
    steps: Vec<Id>,
    persistent: Vec<(Id, &'s str, Range<usize>)>,
    result: Id,
    locals: usize,
    len: usize,
}

#[derive(Clone, Debug)]
pub struct Program<'s> {
    expr: Expression<'s>,
    arity: usize,
    used: Vec<usize>,
    row_width: Option<usize>,
}

impl<'s> Expression<'s> {
    /// Resolve all input names, including references in unselected branches.
    pub fn bind(&self, names: &[&str]) -> Result<Program<'s>, Error> {
        self.resolve(None, 0, names, false)
    }

    /// Evaluate with the original row at slot zero, followed by the columns
    /// in header order and then extra host inputs such as the file name.
    pub fn bind_row(
        &self,
        headers: &[&str],
        extra: &[&str],
    ) -> Result<Program<'s>, Error> {
        self.resolve(Some(headers), headers.len(), extra, false)
    }

    fn resolve(
        &self,
        headers: Option<&[&str]>,
        width: usize,
        extra: &[&str],
        session: bool,
    ) -> Result<Program<'s>, Error> {
        let offset = usize::from(headers.is_some());
        let columns = headers.unwrap_or_default();
        let columns = &columns[..columns.len().min(width)];
        let limit = || Error {
            kind: Kind::Limit,
            span: 0..self.len,
        };
        let arity = width.checked_add(offset + extra.len()).ok_or_else(limit)?;
        let mut expr = self.clone();
        let mut used = Vec::new();
        used.try_reserve_exact(arity).map_err(|_| limit())?;
        used.resize(arity, false);
        for term in Arc::make_mut(&mut expr.terms) {
            let slot = match term.node {
                Node::QuotedColumn(ref name) => {
                    offset
                        + headers
                            .map_or(extra, |_| columns)
                            .iter()
                            .position(|&n| n == name)
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Name(ref name) if session && name.starts_with("__") => {
                    offset
                        + width
                        + extra
                            .iter()
                            .position(|&n| n == name)
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Name(ref name) => {
                    offset
                        + columns
                            .iter()
                            .position(|&n| n == name)
                            .or_else(|| {
                                extra.iter().position(|&n| n == name).map(|i| width + i)
                            })
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Column(i) if headers.is_some() && i <= width => i,
                Node::Column(_) => return Err(term.error(Kind::Bounds)),
                _ => continue,
            };
            used[slot] = true;
            term.node = Node::Slot(expr.locals + slot);
        }
        Ok(Program {
            expr,
            arity,
            row_width: headers.filter(|_| extra.is_empty()).map(|_| width),
            used: used
                .iter()
                .enumerate()
                .filter_map(|(i, &yes)| yes.then_some(i))
                .collect(),
        })
    }
}

fn charge(v: &Value, depth: usize, budget: &mut usize) -> Result<(), Kind> {
    charge_value(v, depth, budget, false)
}

fn charge_value(
    v: &Value,
    depth: usize,
    budget: &mut usize,
    retained: bool,
) -> Result<(), Kind> {
    if depth > MAX_DEPTH {
        return Err(Kind::Limit);
    }
    let cost = match v {
        Value::List(items) => {
            for item in items {
                charge_value(item, depth + 1, budget, retained)?;
            }
            1
        }
        Value::Record(fields) => {
            for (key, value) in fields {
                *budget = budget.checked_sub(key.len()).ok_or(Kind::Limit)?;
                charge_value(value, depth + 1, budget, retained)?;
            }
            1
        }
        Value::Lambda(f) => {
            if retained {
                for v in f.captured_values() {
                    charge_value(v, depth + 1, budget, true)?;
                }
            }
            if depth + f.capture_depth() > MAX_DEPTH {
                return Err(Kind::Limit);
            }
            1
        }
        Value::Text(s) => s.len() + 1,
        _ => 1,
    };
    *budget = budget.checked_sub(cost).ok_or(Kind::Limit)?;
    Ok(())
}

pub type Host<'a> = dyn FnMut(&str, &[Value]) -> Result<Value, Kind> + 'a;

fn no_host(_: &str, _: &[Value]) -> Result<Value, Kind> {
    Err(Kind::UnknownName)
}

const LIMIT: usize = 1_000_000;
const MAX_DEPTH: usize = 96;

/// A stored one-argument lambda with an immutable snapshot of the defining row.
pub struct Closure<'a> {
    terms: &'a Arc<Vec<Term>>,
    slot: usize,
    body: Id,
    slot_count: usize,
    slots: Vec<(usize, Value)>,
}
impl Closure<'_> {
    pub fn call(&self, arg: Value) -> Result<Value, Error> {
        self.call_with(arg, &mut no_host)
    }

    pub fn call_with(&self, arg: Value, host: &mut Host<'_>) -> Result<Value, Error> {
        let mut slots = vec![Cow::Borrowed(&Value::Null); self.slot_count];
        for (index, value) in &self.slots {
            slots[*index] = Cow::Borrowed(value);
        }
        slots[self.slot] = Cow::Owned(arg);
        let mut budget = LIMIT;
        evaluate(self.terms, self.body, &mut slots, &mut budget, host)
    }
}

impl Program<'_> {
    /// Sorted, distinct input slots referenced by any branch of the program.
    /// Keep the full input length and pass Null for unused slots.
    pub fn input_indices(&self) -> &[usize] {
        &self.used
    }

    /// Fold only successful constant scalar calls. Keep failing operations lazy.
    pub fn optimized(&self) -> Self {
        let mut copy = self.clone();
        let terms = &mut copy.expr.terms;
        for i in 0..terms.len() {
            let mut budget = LIMIT;
            if let Node::Call(name, args) = &terms[i].node
                && !matches!(
                    name.as_str(),
                    "list" | "map" | "filter" | "sort_by" | "range" | "split"
                )
                && args.iter().all(|&a| {
                    matches!(terms[a].node, Node::Literal(_))
                        || terms[a].folded.is_some()
                })
                && let Ok(v) = evaluate(terms, i, &mut [], &mut budget, &mut no_host)
            {
                Arc::make_mut(terms)[i].folded = Some((v, LIMIT - budget));
            }
        }
        copy
    }

    pub fn eval(&self, inputs: &[Value]) -> Result<Value, Error> {
        self.eval_with(inputs, &mut no_host)
    }

    pub fn eval_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let (mut slots, mut budget) = self.prepare(inputs, host)?;
        evaluate(
            &self.expr.terms,
            self.expr.result,
            &mut slots,
            &mut budget,
            host,
        )
    }

    pub fn capture(&self, inputs: &[Value]) -> Result<Closure<'_>, Error> {
        let (slots, mut budget) = self.prepare(inputs, &mut no_host)?;
        let t = &self.expr.terms[self.expr.result];
        let Node::Lambda(slot, 1, body) = t.node else {
            return Err(t.error(Kind::Type));
        };
        let captures = function::captures(&self.expr.terms, body, &slots, &mut budget)?;
        Ok(Closure {
            terms: &self.expr.terms,
            slot,
            body,
            slot_count: slots.len(),
            slots: captures,
        })
    }

    fn prepare<'a>(
        &self,
        inputs: &'a [Value],
        host: &mut Host<'_>,
    ) -> Result<(Vec<Cow<'a, Value>>, usize), Error> {
        let e = &self.expr;
        if inputs.len() != self.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: 0..e.len,
            });
        }
        self.prepare_with(|i| &inputs[i], host)
    }

    fn prepare_with<'a>(
        &self,
        input: impl Fn(usize) -> &'a Value,
        host: &mut Host<'_>,
    ) -> Result<(Vec<Cow<'a, Value>>, usize), Error> {
        let e = &self.expr;
        let mut slots = vec![Cow::Owned(Value::Null); e.locals + self.arity];
        let mut budget = LIMIT;
        for &i in &self.used {
            let input = input(i);
            charge(input, 0, &mut budget)
                .map_err(|kind| self.expr.terms[e.result].error(kind))?;
            slots[e.locals + i] = Cow::Borrowed(input);
        }

        for &root in &e.steps {
            match e.terms[root].node {
                Node::Lambda(..) => {}
                // A discarded binding needs no second copy of its value.
                Node::Bind(slot, child) => {
                    slots[slot] = Cow::Owned(evaluate(
                        &e.terms,
                        child,
                        &mut slots,
                        &mut budget,
                        host,
                    )?);
                }
                _ => {
                    evaluate(&e.terms, root, &mut slots, &mut budget, host)?;
                }
            }
        }
        Ok((slots, budget))
    }
}

fn evaluate(
    terms: &Arc<Vec<Term>>,
    id: Id,
    slots: &mut [Cow<'_, Value>],
    budget: &mut usize,
    host: &mut Host<'_>,
) -> Result<Value, Error> {
    run(terms, id, slots, budget, host, 0)
}

fn run(
    terms: &Arc<Vec<Term>>,
    id: Id,
    slots: &mut [Cow<'_, Value>],
    budget: &mut usize,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    use Value::*;
    let t = &terms[id];
    if depth > MAX_DEPTH {
        return Err(t.error(Kind::Limit));
    }
    // Replay the subtree when either limit could fail inside a folded call.
    if let Some((v, cost)) = &t.folded
        && *budget >= *cost
        && depth + t.depth <= MAX_DEPTH
    {
        *budget -= *cost;
        return Ok(v.clone());
    }
    *budget = budget.checked_sub(1).ok_or_else(|| t.error(Kind::Limit))?;
    let (name, args) = match &t.node {
        Node::Literal(v) => return Ok(v.clone()),
        Node::Bind(slot, child) => {
            let value = run(terms, *child, slots, budget, host, depth + 1)?;
            charge(&value, 0, budget).map_err(|k| t.error(k))?;
            slots[*slot] = Cow::Owned(value.clone());
            return Ok(value);
        }
        Node::Slot(i) => {
            let v = slots[*i].as_ref();
            charge(v, 0, budget).map_err(|kind| t.error(kind))?;
            return Ok(v.clone());
        }
        Node::Record(fields) => {
            let mut row = std::collections::BTreeMap::new();
            for (key, child) in fields {
                *budget = budget
                    .checked_sub(key.len())
                    .ok_or_else(|| t.error(Kind::Limit))?;
                row.insert(
                    key.to_owned(),
                    run(terms, *child, slots, budget, host, depth + 1)?,
                );
            }
            return Ok(Record(row));
        }
        Node::Field(base, key) => {
            // Read bound rows in place, including the parameter of sort_by.
            if let Node::Slot(slot) = terms[*base].node {
                *budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| terms[*base].error(Kind::Limit))?;
                let Record(row) = slots[slot].as_ref() else {
                    return Err(t.error(Kind::Type));
                };
                let v = row.get(key).ok_or_else(|| t.error(Kind::UnknownName))?;
                charge(v, 0, budget).map_err(|k| t.error(k))?;
                return Ok(v.clone());
            }
            let Record(mut row) = run(terms, *base, slots, budget, host, depth + 1)?
            else {
                return Err(t.error(Kind::Type));
            };
            return row.remove(key).ok_or_else(|| t.error(Kind::UnknownName));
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
            return value::format_args(args, captures, budget).map_err(|k| t.error(k));
        }
        Node::Host(name, args) => {
            let values = args
                .iter()
                .map(|&i| run(terms, i, slots, budget, host, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            let result = host(name, &values).map_err(|kind| t.error(kind))?;
            charge(&result, 0, budget).map_err(|kind| t.error(kind))?;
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
    // A row lookup should copy one value, not the entire column per row.
    if matches!(name, "item" | "nth")
        && let Node::Slot(slot) = terms[args[0]].node
    {
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| terms[args[0]].error(Kind::Limit))?;
        let i = run(terms, args[1], slots, budget, host, depth + 1)?;
        let list = match slots[slot].as_ref() {
            List(xs) => xs,
            Null if name == "nth" => return Ok(Null),
            _ => return Err(t.error(Kind::Type)),
        };
        let selected = match value::item(list, &i) {
            Ok(v) => v,
            Err(Kind::Bounds) if name == "nth" => return Ok(Null),
            Err(kind) => return Err(t.error(kind)),
        };
        charge(selected, 0, budget).map_err(|kind| t.error(kind))?;
        return Ok(selected.clone());
    }
    let mut arg = |i: usize| run(terms, args[i], slots, budget, host, depth + 1);
    let callback = |n: usize, v: Value| -> Result<Function, Error> {
        let Lambda(f) = v else {
            return Err(t.error(Kind::Type));
        };
        if f.arity() != n {
            return Err(t.error(Kind::Arity));
        }
        Ok(f)
    };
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
                let f = callback(args.len() - 1, arg(0)?)?;
                for i in 1 + values.len()..args.len() {
                    values.push(arg(i)?);
                }
                return f.invoke(values, budget, host, depth);
            };
            let values = (1..args.len())
                .map(&mut arg)
                .collect::<Result<Vec<_>, _>>()?;
            for (i, v) in values.into_iter().enumerate() {
                slots[slot + i] = Cow::Owned(v);
            }
            run(terms, body, slots, budget, host, depth + 1)
        }
        "map" | "filter" | "sort_by" | "partition" | "take_while" | "filter_index"
        | "flat_map" | "reduce" => {
            let input = arg(0)?;
            if !matches!(input, List(_) | Null) {
                return Err(t.error(Kind::Type));
            }
            let mut acc = if name == "reduce" { arg(1)? } else { Null };
            let List(items) = input else {
                // Null skips callback validation and invocation, but the
                // argument still produces bindings, host calls and errors.
                // A direct lambda has no work until its body is invoked.
                let last = args.len() - 1;
                if !matches!(terms[args[last]].node, Node::Lambda(..)) {
                    arg(last)?;
                }
                return Ok(acc);
            };
            if name == "reduce" {
                let Node::Lambda(slot, _, body) = terms[args[2]].node else {
                    let f = callback(2, arg(2)?)?;
                    for item in items {
                        acc = f.invoke(vec![acc, item], budget, host, depth)?;
                    }
                    return Ok(acc);
                };
                for item in items {
                    slots[slot] = Cow::Owned(acc);
                    slots[slot + 1] = Cow::Owned(item);
                    acc = run(terms, body, slots, budget, host, depth + 1)?;
                }
                return Ok(acc);
            }
            let dynamic = if matches!(terms[args[1]].node, Node::Lambda(..)) {
                None
            } else {
                Some(callback(1, arg(1)?)?)
            };
            let mut out = Vec::new();
            let mut keyed: Vec<(Value, Value)> = Vec::new();
            let mut rejected = Vec::new();
            for (index, v) in items.into_iter().enumerate() {
                let (result, original) = if let Some(f) = &dynamic {
                    charge(&v, 0, budget).map_err(|k| t.error(k))?;
                    (f.invoke(vec![v.clone()], budget, host, depth)?, v)
                } else {
                    let Node::Lambda(slot, _, body) = terms[args[1]].node else {
                        unreachable!()
                    };
                    slots[slot] = Cow::Owned(v);
                    let result = run(terms, body, slots, budget, host, depth + 1)?;
                    (
                        result,
                        std::mem::replace(&mut slots[slot], Cow::Owned(Null))
                            .into_owned(),
                    )
                };
                match name {
                    "sort_by" => {
                        result.check_key().map_err(|k| t.error(k))?;
                        keyed.push((result, original));
                    }
                    "map" => out.push(result),
                    "flat_map" => match result {
                        List(items) => out.extend(items),
                        other => out.push(other),
                    },
                    // tva partition accepts only literal true in the first group.
                    "partition" if result != Bool(true) => rejected.push(original),
                    "partition" => out.push(original),
                    "filter_index" if value::truthy(&result) => {
                        out.push(Int(index as i64))
                    }
                    "filter_index" => {}
                    _ if value::truthy(&result) => out.push(original),
                    "take_while" => break,
                    _ => {}
                }
            }
            if name == "partition" {
                return Ok(List(vec![List(out), List(rejected)]));
            }
            if name == "sort_by" {
                // Each key was validated once before sorting.
                keyed.sort_by(|a, b| a.0.key_order(&b.0));
                out.extend(keyed.into_iter().map(|(_, v)| v));
            }
            Ok(List(out))
        }
        _ => {
            let values = (0..args.len())
                .map(|i| {
                    if matches!(name, "min" | "max")
                        && matches!(terms[args[i]].node, Node::Lambda(..))
                    {
                        Ok(Null)
                    } else {
                        arg(i)
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;
            if matches!(name, "regex_match" | "regex_extract" | "regex_replace") {
                return transform::pattern(name, &values, budget, t.pattern.as_deref())
                    .map_err(|k| t.error(k));
            }
            if name == "fmt" {
                return value::format_args(&values, &[], budget).map_err(|k| t.error(k));
            }
            value::apply(name, values, budget).map_err(|k| t.error(k))
        }
    }
}

/// Evaluate one table row, inferring only referenced fields. For many rows
/// bind once with [Expression::bind_row] and reuse [Program::eval_row].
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
    /// Supply fields in header order to a program bound with bind_row
    /// without extra host inputs. Slot zero contains the tab-joined row.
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
                span: 0..self.expr.len,
            });
        }
        let mut inputs = vec![Value::Null; self.arity];
        for &index in &self.used {
            inputs[index] = if index == 0 {
                Value::Text(fields.join("\t"))
            } else {
                Value::parse_field(fields[index - 1]).map_err(|kind| {
                    let slot = self.expr.locals + index;
                    self.expr
                        .terms
                        .iter()
                        .find(|t| matches!(t.node, Node::Slot(i) if i == slot))
                        .expect("referenced input")
                        .error(kind)
                })?
            };
        }
        self.eval_with(&inputs, host)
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
        assert_eq!(c.slots.len(), 1);
        assert_eq!(c.call(Value::Bool(true)), Ok(Value::Int(7)));
        assert_eq!(c.call(Value::Bool(false)), Ok(Value::Null));
    }
}
