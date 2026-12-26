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
#[test_case("str:len('abc')%(-10)",Int(3); "larger divisor")]
#[test_case("(-7.5)%2",Float(-1.5); "fractional dividend")]
#[test_case("7%(-2.5)",Float(2.0); "fractional divisor")]
#[test_case("(-9223372036854775808)%3",Int(-2); "minimum dividend")]
#[test_case("9223372036854775807%(-9223372036854775808)",Int(i64::MAX); "minimum divisor")]
fn remainder(src: &str, want: Value) {
    check(src, want);
}

#[test_case(1; "positive unit")]
#[test_case(-1; "negative unit")]
fn minimum_remainder(divisor: i64) {
    check(&format!("(-9223372036854775808)%({divisor})"), Int(0));
    let p = parse("@x%@y").unwrap().bind(&["x", "y"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[Int(i64::MIN), Int(divisor)]), Ok(Some(Int(0))));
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
                Ok(Some(List([Int(7 * sign), Float(1.5 * s)].into())))
            );
        }
    }
}
