//! Escaping lambdas share immutable code and own only their captured values.
use crate::{
    DetailedError, Error, EvaluationReason, Host, Kind, LimitReason, Program, Value,
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    eval::{no_host, run, unpack},
    program::{BoundCode, Lambda, ListParam, Node, Parameters},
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

/// A unary function that borrows its program and owns its captured values.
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

#[derive(Clone, Copy)]
pub(super) struct Parameter<'a> {
    pub slot: usize,
    pub list: Option<&'a ListParam>,
}

impl Parameter<'_> {
    pub fn bind(
        self,
        value: Value,
        slots: &mut [Value],
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        if let Some(param) = self.list {
            let target = &mut slots[self.slot..self.slot + param.width];
            unpack(&value, target, &param.span, budget)
        } else {
            slots[self.slot] = value;
            Ok(())
        }
    }
}

impl Lambda {
    pub fn parameters(self, terms: &BoundCode) -> impl Iterator<Item = Parameter<'_>> {
        let mut slot = self.slot;
        ListParam::by_argument(terms.parameters[self.index].lists(), self.arity).map(
            move |list| {
                let param = Parameter { slot, list };
                slot += list.map_or(1, |p| p.width);
                param
            },
        )
    }

    fn parameter_slots(self, terms: &BoundCode) -> std::ops::Range<usize> {
        let extra: usize = terms.parameters[self.index]
            .lists()
            .iter()
            .map(|p| p.width - 1)
            .sum();
        self.slot..self.slot + self.arity + extra
    }

    // All arguments have been evaluated. No body can read these slots
    // until every parameter has matched, including unused parameters.
    pub(super) fn bind_arguments(
        self,
        terms: &BoundCode,
        args: impl IntoIterator<Item = Value>,
        slots: &mut [Value],
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        for (param, value) in self.parameters(terms).zip(args) {
            param.bind(value, slots, budget)?;
        }
        Ok(())
    }

    // Destructuring has succeeded. Evaluate only omitted defaults, in
    // declaration order, at the same depth and in the same frame as the body.
    pub fn run_body(
        self,
        terms: &BoundCode,
        mut supplied: Vec<(usize, Value)>,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let body = self.body;
        match &terms.parameters[self.index] {
            Parameters::Script { options, .. } if !options.is_empty() => {
                supplied.sort_unstable_by_key(|&(i, _)| i);
                let mut supplied = supplied.into_iter().peekable();
                for (i, option) in options.iter().enumerate() {
                    slots[option.slot] = match supplied.next_if(|&(index, _)| index == i)
                    {
                        Some((_, value)) => value,
                        None => run(terms, option.default, slots, budget, host, depth)?,
                    };
                }
            }
            Parameters::Builtin(_) if !supplied.is_empty() => {
                return terms[body].forward_options(
                    terms,
                    &slots[self.slot..self.slot + self.arity],
                    supplied,
                    budget,
                    depth,
                );
            }
            Parameters::Host(Some(names)) => {
                // Each pair copies a key, creates two items and occupies one
                // position in the outer list. The value itself is shared.
                let error = |k| terms[body].error(k);
                let mut pairs = Vec::with_capacity(supplied.len());
                for (i, value) in supplied {
                    let key = names[i];
                    budget.spend(key.len() + 3).map_err(error)?;
                    pairs.push(Value::List([Value::Text(key.into()), value].into()));
                }
                let pairs = Value::List(pairs.into());
                budget.check_depth(&pairs).map_err(error)?;
                slots[self.slot + self.arity] = pairs;
            }
            _ => {}
        }
        run(terms, body, slots, budget, host, depth)
    }
}

fn analyze(
    terms: &BoundCode,
    lambda: Lambda,
    budget: &mut EvalState,
) -> Result<CapturePlan, Error> {
    let parameters = lambda.parameter_slots(terms);
    let mut keep = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![lambda.body];
    todo.extend(
        terms.parameters[lambda.index]
            .defaults()
            .iter()
            .map(|opt| opt.default),
    );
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
        if let Some(children) = node.children(terms) {
            todo.extend(children);
        }
    }
    // Direct calls reuse slots. Bindings and nested parameters are assigned
    // inside the body, so a previous invocation's values are never captures.
    // A reference can be visited before its declaration.
    for option in terms.parameters[lambda.index].defaults() {
        keep.remove(&option.slot);
    }
    let visits = seen.len();
    for i in seen {
        match terms[i].node {
            Node::Bind(slot, _) => {
                keep.remove(&slot);
            }
            Node::Unpack(ref slots, _) => {
                for slot in slots.clone() {
                    keep.remove(&slot);
                }
            }
            Node::Lambda(nested)
                if matches!(
                    terms.parameters[nested.index],
                    Parameters::Script { .. }
                ) =>
            {
                for param in nested.parameter_slots(terms) {
                    keep.remove(&param);
                }
                for option in terms.parameters[nested.index].defaults() {
                    keep.remove(&option.slot);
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
    if !matches!(terms.parameters[lambda.index], Parameters::Script { .. }) {
        return Ok(Vec::new());
    }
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
    /// Capture a statically known unary lambda or qualified function reference.
    /// For a dynamically selected function, evaluate the program and match
    /// `Some(Value::Lambda(_))`.
    /// A block containing just a known lambda preserves that identity.
    /// A block with preceding statements requires [Self::eval] instead.
    /// With a result, top-level statements run before the type check.
    /// A program with no result returns [Kind::Type] without running them.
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
    /// The public option names in declaration order.
    pub fn option_names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.terms.parameters[self.frame.lambda.index].option_names()
    }

    /// Call with the same argument and work limits as [Function::call].
    pub fn call(&self, arg: Value) -> Result<Value, Error> {
        self.call_with(arg, &mut no_host)
    }

    /// Check the argument before invoking any host callback.
    pub fn call_with(&self, arg: Value, host: &mut Host<'_>) -> Result<Value, Error> {
        self.call_with_options(arg, &[], host)
    }

    /// Like [Function::call_with_options], with one positional argument.
    pub fn call_with_options(
        &self,
        arg: Value,
        options: &[(&str, Value)],
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.frame.call_with(
            self.terms,
            [arg],
            options,
            host,
            &mut EvalState::new(LIMIT),
        )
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
        self.call_detailed_with_options(arg, &[], host)
    }

    /// Like [Self::call_with_options], retaining the source and call path on failure.
    pub fn call_detailed_with_options(
        &self,
        arg: Value,
        options: &[(&str, Value)],
        host: &mut Host<'_>,
    ) -> Result<Value, DetailedError> {
        EvalState::detailed(self.terms, |state| {
            self.frame
                .call_with(self.terms, [arg], options, host, state)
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

    /// Number of required positional arguments. A list parameter such as `[x,y]` counts as one.
    pub fn arity(&self) -> usize {
        self.0.frame.lambda.arity
    }

    /// The public option names in declaration order. They do not count
    /// towards [Self::arity] and cannot be passed positionally.
    pub fn option_names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.parameters().option_names()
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
        self.call_with_options(args, &[], host)
    }

    /// Supply named overrides alongside positional arguments. Missing options
    /// evaluate their defaults on each call. [Value::Null] is an explicit value.
    /// Unknown or repeated names report [Kind::UnknownName] or [Kind::Duplicate]
    /// at the body, as a Rust caller has no expression span.
    ///
    /// ```
    /// use helixexpr::{parse, Value::{Lambda, Int}};
    /// let p = parse("(x, factor=2) => @x * @factor")?.bind(&[])?;
    /// let Some(Lambda(f)) = p.eval(&[])? else { panic!() };
    /// assert_eq!(f.arity(), 1);
    /// assert_eq!(f.option_names().collect::<Vec<_>>(), ["factor"]);
    /// assert_eq!(f.call(vec![Int(3)])?, Int(6));
    /// let opts = [("factor", Int(4))];
    /// assert_eq!(f.call_with_options(vec![Int(3)], &opts, &mut |_, _| unreachable!())?, Int(12));
    /// # Ok::<(), helixexpr::Error>(())
    /// ```
    pub fn call_with_options(
        &self,
        args: Vec<Value>,
        options: &[(&str, Value)],
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.0.frame.call_with(
            &self.0.terms,
            args,
            options,
            host,
            &mut EvalState::new(LIMIT),
        )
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
        self.call_detailed_with_options(args, &[], host)
    }

    /// Like [Self::call_with_options], retaining the source and call path on failure.
    pub fn call_detailed_with_options(
        &self,
        args: Vec<Value>,
        options: &[(&str, Value)],
        host: &mut Host<'_>,
    ) -> Result<Value, DetailedError> {
        EvalState::detailed(&self.0.terms, |state| {
            self.0
                .frame
                .call_with(&self.0.terms, args, options, host, state)
        })
    }

    pub(super) fn code(&self) -> &BoundCode {
        &self.0.terms
    }

    pub(super) fn parameters(&self) -> &Parameters {
        &self.0.terms.parameters[self.0.frame.lambda.index]
    }

    pub(super) fn invoke(
        &self,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        supplied: Vec<(usize, Value)>,
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        self.0
            .frame
            .invoke(&self.0.terms, args, supplied, budget, host, depth)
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
        options: &[(&str, Value)],
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Value, Error> {
        let site = &terms[self.lambda.body];
        for v in args.as_ref() {
            budget.charge(v).map_err(|kind| site.error(kind))?;
        }
        if args.as_ref().len() != self.lambda.arity {
            return Err(site.error(Kind::Arity));
        }
        let params = &terms.parameters[self.lambda.index];
        let mut seen = std::collections::BTreeSet::new();
        let mut supplied = Vec::new();
        for (name, value) in options {
            let index = params
                .option_index(name)
                .ok_or_else(|| site.error(Kind::UnknownName))?;
            if !seen.insert(index) {
                return Err(site.error(Kind::Duplicate));
            }
            budget.charge(value).map_err(|kind| site.error(kind))?;
            supplied.push((index, value.clone()));
        }
        self.invoke(terms, args, supplied, budget, host, 0)
    }

    fn invoke(
        &self,
        terms: &BoundCode,
        args: impl AsRef<[Value]> + IntoIterator<Item = Value>,
        supplied: Vec<(usize, Value)>,
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let t = &terms[self.lambda.body];
        debug_assert_eq!(args.as_ref().len(), self.lambda.arity);
        // Billing uses the full definition layout, including unused inputs.
        budget
            .spend(terms.locals + terms.layout.arity)
            .map_err(|kind| t.error(kind))?;
        let mut slots = vec![Value::Null; terms.slot_count()];
        for (i, v) in &self.captures {
            slots[*i] = v.clone();
        }
        self.lambda
            .bind_arguments(terms, args, &mut slots, budget)?;
        self.lambda
            .run_body(terms, supplied, &mut slots, budget, host, depth + 1)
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
    fn a_compound_body_charges_each_captured_node_even_after_caching() {
        let expression = parse("x => { 1 as @t }").unwrap();
        let program = expression.bind(&[]).unwrap();
        // The lambda itself, the compound, the binding and its literal.
        for p in [&program, &program.optimized()] {
            let mut exact = EvalState::new(4);
            assert!(matches!(
                p.eval_in(&[], &mut no_host, &mut exact),
                Ok(Some(Value::Lambda(_)))
            ));
            assert_eq!(exact.remaining, 0);
            for (quota, span) in [(1, 5..6), (2, 9..11), (3, 7..8)] {
                let mut short = EvalState::new(quota);
                let error = p.eval_in(&[], &mut no_host, &mut short).unwrap_err();
                assert_eq!(
                    error,
                    Error {
                        kind: Kind::Limit,
                        span
                    }
                );
            }
        }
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
