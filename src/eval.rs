//! Execution, call order and replay of folded values.
use crate::{
    DetailedError, Error, EvaluationReason, Function, Kind, LimitReason, Program, Value,
    ast::BinaryOp,
    builtin::{self, Builtin, Series},
    diagnostic::{EvalState, LIMIT, MAX_DEPTH},
    format, higher_order, parse,
    plan::{ArrayInput, BuiltinCall, Fold, Members, Plan},
    program::{
        Application, ApplyTarget, Binding, Bindings, BoundCode, Cached, Call, Code,
        HostArgs, Id, Node, Term,
    },
    transform, value,
};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    sync::Arc,
};

/// Work aggregated by source identity and byte span across one budget.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkSite {
    /// Assigned by [crate::Expression::with_source_id].
    pub source_id: Option<Arc<str>>,
    /// Half-open UTF-8 byte range of the evaluated site.
    pub span: std::ops::Range<usize>,
    /// Visits, including failed attempts and folded replays.
    pub visits: usize,
    /// Work charged here, including nested sites. Recursive visits overlap
    /// and can sum to more than the total budget consumed. Saturates at [usize::MAX].
    pub inclusive: usize,
    /// Work charged here, excluding nested sites.
    pub exclusive: usize,
}

// Keep label and span ordering. The retained Arc keeps its allocation alive
// for the lifetime of the key, so its address disambiguates equal labels.
type SiteKey = (Option<Arc<str>>, usize, usize, Option<usize>);

#[derive(Default)]
pub(crate) struct Profile {
    sites: BTreeMap<SiteKey, WorkSite>,
    attributed: usize,
}

impl Profile {
    fn record(&mut self, code: &BoundCode, term: &Term, inclusive: usize, prior: usize) {
        // Completed descendants have already attributed their exclusive costs.
        let exclusive = inclusive - (self.attributed - prior);
        self.attributed += exclusive;
        let span = &term.span;
        let identity = code.source_id.as_ref().map(|id| Arc::as_ptr(id).addr());
        let key = (code.source_id.clone(), span.start, span.end, identity);
        let site = self.sites.entry(key).or_insert_with(|| WorkSite {
            source_id: code.source_id.clone(),
            span: span.clone(),
            visits: 0,
            inclusive: 0,
            exclusive: 0,
        });
        site.visits += 1;
        site.inclusive = site.inclusive.saturating_add(inclusive);
        site.exclusive += exclusive;
    }
}

/// Work shared across program evaluations. Create one with [Self::default] or [Self::new]
/// per host operation. Completed work remains charged on error. Locals and
/// diagnostic frames belong to each call. Intermediate segment observations
/// share a separate allowance across the same calls.
pub struct WorkBudget {
    limit: usize,
    pub(crate) remaining: usize,
    pub(crate) observation: usize,
    pub(crate) profile: Option<Box<Profile>>,
}

impl WorkBudget {
    /// Give evaluation and intermediate segment observations separate
    /// allowances of `limit` units each. Zero rejects any positive charge.
    /// Larger allowances can permit larger allocations. Choose a limit
    /// appropriate for the host's available memory.
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            remaining: limit,
            observation: limit,
            profile: None,
        }
    }

    /// Collect work by source location from now on, preserving both balances
    /// and any existing records.
    #[must_use]
    pub fn with_profile(mut self) -> Self {
        self.profile.get_or_insert_with(Box::default);
        self
    }

    /// Start with the default allowances and collect work by source location.
    pub fn profiled() -> Self {
        Self::default().with_profile()
    }

    /// Aggregates for executed composite expressions, ordered by label and span.
    /// Equal labels with different [Arc] identities have separate entries
    /// with unspecified tie order. Unlabeled sites share one namespace.
    /// Reuse the same [Arc] across segments of one source to combine visits.
    /// Empty unless profiling is enabled. Folded or fused work belongs to the executing
    /// site. Input loading and other work outside sites are not attributed.
    /// Subtract summed exclusive costs from total charges to find that remainder.
    pub fn sites(&self) -> impl Iterator<Item = &WorkSite> {
        self.profile.iter().flat_map(|p| p.sites.values())
    }

    /// Total evaluation work charged since construction, including work before
    /// failures or before profiling began. Excludes intermediate observations.
    pub fn charged(&self) -> usize {
        self.limit - self.remaining
    }

    /// Returns the remaining evaluation work, excluding the separate allowance
    /// for intermediate segment observations. Subtract the reading after a call
    /// from the reading before it to measure work charged, even on error.
    /// A rejected charge can leave a nonzero balance.
    pub fn remaining(&self) -> usize {
        self.remaining
    }
}

impl Default for WorkBudget {
    fn default() -> Self {
        Self::new(LIMIT)
    }
}

// A host can observe a binding before a later statement shadows it.
// Bound that extra work independently, then replay only the cost of
// captures still visible at the ordinary end of the program.
#[derive(Default)]
struct Exports {
    functions: BTreeMap<Id, Cached>,
    intermediate: bool,
}

impl Cached {
    // On a tight budget or near the depth limit, visit the original nodes
    // to report the same first failure and leave the same work remaining.
    fn replay(&self, t: &Term, depth: usize, budget: &mut EvalState) -> Option<&Value> {
        if budget.remaining < self.cost || depth + t.depth > MAX_DEPTH {
            return None;
        }
        budget.remaining -= self.cost;
        Some(&self.value)
    }
}

impl Members {
    fn get_or_eval(
        &self,
        list: &Term,
        depth: usize,
        budget: &mut EvalState,
        build: impl FnOnce(&mut EvalState) -> Result<Value, Error>,
    ) -> Result<&Value, Error> {
        if let Some(cached) = self.list.get()
            && let Some(value) = cached.replay(list, depth, budget)
        {
            return Ok(value);
        }
        let before = budget.remaining;
        let value = build(budget)?;
        let cost = before - budget.remaining;
        let cached = self.list.get_or_init(|| Cached { value, cost });
        Ok(&cached.value)
    }
}

impl Term {
    fn leaf<'a>(&'a self, terms: &BoundCode, slots: &'a [Value]) -> Option<&'a Value> {
        match &self.node {
            Node::Literal(value) => Some(value),
            Node::Slot(i) => Some(&slots[*i]),
            Node::Input(i) => Some(&slots[terms.layout.input_slots[*i]]),
            _ => None,
        }
    }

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

    // Inline leaf reads so a callback's literals and parameters do not each
    // allocate a stack frame for the whole evaluator. Keep recursion out of line.
    #[inline(always)]
    pub(super) fn run(
        &self,
        terms: &BoundCode,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        self.profiled(terms, budget, |budget| {
            self.run_inner(terms, slots, budget, host, depth)
        })
    }

    #[inline(always)]
    fn profiled(
        &self,
        terms: &BoundCode,
        budget: &mut EvalState,
        eval: impl FnOnce(&mut EvalState) -> Result<Value, Error>,
    ) -> Result<Value, Error> {
        let before = budget.remaining;
        let prior = budget.profile.as_ref().map(|p| p.attributed);
        let result = eval(budget);
        if let (Some(prior), Some(profile)) = (prior, &mut budget.profile)
            && !matches!(
                self.node,
                Node::Literal(_)
                    | Node::Slot(_)
                    | Node::Input(_)
                    | Node::Compound { .. }
            )
        {
            profile.record(terms, self, before - budget.remaining, prior);
        }
        result
    }

    // A reference has just one forwarding body, with positional slot reads.
    // Its caller already evaluated and checked the explicit option values.
    pub(super) fn forward_options(
        &self,
        terms: &BoundCode,
        args: &[Value],
        supplied: Vec<(usize, Value)>,
        budget: &mut EvalState,
        depth: usize,
    ) -> Result<Value, Error> {
        let Node::Builtin(call) = &self.node else {
            unreachable!()
        };
        self.profiled(terms, budget, |budget| {
            self.enter(depth, budget)?;
            let error = |k| self.error(k);
            for _ in 0..args.len() + supplied.len() {
                self.enter(depth + 1, budget)?;
            }
            let mut values = Vec::with_capacity(args.len() + supplied.len());
            values.extend_from_slice(args);
            let mut indices = Vec::with_capacity(supplied.len());
            for (i, value) in supplied {
                indices.push(i);
                values.push(value);
            }
            let v = match &call.plan {
                Plan::Ordinary(op, _) => op.apply(&mut values, &indices, budget),
                Plan::Regex(op, source) => {
                    transform::pattern(*op, &values, budget, source)
                }
                _ => unreachable!("only eager built-ins declare options"),
            }
            .map_err(error)?;
            budget.check_depth(&v).map_err(error)?;
            Ok(v)
        })
    }

    #[inline(always)]
    fn run_inner(
        &self,
        terms: &BoundCode,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        if terms.optimized
            && let Some(value) = self
                .folded
                .get()
                .and_then(|c| c.replay(self, depth, budget))
        {
            return Ok(value.clone());
        }
        // Braces group expressions at the caller's depth and cost no call.
        if let Node::Compound { items, has_result } = &self.node {
            return run_sequence(terms, items, *has_result, slots, budget, host, depth);
        }
        self.enter(depth, budget)?;
        if let Some(value) = self.leaf(terms, slots) {
            return Ok(value.clone());
        }
        let v = run_composite(terms, self, slots, budget, host, depth)?;
        // A callback can add a new layer at every step without recursing.
        budget.check_depth(&v).map_err(|kind| self.error(kind))?;
        Ok(v)
    }
}

/// Implements registered calls, including calls made by incoming [Function]
/// values. The evaluator supplies the call site for errors returned here.
pub type Host<'a> = dyn FnMut(&str, &[Value]) -> Result<Value, Kind> + 'a;

/// The result and visible local bindings of one [Program::eval_bindings] call.
#[derive(Clone, Debug, PartialEq)]
pub struct Evaluation {
    /// A trailing semicolon gives `None`. An explicit `null` gives `Some(Value::Null)`.
    pub result: Option<Value>,
    /// Final local values keyed by name without `@`. Inputs are not included.
    pub bindings: BTreeMap<String, Value>,
}

pub(super) fn no_host(_: &str, _: &[Value]) -> Result<Value, Kind> {
    Err(Kind::UnknownName)
}

fn unselected_argument(code: &Code, node: &Node) -> Option<usize> {
    let Node::Call(
        op @ (Call::If | Call::Default | Call::Binary(BinaryOp::And | BinaryOp::Or)),
        args,
    ) = node
    else {
        return None;
    };
    let Node::Literal(value) = &code[args[0]].node else {
        return None;
    };
    if matches!(op, Call::Default) {
        return (!value.is_null()).then_some(1);
    }
    let truthy = value::truthy(value);
    match op {
        Call::If => Some(if truthy { 2 } else { 1 }),
        Call::Binary(BinaryOp::And) if !truthy => Some(1),
        Call::Binary(BinaryOp::Or) if truthy => Some(1),
        _ => None,
    }
}

fn folding_mask(code: &Code) -> Option<Vec<bool>> {
    if !code
        .iter()
        .any(|t| unselected_argument(code, &t.node).is_some())
    {
        return None;
    }
    // Each term only refers to earlier terms. Mark all uses, including a
    // lambda shared by several calls, before visiting the term itself.
    let mut live = code.root_mask();
    for (id, term) in code.iter().enumerate().rev() {
        if live[id]
            && let Some(children) = term.node.children(code)
        {
            let skip = unselected_argument(code, &term.node);
            for (i, child) in children.enumerate() {
                if Some(i) != skip {
                    live[child] = true;
                }
            }
        }
    }
    Some(live)
}

impl Program<'_> {
    /// Fold successful constant scalar calls whose recorded cost is sufficient
    /// to replay them. All candidates share a work budget, separate from each
    /// evaluation. Skip branches ruled out by literal conditions. Other
    /// optimized bindings of the same expression reuse this pass. Keep
    /// failures and budget-dependent checks lazy.
    pub fn optimized(&self) -> Self {
        let mut copy = self.clone();
        copy.optimize();
        copy
    }

    pub(super) fn optimize(&mut self) {
        if !self.code.optimized {
            self.code.optimized = true;
            self.code.folding.get_or_init(|| self.fold_constants());
        }
    }

    fn fold_constants(&self) {
        let terms = &self.code;
        // Dynamic branches can contain many large constants. Stop caching
        // when the pass runs out of work, leaving the code intact.
        let mut budget = EvalState::new(LIMIT);
        let live = folding_mask(terms);
        for i in 0..terms.len() {
            if live.as_ref().is_some_and(|mask| !mask[i]) {
                continue;
            }
            let before = budget.remaining;
            if before == 0 {
                break;
            }
            let (args, policy) = match &terms[i].node {
                Node::Call(Call::List, _) => continue,
                Node::Builtin(call) => (&call.args, call.plan.folding()),
                Node::Format { args, explicit, .. } if *explicit == args.len() => {
                    (args, Fold::Recheck)
                }
                Node::Call(_, args) => (args, Fold::Once),
                Node::ArrayCall(operation, _, args) if operation.can_fold() => {
                    (args, Fold::Once)
                }
                _ => continue,
            };
            if matches!(policy, Fold::Skip) {
                continue;
            }
            if args.iter().all(|&a| {
                matches!(terms[a].node, Node::Literal(_))
                    || terms[a].folded.get().is_some()
            }) && let Ok(v) = evaluate(terms, i, &mut [], &mut budget, &mut no_host)
            {
                let cost = before - budget.remaining;
                // Precision and capture expansion can require more work up
                // front than is ultimately charged. Cache only if the call
                // also succeeds with the smallest budget that would reuse it.
                if matches!(policy, Fold::Recheck) {
                    let mut remaining = EvalState::new(cost);
                    if evaluate(terms, i, &mut [], &mut remaining, &mut no_host).is_err()
                    {
                        continue;
                    }
                }
                terms[i]
                    .folded
                    .get_or_init(|| Box::new(Cached { value: v, cost }));
            }
        }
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
        self.eval_detailed_in(inputs, host, &mut WorkBudget::default())
    }

    /// Like [Self::eval_detailed_with], charging the supplied [WorkBudget].
    pub fn eval_detailed_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        work: &mut WorkBudget,
    ) -> Result<Option<Value>, DetailedError> {
        EvalState::detailed_in(&self.code, work, |state| {
            self.eval_in(inputs, host, state)
        })
    }

    /// Run once and retain the last visible `as` binding for each name, including
    /// bindings in the result expression. Block, branch and function locals stay
    /// private. Like [Self::eval], this starts with fresh locals on each call.
    ///
    /// ```
    /// use helixexpr::{parse, Value::Int};
    /// let program = parse("[@width, 2] as [@w, @h];").unwrap().bind(&["width"]).unwrap();
    /// let output = program.eval_bindings(&[Int(6)]).unwrap();
    /// assert_eq!(output.result, None);
    /// assert_eq!(output.bindings["w"], Int(6));
    /// assert_eq!(output.bindings["h"], Int(2));
    /// ```
    pub fn eval_bindings(&self, inputs: &[Value]) -> Result<Evaluation, DetailedError> {
        self.eval_bindings_with(inputs, &mut no_host)
    }

    /// Like [Self::eval_bindings], with host calls. No calls are replayed.
    /// Capturing a visible function that would otherwise be discarded uses
    /// the same work budget as the program. Errors return no partial bindings.
    pub fn eval_bindings_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
    ) -> Result<Evaluation, DetailedError> {
        self.eval_bindings_in(inputs, host, &mut WorkBudget::default())
    }

    /// Like [Self::eval_bindings_with], charging the supplied [WorkBudget].
    pub fn eval_bindings_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        work: &mut WorkBudget,
    ) -> Result<Evaluation, DetailedError> {
        EvalState::detailed_in(&self.code, work, |state| {
            let mut slots = self.eval_statements(inputs, host, state)?;
            let result = self.eval_result(&mut slots, state, host)?;
            self.collect_bindings(
                &self.bindings,
                result,
                &mut slots,
                state,
                host,
                &mut Exports::default(),
            )
        })
    }

    /// Run the ranges from [crate::embed::Source::sequence_with] in order,
    /// using one set of inputs, locals and work budget. After each complete
    /// range, report only the bindings it introduced or replaced. Only the
    /// final range can produce a result. An ordinary program has one range.
    ///
    /// A failure stops execution. Already reported ranges and host calls
    /// are not rolled back. All intermediate function observations share
    /// one additional work limit. Final visible functions are charged in
    /// the same order and at the same point as in [Self::eval_bindings].
    pub fn eval_segments_with(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        visit: impl FnMut(Evaluation),
    ) -> Result<(), DetailedError> {
        self.eval_segments_in(inputs, host, &mut WorkBudget::default(), visit)
    }

    /// Like [Self::eval_segments_with], charging the supplied [WorkBudget].
    pub fn eval_segments_in(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        work: &mut WorkBudget,
        mut visit: impl FnMut(Evaluation),
    ) -> Result<(), DetailedError> {
        if self.segments.len() <= 1 {
            visit(self.eval_bindings_in(inputs, host, work)?);
            return Ok(());
        }
        EvalState::detailed_in(&self.code, work, |state| {
            let mut slots = self.load_inputs(inputs, state)?;
            let mut exports = Exports::default();
            let mut start = 0;
            for (i, segment) in self.segments.iter().enumerate() {
                let items = &self.code.statements[start..segment.end];
                run_sequence(&self.code, items, false, &mut slots, state, host, 0)?;
                start = segment.end;
                exports.intermediate = i + 1 < self.segments.len();
                if exports.intermediate {
                    std::mem::swap(&mut state.observation, &mut state.remaining);
                    let profile = state.profile.take();
                    let changes = self.collect_bindings(
                        &segment.bindings,
                        None,
                        &mut slots,
                        state,
                        host,
                        &mut exports,
                    );
                    std::mem::swap(&mut state.observation, &mut state.remaining);
                    state.profile = profile;
                    visit(changes?);
                } else {
                    let result = match self.code.result {
                        Some(id) if exports.functions.contains_key(&id) => Some(
                            self.export(id, &mut slots, state, host, &mut exports)?,
                        ),
                        _ => self.eval_result(&mut slots, state, host)?,
                    };
                    let mut output = self.collect_bindings(
                        &self.bindings,
                        result,
                        &mut slots,
                        state,
                        host,
                        &mut exports,
                    )?;
                    output.bindings.retain(|name, _| {
                        segment
                            .bindings
                            .as_ref()
                            .is_some_and(|m| m.contains_key(name.as_str()))
                    });
                    visit(output);
                }
            }
            Ok(())
        })
    }

    fn export(
        &self,
        id: Id,
        slots: &mut [Value],
        state: &mut EvalState,
        host: &mut Host<'_>,
        exports: &mut Exports,
    ) -> Result<Value, Error> {
        match exports.functions.entry(id) {
            Entry::Occupied(mut entry) => {
                let captured = entry.get_mut();
                if !exports.intermediate && captured.cost != 0 {
                    if captured.replay(&self.code[id], 0, state).is_none() {
                        // A tight budget must fail at the original capture node.
                        return evaluate(&self.code, id, slots, state, host);
                    }
                    captured.cost = 0;
                }
                Ok(captured.value.clone())
            }
            Entry::Vacant(entry) => {
                let before = state.remaining;
                let value = evaluate(&self.code, id, slots, state, host)?;
                let cost = if exports.intermediate {
                    before - state.remaining
                } else {
                    0
                };
                entry.insert(Cached {
                    value: value.clone(),
                    cost,
                });
                Ok(value)
            }
        }
    }

    fn collect_bindings(
        &self,
        visible: &Bindings<'_>,
        result: Option<Value>,
        slots: &mut [Value],
        state: &mut EvalState,
        host: &mut Host<'_>,
        exports: &mut Exports,
    ) -> Result<Evaluation, Error> {
        let mut bindings = BTreeMap::new();
        if let Some(visible) = visible {
            // Named lambdas can be inlined without a slot. Share a single
            // capture among aliases and a directly returned function.
            if let (Some(id), Some(value @ Value::Lambda(_))) =
                (self.code.result, &result)
            {
                exports.functions.insert(
                    id,
                    Cached {
                        value: value.clone(),
                        cost: 0,
                    },
                );
            }
            for (&name, &binding) in visible.iter() {
                let value = match binding {
                    Binding::Slot(i) => slots[i].clone(),
                    Binding::Lambda(id, _) => {
                        self.export(id, slots, state, host, exports)?
                    }
                    Binding::Parameter(_) => {
                        unreachable!("parameter outside a function")
                    }
                };
                bindings.insert(name.to_owned(), value);
            }
        }
        Ok(Evaluation { result, bindings })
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
        self.code
            .result
            .map(|id| evaluate(&self.code, id, slots, budget, host))
            .transpose()
    }

    #[inline]
    pub(super) fn eval_statements(
        &self,
        inputs: &[Value],
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        let mut slots = self.load_inputs(inputs, budget)?;
        self.run_statements(&mut slots, host, budget)?;
        Ok(slots)
    }

    fn load_inputs(
        &self,
        inputs: &[Value],
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        if inputs.len() != self.code.layout.arity {
            return Err(Error {
                kind: Kind::Arity,
                span: 0..self.source.len(),
            });
        }
        self.load_inputs_from(
            Vec::new(),
            self.code.layout.arity,
            |i, _| Ok(inputs[i].clone()),
            budget,
        )
    }

    // Initialize input slots and keep each statement's bindings for later use.
    pub(super) fn eval_statements_from(
        &self,
        slots: Vec<Value>,
        external_slots: usize,
        input: impl FnMut(usize, &mut EvalState) -> Result<Value, Kind>,
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        let mut slots = self.load_inputs_from(slots, external_slots, input, budget)?;
        self.run_statements(&mut slots, host, budget)?;
        Ok(slots)
    }

    fn load_inputs_from(
        &self,
        mut slots: Vec<Value>,
        external_slots: usize,
        mut input: impl FnMut(usize, &mut EvalState) -> Result<Value, Kind>,
        budget: &mut EvalState,
    ) -> Result<Vec<Value>, Error> {
        let e = &self.code;
        debug_assert!(slots.is_empty());
        slots.reserve_exact(e.slot_count());
        slots.resize(e.locals, Value::Null);
        // Convert every referenced field before charging the inputs or
        // running a statement. In particular, later conversion errors win
        // over a large earlier field that would exhaust the budget.
        for &i in self.input_indices() {
            let value =
                input(i, budget).map_err(|kind| self.input_error(slots.len(), kind))?;
            slots.push(value);
        }
        for (&i, input) in self.input_indices().iter().zip(&slots[e.locals..]) {
            // Only the prefix arrives from the host. Session state has already
            // passed the retention check, so loading it just fills a slot.
            if i < external_slots {
                budget.charge(input)
            } else {
                budget.spend(1)
            }
            .map_err(|kind| e.last_term().error(kind))?;
        }

        Ok(slots)
    }

    fn run_statements(
        &self,
        slots: &mut [Value],
        host: &mut Host<'_>,
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        let e = &self.code;
        if !e.statements.is_empty() {
            run_sequence(e, &e.statements, false, slots, budget, host, 0)?;
        }
        Ok(())
    }
}

// A recursive function may traverse many nested blocks per call without
// increasing its evaluation depth. Resume enclosing statements explicitly
// so this nesting does not multiply the use of the native stack.
#[inline(never)]
fn run_sequence<'a>(
    terms: &'a BoundCode,
    mut items: &'a [Id],
    mut has_result: bool,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    let mut parents = Vec::new();
    loop {
        let value = loop {
            let Some((&root, rest)) = items.split_first() else {
                break Value::Null;
            };
            items = rest;
            let tail = has_result && rest.is_empty();
            let (id, target) = match terms[root].node {
                Node::Lambda(..) if !tail => continue,
                // Move a statement's value directly into its binding.
                Node::Bind(slot, child) if !tail => (child, Some(slot)),
                _ => (root, None),
            };
            if let Node::Compound {
                items: inner,
                has_result: returns,
            } = &terms[id].node
            {
                if !tail {
                    parents.push((items, has_result, target));
                }
                items = inner;
                has_result = *returns;
                continue;
            }
            let value = run(terms, id, slots, budget, host, depth)?;
            if tail {
                break value;
            }
            if let Some(slot) = target {
                slots[slot] = value;
            }
        };

        let Some((outer, returns, target)) = parents.pop() else {
            return Ok(value);
        };
        items = outer;
        has_result = returns;
        if let Some(slot) = target {
            slots[slot] = value;
        }
    }
}

fn evaluate(
    terms: &BoundCode,
    id: Id,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
) -> Result<Value, Error> {
    run(terms, id, slots, budget, host, 0)
}

#[inline(always)]
pub(super) fn run(
    terms: &BoundCode,
    id: Id,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    terms[id].run(terms, slots, budget, host, depth)
}

// Direct series calls are never folded. Keep their call site and depth
// even when a consumer does not need a materialized list.
pub(super) fn series_input(
    terms: &BoundCode,
    id: Id,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Option<Series>, Error> {
    let t = &terms[id];
    t.enter(depth, budget)?;
    let (op, args) = t.node.ordinary_builtin().expect("series producer");
    apply_eager(
        t,
        args,
        budget,
        |id, budget| run(terms, id, slots, budget, host, depth + 1),
        |values, budget| op.series(values, budget),
    )
}

// Keep small calls on the stack. Argument errors retain their own locations,
// while errors from applying the function belong to its call site.
fn apply_eager<T>(
    site: &Term,
    ids: &[Id],
    budget: &mut EvalState,
    mut eval: impl FnMut(Id, &mut EvalState) -> Result<Value, Error>,
    apply: impl FnOnce(&mut [Value], &mut EvalState) -> Result<T, Kind>,
) -> Result<T, Error> {
    let mut arg = |id| eval(id, budget);
    match *ids {
        [a] => apply(&mut [arg(a)?], budget),
        [a, b] => apply(&mut [arg(a)?, arg(b)?], budget),
        [a, b, c] => apply(&mut [arg(a)?, arg(b)?, arg(c)?], budget),
        _ => apply(&mut eval_args(ids, arg)?, budget),
    }
    .map_err(|kind| site.error(kind))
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

// The same shape check and work charge apply to lambda parameters and
// ordinary bindings. Cloning a list element shares its text or array storage.
pub(super) fn unpack(
    value: &Value,
    target: &mut [Value],
    span: &std::ops::Range<usize>,
    budget: &mut EvalState,
) -> Result<(), Error> {
    let Value::List(items) = value else {
        return Err(Error {
            kind: budget.failure(
                Kind::Type,
                EvaluationReason::ExpectedList(value.type_name()),
            ),
            span: span.clone(),
        });
    };
    unpack_items(items.iter(), target, span, budget)
}

pub(super) fn unpack_items<'a>(
    items: impl ExactSizeIterator<Item = &'a Value>,
    target: &mut [Value],
    span: &std::ops::Range<usize>,
    budget: &mut EvalState,
) -> Result<(), Error> {
    let error = |kind| Error {
        kind,
        span: span.clone(),
    };
    if items.len() != target.len() {
        return Err(error(budget.failure(
            Kind::Type,
            EvaluationReason::ListLength {
                expected: target.len(),
                actual: items.len(),
            },
        )));
    }
    budget.spend(items.len()).map_err(error)?;
    for (slot, value) in target.iter_mut().zip(items) {
        *slot = value.clone();
    }
    Ok(())
}

#[inline(never)]
fn run_composite(
    terms: &BoundCode,
    t: &Term,
    slots: &mut [Value],
    budget: &mut EvalState,
    host: &mut Host<'_>,
    depth: usize,
) -> Result<Value, Error> {
    use Value::*;
    let mut child = |id| run(terms, id, slots, budget, host, depth + 1);
    let (op, args) = match &t.node {
        Node::Literal(_) | Node::Slot(_) | Node::Input(_) | Node::Compound { .. } => {
            unreachable!()
        }
        Node::Bind(slot, id) => {
            let value = child(*id)?;
            slots[*slot] = value.clone();
            return Ok(value);
        }
        Node::Unpack(target, id) => {
            let value = child(*id)?;
            unpack(&value, &mut slots[target.clone()], &t.span, budget)?;
            return Ok(value);
        }
        Node::Field(base, key) => {
            return value::lookup(&child(*base)?, key, false, budget)
                .map_err(|k| t.error(k));
        }
        Node::Lambda(lambda) => {
            return Function::capture(terms, *lambda, slots, budget).map(Lambda);
        }
        Node::Format {
            args,
            explicit,
            cache,
        } => {
            let values = eval_args(args, child)?;
            return format::render(&values, *explicit, cache.as_deref(), budget)
                .map_err(|k| t.error(k));
        }
        Node::ArrayCall(operation, input, args) => {
            return higher_order::Call {
                terms,
                site: t,
                operation: *operation,
                depth,
                wrapper: None,
            }
            .eval(*input, args, slots, budget, host);
        }
        Node::Host(name, args) => {
            let mut values;
            let args = match args {
                HostArgs::Call { ids, empty_options } => {
                    values = eval_args(ids, child)?;
                    if *empty_options {
                        values.push(List([].into()));
                    }
                    &values[..]
                }
                HostArgs::Slots(range) => {
                    budget.spend(range.len()).map_err(|kind| t.error(kind))?;
                    &slots[range.clone()]
                }
            };
            let result = host(name, args).map_err(|kind| t.error(kind))?;
            budget.charge(&result).map_err(|kind| t.error(kind))?;
            return Ok(result);
        }
        Node::Builtin(call) => return call.eval(terms, t, slots, budget, host, depth),
        Node::Apply(call) => return call.eval(terms, t, slots, budget, host, depth),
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
            let lhs = &terms[args[0]];
            let rhs = &terms[args[1]];
            // Borrow both operands only when neither can write to a slot.
            let value = if let Some(a) = lhs.leaf(terms, slots)
                && let Some(b) = rhs.leaf(terms, slots)
            {
                lhs.enter(depth + 1, budget)?;
                rhs.enter(depth + 1, budget)?;
                value::eval_binary(op, a, b, budget)
            } else {
                let a = run(terms, args[0], slots, budget, host, depth + 1)?;
                let b = run(terms, args[1], slots, budget, host, depth + 1)?;
                value::eval_binary(op, &a, &b, budget)
            };
            value.map_err(|k| t.error(k))
        }
        Call::List => {
            let items = eval_args(args, child)?;
            budget.spend(items.len()).map_err(|k| t.error(k))?;
            Ok(List(items.into()))
        }
        Call::Pipe { .. } => {
            arg(0)?;
            arg(1)
        }
        Call::Default => {
            let value = arg(0)?;
            if value.is_null() { arg(1) } else { Ok(value) }
        }
        Call::If => {
            let condition = arg(0)?;
            arg(if value::truthy(&condition) { 1 } else { 2 })
        }
    }
}

impl Application {
    fn eval(
        &self,
        terms: &BoundCode,
        t: &Term,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let (&id, args) = self.args.split_first().expect("application target");
        let mut child = |id| run(terms, id, slots, budget, host, depth + 1);
        match &self.target {
            ApplyTarget::Local(indices) => {
                let Node::Lambda(lambda) = terms[id].node else {
                    unreachable!()
                };
                if indices.is_empty()
                    && args.len() == lambda.arity
                    && let Some(Node::ArrayCall(operation, _, _)) =
                        terms.builtin_reference(id)
                    && operation.takes_prefix()
                    && terms.is_prefix_stage(args[0])
                {
                    return higher_order::Call {
                        terms,
                        site: &terms[lambda.body],
                        operation: *operation,
                        depth,
                        wrapper: Some(t),
                    }
                    .eval(
                        ArrayInput::PrefixPipeline,
                        args,
                        slots,
                        budget,
                        host,
                    );
                }
                let (positional, named) = args.split_at(lambda.arity);
                let values = eval_args(positional, &mut child)?;
                let mut supplied = Vec::with_capacity(indices.len());
                for (&i, &id) in indices.iter().zip(named) {
                    supplied.push((i, child(id)?));
                }
                lambda
                    .bind_arguments(terms, values, slots, budget)
                    .and_then(|()| {
                        lambda.run_body(terms, supplied, slots, budget, host, depth + 1)
                    })
                    .inspect_err(|_| budget.frame(terms, t, terms, None))
            }
            ApplyTarget::Dynamic {
                names,
                implicit_pipe,
            } => {
                let (positional, named) = args.split_at(args.len() - names.len());
                let mut values = Vec::with_capacity(positional.len());
                // An explicit placeholder already has a separate left binding.
                if *implicit_pipe {
                    values.push(child(positional[0])?);
                }
                let f = Function::from_argument(child(id)?, positional.len(), budget)
                    .map_err(|kind| t.error(kind))?;
                // Check every key before running any explicit argument.
                let mut supplied = Vec::with_capacity(names.len());
                for key in names {
                    let index =
                        f.parameters()
                            .option_index(&key.name)
                            .ok_or_else(|| Error {
                                kind: Kind::UnknownName,
                                span: key.span.clone(),
                            })?;
                    supplied.push((index, Value::Null));
                }
                for &id in &positional[values.len()..] {
                    values.push(run(terms, id, slots, budget, host, depth + 1)?);
                }
                for ((_, value), &id) in supplied.iter_mut().zip(named) {
                    *value = run(terms, id, slots, budget, host, depth + 1)?;
                }
                f.invoke(values, supplied, budget, host, depth)
                    .inspect_err(|_| budget.frame(terms, t, f.code(), None))
            }
        }
    }
}

impl BuiltinCall {
    #[inline(never)]
    fn eval(
        &self,
        terms: &BoundCode,
        t: &Term,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        depth: usize,
    ) -> Result<Value, Error> {
        let Self { plan, args } = self;
        let mut child =
            |id, budget: &mut EvalState| run(terms, id, slots, budget, host, depth + 1);
        match plan {
            Plan::Ordinary(op, indices) => {
                apply_eager(t, args, budget, child, |values, budget| {
                    op.apply(values, indices, budget)
                })
            }
            Plan::Regex(op, source) => {
                apply_eager(t, args, budget, child, |values, budget| {
                    transform::pattern(*op, values, budget, source)
                })
            }
            Plan::KnownLambda(_, result) => Ok((**result).clone()),
            Plan::SeriesQuery(op, query) => {
                match series_input(terms, args[0], slots, budget, host, depth + 1)? {
                    Some(items) => Ok(query.series(items)),
                    None => op
                        .apply(&mut [Value::Null], &[], budget)
                        .map_err(|k| t.error(k)),
                }
            }
            Plan::SplitQuery(_, query) => {
                let split = &terms[args[0]];
                split.enter(depth + 1, budget)?;
                apply_eager(
                    split,
                    split.node.ordinary_builtin().expect("split arguments").1,
                    budget,
                    |id, budget| run(terms, id, slots, budget, host, depth + 2),
                    |values, budget| query.split(values, budget),
                )
            }
            Plan::MapAggregate(op) => {
                let map = &terms[args[0]];
                let depth = depth + 1;
                map.enter(depth, budget)?;
                let Node::ArrayCall(operation, input, args) = &map.node else {
                    unreachable!("the aggregation plan requires a map")
                };
                higher_order::Call {
                    terms,
                    site: map,
                    operation: *operation,
                    depth,
                    wrapper: None,
                }
                .aggregate_map(
                    *input,
                    args,
                    slots,
                    budget,
                    host,
                    (t, *op == Builtin::Mean),
                )
            }
            Plan::Members(cache) => {
                let list =
                    cache.get_or_eval(&terms[args[0]], depth + 1, budget, |budget| {
                        child(args[0], budget)
                    })?;
                let target = child(args[1], budget)?;
                builtin::contains(list, &target, budget, Some(&cache.index))
                    .map_err(|k| t.error(k))
            }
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
        None => expr.resolve(Some(&[]), fields.len(), &[] as &[&str], &[], false)?,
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
                span: 0..self.source.len(),
            });
        }
        let mut budget = EvalState::new(LIMIT);
        let mut slots = self.eval_statements_from(
            Vec::new(),
            self.code.layout.arity,
            |index, _| {
                if index == 0 {
                    Ok(Value::Text(fields.join("\t").into()))
                } else {
                    Value::parse_field(fields[index - 1])
                }
            },
            host,
            &mut budget,
        )?;
        self.eval_result(&mut slots, &mut budget, host)
    }
}

#[cfg(test)]
mod work;

#[cfg(test)]
mod folding {
    use super::*;
    use test_case::test_case;

    #[test_case("str:split('a,b',',')", false; "skip split arrays")]
    #[test_case("range(0,4)", false; "skip range arrays")]
    #[test_case("str:upper('a')", true; "ordinary text operation")]
    #[test_case("str:regex_extract('a','(a)')", true; "constant regex capture")]
    #[test_case("fmt('%(:03)',1)", true; "fixed width")]
    #[test_case("fmt('%(:.42)','a')", false; "precision larger than output")]
    #[test_case("str:regex_replace('a','a','b')", true; "literal replacement")]
    #[test_case("str:regex_replace('a','a','$0')", false; "capture expansion bound")]
    #[test_case("fmt(str:concat('%','()'),1)", true; "constant computed template")]
    #[test_case("'%(:03)' | fmt(1)", true; "piped literal template")]
    #[test_case("fmt('%%(@x)')", true; "escaped capture marker")]
    fn replayable_text_calls(call: &str, fold: bool) {
        let source = format!("len({call})");
        let p = parse(&source).unwrap().bind(&[]).unwrap();
        let opt = p.optimized();
        assert_eq!(opt.code.last_term().folded.get().is_some(), fold);
        assert_eq!(p.eval(&[]), opt.eval(&[]));
    }

    #[test]
    fn dynamic_branches_share_one_folding_budget() {
        let source = "if(@live,[fmt('%(:600000)',0),fmt('%(:600000)',1)],[1])";
        let p = parse(source).unwrap().bind(&["live"]).unwrap();
        let opt = p.optimized();
        for q in [&opt, &opt.optimized()] {
            let cached = q.code.iter().filter_map(|t| t.folded.get());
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

    #[test_case("default(false,str:regex_match('中','('))", false; "default keeps false")]
    #[test_case("if(false,str:regex_match('中','('),true)", true; "false if branch")]
    #[test_case("if(true,false,str:regex_match('中','('))", false; "true if branch")]
    #[test_case("true or str:regex_match('中','(')", true; "short circuit or")]
    #[test_case("false and str:regex_match('中','(')", false; "short circuit and")]
    #[test_case("if('',str:regex_match('中','('),true)", true; "falsy text")]
    #[test_case("false | if(str:regex_match('中','('),true)", true; "piped condition")]
    #[test_case("map([0],x=>if(false,str:regex_match('中','('),@x))==[0]", true; "callback body")]
    fn literal_branches_skip_preparation_but_keep_inspection(
        source: &str,
        expected: bool,
    ) {
        let expr = parse(source).unwrap();
        let warning = expr.regex_warnings().pop().unwrap();
        assert_eq!(warning.kind, Kind::Domain);
        assert_eq!(&source[warning.span], "'('");
        let pattern = expr
            .terms
            .iter()
            .find_map(|t| t.node.literal_pattern())
            .unwrap()
            .1;
        for _ in 0..2 {
            let p = expr.bind(&[]).unwrap().optimized();
            assert!(pattern.get().is_none());
            assert_eq!(p.eval(&[]), Ok(Some(Value::Bool(expected))));
            assert!(pattern.get().is_none());
        }
    }

    #[test]
    fn other_occurrences_keep_shared_lambda_reachable() {
        let expr =
            parse("(x=>str:regex_match('x','x')) as @f; if(false,@f(1),@f(2))").unwrap();
        let pattern = expr
            .terms
            .iter()
            .find_map(|t| t.node.literal_pattern())
            .unwrap()
            .1;
        let opt = expr.bind(&[]).unwrap().optimized();
        assert!(matches!(pattern.get(), Some(Ok(_))));
        assert_eq!(opt.eval(&[]), Ok(Some(Value::Bool(true))));
    }

    #[test]
    fn host_or_dynamic_condition_keeps_both_arguments_reachable() {
        let expr = crate::parse_with_functions(
            "if(false,str:regex_match('a','a'),false)",
            &[("if", 3)],
        )
        .unwrap();
        let p = expr.bind(&[]).unwrap().optimized();
        let pattern = expr
            .terms
            .iter()
            .find_map(|t| t.node.literal_pattern())
            .unwrap()
            .1;
        assert!(matches!(pattern.get(), Some(Ok(_))));
        assert_eq!(
            p.eval_with(&[], &mut |name, args| {
                assert_eq!(name, "if");
                assert_eq!(
                    args,
                    [Value::Bool(false), Value::Bool(true), Value::Bool(false)]
                );
                Ok(args[1].clone())
            }),
            Ok(Some(Value::Bool(true)))
        );

        let expr = parse("if(@live,str:regex_match('a','a'),str:regex_match('b','b'))")
            .unwrap();
        let p = expr.bind(&["live"]).unwrap().optimized();
        let patterns = expr.terms.iter().filter_map(|t| t.node.literal_pattern());
        let states: Vec<_> = patterns
            .map(|(_, p)| matches!(p.get(), Some(Ok(_))))
            .collect();
        assert_eq!(states, [true, true]);
        for live in [true, false] {
            assert_eq!(p.eval(&[Value::Bool(live)]), Ok(Some(Value::Bool(true))));
        }
    }

    #[test]
    fn skipped_constants_leave_work_for_following_statements() {
        let p =
            parse("if(false,fmt('%(:750000)',0),null); str:len(fmt('%(:400000)',1))")
                .unwrap()
                .bind(&[])
                .unwrap();
        let opt = p.optimized();
        assert!(opt.code.last_term().folded.get().is_some());
        assert_eq!(opt.eval(&[]), Ok(Some(Value::Int(400000))));
    }
}
