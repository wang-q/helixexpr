use super::*;
use test_case::test_case;
#[test_case("-pow(2,2)",Int(-4); "unary before power call")]
#[test_case("pow(-2,2)",Int(4); "negative base")]
#[test_case("pow(2,pow(3,2))",Int(512); "nested exponent")]
#[test_case("1+2*3",Int(7); "multiply before add")]
#[test_case("9-4-2",Int(3); "left associative subtraction")]
#[test_case("pow(2,-2)",Float(0.25); "negative exponent")]
fn precedence(src: &str, want: Value) {
    check(src, want);
}
#[test_case("default(0,7)",Int(0); "zero")]
#[test_case("default('0',7)",Text("0".into()); "zero text")]
#[test_case("default(false,7)",Bool(false); "false")]
#[test_case("default([],7)",List([].into()); "empty array")]
#[test_case("default(null,7)",Int(7); "null")]
#[test_case("default([null],7)",List([Null].into()); "nonempty array")]
fn fallback(src: &str, want: Value) {
    check(src, want);
}
#[test_case("[['x',null]]:x",Null; "explicit null")]
#[test_case("[['x',[['y',7]]]]:x:y",Int(7); "nested field")]
#[test_case("[['半径',2]]:半径",Int(2); "unicode key")]
#[test_case("[['a',1],['b',2]]==[['b',2],['a',1]]",Bool(false); "order matters")]
#[test_case("[['a',1]]==[['a',1.0]]",Bool(true); "mixed numeric equality")]
#[test_case("[['x',1],['x',2]]:x",Int(1); "first duplicate")]
#[test_case("[['x',1]]:y",Null; "absent")]
#[test_case("[['半径',2]]:值",Null; "unicode absent")]
fn association_lists(src: &str, want: Value) {
    check(src, want);
}
use helixexpr::Kind::*;
#[test_case("1<2<3",Syntax,3,4; "chain")]
#[test_case("{x:1,x:2}",Syntax,1,2; "retired duplicate syntax")]
#[test_case("[['x']]:y",Type,8,9; "missing value in pair")]
#[test_case("[['半径']]:值",Type,13,16; "malformed unicode pair")]
#[test_case("default(null,int(NaN))",Domain,13,16; "selected fallback")]
fn errors(src: &str, kind: helixexpr::Kind, start: usize, end: usize) {
    check_error(src, kind, start..end);
}
