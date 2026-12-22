//! Check the published function tables against both registries.
use crate::{
    builtin::{Builtin, RegexOp, Special},
    builtin_arity,
    higher_order::Operation,
    standard,
};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

const INDEX: &str = include_str!("../docs/functions/README.md");
const BUILTINS: &str = "内置函数";
const ENVIRONMENT: &str = "标准环境";
const HEADER: &str = "| 调用 | 返回 | 说明 |\n";

fn signatures(heading: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let section = INDEX
        .split("\n## ")
        .find(|s| s.lines().next() == Some(heading))
        .unwrap_or_else(|| panic!("Missing section: {heading}"));
    let (_, table) = section
        .split_once(HEADER)
        .unwrap_or_else(|| panic!("Missing signature table in {heading}"));
    table
        .lines()
        .skip(1)
        .take_while(|s| s.starts_with('|'))
        .map(|row| {
            row.strip_prefix("| [`")
                .and_then(|s| s.split_once(")`]("))
                .and_then(|(call, _)| call.split_once('('))
                .unwrap_or_else(|| panic!("Malformed signature: {row}"))
        })
}

#[test]
fn handbook_lists_every_registered_function() {
    let builtins = [
        Builtin::NAMES,
        RegexOp::NAMES,
        Special::NAMES,
        Operation::NAMES,
    ]
    .concat();
    let tables = [
        (BUILTINS, builtins.as_slice()),
        (ENVIRONMENT, standard::FUNCTION_NAMES),
    ];
    assert_eq!(INDEX.matches(HEADER).count(), tables.len());
    let mut names = BTreeSet::new();
    for (heading, registered) in tables {
        let documented: Vec<_> = signatures(heading).map(|(name, _)| name).collect();
        for name in &documented {
            assert!(names.insert(*name), "Duplicate function: {name}");
        }
        let mut expected = registered.to_vec();
        expected.sort_unstable();
        assert_eq!(documented, expected, "Check names and order in {heading}");
    }
}

fn argument_counts(args: &str) -> RangeInclusive<usize> {
    if args.is_empty() {
        return 0..=0;
    }
    let mut required = 0;
    let mut total = 0;
    for arg in args.split(", ") {
        assert!(
            !arg.is_empty() && !arg.contains(','),
            "Malformed parameters: {args}"
        );
        if arg == "..." {
            assert_eq!(total, required, "Optional parameter before ... in {args}");
            total = usize::MAX;
        } else {
            assert_ne!(total, usize::MAX, "Parameter after ... in {args}");
            if !arg.ends_with('?') {
                assert_eq!(total, required, "Required parameter after ? in {args}");
                required += 1;
            }
            total += 1;
        }
    }
    required..=total
}

#[test]
fn function_signatures_match_the_registry() {
    for heading in [BUILTINS, ENVIRONMENT] {
        for (name, args) in signatures(heading) {
            let range = if heading == ENVIRONMENT {
                standard::arity(name)
            } else {
                builtin_arity(name)
            };
            assert_eq!(Some(argument_counts(args)), range, "{name}({args})");
        }
    }
}
