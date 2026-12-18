// Adapt op/int.t to truncation toward zero and signed remainders.
use super::*;
use test_case::test_case;

#[test_case("int(-1.234)",-1; "negative fraction")]
#[test_case("int(1.234)",1; "positive fraction")]
#[test_case("int('-2.9')",-2; "numeric text")]
#[test_case("int(-0.99)",0; "near zero")]
#[test_case("int('-9007199254740993')",-9007199254740993; "exact integer text")]
fn truncate(src: &str, want: i64) {
    check(src, Int(want));
}

#[test_case("-7%3",Int(-1); "negative dividend")]
#[test_case("7%(-3)",Int(1); "negative divisor")]
#[test_case("(-7)%(-3)",Int(-1); "two negatives")]
#[test_case("len('abc')%(-10)",Int(3); "larger divisor")]
#[test_case("(-7.5)%2",Float(-1.5); "fractional dividend")]
#[test_case("7%(-2.5)",Float(2.0); "fractional divisor")]
#[test_case("(-9223372036854775808)%3",Int(-2); "minimum dividend")]
#[test_case("9223372036854775807%(-9223372036854775808)",Int(i64::MAX); "minimum divisor")]
fn remainder(src: &str, want: Value) {
    check(src, want);
}

#[test]
fn minimum_remainder_overflow() {
    let src = "(-9223372036854775808)%(-1)";
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let e = q.eval(&[]).unwrap_err();
        assert_eq!((e.kind, e.span), (helix_expr::Kind::Overflow, 22..23));
    }
}

#[test]
fn bound_values_follow_literal_rules() {
    let p = parse("[int(@x),@x%3]").unwrap().bind(&["x"]).unwrap();
    for q in [&p, &p.optimized()] {
        for sign in [-1, 1] {
            let s = sign as f64;
            assert_eq!(
                q.eval(&[Float(7.5 * s)]),
                Ok(List(vec![Int(7 * sign), Float(1.5 * s)]))
            );
        }
    }
}
