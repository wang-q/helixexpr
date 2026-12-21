use helixexpr::{Error, Kind::Limit, Value, Value::*, parse};
use test_case::test_case;

use crate::support;

#[test_case(Int(1), Float(1.0), false; "different numeric types")]
#[test_case(Float(0.0), Float(-0.0), false; "signed zero")]
#[test_case(List([Float(0.0)].into()), List([Float(-0.0)].into()), false; "nested signed zero")]
#[test_case(Float(f64::NAN), Float(f64::from_bits(0xfff8000000000002)), true; "NaN payloads")]
#[test_case(List([Float(f64::NAN)].into()), List([Float(f64::NAN)].into()), true; "nested NaN")]
#[test_case(List([Null].into()), List([Null, Null].into()), false; "different lengths")]
#[test_case(List([Int(1), Null].into()), List([Null, Int(1)].into()), false; "different order")]
fn data_equivalence(left: Value, right: Value, expected: bool) {
    assert_eq!(support::values::equivalent(&left, &right), expected);
}

#[test_case("+"; "add")]
#[test_case("-"; "subtract")]
#[test_case("*"; "multiply")]
#[test_case("/"; "divide")]
#[test_case("%"; "remainder")]
#[test_case("**"; "power")]
fn folding(op: &str) {
    for a in [
        "-9223372036854775808",
        "-1",
        "-0.0",
        "0",
        "2",
        "9223372036854775807",
        "Inf",
        "NaN",
        "'中'",
    ] {
        for b in ["-1", "0", "1", "2", "0.5", "Inf", "NaN", "false"] {
            let src = format!("({a}) {op} ({b})");
            let p = parse(&src).unwrap().bind(&[]).unwrap();
            support::values::same(&p.optimized().eval(&[]), &p.eval(&[]), &src);
        }
    }
}

// The input and two nodes cost size + 3. Each completed iteration costs
// seven units, including one visit and one slot in the result.
#[test_case(130_000, 13..15; "callback parameter")]
#[test_case(129_999, 18..19; "folded addition")]
#[test_case(129_998, 17..18; "first folded operand")]
#[test_case(129_997, 19..20; "second folded operand")]
#[test_case(129_996, 0..3; "result slot")]
fn budget_matches(size: usize, span: std::ops::Range<usize>) {
    let p = parse("map(@data,x=>@x+(1+2))")
        .unwrap()
        .bind(&["data"])
        .unwrap();
    let args = [List(vec![Int(1); size].into())];
    let err = p.eval(&args).unwrap_err();
    assert_eq!(err, Error { kind: Limit, span });
    assert_eq!(p.optimized().eval(&args), Err(err));
}
