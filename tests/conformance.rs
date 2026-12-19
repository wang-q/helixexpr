//! The four columns in each chapter give independent expectations for the
//! public APIs. Never derive a result from hxe output or an optimized program.
use helix_expr::{Error, Value, ast, parse};
use std::sync::LazyLock;
use test_case::test_case;

#[path = "support/entries.rs"]
mod entries;

#[path = "conformance/evaluation.rs"]
mod evaluation;
#[path = "conformance/hosts.rs"]
mod hosts;
#[path = "conformance/syntax.rs"]
mod syntax;

struct Case {
    chapter: usize,
    source: String,
    stage: &'static str,
    kind: &'static str,
    expected: String,
}

static CASES: LazyLock<Vec<Case>> = LazyLock::new(|| {
    let chapters = [
        include_str!("../docs/spec/01-lexical.md"),
        include_str!("../docs/spec/02-grammar.md"),
        include_str!("../docs/spec/03-values.md"),
        include_str!("../docs/spec/04-bindings.md"),
        include_str!("../docs/spec/05-evaluation.md"),
        include_str!("../docs/spec/06-operators.md"),
        include_str!("../docs/spec/07-functions.md"),
        include_str!("../docs/spec/08-errors.md"),
        include_str!("../docs/spec/09-limits.md"),
        include_str!("../docs/spec/10-extensions.md"),
    ];
    let mut cases = Vec::new();
    for (i, markdown) in chapters.iter().enumerate() {
        let (_, table) = markdown
            .split_once(
                "| 源码 | 阶段 | 类型或错误 | 值或范围 |\n| --- | --- | --- | --- |",
            )
            .unwrap_or_else(|| panic!("missing conformance table in chapter {}", i + 1));
        assert!(!table.trim().is_empty(), "empty chapter {}", i + 1);
        for row in table.trim().lines() {
            let columns = row
                .strip_prefix("| ")
                .and_then(|s| s.strip_suffix(" |"))
                .unwrap_or_else(|| panic!("malformed row: {row}"))
                .split(" | ")
                .collect::<Vec<_>>();
            let [source, stage, kind, expected] = columns.as_slice() else {
                panic!("expected four columns: {row}");
            };
            cases.push(Case {
                chapter: i + 1,
                source: code(source),
                stage,
                kind,
                expected: code(expected),
            });
        }
    }
    cases
});

#[test]
fn entry_list_matches_fixtures() {
    entries::verify(
        "conformance",
        CASES
            .iter()
            .map(|c| format!("ch{:02} {} {}", c.chapter, c.kind, c.source)),
        include_str!("fixtures/conformance_entries.rs"),
    );
}

include!("fixtures/conformance_entries.rs");

fn code(cell: &str) -> String {
    cell.strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or_else(|| panic!("expected a code span: {cell}"))
        .replace(r"\|", "|")
}

fn check(index: usize) {
    let Case {
        ref source,
        stage,
        kind,
        ref expected,
        ..
    } = CASES[index];
    let source = source.as_str();
    let expected = expected.as_str();
    let error = |actual: Error| {
        assert_eq!(format!("{:?}", actual.kind), kind, "{source}");
        assert_eq!(format!("{:?}", actual.span), expected, "{source}");
        assert!(source.get(actual.span).is_some(), "{source}");
    };
    if stage == "语法" {
        error(ast::parse(source).expect_err(source));
        error(parse(source).expect_err(source));
        return;
    }
    ast::parse(source).expect(source);
    if stage == "检查" {
        error(parse(source).expect_err(source));
        return;
    }
    let expression = parse(source).expect(source);
    if stage == "绑定" {
        error(expression.bind(&[]).expect_err(source));
        return;
    }
    let p = expression.bind(&[]).expect(source);
    for program in [&p, &p.optimized()] {
        let actual = program.eval(&[]);
        if stage == "求值" {
            error(actual.expect_err(source));
            continue;
        }
        assert_eq!(stage, "结果", "{source}");
        let value = actual.expect(source);
        let matches = match (kind, &value) {
            ("null", Value::Null) => expected == "null",
            ("bool", Value::Bool(b)) => expected.parse::<bool>() == Ok(*b),
            ("int", Value::Int(i)) => expected.parse::<i64>() == Ok(*i),
            ("string", Value::Text(s)) => expected == format!("{s:?}"),
            ("float", Value::Float(f)) if expected == "NaN" => f.is_nan(),
            ("float", Value::Float(f)) => {
                expected.parse::<f64>().map(f64::to_bits) == Ok(f.to_bits())
            }
            _ => false,
        };
        assert!(
            matches,
            "{source}: expected {kind} {expected}, got {value:?}"
        );
    }
}
