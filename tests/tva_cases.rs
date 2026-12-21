#[path = "fixtures/tva_cases.rs"]
mod cases;
#[path = "support/values.rs"]
mod values;
use helixexpr::{Value::Float, parse};

use helixexpr::{Kind, Value};
use std::sync::LazyLock;
use test_case::test_case;
#[path = "support/entries.rs"]
mod entries;
static CASES: LazyLock<Vec<(String, Result<Value, Kind>)>> = LazyLock::new(|| {
    let mut cases = Vec::new();
    cases::run(|source, expected| cases.push((source.to_owned(), expected)));
    cases
});
fn check(index: usize) {
    let (source, expected) = &CASES[index];
    let source = source.as_str();
    let actual = parse(source).and_then(|p| p.bind(&[])).and_then(|p| {
        let result = p.eval(&[]);
        values::same(&result, &p.optimized().eval(&[]), source);
        result.map(|value| value.expect(source))
    });
    if let Err(e) = &actual {
        let span = match (source, source.split_once('(')) {
            ("1++2", _) => 1..3,
            (_, Some((function, _))) => 0..function.len(),
            _ => {
                let op = source
                    .split_whitespace()
                    .find(|s| matches!(*s, "/" | "%" | "<" | ">"))
                    .unwrap_or_else(|| panic!("{source}: unexpected error {e:?}"));
                let start = source.find(op).unwrap();
                start..start + op.len()
            }
        };
        assert_eq!(e.span, span, "{source}");
    }
    let result = actual.map_err(|e| e.kind);
    if let (Ok(Float(a)), Ok(Float(b))) = (&result, expected) {
        assert!(
            a == b || a.is_nan() && b.is_nan() || (a - b).abs() < 1e-10,
            "{source}: {a} vs {b}"
        );
    } else {
        assert_eq!(&result, expected, "{source}");
    }
}
#[test]
fn entry_list_matches_fixtures() {
    entries::verify(
        "tva_cases",
        CASES.iter().map(|(source, _)| (source, source)),
        include_str!("fixtures/tva_cases_entries.rs"),
    );
    assert_eq!(CASES.len(), 896);
}
include!("fixtures/tva_cases_entries.rs");
