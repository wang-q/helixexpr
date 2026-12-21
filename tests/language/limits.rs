use helixexpr::{Kind::*, Session, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage::*, fails_at};
use crate::support::check;

#[test_case("1+".repeat(200) + "1", 193..194; "term depth")]
#[test_case("- ".repeat(150) + "1", 194..195; "prefix depth")]
fn depth_limit(source: String, span: std::ops::Range<usize>) {
    fails_at(&source, Grammar, Limit, span);
}

#[test]
fn depth_limit_counts_nested_additions_not_list_items() {
    let chain = "1+".repeat(96) + "1";
    let sum = format!("sum([{}])", ["1"; 98].join(","));
    for (source, expected) in [(&chain, 97), (&sum, 98)] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Some(Int(expected))));
        }
    }
    let e = parse(&(chain + "+1")).unwrap_err();
    assert_eq!((e.kind, e.span), (Limit, 193..194));
}

#[test_case(200; "two hundred pairs")]
#[test_case(10000; "ten thousand pairs")]
fn redundant_parentheses(count: usize) {
    let source = format!("{}1{}", "(".repeat(count), ")".repeat(count));
    check(&source, Int(1));
}

#[test]
fn reject_oversized_seed() {
    let e = parse("@__x").unwrap();
    let err = Session::new(&e, &[], &[("__x", Text("x".repeat(1_000_000)))])
        .err()
        .unwrap();
    assert_eq!((err.kind, err.span), (Limit, 0..4));
}
