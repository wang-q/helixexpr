use helixexpr::{
    Error, Kind,
    Kind::*,
    Number::{self, *},
    parse,
};
use test_case::test_case;

use crate::errors::{Stage::Eval, fails_at, fails_at_call};
use crate::support::check;

#[test_case("1 + 2 * 3", Int(7); "multiplication before addition")]
#[test_case("(1 + 2) * 3", Int(9); "parenthesized sum")]
#[test_case("10-3-2", Int(5); "left associative subtraction")]
#[test_case("- -3 + +1", Int(4); "repeated unary signs")]
#[test_case("10/3*3", Float(10.0); "division then multiplication")]
#[test_case("4/2", Float(2.0); "exact division returns float")]
#[test_case("12 / 3 / 2", Float(2.0); "left associative division")]
#[test_case("1 + 2.5", Float(3.5); "mixed addition")]
#[test_case("1.5e-2 * 1E+3", Float(15.0); "decimal exponent notation")]
#[test_case("9007199254740993 - 9007199254740992", Int(1); "adjacent large integers")]
#[test_case("-9223372036854775808", Int(i64::MIN); "minimum integer literal")]
fn arithmetic(source: &str, expected: Number) {
    check(source, expected);
}

#[test]
fn positions() {
    let tree = parse("@position - @start").unwrap();
    let program = tree.bind(&["position", "start"]).unwrap();
    for q in [&program, &program.optimized()] {
        for offset in [0, 3, 10] {
            assert_eq!(
                q.eval(&[Int(180000000 + offset), Int(180000000)]),
                Ok(Some(Int(offset)))
            );
            assert_eq!(
                q.eval(&[Float(180000000.0 + offset as f64), Float(180000000.0)]),
                Ok(Some(Float(offset as f64)))
            );
        }
        assert_eq!(
            q.eval(&[]),
            Err(Error {
                kind: Arity,
                span: 0..18
            })
        );
    }
    let reversed = tree.bind(&["start", "position"]).unwrap();
    for q in [&reversed, &reversed.optimized()] {
        assert_eq!(q.eval(&[Int(1), Int(4)]), Ok(Some(Int(3))));
    }
}

#[test_case("min(int('10'),int('5'))", Int(5); "min numeric text")]
#[test_case("min(null,float('5.0'),int(true))", Int(1); "min null numeric text and boolean")]
#[test_case("max(null,2.0)", Float(2.0); "max skips null")]
#[test_case("min(1,[2])", Int(1); "min scalar and list")]
#[test_case(
    "max(int('9007199254740993'),9007199254740992.0)",
    Int(9007199254740993);
    "max large positive integer text"
)]
#[test_case(
    "min(-9007199254740992.0,int('-9007199254740993'))",
    Int(-9007199254740993);
    "min large negative integer text"
)]
#[test_case(
    "max(9223372036854775807,9223372036854775808.0)",
    Float(9223372036854775808.0);
    "max above integer range"
)]
#[test_case("abs(int('-9223372036854775807'))", Int(i64::MAX); "abs converted integer text")]
#[test_case("round(int('9007199254740993'))", Int(9007199254740993); "round converted large integer text")]
#[test_case("sum([9007199254740993,0.5,-9007199254740992])", Float(1.5); "sum exact cancellation")]
#[test_case(
    "mean([9007199254740993,0.5,-9007199254740992])",
    Float(0.5);
    "mean exact cancellation"
)]
#[test_case("sum([1e20,1.0,-1e20])", Float(1.0); "sum recovers small term")]
fn table_numbers_keep_integer_digits(source: &str, expected: Number) {
    check(source, expected);
}

#[test_case("abs('-9223372036854775808')", Type; "abs rejects text")]
#[test_case("ceil('9223372036854775808')", Type; "ceil rejects text")]
#[test_case("abs(-9223372036854775808)", Overflow; "abs minimum integer")]
#[test_case("min('abc','def')", Type; "min nonnumeric text")]
fn invalid_table_numbers(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test_case("sum([9223372036854775807,1,-1])", Int(i64::MAX); "sum intermediate above maximum")]
#[test_case("sum([-9223372036854775808,-1,1])", Int(i64::MIN); "sum intermediate below minimum")]
#[test_case(
    "mean([9223372036854775807,1,-9223372036854775808])",
    Float(0.0);
    "mean opposite integer limits"
)]
#[test_case("min(2.0,3)", Float(2.0); "min preserves winning float")]
#[test_case("max(2.0,2)", Float(2.0); "max tie keeps first float")]
#[test_case("max(2,2.0)", Int(2); "max tie keeps first integer")]
fn aggregate_precision(source: &str, expected: Number) {
    check(source, expected);
}

// All three terms and their exact total are binary fractions. Force a second
// summation pass with four cancelling terms whose first subtotal overflows.
#[test_case([Int(9_007_199_254_740_993), Int(-9_007_199_254_740_992), Float(0.5)], 1.5; "integer rounds down")]
#[test_case([Int(9_007_199_254_740_995), Int(-9_007_199_254_740_996), Float(-0.5)], -1.5; "integer rounds up")]
#[test_case([Int(i64::MIN), Int(i64::MAX), Float(0.25)], -0.75; "opposite limits")]
#[test_case([Float(1e20), Float(-1e20), Float(0.75)], 0.75; "small floating term")]
fn aggregate_correction_survives_rescaling(terms: [Number; 3], total: f64) {
    let p = parse("[sum(@xs),mean(@xs)]")
        .unwrap()
        .bind(&["xs"])
        .unwrap();
    let optimized = p.optimized();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let [a, b, c] = order.map(|i| terms[i].clone());
        for rescale in [false, true] {
            let mut xs = vec![Null];
            if rescale {
                xs.extend([Float(1e308), Float(1e308), Float(-1e308), Float(-1e308)]);
            }
            xs.extend([a.clone(), Null, b.clone(), c.clone()]);
            let input = [List(xs.into())];
            let mean = total / if rescale { 7.0 } else { 3.0 };
            let expected = Ok(Some(List([Float(total), Float(mean)].into())));
            for program in [&p, &optimized] {
                assert_eq!(program.eval(&input), expected, "{input:?}");
            }
        }
    }
}

#[test_case(f64::MAX; "positive largest finite value")]
#[test_case(-f64::MAX; "negative largest finite magnitude")]
fn rescaling_keeps_a_finite_total_when_the_first_pair_overflows(n: f64) {
    // n + n - n is exactly n. Dividing each term by three rounds the
    // terms far enough that restoring the scale can produce infinity.
    let p = parse("sum(@xs)").unwrap().bind(&["xs"]).unwrap();
    let input = [List([Float(n), Float(n), Float(-n)].into())];
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&input), Ok(Some(Float(n))));
    }
}

#[test]
fn adjacent_table_positions_survive_binding() {
    let p = parse("[max(@a,@b), @a > @b, sum([@a,0.5,-@b])]")
        .unwrap()
        .bind(&["a", "b"])
        .unwrap();
    let a = 9007199254740993;
    for q in [&p, &p.optimized()] {
        for b in [Int(a - 1), Float((a - 1) as f64)] {
            assert_eq!(
                q.eval(&[Int(a), b]),
                Ok(Some(List([Int(a), Bool(true), Float(1.5)].into())))
            );
        }
    }
}

#[test]
fn large_odd_exponent_as_text_is_rejected() {
    fails_at_call("pow(-1,'9007199254740993')", Eval, Type);
}

#[test]
fn sine_in_degrees() {
    check("sin_deg(90)", Float(1.0));
}

#[test_case("str:starts_with(1,2)"; "starts_with")]
#[test_case("str:ends_with(1,2)"; "ends_with")]
#[test_case("str:truncate(1,2)"; "truncate")]
#[test_case("slice(1,2)"; "slice")]
fn invalid_binary_arguments_are_not_arithmetic(source: &str) {
    fails_at_call(source, Eval, Type);
}
#[test]
fn math_functions_require_numeric_arguments() {
    for name in [
        "abs", "ceil", "floor", "round", "sqrt", "sin", "sin_rad", "sin_deg", "cos",
        "tan", "exp", "ln", "log10",
    ] {
        for value in ["'0'", "true", "null", "[]"] {
            fails_at_call(&format!("{name}({value})"), Eval, Type);
        }
    }
    for base in ["'2'", "true", "null", "[]"] {
        fails_at_call(&format!("pow({base},2)"), Eval, Type);
        fails_at_call(&format!("pow(2,{base})"), Eval, Type);
    }
}

#[test]
fn numeric_math_accepts_explicit_conversions() {
    check("abs(int('-3'))", Int(3));
    check("ceil(float('3.2'))", Int(4));
    check("sqrt(int('16'))", Float(4.0));
    check("pow(int('2'),int('3'))", Int(8));
}

#[test]
fn math_argument_order_and_numeric_boundaries() {
    fails_at("pow(null,int('bad'))", Eval, Type, 9..12);
    fails_at_call("abs(-9223372036854775808)", Eval, Overflow);
    check("sqrt(-1)", Float(f64::NAN));
    fails_at_call("round(NaN)", Eval, Domain);
    fails_at_call("sum(null)", Eval, Type);
    check("sum([null])", Int(0));
    check("mean([null])", Null);
}
