//! Signatures and evaluation of array functions that take callbacks.
use crate::{
    Error, Function, Host, Kind, LimitReason, Value,
    Value::*,
    builtin::{MappedNumbers, Series, integer_at},
    diagnostic::{EvalState, MAX_DEPTH},
    eval::{run, series_input, unpack, unpack_items},
    function::Parameter,
    plan::ArrayInput,
    program::{BoundCode, Id, Lambda as LocalLambda, Node, Term},
    value,
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, btree_map::Entry},
    ops::RangeInclusive,
};

mod prefix;

#[derive(Clone, Copy)]
pub(super) struct Signature {
    pub callback_index: usize,
    pub callback_arity: usize,
    pub seed_index: Option<usize>,
}

impl Signature {
    pub fn arity(self) -> RangeInclusive<usize> {
        let count = self.callback_index + 1;
        count..=count
    }
}

const UNARY: Signature = Signature {
    callback_index: 1,
    callback_arity: 1,
    seed_index: None,
};
const ACCUMULATE: Signature = Signature {
    callback_index: 2,
    callback_arity: 2,
    seed_index: Some(1),
};

macro_rules! array_functions {
    ($($op:ident => $name:literal, $signature:ident;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Operation {
            $($op,)+
        }

        impl Operation {
            pub fn lookup(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$op),)+
                    _ => None,
                }
            }

            fn name(self) -> &'static str {
                match self {
                    $(Self::$op => $name,)+
                }
            }

            pub fn signature(self) -> Signature {
                match self {
                    $(Self::$op => $signature,)+
                }
            }

            #[cfg(test)]
            pub const NAMES: &[&str] = &[$($name,)+];
        }
    };
}

array_functions! {
    All => "all", UNARY;
    Any => "any", UNARY;
    ChunkBy => "chunk_by", UNARY;
    CollectBy => "collect_by", UNARY;
    Filter => "filter", UNARY;
    FilterIndex => "filter_index", UNARY;
    FlatMap => "flat_map", UNARY;
    GroupBy => "group_by", UNARY;
    Map => "map", UNARY;
    Partition => "partition", UNARY;
    Reduce => "reduce", ACCUMULATE;
    Scan => "scan", ACCUMULATE;
    SortBy => "sort_by", UNARY;
    TakeUntil => "take_until", UNARY;
    TakeWhile => "take_while", UNARY;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrefixAction {
    KeepGoing,
    StopBefore,
    StopAfter,
}

impl Operation {
    pub fn can_fold(self) -> bool {
        !matches!(self, Self::Filter | Self::Map | Self::SortBy)
    }

    pub fn takes_prefix(self) -> bool {
        matches!(self, Self::TakeWhile | Self::TakeUntil)
    }

    pub fn produces_items(self) -> bool {
        matches!(self, Self::Map | Self::Filter | Self::FlatMap | Self::Scan)
    }

    fn prefix_action(self, result: &Value) -> PrefixAction {
        match (self, value::truthy(result)) {
            (Self::TakeWhile, false) => PrefixAction::StopBefore,
            (Self::TakeUntil, true) => PrefixAction::StopAfter,
            _ => PrefixAction::KeepGoing,
        }
    }
}

enum Callable<'a, T> {
    Local(Local<'a>),
    Stored(T),
}

struct Local<'a> {
    seed: Option<Parameter<'a>>,
    item: Parameter<'a>,
    lambda: LocalLambda,
}

enum Prepared<'a> {
    Missing(Value),
    Ready {
        items: Series,
        seed: Value,
        function: Callable<'a, Function>,
    },
}

impl Parameter<'_> {
    // A generated row has already passed the producer's depth and work
    // checks. Materialize it only if the operation needs the whole row.
    fn bind_item(
        self,
        items: &Series,
        index: usize,
        slots: &mut [Value],
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        let Some(param) = self.list else {
            slots[self.slot] = items.item(index);
            return Ok(());
        };
        let target = &mut slots[self.slot..self.slot + param.width];
        match items {
            Series::Windows {
                items, width, step, ..
            } => {
                let start = index * step;
                unpack_items(
                    items[start..start + width].iter(),
                    target,
                    &param.span,
                    budget,
                )
            }
            Series::Zip { columns, .. } => unpack_items(
                columns.iter().map(|col| &col[index]),
                target,
                &param.span,
                budget,
            ),
            Series::List(rows) => unpack(&rows[index], target, &param.span, budget),
            Series::Integers { .. } => {
                unpack(&items.item(index), target, &param.span, budget)
            }
        }
    }
}

enum Item<'a> {
    Source(&'a Series, usize),
    Value(Value),
}

impl Item<'_> {
    fn read(&mut self) -> Value {
        match self {
            Self::Source(items, index) => {
                let value = items.item(*index);
                // Several stages can read the same generated row.
                if matches!(items, Series::Windows { .. } | Series::Zip { .. }) {
                    *self = Self::Value(value.clone());
                }
                value
            }
            Self::Value(value) => value.clone(),
        }
    }

    fn into_value(self) -> Value {
        match self {
            Self::Source(items, index) => items.item(index),
            Self::Value(value) => value,
        }
    }

    fn bind(
        &mut self,
        parameter: Parameter<'_>,
        slots: &mut [Value],
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        match self {
            Self::Source(items, index) if parameter.list.is_some() => {
                parameter.bind_item(items, *index, slots, budget)
            }
            _ => parameter.bind(self.read(), slots, budget),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Call<'a> {
    pub terms: &'a BoundCode,
    pub site: &'a Term,
    pub operation: Operation,
    pub depth: usize,
    /// Outer function call frame for a call through a known built-in reference.
    pub wrapper: Option<&'a Term>,
}

impl<'a> Call<'a> {
    pub fn wrapper_frame(&self, budget: &mut EvalState) {
        if let Some(site) = self.wrapper {
            budget.frame(self.terms, site, self.terms, None);
        }
    }

    pub fn wrapped_error(&self, budget: &mut EvalState, error: Error) -> Error {
        self.wrapper_frame(budget);
        error
    }

    pub fn wrap_result<T>(
        &self,
        budget: &mut EvalState,
        result: Result<T, Error>,
    ) -> Result<T, Error> {
        if result.is_err() {
            self.wrapper_frame(budget);
        }
        result
    }

    pub fn eval(
        self,
        source: ArrayInput,
        args: &[Id],
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        if matches!(source, ArrayInput::PrefixPipeline) {
            return self.eval_prefix(args[0], args[1], slots, budget, host);
        }
        let (items, acc, function) =
            match self.prepare(source, args, slots, budget, host)? {
                Prepared::Missing(value) => return Ok(value),
                Prepared::Ready {
                    items,
                    seed,
                    function,
                } => (items, seed, function),
            };
        // Choose how to read an item once for the entire traversal.
        let result = budget.traverse(items.len(), |budget| match &items {
            Series::List(values) => self.apply(
                function,
                (&items, |i: usize| values[i].clone()),
                acc,
                slots,
                budget,
                host,
            ),
            Series::Integers { start, step, .. } => self.apply(
                function,
                (&items, |i| integer_at(*start, *step, i)),
                acc,
                slots,
                budget,
                host,
            ),
            Series::Windows { .. } | Series::Zip { .. } => {
                // Predicates and key selectors may read a row twice.
                // Keep just the current row for the second read.
                let mut cached: Option<(usize, Value)> = None;
                let read = |index| {
                    if let Some((i, value)) = &cached
                        && *i == index
                    {
                        return value.clone();
                    }
                    let value = items.item(index);
                    cached = Some((index, value.clone()));
                    value
                };
                self.apply(function, (&items, read), acc, slots, budget, host)
            }
        });
        self.wrap_result(budget, result)
    }

    fn prepare(
        &self,
        source: ArrayInput,
        args: &[Id],
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Prepared<'a>, Error> {
        let mut input = match source {
            ArrayInput::Series => {
                series_input(self.terms, args[0], slots, budget, host, self.depth + 1)?
                    .ok_or(Null)
            }
            ArrayInput::Value => {
                match run(self.terms, args[0], slots, budget, host, self.depth + 1)? {
                    List(items) => Ok(Series::List(items)),
                    other => Err(other),
                }
            }
            ArrayInput::PrefixPipeline => {
                unreachable!("prefix pipeline prepares its own source")
            }
        };
        // Temporary arguments have now been dropped. Discard unused tails
        // before the seed or callback can allocate other large values.
        if let Ok(Series::Zip { columns, count }) = &mut input {
            for column in columns {
                column.trim_unshared_tail(*count);
            }
        }
        let (seed, callback) = self.prepare_args(args, slots, budget, host)?;
        let items = match input {
            Ok(items) => items,
            Err(Null) if self.operation == Operation::Reduce => {
                return Ok(Prepared::Missing(seed));
            }
            Err(Null) => return Ok(Prepared::Missing(Null)),
            Err(_) => {
                let error = self.site.error(Kind::Type);
                return Err(self.wrapped_error(budget, error));
            }
        };
        let function = self.check_callback(callback, budget)?;
        Ok(Prepared::Ready {
            items,
            seed,
            function,
        })
    }

    fn prepare_args(
        &self,
        args: &[Id],
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<(Value, Callable<'a, Value>), Error> {
        let signature = self.operation.signature();
        let seed = signature.seed_index.map_or(Ok(Null), |i| {
            run(self.terms, args[i], slots, budget, host, self.depth + 1)
        })?;
        // Only arrays need a callable value. A direct lambda has
        // no work here, but other arguments can bind, print or fail.
        let callback =
            self.callback(args[signature.callback_index], slots, budget, host)?;
        Ok((seed, callback))
    }

    fn callback(
        &self,
        id: Id,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Callable<'a, Value>, Error> {
        Ok(match &self.terms[id].node {
            Node::Lambda(lambda) => {
                let mut params = lambda.parameters(self.terms);
                Callable::Local(Local {
                    seed: self
                        .operation
                        .signature()
                        .seed_index
                        .and_then(|_| params.next()),
                    item: params.next().expect("checked callback arity"),
                    lambda: *lambda,
                })
            }
            _ => Callable::Stored(run(
                self.terms,
                id,
                slots,
                budget,
                host,
                self.depth + 1,
            )?),
        })
    }

    fn check_callback(
        &self,
        callback: Callable<'a, Value>,
        budget: &mut EvalState,
    ) -> Result<Callable<'a, Function>, Error> {
        Ok(match callback {
            Callable::Local(local) => Callable::Local(local),
            Callable::Stored(value) => {
                let function = Function::from_argument(
                    value,
                    self.operation.signature().callback_arity,
                    budget,
                );
                match function {
                    Ok(function) => Callable::Stored(function),
                    Err(kind) => {
                        let error = self.site.error(kind);
                        return Err(self.wrapped_error(budget, error));
                    }
                }
            }
        })
    }

    fn frame(&self, index: usize, callee: &BoundCode, budget: &mut EvalState) {
        budget.frame(
            self.terms,
            self.site,
            callee,
            Some((self.operation.name(), index)),
        );
    }

    fn spend_at(
        &self,
        index: usize,
        cost: usize,
        budget: &mut EvalState,
    ) -> Result<(), Error> {
        budget.spend(cost).map_err(|kind| {
            self.frame(index, self.terms, budget);
            self.site.error(kind)
        })
    }

    fn advance(
        &self,
        function: &Callable<'_, Function>,
        (index, item): (usize, &mut Item<'_>),
        acc: Value,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.spend_at(index, 1, budget)?;
        match function {
            Callable::Stored(f) => f
                .invoke([acc, item.read()], Vec::new(), budget, host, self.depth)
                .inspect_err(|_| self.frame(index, f.code(), budget)),
            Callable::Local(local) => local
                .seed
                .expect("accumulator")
                .bind(acc, slots, budget)
                .and_then(|()| item.bind(local.item, slots, budget))
                .and_then(|()| {
                    local.lambda.run_body(
                        self.terms,
                        Vec::new(),
                        slots,
                        budget,
                        host,
                        self.depth + 1,
                    )
                })
                .inspect_err(|_| self.frame(index, self.terms, budget)),
        }
    }

    fn invoke_unary(
        &self,
        function: &Callable<'_, Function>,
        (items, index, read): (&Series, usize, impl FnOnce(usize) -> Value),
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.spend_at(index, 1, budget)?;
        let (terms, depth) = (self.terms, self.depth);
        match function {
            Callable::Stored(f) => f
                .invoke([read(index)], Vec::new(), budget, host, depth)
                .inspect_err(|_| self.frame(index, f.code(), budget)),
            Callable::Local(local) => {
                let body = &terms[local.lambda.body];
                let slot = local.item.slot;
                let result = if local.item.list.is_some()
                    || terms.parameters[local.lambda.index].needs_option_setup()
                {
                    local
                        .item
                        .bind_item(items, index, slots, budget)
                        .and_then(|()| {
                            local.lambda.run_body(
                                terms,
                                Vec::new(),
                                slots,
                                budget,
                                host,
                                depth + 1,
                            )
                        })
                } else {
                    // A leaf cannot read this parameter indirectly or let it escape.
                    match &body.node {
                        Node::Slot(i) if *i == slot => {
                            body.enter(depth + 1, budget).map(|_| read(index))
                        }
                        Node::Literal(_) | Node::Input(_) | Node::Slot(_) => {
                            body.run(terms, slots, budget, host, depth + 1)
                        }
                        _ => {
                            slots[slot] = read(index);
                            body.run(terms, slots, budget, host, depth + 1)
                        }
                    }
                };
                result.inspect_err(|_| self.frame(index, terms, budget))
            }
        }
    }

    pub fn aggregate_map(
        &self,
        source: ArrayInput,
        args: &[Id],
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
        (consumer, mean): (&Term, bool),
    ) -> Result<Value, Error> {
        let Prepared::Ready {
            items, function, ..
        } = self.prepare(source, args, slots, budget, host)?
        else {
            return Err(consumer.error(Kind::Type));
        };
        let len = items.len();
        let mut numbers = MappedNumbers::default();
        let mut too_deep = false;
        budget.traverse(len, |budget| {
            for index in 0..len {
                let value = self.invoke_unary(
                    &function,
                    (&items, index, |i| items.item(i)),
                    slots,
                    budget,
                    host,
                )?;
                self.spend_at(index, 1, budget)?;
                if matches!(value, List(_) | Lambda(_)) {
                    too_deep |= value.info().depth >= MAX_DEPTH;
                }
                numbers.push(&value);
            }
            Ok(())
        })?;
        drop(items);
        // A bad aggregate element cannot hide a later callback failure or
        // a map result that exceeds the depth limit. Pay for aggregation last.
        if too_deep {
            return Err(self.site.error(budget.limit(LimitReason::Depth)));
        }
        budget.spend(len).map_err(|kind| consumer.error(kind))?;
        numbers.finish(mean).map_err(|kind| consumer.error(kind))
    }

    fn apply(
        self,
        function: Callable<'_, Function>,
        (items, mut item): (&Series, impl FnMut(usize) -> Value),
        mut acc: Value,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let &Self {
            terms,
            site: t,
            operation,
            ..
        } = &self;
        use Operation::*;
        let name = operation.name();
        let len = items.len();
        // The operation owns failures outside the callback body, even
        // when the callback itself came from another source.
        let item_error = |state: &mut EvalState, index, kind| {
            state.frame(terms, t, terms, Some((name, index)));
            t.error(kind)
        };
        let mut out = Vec::new();
        if matches!(operation, Reduce | Scan) {
            for index in 0..len {
                acc = self.advance(
                    &function,
                    (index, &mut Item::Source(items, index)),
                    acc,
                    slots,
                    budget,
                    host,
                )?;
                if operation == Scan {
                    budget.spend(1).map_err(|k| item_error(budget, index, k))?;
                    out.push(acc.clone());
                }
            }
            return Ok(if operation == Scan {
                List(out.into())
            } else {
                acc
            });
        }
        let short_circuit = matches!(operation, Any | All);
        let mut keyed: Vec<(Value, Value)> = Vec::new();
        let mut chunk: Option<(Value, Vec<Value>)> = None;
        let mut rejected = Vec::new();
        let mut text_groups = Groups::new();
        let mut groups = Groups::new();
        // Only read the current item. Short-circuiting leaves the tail untouched.
        for index in 0..len {
            let charge = |state: &mut EvalState, n| {
                state.spend(n).map_err(|k| item_error(state, index, k))
            };
            let result = self.invoke_unary(
                &function,
                (items, index, &mut item),
                slots,
                budget,
                host,
            )?;
            let item = match operation {
                SortBy | ChunkBy | CollectBy => {
                    budget
                        .charge(&result)
                        .and_then(|_| result.check_key())
                        .map_err(|k| item_error(budget, index, k))?;
                    charge(budget, 1)?;
                    if operation == SortBy {
                        keyed.push((result, item(index)));
                    } else if operation == CollectBy {
                        groups
                            .push(GroupKey(result), item(index), budget)
                            .map_err(|k| item_error(budget, index, k))?;
                    } else if let Some((key, items)) = &mut chunk
                        && key.key_order(&result).is_eq()
                    {
                        items.push(item(index));
                    } else {
                        // Only the current run needs a key. A returning key
                        // starts a new run, even if it occurred before.
                        charge(budget, 1)?;
                        if let Some((_, items)) =
                            chunk.replace((result, vec![item(index)]))
                        {
                            out.push(List(items.into()));
                        }
                    }
                    continue;
                }
                Map => result,
                Any | All => {
                    let matched = value::truthy(&result);
                    if matched == (operation == Any) {
                        return Ok(Bool(matched));
                    }
                    continue;
                }
                GroupBy => {
                    let Text(key) = result else {
                        return Err(item_error(budget, index, Kind::Type));
                    };
                    charge(budget, key.len() + 1)?;
                    text_groups
                        .push(key, item(index), budget)
                        .map_err(|k| item_error(budget, index, k))?;
                    continue;
                }
                FlatMap => match result {
                    List(items) => {
                        charge(budget, items.len())?;
                        out.extend_from_slice(&items);
                        continue;
                    }
                    other => other,
                },
                Filter | Partition if value::truthy(&result) => item(index),
                Partition => {
                    charge(budget, 1)?;
                    rejected.push(item(index));
                    continue;
                }
                FilterIndex if value::truthy(&result) => Int(index as i64),
                TakeWhile | TakeUntil => match operation.prefix_action(&result) {
                    PrefixAction::KeepGoing => item(index),
                    PrefixAction::StopBefore => break,
                    PrefixAction::StopAfter => {
                        charge(budget, 1)?;
                        out.push(item(index));
                        break;
                    }
                },
                FilterIndex | Filter => continue,
                Reduce | Scan => unreachable!(),
            };
            charge(budget, 1)?;
            out.push(item);
        }
        if short_circuit {
            return Ok(Bool(operation == All));
        }
        if operation == GroupBy {
            return Ok(text_groups.finish(Text));
        }
        if operation == CollectBy {
            return Ok(groups.finish(|key| key.0));
        }
        if let Some((_, items)) = chunk {
            out.push(List(items.into()));
        }
        if operation == Partition {
            budget.spend(2).map_err(|k| t.error(k))?;
            return Ok(List(vec![List(out.into()), List(rejected.into())].into()));
        }
        if operation == SortBy {
            // Each key was validated once before sorting.
            keyed.sort_by(|a, b| a.0.key_order(&b.0));
            out.extend(keyed.into_iter().map(|(_, v)| v));
        }
        Ok(List(out.into()))
    }
}

// Validated keys use collection ordering, including for nested NaNs.
struct GroupKey(Value);

impl Ord for GroupKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.key_order(&other.0)
    }
}

impl PartialOrd for GroupKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for GroupKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for GroupKey {}

/// Keep one copy of each key and restore first-seen order when emitting pairs.
struct Groups<K>(BTreeMap<K, (usize, Vec<Value>)>);

impl<K: Ord> Groups<K> {
    fn new() -> Self {
        Self(BTreeMap::new())
    }

    fn push(&mut self, key: K, item: Value, budget: &mut EvalState) -> Result<(), Kind> {
        let next = self.0.len();
        let (_, items) = match self.0.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                // One output pair with a key and a list of members.
                budget.spend(3)?;
                entry.insert((next, Vec::new()))
            }
        };
        items.push(item);
        Ok(())
    }

    fn finish(self, into_value: impl Fn(K) -> Value) -> Value {
        let mut out = vec![Null; self.0.len()];
        for (key, (index, items)) in self.0 {
            out[index] = List([into_value(key), List(items.into())].into());
        }
        List(out.into())
    }
}
