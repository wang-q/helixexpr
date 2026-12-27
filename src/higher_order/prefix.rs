//! A prefix can take items from adjacent array calls without building their arrays.
use super::{Call, Callable, Item, Operation, PrefixAction, Prepared};
use crate::{
    Error, Function, Host, SharedList, Value,
    Value::{List, Null},
    builtin::Series,
    diagnostic::EvalState,
    eval::run,
    program::{self, Id, Node},
    value,
};

struct Pending<'a> {
    call: Call<'a>,
    args: &'a [Id],
    has_placeholder: bool,
}

struct Stage<'a> {
    call: Call<'a>,
    function: Callable<'a, Function>,
    seed: Value,
    index: usize,
}

impl<'a> Stage<'a> {
    fn new(call: Call<'a>, function: Callable<'a, Function>, seed: Value) -> Self {
        Self {
            call,
            function,
            seed,
            index: 0,
        }
    }
}

impl<'a> Call<'a> {
    #[inline(never)]
    pub(super) fn eval_prefix(
        &self,
        mut source: Id,
        predicate: Id,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let mut depth = self.depth + 1;
        let mut pending = Vec::new();
        let (call, prepared) = loop {
            let mut term = &self.terms[source];
            let mut placeholder_source = None;
            if let Node::Call(program::Call::Pipe { array_first }, args) = &term.node {
                term.enter(depth, budget)?;
                depth += 1;
                let binding = &self.terms[args[0]];
                if *array_first
                    && let Node::Bind(_, left) = binding.node
                    && self.terms.is_prefix_stage(left)
                {
                    // Keep the wrapper's work and depth, but there is no
                    // array value to assign to this single-use slot.
                    binding.enter(depth, budget)?;
                    placeholder_source = Some(left);
                } else {
                    run(self.terms, args[0], slots, budget, host, depth)?;
                }
                term = &self.terms[args[1]];
            }
            if placeholder_source.is_none() {
                term.enter(depth, budget)?;
            }
            let (call, input, args) = match &term.node {
                Node::ArrayCall(operation, input, args) => (
                    Self {
                        terms: self.terms,
                        site: term,
                        operation: *operation,
                        depth,
                        wrapper: None,
                    },
                    *input,
                    args.as_slice(),
                ),
                Node::Apply(app) => {
                    let (operation, body) = self
                        .terms
                        .alias_operation(app)
                        .expect("prefix stage requires a known array operation");
                    let args = &app.args[1..];
                    (
                        Self {
                            terms: self.terms,
                            site: &self.terms[body],
                            operation,
                            depth,
                            wrapper: Some(term),
                        },
                        self.terms.array_input(args[0], operation),
                        args,
                    )
                }
                _ => unreachable!("prefix pipeline requires a resolved array stage"),
            };
            let has_placeholder = placeholder_source.is_some();
            if let Some(left) = placeholder_source
                .or_else(|| self.terms.is_prefix_stage(args[0]).then_some(args[0]))
            {
                pending.push(Pending {
                    call,
                    args,
                    has_placeholder,
                });
                source = left;
                depth += 1;
            } else {
                let prepared = call.prepare(input, args, slots, budget, host)?;
                break (call, prepared);
            }
        };

        // The input and other arguments are evaluated from source to sink,
        // before the first item. Missing input still evaluates the arguments
        // but does not require them to hold callable values.
        let mut stages = Vec::with_capacity(pending.len() + 1);
        let items = match prepared {
            Prepared::Ready {
                items,
                seed,
                function,
            } => {
                stages.push(Stage::new(call, function, seed));
                Some(items)
            }
            Prepared::Missing(_) => None,
        };
        for Pending {
            call,
            args,
            has_placeholder,
        } in pending.into_iter().rev()
        {
            if has_placeholder {
                // An explicit pipe enters its right-hand call after the
                // left side, even when the placeholder slot isn't assigned.
                let site = call.wrapper.unwrap_or(call.site);
                site.enter(call.depth, budget)?;
                self.terms[args[0]].enter(call.depth + 1, budget)?;
            }
            let (seed, callback) = call.prepare_args(args, slots, budget, host)?;
            if items.is_some() {
                let function = call.check_callback(callback, budget)?;
                stages.push(Stage::new(call, function, seed));
            }
        }
        let callback = self.callback(predicate, slots, budget, host)?;
        let Some(items) = items else {
            return Ok(Null);
        };
        let predicate = self.check_callback(callback, budget)?;
        budget.traverse(items.len(), |budget| {
            self.collect_prefix(&items, stages, predicate, slots, budget, host)
        })
    }

    fn collect_prefix(
        &self,
        items: &Series,
        mut stages: Vec<Stage<'a>>,
        predicate: Callable<'a, Function>,
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        let mut out = Vec::new();
        let mut source_index = 0;
        // A flat_map expansion resumes at the next stage. Nested expansions
        // are consumed before earlier ones resume, without recursive calls.
        let mut pending: Vec<(usize, SharedList, usize)> = Vec::new();
        'next_item: loop {
            let (start, mut item) = loop {
                if let Some((start, values, index)) = pending.last_mut() {
                    if let Some(value) = values.get(*index) {
                        *index += 1;
                        break (*start, Item::Value(value.clone()));
                    }
                    pending.pop();
                } else if source_index < items.len() {
                    let item = Item::Source(items, source_index);
                    source_index += 1;
                    break (0, item);
                } else {
                    break 'next_item;
                }
            };
            for (i, stage) in stages.iter_mut().enumerate().skip(start) {
                let Stage {
                    call,
                    function,
                    seed,
                    index,
                } = stage;
                let current = *index;
                *index += 1;
                if call.operation == Operation::Scan {
                    let acc = std::mem::replace(seed, Null);
                    let result = call.advance(
                        function,
                        (current, &mut item),
                        acc,
                        slots,
                        budget,
                        host,
                    );
                    *seed = call.wrap_result(budget, result)?;
                    item = Item::Value(seed.clone());
                    continue;
                }
                let result = call.invoke_item(
                    function,
                    (&mut item, current),
                    slots,
                    budget,
                    host,
                );
                let result = call.wrap_result(budget, result)?;
                match call.operation {
                    Operation::Map => item = Item::Value(result),
                    Operation::Filter if value::truthy(&result) => {}
                    Operation::Filter => continue 'next_item,
                    Operation::FlatMap => match result {
                        List(values) => {
                            if !values.is_empty() {
                                pending.push((i + 1, values, 0));
                            }
                            continue 'next_item;
                        }
                        other => item = Item::Value(other),
                    },
                    _ => unreachable!("operation cannot produce prefix items"),
                }
            }
            let index = out.len();
            let result =
                self.invoke_item(&predicate, (&mut item, index), slots, budget, host);
            let result = self.wrap_result(budget, result)?;
            let action = self.operation.prefix_action(&result);
            if action == PrefixAction::StopBefore {
                break;
            }
            let spent = self.spend_at(index, 1, budget);
            self.wrap_result(budget, spent)?;
            out.push(item.into_value());
            if action == PrefixAction::StopAfter {
                break;
            }
        }
        let result = List(out.into());
        // A fused alias skips the body term that normally checks result depth.
        // Report the failure there before returning to the outer call.
        if self.wrapper.is_some() {
            budget
                .check_depth(&result)
                .map_err(|kind| self.wrapped_error(budget, kind))?;
        }
        Ok(result)
    }

    fn invoke_item(
        &self,
        function: &Callable<'_, Function>,
        (item, index): (&mut Item<'_>, usize),
        slots: &mut [Value],
        budget: &mut EvalState,
        host: &mut Host<'_>,
    ) -> Result<Value, Error> {
        self.spend_at(index, 1, budget)?;
        match function {
            Callable::Stored(f) => f
                .invoke([item.read()], Vec::new(), budget, host, self.depth)
                .inspect_err(|_| self.frame(index, f.code(), budget)),
            Callable::Local(local) => item
                .bind(local.item, slots, budget)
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
}
