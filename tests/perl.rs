// Boundary cases inspired by Perl 5.42.0 t/op, evaluated under HelixExpr rules.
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
#[path = "perl/format.rs"]
mod format;
#[path = "perl/order.rs"]
mod order;
#[path = "perl/text.rs"]
mod text;
