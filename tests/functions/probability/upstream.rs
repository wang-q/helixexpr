//! Ports of MIT-licensed reference tests. See upstream/LICENSE-MIT and
//! docs/maintenance/test-sources.md for revisions, scope and adaptations.
use crate::support::both;
use helixexpr::{
    Value,
    Value::{Float, List},
    parse,
};

mod epistat;
mod invariants;
mod rv;
mod statistics;
mod statoxide;
mod statrs;

// Some reference samples exceed a single default evaluation budget.
fn with_budget(source: &str, names: &[&str], input: &[Value], limit: usize) -> Value {
    let program = parse(source).expect(source).bind(names).expect(source);
    let run = |p: &helixexpr::Program| {
        p.eval_detailed_in(
            input,
            &mut |_, _| unreachable!(),
            &mut helixexpr::WorkBudget::new(limit),
        )
    };
    let result = run(&program);
    crate::support::values::same(&run(&program.optimized()), &result, source);
    result.expect(source).expect(source)
}

// Parse a numeric grid's expression once and compare both programs on each row.
fn bind<'a>(source: &'a str, names: &[&str]) -> impl Fn(&[Value]) -> Value + 'a {
    let program = parse(source).expect(source).bind(names).expect(source);
    let optimized = program.optimized();
    move |input| {
        let result = program.eval(input);
        crate::support::values::same(&optimized.eval(input), &result, source);
        result
            .unwrap_or_else(|e| panic!("{source} with {input:?}: {e:?}"))
            .expect(source)
    }
}

#[track_caller]
fn number(source: &str) -> f64 {
    let Float(x) = both(source).expect(source) else {
        panic!("expected a float from {source}")
    };
    x
}

#[track_caller]
fn numbers<const N: usize>(source: &str) -> [f64; N] {
    let List(xs) = both(source).expect(source) else {
        panic!("expected a list from {source}")
    };
    assert_eq!(xs.len(), N, "{source}");
    std::array::from_fn(|i| xs[i].as_float().expect(source))
}

#[track_caller]
fn close(actual: f64, expected: f64, tolerance: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{label}: got {actual:e}, expected {expected:e} within {tolerance:e}"
    );
}

#[track_caller]
fn relative(actual: f64, expected: f64, tolerance: f64, label: &str) {
    close(actual, expected, tolerance * expected.abs(), label);
}
