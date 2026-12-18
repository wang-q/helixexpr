use super::*;
use test_case::test_case;
#[test_case("ln(1)",Float(0.0); "natural log unit")]
#[test_case("ln(0)",Float(f64::NEG_INFINITY); "log zero")]
#[test_case("ln(-2)",Float(f64::NAN); "negative log")]
#[test_case("exp(0)",Float(1.0); "exp zero")]
#[test_case("exp(-1000)",Float(0.0); "exp underflow")]
#[test_case("exp(1000)",Float(f64::INFINITY); "exp overflow")]
#[test_case("sqrt(-Inf)",Float(f64::NAN); "sqrt negative infinity")]
#[test_case("sqrt(Inf)",Float(f64::INFINITY); "sqrt positive infinity")]
#[test_case("cos(0)",Float(1.0); "cos zero")]
#[test_case("sin(Inf)",Float(f64::NAN); "sin infinity")]
#[test_case("tan(-Inf)",Float(f64::NAN); "tan infinity")]
#[test_case("log10(100)",Float(2.0); "log base ten")]
fn functions(src: &str, want: Value) {
    check(src, want);
}
