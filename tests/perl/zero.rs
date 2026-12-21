// Inspired by op/numconvert.t and op/infnan.t. Equality alone misses the sign.
use super::*;
use test_case::test_case;

#[test_case("-0.0",-0.0; "negative literal")]
#[test_case("sqrt(-0.0)",-0.0; "square root preserves sign")]
#[test_case("abs(-0.0)",0.0; "absolute value clears sign")]
#[test_case("-1/Inf",-0.0; "negative numerator")]
#[test_case("1/(-Inf)",-0.0; "negative denominator")]
#[test_case("-0.0*2",-0.0; "positive factor")]
#[test_case("-0.0*(-2)",0.0; "negative factor")]
#[test_case("-0.0+0.0",0.0; "opposite signs")]
#[test_case("-0.0-0.0",-0.0; "subtract positive zero")]
#[test_case("-0.0%3",-0.0; "remainder")]
fn signed_bits(src: &str, want: f64) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let Some(Float(v)) = q.eval(&[]).unwrap() else {
            panic!("expected float for {src}")
        };
        assert_eq!(v.to_bits(), want.to_bits(), "{src}");
    }
}

#[test_case("-0.0==0.0",true; "equal zeros")]
#[test_case("-0.0<0",false; "mixed comparison")]
#[test_case("not -0.0",true; "false in condition")]
#[test_case("is_nan(0.0/(-0.0))",true; "zero over zero")]
#[test_case("is_nan(Inf*0.0)",true; "infinity times zero")]
fn predicates(src: &str, want: bool) {
    check(src, Bool(want));
}

#[test]
fn reciprocal_reuses_program() {
    let p = parse("1/@x").unwrap().bind(&["x"]).unwrap();
    for q in [&p, &p.optimized()] {
        for (x, want) in [
            (Float(-0.0), f64::NEG_INFINITY),
            (Int(0), f64::INFINITY),
            (Float(0.0), f64::INFINITY),
        ] {
            assert_eq!(q.eval(&[x]), Ok(Some(Float(want))));
        }
    }
}
