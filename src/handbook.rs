//! Check the published function tables against both registries.
use crate::{
    builtin::{Builtin, RegexOp, Special},
    builtin_arity, builtin_named_arguments,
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
        .filter(|(name, _)| {
            cfg!(feature = "probability")
                || !(name.starts_with("dist:") || name.starts_with("stat:"))
        })
}

#[test]
fn handbook_lists_every_registered_function() {
    let builtins = [
        Builtin::NAMES,
        #[cfg(feature = "probability")]
        crate::builtin::Probability::NAMES,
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

fn signature(args: &str) -> (RangeInclusive<usize>, Vec<&str>) {
    if args.is_empty() {
        return (0..=0, Vec::new());
    }
    let mut positional = 0;
    let mut variadic = false;
    let mut options = Vec::new();
    for arg in args.split(", ") {
        assert!(
            !arg.is_empty() && !arg.contains([',', '?']),
            "Malformed parameters: {args}"
        );
        if let Some((name, default)) = arg.split_once('=') {
            assert!(!default.is_empty(), "Missing default in {args}");
            options.push(name);
        } else {
            assert!(!variadic && options.is_empty(), "Misplaced {arg} in {args}");
            if arg == "..." {
                variadic = true;
            } else {
                positional += 1;
            }
        }
    }
    let max = if variadic { usize::MAX } else { positional };
    (positional..=max, options)
}

#[test]
fn function_signatures_match_the_registry() {
    for heading in [BUILTINS, ENVIRONMENT] {
        for (name, args) in signatures(heading) {
            let (range, options) = signature(args);
            let (arity, names) = if heading == ENVIRONMENT {
                (standard::arity(name), standard::named_arguments(name))
            } else {
                (builtin_arity(name), builtin_named_arguments(name))
            };
            assert_eq!(Some(range), arity, "{name}({args})");
            assert_eq!(options, names.unwrap_or_default(), "{name}({args})");
        }
    }
}
