use helixexpr::{Kind::*, Value, Value::*};
use test_case::test_case;

use crate::errors::{Stage::*, fails_at, fails_on};
use crate::support::check;

// Perl t/op/pow.t 29-44 and tva tests/cli_expr_docs.rs.
#[test_case("pow(2,pow(3,2))", Int(512); "nested power calls")]
#[test_case("-pow(3,2)", Int(-9); "unary minus before power")]
#[test_case("pow(-3,2)", Int(9); "negative base squared")]
#[test_case("-pow(3,0)", Int(-1); "unary minus before power zero")]
#[test_case("pow(-3,0)", Int(1); "negative base to zero")]
#[test_case("pow(2,-2)", Float(0.25); "negative exponent")]
#[test_case("9007199254740993%2", Int(1); "remainder above float precision")]
#[test_case("5%2", Int(1); "remainder by two")]
#[test_case("10%3", Int(1); "remainder by three")]
#[test_case("-5%3", Int(-2); "negative remainder")]
#[test_case("5.5%2", Float(1.5); "float remainder")]
#[test_case("1+pow(2,3)*4", Int(33); "power before multiply and add")]
#[test_case("pow(2,63)", Float(2f64.powi(63)); "power promotes past i64 maximum")]
#[test_case("pow(3,34)", Int(16677181699666569); "power keeps exact large integer")]
#[test_case("pow(9007199254740993,1)", Int(9007199254740993); "exact integer base")]
#[test_case("pow(2,1024)", Float(f64::INFINITY); "power overflows to infinity")]
#[test_case(
    "pow(-2,9007199254740993)",
    Float(f64::NEG_INFINITY);
    "negative base large odd exponent"
)]
#[test_case("pow(-1,9007199254740993)", Int(-1); "minus one large odd exponent")]
#[test_case("pow(-2,63)", Int(i64::MIN); "minimum integer power")]
#[test_case("str([pow(2,3),pow(2.0,3)])", Text("[8,8.0]".into()); "power result types")]
fn arithmetic(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn power_result_overflow_follows_the_outer_operation() {
    fails_on("pow(2,62)*2", Eval, Overflow, "*");
    fails_on("-pow(-2,63)", Eval, Overflow, "-");
}

#[test_case("9223372036854775807*2"; "adjacent")]
#[test_case("9223372036854775807 * 2"; "spaced")]
fn multiplication_overflow(source: &str) {
    fails_on(source, Eval, Overflow, "*");
}

#[test]
fn removed_power_operator_reports_the_second_star() {
    fails_at("2**3", Grammar, Syntax, 2..3);
    fails_at("1***2", Grammar, Syntax, 2..3);
}

#[test_case("1 + +2", Int(3); "separate signs")]
#[test_case("1+\t+2", Int(3); "tab between signs")]
#[test_case("1+ // ++\n+2", Int(3); "comment between signs")]
#[test_case("1+ + +2", Int(3); "three separate pluses")]
#[test_case("+ +2", Int(2); "two separated unary pluses")]
#[test_case("+2.0", Float(2.0); "unary plus on float")]
#[test_case("2*+3", Int(6); "positive product operand")]
#[test_case("-2*2", Int(-4); "minus on the first factor")]
#[test_case("2 as @x; [+ +@x,@x]", List([Int(2), Int(2)].into()); "prefix leaves name unchanged")]
#[test_case("str:concat(str(1),str(2+3))", Text("15".into()); "addition in concat")]
#[test_case("'++'", Text("++".into()); "quoted signs")]
#[test_case("1 - -2", Int(3); "separate minuses")]
#[test_case("1-\t-2", Int(3); "tab between minuses")]
#[test_case("1- // --\n-2", Int(3); "comment between minuses")]
#[test_case("1- - -2", Int(-1); "three separate minuses")]
#[test_case("- -2", Int(2); "two separated unary minuses")]
#[test_case("1+-2", Int(-1); "addition of a negative operand")]
#[test_case("1-+2", Int(-1); "subtraction of a positive operand")]
#[test_case("'--'", Text("--".into()); "quoted minuses")]
fn separated_signs_are_arithmetic(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("+'001'"; "numeric text")]
#[test_case("+true"; "boolean")]
#[test_case("+null"; "null")]
#[test_case("+[1]"; "list")]
#[test_case("'中' + + '文'"; "second plus after unicode text")]
fn unary_plus_requires_a_number(source: &str) {
    let at = source.rfind('+').unwrap();
    fails_at(source, Eval, Type, at..at + 1);
}

#[test_case(r#"str:concat("a",str(1 + 2))"#, Text("a3".into()); "concat arithmetic")]
#[test_case("str:concat(str(1), str(2 + 3))", Text("15".into()); "concat numbers")]
#[test_case(r#"str:ne("001",str(1))"#, Bool(true); "ne retains leading zeroes")]
#[test_case("str:lt(str(10),str(2))", Bool(true); "lt lexical order")]
#[test_case("str:ge(str(2),str(2))", Bool(true); "ge equality")]
#[test_case("str:eq(q(abc),'abc')", Bool(true); "eq quoted text")]
#[test_case(
    "str:concat(q(a // b), // hi\n q(c))",
    Text("a // bc".into());
    "comments inside and outside q"
)]
fn strings(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn former_word_comparisons_fail_at_the_first_word() {
    fails_on("1 lt 2 eq true", Grammar, Syntax, "lt");
}

// Compare with the two-row tva file cases in design/22-expressions.md.
#[test_case("null == null", true; "two nulls")]
#[test_case("first([]) == null", true; "null from empty list")]
#[test_case("null == 0", false; "null and zero")]
#[test_case("null == ''", false; "null and empty text")]
#[test_case("true == 1", false; "boolean and integer")]
#[test_case("5 == 5.0", true; "positive integer and float")]
#[test_case("-3 == -3.0", true; "negative integer and float")]
#[test_case("[9007199254740993] == [9007199254740992.0]", false; "large integers in lists")]
#[test_case("[[['a',[1.0]]]] == [[['a',[1]]]]", true; "nested numbers")]
fn equality(source: &str, expected: bool) {
    check(source, Bool(expected));
}

#[test]
fn compare_each_element_to_null() {
    check(
        "map([null,1,''],x=>@x==null)",
        List([Bool(true), Bool(false), Bool(false)].into()),
    );
}

#[test]
fn null_arithmetic_reports_the_operator() {
    fails_on("null + 1", Eval, Type, "+");
}
