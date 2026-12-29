//! Execution plans for resolved built-ins and directly combined calls.
use crate::{
    Value,
    builtin::{Builtin, ListQuery, MemberIndex, RegexOp},
    diagnostic::LIMIT,
    higher_order::Operation,
    program::{Application, ApplyTarget, Cached, Call, Code, Id, Node},
    transform::PatternSource,
};
use std::sync::OnceLock;

pub(super) struct BuiltinCall {
    pub plan: Plan,
    pub args: Vec<Id>,
}

impl std::fmt::Debug for BuiltinCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match &self.plan {
            Plan::Ordinary(op, _)
            | Plan::KnownLambda(op, _)
            | Plan::SeriesQuery(op, _)
            | Plan::SplitQuery(op, _)
            | Plan::MapAggregate(op) => op.name(),
            Plan::Regex(op, _) => op.name(),
            Plan::Members(_) => Builtin::Contains.name(),
        };
        f.debug_tuple(name).field(&self.args).finish()
    }
}

pub(super) enum Plan {
    // Indices refer to the signature, in argument evaluation order.
    Ordinary(Builtin, Box<[usize]>),
    KnownLambda(Builtin, Box<Value>),
    Regex(RegexOp, PatternSource),
    Members(Box<Members>),
    SeriesQuery(Builtin, ListQuery),
    SplitQuery(Builtin, ListQuery),
    MapAggregate(Builtin),
}

pub(super) enum Fold {
    Skip,
    Once,
    Recheck,
}

impl Plan {
    pub fn folding(&self) -> Fold {
        match self {
            Self::Ordinary(op, _) if !op.can_fold() => Fold::Skip,
            Self::MapAggregate(_) => Fold::Skip,
            // Capture expansion can require more work up front than is charged.
            Self::Regex(RegexOp::Replace, _) => Fold::Recheck,
            _ => Fold::Once,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ArrayInput {
    Value,
    Series,
    PrefixPipeline,
}

#[derive(Default)]
pub(super) struct Members {
    pub list: OnceLock<Cached>,
    pub index: MemberIndex,
}

impl Code {
    pub fn is_prefix_stage(&self, mut id: Id) -> bool {
        if let Node::Call(Call::Pipe { .. }, args) = &self[id].node {
            id = args[1];
        }
        match &self[id].node {
            Node::ArrayCall(operation, _, _) => operation.produces_items(),
            Node::Apply(app) => self
                .alias_operation(app)
                .is_some_and(|(operation, _)| operation.produces_items()),
            _ => false,
        }
    }

    // A call through a statically known built-in array function reference.
    // Return the operation and the lambda body term used for callback frames.
    pub fn alias_operation(&self, app: &Application) -> Option<(Operation, Id)> {
        let ApplyTarget::Local(options) = &app.target else {
            return None;
        };
        if !options.is_empty() {
            return None;
        }
        let (&target, args) = app.args.split_first()?;
        let Node::Lambda(lambda) = self[target].node else {
            return None;
        };
        if args.len() != lambda.arity {
            return None;
        }
        let Node::ArrayCall(operation, _, _) = self.builtin_reference(target)? else {
            return None;
        };
        Some((*operation, lambda.body))
    }

    pub fn array_input(&self, id: Id, consumer: Operation) -> ArrayInput {
        if consumer.takes_prefix() && self.is_prefix_stage(id) {
            return ArrayInput::PrefixPipeline;
        }
        match self[id].node.ordinary_builtin() {
            Some((op, _)) if op.is_series() => ArrayInput::Series,
            _ => ArrayInput::Value,
        }
    }

    pub fn regex(&self, op: RegexOp, args: Vec<Id>) -> Node {
        let source = match &self[args[1]].node {
            Node::Literal(Value::Text(_)) => PatternSource::Literal(Box::default()),
            Node::Input(_) => PatternSource::Input,
            _ => PatternSource::Dynamic,
        };
        Node::Builtin(BuiltinCall {
            plan: Plan::Regex(op, source),
            args,
        })
    }

    // Host overrides have already been resolved and arity has been checked.
    pub fn builtin(
        &mut self,
        op: Builtin,
        args: Vec<Id>,
        indices: Box<[usize]>,
    ) -> Node {
        let plan = if op == Builtin::Contains && self.reserve_members(args[0]) {
            Plan::Members(Box::default())
        } else if let [id] = args.as_slice()
            && matches!(self[*id].node, Node::Lambda(_))
            && let Some(value) = op.on_known_lambda()
        {
            Plan::KnownLambda(op, Box::new(value))
        } else if let Some(query) = ListQuery::for_builtin(op) {
            match self[args[0]].node.ordinary_builtin() {
                Some((producer, _)) if producer.is_series() => {
                    Plan::SeriesQuery(op, query)
                }
                Some((Builtin::Split, _)) => Plan::SplitQuery(op, query),
                _ => Plan::Ordinary(op, indices),
            }
        } else if matches!(op, Builtin::Sum | Builtin::Mean)
            && matches!(self[args[0]].node, Node::ArrayCall(Operation::Map, ..))
        {
            Plan::MapAggregate(op)
        } else {
            Plan::Ordinary(op, indices)
        };
        Node::Builtin(BuiltinCall { plan, args })
    }

    // Bound retention across all branches and bindings of a script. One slot
    // for the list itself also bounds the number of empty lists.
    fn reserve_members(&mut self, id: Id) -> bool {
        if let Node::Call(Call::List, items) = &self[id].node
            && items.len() < LIMIT - self.member_slots
            && items
                .iter()
                .all(|&i| matches!(self[i].node, Node::Literal(_)))
        {
            self.member_slots += 1 + items.len();
            true
        } else {
            false
        }
    }
}

impl Node {
    pub fn ordinary_builtin(&self) -> Option<(Builtin, &[Id])> {
        match self {
            Self::Builtin(BuiltinCall {
                plan: Plan::Ordinary(op, _),
                args,
            }) => Some((*op, args)),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn literal_pattern(&self) -> Option<(Id, &crate::transform::Pattern)> {
        match self {
            Node::Builtin(BuiltinCall {
                plan: Plan::Regex(_, PatternSource::Literal(cache)),
                args,
                ..
            }) => Some((args[1], cache)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Value::*, parse, parse_with_functions};
    use test_case::test_case;

    #[test_case("window(@xs,3) | map(w=>mean(@w))", true; "direct window callback")]
    #[test_case("window(@xs,3,step=@step) | map(w=>mean(@w))", true; "callback with a variable step")]
    #[test_case("@xs | window(2,step=3) | last()", true; "last with a step")]
    #[test_case("first(window(@xs,2))", true; "direct window query")]
    #[test_case("@xs | window(2) | count()", true; "implicit pipes")]
    #[test_case("window(@xs,2) as @ws; map(@ws,w=>@w)", false; "saved windows")]
    #[test_case("window(@xs,2) | map(_,w=>@w)", false; "placeholder binds the windows")]
    #[test_case("window(@xs,2)", false; "returned windows")]
    #[test_case("map(zip(@xs,@ys),p=>sum(@p))", true; "direct zip callback")]
    #[test_case("@xs | zip(@ys,@zs) | reduce(0,(a,p)=>@a+last(@p))", true; "variadic zip in a pipe")]
    #[test_case("first(zip(@xs,@ys))", true; "direct zip query")]
    #[test_case("zip(@xs,@ys) | count()", true; "zip query in a pipe")]
    #[test_case("zip(@xs,@ys) as @ps; map(@ps,p=>@p)", false; "saved pairs")]
    #[test_case("zip(@xs,@ys) | map(_,p=>@p)", false; "placeholder binds the pairs")]
    #[test_case("(ps=>first(@ps))(zip(@xs,@ys))", false; "pairs passed to a function")]
    #[test_case("zip(@xs,@ys)", false; "returned pairs")]
    fn only_direct_series_consumers_skip_array_construction(source: &str, direct: bool) {
        let expr = parse(source).unwrap();
        let streamed = expr.terms.iter().any(|t| {
            matches!(
                t.node,
                Node::ArrayCall(_, ArrayInput::Series, _)
                    | Node::Builtin(BuiltinCall {
                        plan: Plan::SeriesQuery(..),
                        ..
                    })
            )
        });
        assert_eq!(streamed, direct);
    }

    #[test_case("len(str:split(@s,@d))", true; "direct length")]
    #[test_case("str:split(@s,@d) | count()", true; "implicit pipe")]
    #[test_case("@s | str:split(@d) | is_empty()", true; "two implicit pipes")]
    #[test_case("str:split(@s,@d) | first(_)", false; "placeholder binds the array")]
    #[test_case("str:split(@s,@d) as @a; last(@a)", false; "local binding")]
    #[test_case("(a=>last(@a))(str:split(@s,@d))", false; "array passed to a function")]
    #[test_case("(x=>first(str:split(@x,@d)))(@s)", true; "direct use inside a function")]
    #[test_case("str:split(@s,@d)", false; "full result")]
    fn only_direct_builtin_split_queries_skip_array_construction(
        source: &str,
        direct: bool,
    ) {
        let expr = parse(source).unwrap();
        let queries = expr
            .terms
            .iter()
            .filter(|t| {
                matches!(
                    t.node,
                    Node::Builtin(BuiltinCall {
                        plan: Plan::SplitQuery(..),
                        ..
                    })
                )
            })
            .count();
        assert_eq!(queries, usize::from(direct));
    }

    #[test_case("sum(map(@xs,x=>@x))", None, true; "direct sum")]
    #[test_case("@xs | map(x=>@x) | mean()", None, true; "implicit mean")]
    #[test_case("map(@xs,x=>@x) | mean(_)", None, false; "placeholder mean")]
    #[test_case("map(@xs,x=>@x) as @ys; sum(@ys)", None, false; "saved map")]
    #[test_case("sum(map(@xs,x=>@x))", Some(("sum",1)), false; "host sum")]
    #[test_case("sum(map(@xs,x=>@x))", Some(("map",2)), false; "host map")]
    fn only_direct_builtin_aggregates_plan_a_map(
        source: &str,
        host: Option<(&str, usize)>,
        direct: bool,
    ) {
        let overrides: Vec<_> = host.into_iter().collect();
        let expr = parse_with_functions(source, &overrides).unwrap();
        let planned = expr.terms.iter().any(|t| {
            matches!(
                t.node,
                Node::Builtin(BuiltinCall {
                    plan: Plan::MapAggregate(_),
                    ..
                })
            )
        });
        assert_eq!(planned, direct);
    }

    #[test]
    fn only_builtin_membership_of_literal_lists_reserves_space() {
        for expr in [
            parse("contains([@x],1)").unwrap(),
            parse("contains([1+1],2)").unwrap(),
            parse("contains([x=>@x],1)").unwrap(),
            parse("contains([[1]],1)").unwrap(),
            parse_with_functions("contains([1],1)", &[("contains", 2)]).unwrap(),
        ] {
            assert_eq!(expr.terms.member_slots, 0);
        }
        let mut code = Code::default();
        let item = code.push(Node::Literal(Int(1)), 1..2).unwrap();
        let list = code.push(Node::Call(Call::List, vec![item]), 0..1).unwrap();
        code.member_slots = LIMIT - 2;
        assert!(code.reserve_members(list));
        assert!(!code.reserve_members(list));
        assert_eq!(code.member_slots, LIMIT);
    }

    #[test]
    fn only_repeated_long_scans_prepare_an_index() {
        let keys = (0..128)
            .rev()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let source = format!("if(@skip,false,[{keys}] | contains(@n))");
        let expr = parse(&source).unwrap();
        let p = expr.bind(&["skip", "n"]).unwrap().optimized();
        let cache = expr
            .terms
            .iter()
            .find_map(|term| match &term.node {
                Node::Builtin(BuiltinCall {
                    plan: Plan::Members(cache),
                    ..
                }) => Some(cache),
                _ => None,
            })
            .unwrap();
        assert_eq!(p.eval(&[Bool(true), Null]), Ok(Some(Bool(false))));
        assert!(cache.list.get().is_none());
        for _ in 0..1024 {
            assert_eq!(p.eval(&[Bool(false), Int(127)]), Ok(Some(Bool(true))));
        }
        let original = &cache.list.get().unwrap().value;
        assert_eq!(p.eval(&[Bool(false), Null]), Ok(Some(Bool(false))));
        assert!(!cache.index.is_ready());
        for _ in 0..32 {
            assert_eq!(p.eval(&[Bool(false), Float(0.)]), Ok(Some(Bool(true))));
        }
        assert!(cache.index.is_ready());
        let List(items) = original else { panic!() };
        assert_eq!(items.first(), Some(&Int(127)));
        assert_eq!(items.last(), Some(&Int(0)));
    }
}
