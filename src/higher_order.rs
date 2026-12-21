//! Signatures and evaluation of array functions that take callbacks.
use crate::{
    Error, Function, Host, Kind, Value,
    Value::*,
    diagnostic::EvalState,
    eval::run,
    program::{Code, Id, Node, Term},
    value,
};
use std::{borrow::Cow, ops::RangeInclusive, sync::Arc};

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
    Filter => "filter", UNARY;
    FilterIndex => "filter_index", UNARY;
    FlatMap => "flat_map", UNARY;
    GroupBy => "group_by", UNARY;
    Map => "map", UNARY;
    Partition => "partition", UNARY;
    Reduce => "reduce", ACCUMULATE;
    Scan => "scan", ACCUMULATE;
    SortBy => "sort_by", UNARY;
    TakeWhile => "take_while", UNARY;
}

impl Operation {
    pub fn can_fold(self) -> bool {
        !matches!(self, Self::Filter | Self::Map | Self::SortBy)
    }
}

enum Callable<T> {
    Local { slot: usize, body: Id },
    Stored(T),
}

pub(super) struct Call<'a> {
    pub terms: &'a Arc<Code>,
    pub site: &'a Term,
    pub operation: Operation,
    pub depth: usize,
}

impl Call<'_> {
    pub fn eval(
        self,
        args: &[Id],
        slots: &mut [Cow<'_, Value>],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let signature = self.operation.signature();
        let mut arg =
            |i: usize| run(self.terms, args[i], slots, budget, host, self.depth + 1);
        let input = arg(0)?;
        let acc = signature.seed_index.map_or(Ok(Null), &mut arg)?;
        // Only arrays need a callable value. A direct lambda has
        // no work here, but other arguments can bind, print or fail.
        let callback = args[signature.callback_index];
        let candidate = match self.terms[callback].node {
            Node::Lambda(slot, _, body) => Callable::Local { slot, body },
            _ => Callable::Stored(arg(signature.callback_index)?),
        };
        let List(items) = input else {
            return match input {
                Null if self.operation == Operation::Reduce => Ok(acc),
                Null => Ok(Null),
                _ => Err(self.site.error(Kind::Type)),
            };
        };
        let function = match candidate {
            Callable::Local { slot, body } => Callable::Local { slot, body },
            Callable::Stored(value) => Callable::Stored(
                Function::from_argument(value, signature.callback_arity, budget)
                    .map_err(|kind| self.site.error(kind))?,
            ),
        };
        self.apply(function, items, acc, slots, budget, host)
    }

    fn apply(
        self,
        function: Callable<Function>,
        items: Vec<Value>,
        mut acc: Value,
        slots: &mut [Cow<'_, Value>],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let Self {
            terms,
            site: t,
            operation,
            depth,
        } = self;
        use Operation::*;
        let name = operation.name();
        // The operation owns failures outside the callback body, even
        // when the callback itself came from another source.
        let item_error = |state: &mut EvalState, index, kind| {
            state.frame(terms, t, terms, Some((name, index)));
            t.error(kind)
        };
        let mut out = Vec::new();
        if matches!(operation, Reduce | Scan) {
            for (index, item) in items.into_iter().enumerate() {
                let step = Some((name, index));
                acc = match function {
                    Callable::Stored(ref f) => f
                        .invoke(vec![acc, item], budget, host, depth)
                        .inspect_err(|_| budget.frame(terms, t, f.code(), step))?,
                    Callable::Local { slot, body } => {
                        slots[slot] = Cow::Owned(acc);
                        slots[slot + 1] = Cow::Owned(item);
                        run(terms, body, slots, budget, host, depth + 1)
                            .inspect_err(|_| budget.frame(terms, t, terms, step))?
                    }
                };
                if operation == Scan {
                    budget
                        .charge(&acc)
                        .map_err(|k| item_error(budget, index, k))?;
                    out.push(acc.clone());
                }
            }
            return Ok(if operation == Scan { List(out) } else { acc });
        }
        let short_circuit = matches!(operation, Any | All);
        let mut keyed: Vec<(Value, Value)> = Vec::new();
        let mut rejected = Vec::new();
        let mut groups = Groups::default();
        for (index, v) in items.into_iter().enumerate() {
            let step = Some((name, index));
            let (result, original) = match function {
                Callable::Stored(ref f) => {
                    let original = if short_circuit {
                        Null
                    } else {
                        budget
                            .charge(&v)
                            .map_err(|k| item_error(budget, index, k))?;
                        v.clone()
                    };
                    (
                        f.invoke(vec![v], budget, host, depth)
                            .inspect_err(|_| budget.frame(terms, t, f.code(), step))?,
                        original,
                    )
                }
                Callable::Local { slot, body } => {
                    slots[slot] = Cow::Owned(v);
                    let result = run(terms, body, slots, budget, host, depth + 1)
                        .inspect_err(|_| budget.frame(terms, t, terms, step))?;
                    (
                        result,
                        std::mem::replace(&mut slots[slot], Cow::Owned(Null))
                            .into_owned(),
                    )
                }
            };
            match operation {
                SortBy => {
                    result
                        .check_key()
                        .map_err(|k| item_error(budget, index, k))?;
                    keyed.push((result, original));
                }
                Map => out.push(result),
                Any | All => {
                    let matched = value::truthy(&result);
                    if matched == (operation == Any) {
                        return Ok(Bool(matched));
                    }
                }
                GroupBy => groups
                    .push(result, original, budget)
                    .map_err(|k| item_error(budget, index, k))?,
                FlatMap => match result {
                    List(items) => out.extend(items),
                    other => out.push(other),
                },
                // tva partition accepts only literal true in the first group.
                Partition if result != Bool(true) => rejected.push(original),
                Partition => out.push(original),
                FilterIndex if value::truthy(&result) => out.push(Int(index as i64)),
                Filter | TakeWhile if value::truthy(&result) => out.push(original),
                TakeWhile => break,
                FilterIndex | Filter => {}
                Reduce | Scan => unreachable!(),
            }
        }
        if short_circuit {
            return Ok(Bool(operation == All));
        }
        if operation == GroupBy {
            return Ok(groups.finish());
        }
        if operation == Partition {
            return Ok(List(vec![List(out), List(rejected)]));
        }
        if operation == SortBy {
            // Each key was validated once before sorting.
            keyed.sort_by(|a, b| a.0.key_order(&b.0));
            out.extend(keyed.into_iter().map(|(_, v)| v));
        }
        Ok(List(out))
    }
}

/// Keep one copy of each key and restore first-seen order when emitting pairs.
#[derive(Default)]
struct Groups(std::collections::BTreeMap<String, (usize, Vec<Value>)>);

impl Groups {
    fn push(
        &mut self,
        key: Value,
        item: Value,
        budget: &mut EvalState,
    ) -> Result<(), Kind> {
        let Text(key) = key else {
            return Err(Kind::Type);
        };
        // Charge the text inspected on each lookup. A new key also creates
        // a text value, a key/value pair and a list of original records.
        budget.spend(key.len())?;
        let next = self.0.len();
        let (_, items) = match self.0.entry(key) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                budget.spend(3)?;
                entry.insert((next, Vec::new()))
            }
        };
        items.push(item);
        Ok(())
    }

    fn finish(self) -> Value {
        let mut out = vec![Null; self.0.len()];
        for (key, (index, items)) in self.0 {
            out[index] = List(vec![Text(key), List(items)]);
        }
        List(out)
    }
}
