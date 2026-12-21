use super::*;
use BinaryOp::*;
use test_case::{test_case, test_matrix};

// The handbook's binary levels, independent of the reader's binding powers.
fn operator(op: BinaryOp) -> (&'static str, u8) {
    match op {
        Or => ("or", 1),
        And => ("and", 2),
        Eq => ("==", 3),
        Ne => ("!=", 3),
        Lt => ("<", 3),
        Le => ("<=", 3),
        Gt => (">", 3),
        Ge => (">=", 3),
        StrEq => ("eq", 3),
        StrNe => ("ne", 3),
        StrLt => ("lt", 3),
        StrLe => ("le", 3),
        StrGt => ("gt", 3),
        StrGe => ("ge", 3),
        Add => ("+", 4),
        Sub => ("-", 4),
        Mul => ("*", 5),
        Div => ("/", 5),
        Mod => ("%", 5),
        Pow => ("**", 6),
    }
}

// Perl t/op/cmpchain.t pairs operators. HelixExpr disallows all ungrouped
// comparison pairs, including a numeric operator next to a text operator.
#[test_matrix(
    [Or, And, Eq, Ne, Lt, Le, Gt, Ge, StrEq, StrNe, StrLt, StrLe, StrGt, StrGe,
     Add, Sub, Mul, Div, Mod, Pow],
    [Or, And, Eq, Ne, Lt, Le, Gt, Ge, StrEq, StrNe, StrLt, StrLe, StrGt, StrGe,
     Add, Sub, Mul, Div, Mod, Pow]
)]
fn binary_pair(first: BinaryOp, second: BinaryOp) {
    let (a, left_level) = operator(first);
    let (b, right_level) = operator(second);
    let plain = format!("5 {a} 3 {b} 2");
    let left = format!("(5 {a} 3) {b} 2");
    let right = format!("5 {a} (3 {b} 2)");
    let left_tree = Expr::binary(
        second,
        Expr::binary(first, Expr::Int(5), Expr::Int(3)),
        Expr::Int(2),
    );
    let right_tree = Expr::binary(
        first,
        Expr::Int(5),
        Expr::binary(second, Expr::Int(3), Expr::Int(2)),
    );
    assert_eq!(parse(&left).unwrap(), left_tree, "{left}");
    assert_eq!(parse(&right).unwrap(), right_tree, "{right}");
    if left_level == 3 && right_level == 3 {
        let start = plain.rfind(b).unwrap();
        reject(&plain, Kind::Syntax, start..start + b.len());
        // The grouped forms are grammatical even if the types cannot be compared.
        helixexpr::parse(&left).unwrap();
        helixexpr::parse(&right).unwrap();
        return;
    }
    let (grouped, tree) = if left_level < right_level || (first == Pow && second == Pow)
    {
        (right, right_tree)
    } else {
        (left, left_tree)
    };
    assert_eq!(parse(&plain).unwrap(), tree, "{plain}");
    let expected = helixexpr::parse(&grouped).unwrap().bind(&[]).unwrap();
    value(&plain, expected.eval(&[]).unwrap().expect("grouped result"));
}

// Perl t/op/pow.t varies the exponent. Odd exponents hide the difference in
// the result, so check the position of the minus sign in both trees.
#[test_case(0, 1)]
#[test_case(1, 3)]
#[test_case(2, 9)]
#[test_case(3, 27)]
fn sign_and_power(exponent: i64, magnitude: i64) {
    let plain = format!("-3**{exponent}");
    let grouped = format!("(-3)**{exponent}");
    let base = Expr::Int(3);
    let power = Expr::Int(exponent);
    assert_eq!(
        parse(&plain).unwrap(),
        Expr::unary(UnaryOp::Neg, Expr::binary(Pow, base.clone(), power.clone()))
    );
    assert_eq!(
        parse(&grouped).unwrap(),
        Expr::binary(Pow, Expr::unary(UnaryOp::Neg, base), power)
    );
    value(&plain, Value::Int(-magnitude));
    let signed = if exponent % 2 == 0 {
        magnitude
    } else {
        -magnitude
    };
    value(&grouped, Value::Int(signed));
}

#[test_case("-9223372036854775807**0", "-(9223372036854775807**0)", Value::Int(-1); "largest positive base")]
#[test_case("-abs(3)", "-(abs(3))", Value::Int(-3); "call before sign")]
#[test_case("abs(-3)", "abs((-3))", Value::Int(3); "sign inside argument")]
#[test_case("-[['n',3]]:n**2", "-(([['n',3]]:n)**2)", Value::Int(-9); "field before power")]
#[test_case("-(x=>@x)(3)**2", "-(((x=>@x)(3))**2)", Value::Int(-9); "call before power")]
#[test_case("-3**2**2", "-(3**(2**2))", Value::Int(-81); "power chain")]
#[test_case("-2**-2", "-(2**(-2))", Value::Float(-0.25); "negative exponent")]
#[test_case("2**-2**2", "2**(-(2**2))", Value::Float(0.0625); "sign in exponent")]
#[test_case("1+ +2**2", "1+(+(2**2))", Value::Int(5); "separated plus signs")]
#[test_case("1- -2**2", "1-(-(2**2))", Value::Int(5); "separated minus signs")]
#[test_case("not 2+1 == 3 and true", "(not ((2+1)==3)) and true", Value::Bool(false); "not and comparison")]
#[test_case("1 == not false or true", "(1 == (not false)) or true", Value::Bool(true); "not on the right")]
fn unary_grouping(source: &str, grouped: &str, expected: Value) {
    assert_eq!(parse(source).unwrap(), parse(grouped).unwrap());
    value(source, expected);
}

#[test]
fn parentheses_include_the_sign_of_the_minimum_integer() {
    let source = "(-9223372036854775808)**0";
    assert_eq!(
        parse(source).unwrap(),
        Expr::binary(Pow, Expr::Int(i64::MIN), Expr::Int(0))
    );
    value(source, Value::Int(1));
}

#[test]
fn negating_a_power_does_not_extend_the_positive_integer_range() {
    reject("-(9223372036854775808**0)", Kind::Overflow, 2..21);
}
