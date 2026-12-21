use helixexpr::{
    Error, Kind,
    Kind::*,
    Number::{self, *},
    parse,
};
use test_case::test_case;

use crate::errors::{Stage::Eval, fails_at_call};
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

#[test_case("min('10','5')", Int(5); "min numeric text")]
#[test_case("min(null,'5.0',true)", Int(1); "min null numeric text and boolean")]
#[test_case("max(null,2.0)", Float(2.0); "max skips null")]
#[test_case("min(1,[2])", Int(1); "min scalar and list")]
#[test_case(
    "max('9007199254740993',9007199254740992.0)",
    Int(9007199254740993);
    "max large positive integer text"
)]
#[test_case(
    "min(-9007199254740992.0,'-9007199254740993')",
    Int(-9007199254740993);
    "min large negative integer text"
)]
#[test_case(
    "max(9223372036854775807,9223372036854775808.0)",
    Float(9223372036854775808.0);
    "max above integer range"
)]
#[test_case("abs('-9223372036854775807')", Int(i64::MAX); "abs negative integer text")]
#[test_case("round('9007199254740993')", Int(9007199254740993); "round large integer text")]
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

#[test_case("abs('-9223372036854775808')", Overflow; "abs minimum integer")]
#[test_case("ceil('9223372036854775808')", Overflow; "ceil above maximum")]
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
fn large_odd_exponent_as_text() {
    check("pow(-1,'9007199254740993')", Float(-1.0));
}

#[test]
fn sine_in_degrees() {
    check("sin_deg(90)", Float(1.0));
}

#[test_case("starts_with(1,2)"; "starts_with")]
#[test_case("ends_with(1,2)"; "ends_with")]
#[test_case("truncate(1,2)"; "truncate")]
#[test_case("slice(1,2)"; "slice")]
fn invalid_binary_arguments_are_not_arithmetic(source: &str) {
    fails_at_call(source, Eval, Type);
}
