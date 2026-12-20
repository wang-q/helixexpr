use helixexpr::{Error, Kind::Limit, Value, Value::*, parse};
use test_case::test_case;

use crate::support;

#[test_case(Int(1), Float(1.0), false; "different numeric types")]
#[test_case(Float(0.0), Float(-0.0), false; "signed zero")]
#[test_case(List(vec![Float(0.0)]), List(vec![Float(-0.0)]), false; "nested signed zero")]
#[test_case(Float(f64::NAN), Float(f64::from_bits(0xfff8000000000002)), true; "NaN payloads")]
#[test_case(List(vec![Float(f64::NAN)]), List(vec![Float(f64::NAN)]), true; "nested NaN")]
#[test_case(List(vec![Null]), List(vec![Null, Null]), false; "different lengths")]
#[test_case(List(vec![Int(1), Null]), List(vec![Null, Int(1)]), false; "different order")]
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

#[test]
fn budget_matches() {
    let p = parse("map(@data,x=>@x+(1+2))")
        .unwrap()
        .bind(&["data"])
        .unwrap();
    let args = [List(vec![Int(1); 130000])];
    let err = p.eval(&args).unwrap_err();
    assert_eq!(
        err,
        Error {
            kind: Limit,
            span: 17..18
        }
    );
    assert_eq!(p.optimized().eval(&args), Err(err));
}
