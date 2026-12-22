//! Choose how to execute a resolved built-in without changing its arguments.
use crate::{
    Value,
    builtin::{Builtin, MemberIndex, RangeQuery, RegexOp},
    diagnostic::LIMIT,
    program::{Cached, Call, Code, Id, Node},
    transform::{Pattern, PatternSource},
};
use std::sync::OnceLock;

pub(super) struct BuiltinCall {
    pub plan: Plan,
    pub args: Vec<Id>,
}

impl std::fmt::Debug for BuiltinCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match &self.plan {
            Plan::Ordinary(op) | Plan::KnownLambda(op, _) | Plan::RangeQuery(op, _) => {
                op.name()
            }
            Plan::Regex(op, _) => op.name(),
            Plan::Members(_) => Builtin::Contains.name(),
        };
        f.debug_tuple(name).field(&self.args).finish()
    }
}

pub(super) enum Plan {
    Ordinary(Builtin),
    KnownLambda(Builtin, Box<Value>),
    Regex(RegexOp, PatternSource),
    Members(Box<Members>),
    RangeQuery(Builtin, RangeQuery),
}

pub(super) enum Fold {
    Skip,
    Once,
    Recheck,
}

impl Plan {
    pub fn folding(&self) -> Fold {
        match self {
            Self::Ordinary(op) if !op.can_fold() => Fold::Skip,
            // Capture expansion can require more work up front than is charged.
            Self::Regex(RegexOp::Replace, _) => Fold::Recheck,
            _ => Fold::Once,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ArrayInput {
    Value,
    Range,
}

#[derive(Default)]
pub(super) struct Members {
    pub list: OnceLock<Cached>,
    pub index: MemberIndex,
}

impl Code {
    pub fn array_input(&self, id: Id) -> ArrayInput {
        match self[id].node {
            Node::Builtin(BuiltinCall {
                plan: Plan::Ordinary(Builtin::Range),
                ..
            }) => ArrayInput::Range,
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
    pub fn builtin(&mut self, op: Builtin, args: Vec<Id>) -> Node {
        let plan = if op == Builtin::Contains && self.reserve_members(args[0]) {
            Plan::Members(Box::default())
        } else if let Some(query) = RangeQuery::for_builtin(op)
            && let ArrayInput::Range = self.array_input(args[0])
        {
            Plan::RangeQuery(op, query)
        } else if let [id] = args.as_slice()
            && matches!(self[*id].node, Node::Lambda(_))
            && let Some(value) = op.on_known_lambda()
        {
            Plan::KnownLambda(op, Box::new(value))
        } else {
            Plan::Ordinary(op)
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
    pub fn literal_pattern(&self) -> Option<(Id, &Pattern)> {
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
