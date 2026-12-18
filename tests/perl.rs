// Boundary cases inspired by Perl 5.42.0 t/op and t/re, evaluated under HelixExpr rules.
use helix_expr::{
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
#[path = "perl/arrays.rs"]
mod arrays;
#[path = "perl/closures.rs"]
mod closures;
#[path = "perl/format.rs"]
mod format;
#[path = "perl/integer.rs"]
mod integer;
#[path = "perl/logic.rs"]
mod logic;
#[path = "perl/order.rs"]
mod order;
#[path = "perl/precision.rs"]
mod precision;
#[path = "perl/ranges.rs"]
mod ranges;
#[path = "perl/regex.rs"]
mod regex;
#[path = "perl/text.rs"]
mod text;
#[path = "perl/zero.rs"]
mod zero;
