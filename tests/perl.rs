// Boundary cases inspired by Perl 5.42.0 and its bundled modules, evaluated under HelixExpr rules.
use helixexpr::{
    Value::{self, *},
    parse,
};
mod support;

fn check(src: &str, expected: Value) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        support::same(&q.eval(&[]), &Ok(expected.clone()), src);
    }
}

#[path = "support/discovery.rs"]
mod discovery;

#[path = "perl/arrays.rs"]
mod arrays;
#[path = "perl/bytes.rs"]
mod bytes;
#[path = "perl/closures.rs"]
mod closures;
#[path = "perl/dates.rs"]
mod dates;
#[path = "perl/format.rs"]
mod format;
#[path = "perl/integer.rs"]
mod integer;
#[path = "perl/lists.rs"]
mod lists;
#[path = "perl/logic.rs"]
mod logic;
#[path = "perl/math.rs"]
mod math;
#[path = "perl/order.rs"]
mod order;
#[path = "perl/precision.rs"]
mod precision;
#[path = "perl/ranges.rs"]
mod ranges;
#[path = "perl/regex.rs"]
mod regex;
#[path = "perl/syntax.rs"]
mod syntax;
#[path = "perl/text.rs"]
mod text;
#[path = "perl/unicode.rs"]
mod unicode;
#[path = "perl/zero.rs"]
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
