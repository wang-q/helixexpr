// Boundary cases inspired by Perl 5.42.0 and its bundled modules, evaluated under HelixExpr rules.
use helixexpr::{
    Value::{self, *},
    parse,
};
use support::check;

#[path = "../support/discovery.rs"]
mod discovery;
#[path = "../support/mod.rs"]
mod support;

mod arrays;
mod bytes;
mod closures;
mod dates;
mod format;
mod integer;
mod lists;
mod logic;
mod math;
mod order;
mod precision;
mod ranges;
mod regex;
mod syntax;
mod text;
mod unicode;
mod zero;

fn check_error(src: &str, kind: helixexpr::Kind, span: std::ops::Range<usize>) {
    let run = |optimized: bool| {
        parse(src).and_then(|e| e.bind(&[])).and_then(|p| {
            if optimized {
                p.optimized().eval(&[])
            } else {
                p.eval(&[])
            }
        })
    };
    for optimized in [false, true] {
        let err = run(optimized).unwrap_err();
        assert_eq!((err.kind, err.span), (kind, span.clone()), "{src}");
    }
}
