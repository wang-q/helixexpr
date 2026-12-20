//! Trace the plain `#[test]` functions in tva 5cd509f, src/libs/expr.
#![cfg(not(target_family = "wasm"))]

use super::discovery::TESTS;
use std::collections::{BTreeMap, BTreeSet};

fn module(source: &str) -> &str {
    match source {
        "mod.rs" => "program",
        "functions/io.rs" => "host",
        "functions/mod.rs" => "registry",
        other => other
            .strip_suffix("/mod.rs")
            .or_else(|| other.strip_suffix(".rs"))
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap(),
    }
}

#[test]
fn every_original_test_has_a_target() {
    let mut sources = BTreeSet::new();
    let mut original = include_str!("../fixtures/tva_original_tests.tsv").lines();
    assert_eq!(original.next(), Some("source\ttest"));
    for line in original {
        let key = line.split_once('\t').unwrap();
        assert!(sources.insert(key), "Duplicate original test: {line}");
    }

    let mut targets = BTreeMap::new();
    let mut mapping = include_str!("../fixtures/tva_test_map.tsv").lines();
    assert_eq!(mapping.next(), Some("source\ttest\ttarget"));
    for line in mapping {
        let (key, target) = line.rsplit_once('\t').unwrap();
        let key = key.split_once('\t').unwrap();
        assert!(sources.contains(&key), "Unknown original test: {line}");
        assert!(
            targets.insert(key, target).is_none(),
            "Duplicate mapping: {line}"
        );
    }
    assert_eq!(sources.len(), 935, "Check the tva 5cd509f source inventory");

    let syntax = env!("CARGO_CRATE_NAME") == "syntax";
    let mut missing = Vec::new();
    for (source, name) in sources {
        if source.starts_with("parser/") != syntax {
            continue;
        }
        let target = match targets.get(&(source, name)) {
            Some(target) => target.to_string(),
            None => format!("{}::{name}", module(source)),
        };
        if !TESTS.contains(&target) {
            missing.push(format!("{source} / {name} -> {target}"));
        }
    }
    assert!(
        missing.is_empty(),
        "Missing TVA tests:\n{}",
        missing.join("\n")
    );
}
