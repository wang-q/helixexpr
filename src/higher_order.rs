//! Array traversal after argument evaluation and callback validation.
use super::{
    Arc, Code, Cow, Error, EvalState, Function, Host, Id, Term, Value, Value::*, run,
    value,
};

pub(super) enum Callable {
    Local { slot: usize, body: Id },
    Stored(Function),
}

pub(super) struct Call<'a> {
    pub terms: &'a Arc<Code>,
    pub site: &'a Term,
    pub name: &'a str,
    pub function: Callable,
    pub depth: usize,
}

impl Call<'_> {
    pub fn apply(
        self,
        items: Vec<Value>,
        mut acc: Value,
        slots: &mut [Cow<'_, Value>],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let Self {
            terms,
            site: t,
            name,
            function,
            depth,
        } = self;
        // The operation owns failures outside the callback body, even
        // when the callback itself came from another source.
        let item_error = |state: &mut EvalState, index, kind| {
            state.frame(terms, t, terms, Some((name, index)));
            t.error(kind)
        };
        let mut out = Vec::new();
        if matches!(name, "reduce" | "scan") {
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
                if name == "scan" {
                    budget
                        .charge(&acc)
                        .map_err(|k| item_error(budget, index, k))?;
                    out.push(acc.clone());
                }
            }
            return Ok(if name == "scan" { List(out) } else { acc });
        }
        let short_circuit = matches!(name, "any" | "all");
        let mut keyed: Vec<(Value, Value)> = Vec::new();
        let mut rejected = Vec::new();
        let mut groups = value::Groups::default();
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
            match name {
                "sort_by" => {
                    result
                        .check_key()
                        .map_err(|k| item_error(budget, index, k))?;
                    keyed.push((result, original));
                }
                "map" => out.push(result),
                "any" | "all" => {
                    let matched = value::truthy(&result);
                    if matched == (name == "any") {
                        return Ok(Bool(matched));
                    }
                }
                "group_by" => groups
                    .push(result, original, budget)
                    .map_err(|k| item_error(budget, index, k))?,
                "flat_map" => match result {
                    List(items) => out.extend(items),
                    other => out.push(other),
                },
                // tva partition accepts only literal true in the first group.
                "partition" if result != Bool(true) => rejected.push(original),
                "partition" => out.push(original),
                "filter_index" if value::truthy(&result) => out.push(Int(index as i64)),
                "filter_index" => {}
                _ if value::truthy(&result) => out.push(original),
                "take_while" => break,
                _ => {}
            }
        }
        if short_circuit {
            return Ok(Bool(name == "all"));
        }
        if name == "group_by" {
            return Ok(groups.finish());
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
}
