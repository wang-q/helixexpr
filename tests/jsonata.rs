// Adapted scenarios from jsonata-js/jsonata 8be5a9b. See docs/maintenance/test-sources.md.
use helix_expr::{
    Value::{self, *},
    parse,
};
#[path = "jsonata/associations.rs"]
mod associations;
#[path = "jsonata/functions.rs"]
mod functions;
#[path = "jsonata/pipelines.rs"]
mod pipelines;
mod support;

fn check(src: &str, expected: Value) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        support::same(&q.eval(&[]), &Ok(expected.clone()), src);
    }
}
