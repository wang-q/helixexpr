#[path = "fixtures/tva_rows.rs"]
mod cases;
#[path = "support/values.rs"]
mod values;

use helixexpr::{Kind, Value};
use std::sync::LazyLock;
use test_case::test_case;
#[path = "support/entries.rs"]
mod entries;
struct RowCase {
    headers: Vec<String>,
    inputs: Vec<Value>,
    source: String,
    expected: Result<Option<Value>, (Kind, std::ops::Range<usize>)>,
}
static CASES: LazyLock<Vec<RowCase>> = LazyLock::new(|| {
    let mut cases = Vec::new();
    cases::run(|headers, inputs, expressions| {
        for (source, expected) in expressions {
            cases.push(RowCase {
                headers: headers.iter().map(|s| s.to_string()).collect(),
                inputs: inputs.to_vec(),
                source: source.to_string(),
                expected: expected.clone().map(Some),
            });
        }
    });
    cases
});
fn check(index: usize) {
    let RowCase {
        headers,
        inputs,
        source,
        expected,
    } = &CASES[index];
    let headers = headers.iter().map(String::as_str).collect::<Vec<_>>();
    let blank = vec![""; inputs.len() - 1];
    let names = if headers.is_empty() { &blank } else { &headers };
    assert_eq!(names.len() + 1, inputs.len());
    let actual = helixexpr::parse(source)
        .and_then(|e| e.bind_row(names, &[]))
        .and_then(|p| {
            let result = p.eval(inputs);
            values::same(&result, &p.optimized().eval(inputs), source);
            result
        })
        .map_err(|e| (e.kind, e.span));
    values::same(&actual, expected, source);
}
#[test]
fn entry_list_matches_fixtures() {
    entries::verify(
        "tva_rows",
        CASES
            .iter()
            .map(|case| (&case.source, (&case.headers, &case.inputs, &case.source))),
        include_str!("fixtures/tva_rows_entries.rs"),
    );
    assert_eq!(CASES.len(), 505);
}
include!("fixtures/tva_rows_entries.rs");
