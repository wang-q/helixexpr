//! Expressions with UTF-8 byte ranges and reusable positional bindings.
//!
//! Bind with `as @name` and read with `@name`. Pass input names
//! without the prefix to [Expression::bind] in the order used by [Program::eval].
//!
//! ```
//! use helixexpr::{parse, Value::Int};
//! let tree = parse("[['x',@start]] as @row; reduce([2,3],@row:x,(s,x)=>@s+@x)").unwrap();
//! let program = tree.bind(&["start"]).unwrap();
//! assert_eq!(program.eval(&[Int(10)]), Ok(Int(15)));
//! ```
#![forbid(unsafe_code)]
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

// Keep the lookup as a match and enumerate the same names in tests only.
macro_rules! function_arities {
    ($(#[$doc:meta])* pub fn $lookup:ident {
        $($($name:literal)|+ => $range:expr,)+
    }) => {
        $(#[$doc])*
        pub fn $lookup(name: &str) -> Option<std::ops::RangeInclusive<usize>> {
            match name {
                $($($name)|+ => Some($range),)+
                _ => None,
            }
        }

        #[cfg(test)]
        pub(super) const FUNCTION_NAMES: &[&str] = &[$($($name,)+)+];
    };
}

pub mod ast;
mod diagnostic;
mod format;
mod function;
mod higher_order;
mod inspect;
mod parser;
mod session;
pub mod standard;
mod transform;
mod value;
use diagnostic::EvalState;
pub use diagnostic::{CallFrame, Callback, DetailedError, LimitReason};
pub use function::{Closure, Function};
pub use inspect::{Reference, ReferenceKind};
pub use parser::{
    ParseCache, builtin_arity, parse, parse_with_functions, parse_with_registry,
};
pub use session::Session;
pub use value::Value;
pub use value::Value as Number;

/// Diagnostic category shared by the parser, evaluator and host callbacks.
/// The core uses floating-point results for division by zero. Hosts may
/// report [Self::DivisionByZero] or [Self::NonFinite] themselves.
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

/// The first failure and its location in the source that raised it.
/// A [Function] supplied by another program can report a span in its own
/// definition. Keep that source when reporting errors across programs.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: Kind,
    /// Zero-based UTF-8 byte range, excluding the end. May be empty at EOF.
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
    Field(Id, String),
    Call(String, Vec<Id>),
    Host(String, Vec<Id>),
    Format(Vec<Id>, usize),
    Lambda(usize, usize, Id),
}

/// Shared by programs and escaping functions, including the definition label.
#[derive(Clone, Debug, Default)]
struct Code {
    source_id: Option<Arc<str>>,
    nodes: Vec<Term>,
}

impl std::ops::Deref for Code {
    type Target = [Term];

    fn deref(&self) -> &[Term] {
        &self.nodes
    }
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

    // Borrowing a slot skips the value copy, but still evaluates the reference.
    fn enter(&self, depth: usize, budget: &mut EvalState) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(self.error(budget.limit(LimitReason::Depth)));
        }
        budget.spend(1).map_err(|kind| self.error(kind))
    }
}

/// A parsed expression with checked calls. Bind it to an input layout with
/// [Self::bind] or [Self::bind_row], or start a [Session] for ordered rows.
#[derive(Clone, Debug)]
pub struct Expression<'s> {
    terms: Arc<Code>,
    steps: Vec<Id>,
    persistent: Vec<(Id, &'s str, Range<usize>)>,
    result: Id,
    locals: usize,
    source: &'s str,
}

/// A reusable expression bound to a fixed input layout. Each evaluation
/// starts with fresh locals and a new work budget.
#[derive(Clone, Debug)]
pub struct Program<'s> {
    expr: Expression<'s>,
    arity: usize,
    used: Vec<usize>,
    row_width: Option<usize>,
}

impl<'s> Expression<'s> {
    fn source_span(&self) -> Range<usize> {
        0..self.source.len()
    }

    fn root_mask(&self) -> Vec<bool> {
        let mut roots = vec![false; self.terms.len()];
        for &id in &self.steps {
            roots[id] = true;
        }
        roots[self.result] = true;
        roots
    }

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
            span: self.source_span(),
        };
        let arity = width.checked_add(offset + extra.len()).ok_or_else(limit)?;
        let mut expr = self.clone();
        let mut used = Vec::new();
        used.try_reserve_exact(arity).map_err(|_| limit())?;
        used.resize(arity, false);
        for term in &mut Arc::make_mut(&mut expr.terms).nodes {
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

fn charge_value(
    v: &Value,
    depth: usize,
    budget: &mut usize,
    retained: bool,
) -> Result<(), LimitReason> {
    if depth > MAX_DEPTH {
        return Err(LimitReason::Depth);
    }
    let cost = match v {
        Value::List(items) => {
            for item in items {
                charge_value(item, depth + 1, budget, retained)?;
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
                return Err(LimitReason::Depth);
            }
            1
        }
        Value::Text(s) => s.len() + 1,
        _ => 1,
    };
    *budget = budget.checked_sub(cost).ok_or(if retained {
        LimitReason::Retained
    } else {
        LimitReason::Work
    })?;
    Ok(())
}

/// Implements registered calls, including calls made by incoming [Function]
/// values. The evaluator supplies the call site for errors returned here.
pub type Host<'a> = dyn FnMut(&str, &[Value]) -> Result<Value, Kind> + 'a;

fn no_host(_: &str, _: &[Value]) -> Result<Value, Kind> {
    Err(Kind::UnknownName)
}

const LIMIT: usize = 1_000_000;
const MAX_DEPTH: usize = 96;

impl Program<'_> {
    /// Sorted, distinct input slots referenced by any branch of the program.
    /// Keep the full input length and pass Null for unused slots.
    pub fn input_indices(&self) -> &[usize] {
        &self.used
    }

    /// Fold successful constant scalar calls whose recorded cost is sufficient
    /// to replay them. Keep failures and budget-dependent checks lazy.
    pub fn optimized(&self) -> Self {
        let mut copy = self.clone();
        let terms = &mut copy.expr.terms;
        for i in 0..terms.len() {
            let mut budget = EvalState::new(LIMIT);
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
                let cost = LIMIT - budget.remaining;
                // Precision and capture expansion can require more work up
                // front than is ultimately charged. Cache only if the call
                // also succeeds with the smallest budget that would reuse it.
                if matches!(name.as_str(), "fmt" | "regex_replace") {
                    let mut remaining = EvalState::new(cost);
                    if evaluate(terms, i, &mut [], &mut remaining, &mut no_host).is_err()
                    {
                        continue;
                    }
                }
                Arc::make_mut(terms).nodes[i].folded = Some((v, cost));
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

    fn eval_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        state: &mut EvalState,
    ) -> Result<Value, Error> {
        let mut slots = self.prepare(inputs, host, state)?;
        evaluate(&self.expr.terms, self.expr.result, &mut slots, state, host)
    }

    fn prepare<'a>(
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

    fn prepare_with<'a>(
        &self,
        input: impl Fn(usize) -> &'a Value,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Cow<'a, Value>>, Error> {
        let e = &self.expr;
        let mut slots = vec![Cow::Owned(Value::Null); e.locals + self.arity];
        for &i in &self.used {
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
fn run(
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
            return value::format_args(args, captures, budget).map_err(|k| t.error(k));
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
        let list = match row {
            List(xs) => xs,
            Null if name == "nth" => return Ok(Null),
            _ => return Err(t.error(Kind::Type)),
        };
        let selected = match value::item(list, &i) {
            Ok(v) => v,
            Err(Kind::Bounds) if name == "nth" => return Ok(Null),
            Err(kind) => return Err(t.error(kind)),
        };
        budget.charge(selected).map_err(|kind| t.error(kind))?;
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
        "map" | "filter" | "sort_by" | "partition" | "take_while" | "filter_index"
        | "flat_map" | "group_by" | "reduce" | "scan" | "any" | "all" => {
            let input = arg(0)?;
            let binary = matches!(name, "reduce" | "scan");
            let acc = if binary { arg(1)? } else { Null };
            // Only arrays need a callable value. A direct lambda has
            // no work here, but other arguments can bind, print or fail.
            let last = args.len() - 1;
            let dynamic = if matches!(terms[args[last]].node, Node::Lambda(..)) {
                None
            } else {
                Some(arg(last)?)
            };
            let List(items) = input else {
                return match input {
                    Null if name == "reduce" => Ok(acc),
                    Null => Ok(Null),
                    _ => Err(t.error(Kind::Type)),
                };
            };
            use higher_order::{Call, Callable};
            let function = if let Some(f) = dynamic {
                Callable::Stored(callback(if binary { 2 } else { 1 }, f)?)
            } else {
                let Node::Lambda(slot, _, body) = terms[args[last]].node else {
                    unreachable!()
                };
                Callable::Local { slot, body }
            };
            Call {
                terms,
                site: t,
                name,
                function,
                depth,
            }
            .apply(items, acc, slots, budget, host)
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

/// Evaluate one table row, inferring only referenced fields.
/// With `None` the field count determines the width. With `Some(headers)`
/// binding uses the header count, then a different field count returns
/// [Kind::Arity]. For many rows of the same width, bind once with
/// [Expression::bind_row] and reuse [Program::eval_row].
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
    // Both row APIs blame the first recorded reference to the failing input.
    fn input_error(&self, index: usize, kind: Kind) -> Error {
        let slot = self.expr.locals + index;
        self.expr
            .terms
            .iter()
            .find(|t| matches!(t.node, Node::Slot(i) if i == slot))
            .expect("referenced input")
            .error(kind)
    }

    /// Supply exactly one field per header to a program bound with
    /// [Expression::bind_row] without extra inputs. Slot zero contains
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
        for &index in &self.used {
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

#[cfg(test)]
mod handbook;

// Keep each reported snippet location relative to its source document.
#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../README.md")]
    struct Readme;

    #[doc = include_str!("../docs/host/README.md")]
    struct GettingStarted;

    #[doc = include_str!("../docs/host/rows.md")]
    struct Rows;

    #[doc = include_str!("../docs/host/functions.md")]
    struct Functions;
}
