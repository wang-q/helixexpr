//! The four columns in each example give independent expectations for the
//! public APIs. Never derive a result from hxe output or an optimized program.
use helixexpr::{Error, Expression, Value, ast, embed::Source, parse};
use std::sync::LazyLock;
use test_case::test_case;

#[path = "../support/discovery.rs"]
mod discovery;
#[path = "../support/entries.rs"]
mod entries;

mod evaluation;
mod hosts;
mod syntax;

struct Case {
    group: usize,
    source: String,
    stage: &'static str,
    kind: &'static str,
    expected: String,
}

static CASES: LazyLock<Vec<Case>> = LazyLock::new(|| {
    let mut cases = Vec::new();
    // The numbered groups keep test names stable as the reference is reorganized.
    let groups = include_str!("../../docs/spec/cases.md")
        .split("\n## ")
        .skip(1);
    for (i, section) in groups.enumerate() {
        let (heading, markdown) = section.split_once('\n').expect("missing group body");
        let group = i + 1;
        assert!(heading.starts_with(&format!("{group:02} ")), "{heading}");
        let (_, table) = markdown
            .split_once(
                "| 源码 | 阶段 | 类型或错误 | 值或范围 |\n| --- | --- | --- | --- |",
            )
            .unwrap_or_else(|| panic!("missing conformance table in {heading}"));
        assert!(!table.trim().is_empty(), "empty table in {heading}");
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
                group,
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
        CASES.iter().map(|c| {
            (
                format!("ch{:02} {} {}", c.group, c.kind, c.source),
                (c.group, c.stage, c.kind, &c.source),
            )
        }),
        include_str!("../fixtures/conformance_entries.rs"),
    );
}

include!("../fixtures/conformance_entries.rs");

fn code(cell: &str) -> String {
    cell.strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or_else(|| panic!("expected a code span: {cell}"))
        .replace(r"\|", "|")
}

fn check(index: usize) {
    let case = &CASES[index];
    check_source(case, &case.source, 0);
    let parsed = Source::new(&case.source).program_with_registry(|_| None);
    check_expression(case, &case.source, 0, parsed);
}

// Wrapping a program only shifts source locations and turns a missing
// result into null. A syntax error can move when a closing token is added.
#[test_case("{", "}"; "one block")]
#[test_case("{ // 中文\n {", "}}"; "nested blocks with a byte offset")]
fn wrapped_programs(prefix: &str, suffix: &str) {
    for case in CASES.iter().filter(|case| case.stage != "语法") {
        let source = format!("{prefix}{}\n{suffix}", case.source);
        check_source(case, &source, prefix.len());
    }
}

#[test]
fn embedded_blocks_leave_the_host_delimiter_and_keep_original_spans() {
    let prefix = "点 #abc ({";
    for case in CASES.iter().filter(|case| case.stage != "语法") {
        let source = format!("{prefix}{}\n}}, 0)", case.source);
        let parsed = Source::new(&source).prefix(prefix.len() - 1);
        let expression = parsed.map(|(expr, end)| {
            assert_eq!(&source[end..], ", 0)", "{source}");
            expr
        });
        check_expression(case, &source, prefix.len(), expression);
    }
}

fn check_source(case: &Case, source: &str, offset: usize) {
    let syntax = ast::parse(source);
    let parsed = parse(source);
    if case.stage == "语法" {
        assert_eq!(
            &syntax.expect_err(source),
            parsed.as_ref().expect_err(source)
        );
    } else {
        syntax.expect(source);
    }
    check_expression(case, source, offset, parsed);
}

fn check_expression(
    case: &Case,
    source: &str,
    offset: usize,
    parsed: Result<Expression<'_>, Error>,
) {
    let (stage, kind, expected) = (case.stage, case.kind, case.expected.as_str());
    let error = |actual: Error| {
        assert_eq!(format!("{:?}", actual.kind), kind, "{source}");
        assert!(actual.span.start >= offset, "{source}: {actual:?}");
        let span = actual.span.start - offset..actual.span.end - offset;
        assert_eq!(format!("{span:?}"), expected, "{source}");
        assert!(source.get(actual.span).is_some(), "{source}");
    };
    if matches!(stage, "语法" | "检查") {
        error(parsed.expect_err(source));
        return;
    }
    let expression = parsed.expect(source);
    if stage == "绑定" {
        error(expression.bind(&[]).expect_err(source));
        return;
    }
    let p = expression.bind(&[]).expect(source);
    for program in [&p, &p.optimized()] {
        for actual in [
            program.eval(&[]),
            program.eval_detailed(&[]).map_err(|detail| detail.error),
        ] {
            if stage == "求值" {
                error(actual.expect_err(source));
                continue;
            }
            assert_eq!(stage, "结果", "{source}");
            if kind == "无返回值" {
                assert_eq!(expected, "—", "{source}");
                assert_eq!(actual, Ok((offset > 0).then_some(Value::Null)), "{source}");
                continue;
            }
            let value = actual.expect(source).expect(source);
            let matches = match (kind, &value) {
                ("null", Value::Null) => expected == "null",
                ("bool", Value::Bool(b)) => expected.parse::<bool>() == Ok(*b),
                ("int", Value::Int(i)) => expected.parse::<i64>() == Ok(*i),
                ("string", Value::Text(s)) => expected == format!("{s:?}"),
                ("datetime", Value::DateTime(t)) => expected.parse().ok() == Some(*t),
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
}
