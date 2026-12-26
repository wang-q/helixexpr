use super::*;
use BinaryOp::*;
use UnaryOp::{Neg, Not, Pos};
use Value::{Bool, Float, Int};
use test_case::{test_case, test_matrix};

// The handbook's binary levels, independent of the reader's binding powers.
const COMPARISON: u8 = 3;
const POWER: u8 = 6;

// Keep every binary matrix tied to the same exhaustive match. The final
// column gives the expected result of applying each operator to 5 and 2.
macro_rules! binary_operators {
    ($($op:ident => ($symbol:literal, $level:expr, $result:expr)),+ $(,)?) => {
        fn operator(op: BinaryOp) -> (&'static str, u8) {
            match op { $($op => ($symbol, $level),)+ }
        }

        fn five_and_two(op: BinaryOp) -> Value {
            match op { $($op => $result,)+ }
        }

        #[test_matrix([$($op),+], [$($op),+])]
        fn binary_pair(first: BinaryOp, second: BinaryOp) {
            check_pair(first, second);
        }

        #[test_matrix([$($op),+], [$($op),+], [$($op),+])]
        fn binary_triple(first: BinaryOp, middle: BinaryOp, last: BinaryOp) {
            check_triple(first, middle, last);
        }

        #[test_matrix([Pos, Neg, Not], [$($op),+])]
        fn prefix_and_binary(unary: UnaryOp, binary: BinaryOp) {
            check_prefix(unary, binary);
        }

        #[test_matrix([$($op),+], ["[['n',2]]:n", "abs(-2)", "(x=>@x)(2)", "first([x=>@x])(2)"])]
        fn call_or_field_and_binary(binary: BinaryOp, operand: &str) {
            check_postfix(binary, operand);
        }

        #[test_matrix([$($op),+], [" | str()", " | first([_])", " as @值; @值"])]
        fn binary_before_pipe_or_binding(binary: BinaryOp, tail: &str) {
            let (op, _) = operator(binary);
            grouped(&format!("5 {op} 2{tail}"), &format!("(5 {op} 2){tail}"));
        }

        #[test_matrix([$($op),+], ["5 | abs()", "5 | abs(_)", "5 as @值"])]
        fn pipe_or_binding_requires_grouping_before_binary(binary: BinaryOp, left: &str) {
            check_pipe_or_binding(binary, left);
        }

        #[test_matrix([$($op),+])]
        fn lambda_body_includes_binary_operator(binary: BinaryOp) {
            check_lambda_body(binary);
        }
    };
}

binary_operators! {
    Or    => ("or", 1, Bool(true)),
    And   => ("and", 2, Bool(true)),
    Eq    => ("==", COMPARISON, Bool(false)),
    Ne    => ("!=", COMPARISON, Bool(true)),
    Lt    => ("<",  COMPARISON, Bool(false)),
    Le    => ("<=", COMPARISON, Bool(false)),
    Gt    => (">",  COMPARISON, Bool(true)),
    Ge    => (">=", COMPARISON, Bool(true)),
    StrEq => ("eq", COMPARISON, Bool(false)),
    StrNe => ("ne", COMPARISON, Bool(true)),
    StrLt => ("lt", COMPARISON, Bool(false)),
    StrLe => ("le", COMPARISON, Bool(false)),
    StrGt => ("gt", COMPARISON, Bool(true)),
    StrGe => ("ge", COMPARISON, Bool(true)),
    Add   => ("+", 4, Int(7)),
    Sub   => ("-", 4, Int(3)),
    Mul   => ("*", 5, Int(10)),
    Div   => ("/", 5, Float(2.5)),
    Mod   => ("%", 5, Int(1)),
    Pow   => ("**", POWER, Int(25)),
}

// Perl t/op/cmpchain.t pairs operators. HelixExpr disallows all ungrouped
// comparison pairs, including a numeric operator next to a text operator.
fn check_pair(first: BinaryOp, second: BinaryOp) {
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
    let left_label = display::round_trip(&left_tree);
    let right_label = display::round_trip(&right_tree);
    if left_level == COMPARISON && right_level == COMPARISON {
        assert_eq!(left_label, left);
        assert_eq!(right_label, right);
        let start = plain.rfind(b).unwrap();
        reject(&plain, Kind::Syntax, start..start + b.len());
        // Both grouped forms parse. The inner comparison produces a
        // boolean, which only some of the outer operators can accept.
        compare_boolean(&left, second, true);
        compare_boolean(&right, first, false);
        return;
    }
    let (grouped, tree) = if left_level < right_level || (first == Pow && second == Pow)
    {
        assert_eq!(left_label, left);
        assert_eq!(right_label, plain);
        (right, right_tree)
    } else {
        assert_eq!(left_label, plain);
        assert_eq!(right_label, right);
        (left, left_tree)
    };
    assert_eq!(parse(&plain).unwrap(), tree, "{plain}");
    value(&plain, support::both(&grouped).unwrap());
}

fn compare_boolean(source: &str, outer: BinaryOp, boolean_on_left: bool) {
    match outer {
        Eq | StrEq => value(source, Bool(false)),
        Ne | StrNe => value(source, Bool(true)),
        // Both "true" and "false" sort after a decimal digit.
        StrGt | StrGe => value(source, Bool(boolean_on_left)),
        StrLt | StrLe => value(source, Bool(!boolean_on_left)),
        Lt | Le | Gt | Ge => {
            let (op, _) = operator(outer);
            let at = if boolean_on_left {
                source.rfind(op)
            } else {
                source.find(op)
            };
            type_error_at(source, at.unwrap(), op.len());
        }
        _ => panic!("expected a comparison: {source}"),
    }
}

// Establish the expected grouping independently before checking the display.
#[track_caller]
fn same_tree(plain: &str, explicit: &str) {
    let tree = parse(explicit).expect(explicit);
    assert_eq!(parse(plain).expect(plain), tree, "{plain} vs {explicit}");
    display::round_trip(&tree);
}

#[track_caller]
fn grouped(plain: &str, explicit: &str) {
    same_tree(plain, explicit);
    value(plain, support::both(explicit).expect(explicit));
}

#[track_caller]
fn type_error(plain: &str, explicit: &str, token: &str) {
    same_tree(plain, explicit);
    for source in [plain, explicit] {
        type_error_at(source, source.find(token).unwrap(), token.len());
    }
}

#[track_caller]
fn type_error_at(source: &str, start: usize, width: usize) {
    let error = support::both(source).unwrap_err();
    assert_eq!(
        (error.kind, error.span),
        (Kind::Type, start..start + width),
        "{source}"
    );
}

// The matrix contains only numbers and binary operators. Every pair in the
// label must be essential: dropping it must change the tree or fail to parse.
fn check_binary_label(source: &str) {
    let tree = parse(source).expect(source);
    let label = display::round_trip(&tree);
    let mut opens = Vec::new();
    for (i, ch) in label.char_indices() {
        match ch {
            '(' => opens.push(i),
            ')' => {
                let mut shorter = label.clone();
                shorter.remove(i);
                shorter.remove(opens.pop().unwrap());
                assert_ne!(
                    parse(&shorter).as_ref().ok(),
                    Some(&tree),
                    "{label} vs {shorter}"
                );
            }
            _ => {}
        }
    }
}

// Perl's cmpchain.t also inserts a third operator. Try every middle operator
// for each outer pair, including a comparison hidden behind arithmetic.
fn check_triple(first: BinaryOp, middle: BinaryOp, last: BinaryOp) {
    let (a, x) = operator(first);
    let (b, y) = operator(middle);
    let (c, z) = operator(last);
    let start = format!("5 {a} 3 ");
    let plain = format!("{start}{b} 2 {c} 1");
    // All five trees can be written with groups, even when the ungrouped
    // expression is illegal. Check that the label preserves each tree.
    let groups = [
        format!("((5 {a} 3) {b} 2) {c} 1"),
        format!("(5 {a} 3) {b} (2 {c} 1)"),
        format!("5 {a} (3 {b} (2 {c} 1))"),
        format!("(5 {a} (3 {b} 2)) {c} 1"),
        format!("5 {a} ((3 {b} 2) {c} 1)"),
    ];
    for group in &groups {
        check_binary_label(group);
    }
    // Only 'and' and 'or' can separate two unparenthesized relations.
    if x == COMPARISON && y == COMPARISON {
        let at = start.len();
        reject(&plain, Kind::Syntax, at..at + b.len());
        return;
    }
    if z == COMPARISON && (y == COMPARISON || x == COMPARISON && y > COMPARISON) {
        let at = plain.rfind(c).unwrap();
        reject(&plain, Kind::Syntax, at..at + c.len());
        return;
    }
    // At equal strength only exponentiation groups the pair on the right.
    let left_first = |p, q| p > q || p == q && p != POWER;
    let [left, balanced, right, middle_left, middle_right] = &groups;
    let explicit = match (left_first(x, y), left_first(y, z)) {
        (true, true) => left,
        (true, false) => balanced,
        (false, false) => right,
        (false, true) if left_first(x, z) => middle_left,
        (false, true) => middle_right,
    };
    grouped(&plain, explicit);
}

fn prefix(op: UnaryOp) -> &'static str {
    match op {
        Pos => "+",
        Neg => "-",
        Not => "not",
    }
}

// Construct the tree directly from the grouping rules. Each sign binds
// outside the power starting at its operand, even inside another exponent.
#[test_matrix([Neg, Pos], [Neg, Pos], [Neg, Pos], [Neg, Pos])]
fn signed_powers_under_not(a: UnaryOp, b: UnaryOp, c: UnaryOp, d: UnaryOp) {
    let [w, x, y, z] = [a, b, c, d].map(prefix);
    let source = format!("not {w}2 ** {x}3 ** {y}4 + {z}5 < 6 and 7");
    let exponent = Expr::unary(
        b,
        Expr::binary(Pow, Expr::Int(3), Expr::unary(c, Expr::Int(4))),
    );
    let power = Expr::unary(a, Expr::binary(Pow, Expr::Int(2), exponent));
    let sum = Expr::binary(Add, power, Expr::unary(d, Expr::Int(5)));
    let comparison = Expr::binary(Lt, sum, Expr::Int(6));
    let tree = Expr::binary(And, Expr::unary(Not, comparison), Expr::Int(7));
    assert_eq!(parse(&source).unwrap(), tree);
    display::round_trip(&tree);
}

#[test_case("not -@中 ** +2 < -3 * +4 ", "eq"; "numeric then text")]
#[test_case("not +1 ge -2 ** -3 + @中 ", "<="; "text then numeric")]
#[test_case("not not -@中 == +2 ** -3 ", ">"; "double not")]
fn signs_do_not_separate_comparisons(left: &str, op: &str) {
    let source = format!("{left}{op} -5");
    let span = left.len()..left.len() + op.len();
    reject(&source, Kind::Syntax, span.clone());
    let error = helixexpr::parse_with_result_ast(&source, |_| None).unwrap_err();
    assert_eq!(
        error,
        Error {
            kind: Kind::Syntax,
            span
        }
    );
}

// CEL-Go unparser_test.go exercises adjacent unary operators. HelixExpr
// retains both nodes, including when two negations have the same net effect.
#[test_matrix([Pos, Neg, Not], [Pos, Neg, Not])]
fn prefix_pair(outer: UnaryOp, inner: UnaryOp) {
    let (a, b) = (prefix(outer), prefix(inner));
    let plain = format!("{a} {b} 2");
    let explicit = format!("{a} ({b} 2)");
    assert_eq!(
        parse(&plain).unwrap(),
        Expr::unary(outer, Expr::unary(inner, Expr::Int(2)))
    );
    if outer != Not && inner == Not {
        type_error(&plain, &explicit, a);
    } else {
        grouped(&plain, &explicit);
    }
}

fn check_prefix(unary: UnaryOp, binary: BinaryOp) {
    let sign = prefix(unary);
    let (op, level) = operator(binary);
    // A sign takes a power. 'not' takes an entire relation.
    let takes_binary = match unary {
        Pos | Neg => binary == Pow,
        Not => level >= COMPARISON,
    };
    let explicit = if takes_binary {
        format!("{sign} (5 {op} 2)")
    } else {
        format!("({sign} 5) {op} 2")
    };
    grouped(&format!("{sign} 5 {op} 2"), &explicit);

    // On the right a prefix starts its own operand, even after '**'.
    let right = format!("5 {op} {sign} 2 ** 2");
    let explicit = format!("5 {op} ({sign} (2 ** 2))");
    if unary == Not
        && matches!(
            binary,
            Lt | Le | Gt | Ge | Add | Sub | Mul | Div | Mod | Pow
        )
    {
        type_error(&right, &explicit, op);
    } else {
        grouped(&right, &explicit);
    }
}

// An inner 'not' starts a new relation. Moving it to the front leaves
// both comparisons at the same level, so the second one is illegal.
#[test_matrix(
    [Eq, Ne, Lt, Le, Gt, Ge, StrEq, StrNe, StrLt, StrLe, StrGt, StrGe],
    [Eq, Ne, Lt, Le, Gt, Ge, StrEq, StrNe, StrLt, StrLe, StrGt, StrGe]
)]
fn comparison_under_not(first: BinaryOp, second: BinaryOp) {
    let (a, _) = operator(first);
    let (b, _) = operator(second);
    let plain = format!("5 {a} not 3 {b} 2");
    let explicit = format!("5 {a} (not (3 {b} 2))");
    if matches!(first, Lt | Le | Gt | Ge) {
        type_error(&plain, &explicit, a);
    } else {
        grouped(&plain, &explicit);
    }
    let bad = format!("not 5 {a} 3 {b} 2");
    let at = bad.rfind(b).unwrap();
    reject(&bad, Kind::Syntax, at..at + b.len());
}

// JSONata numeric-operators places the field on either side of the
// operator. Also exercise direct calls, lambdas and returned functions.
fn check_postfix(binary: BinaryOp, operand: &str) {
    let (op, _) = operator(binary);
    let plain = format!("5 {op} {operand}");
    let tree = Expr::binary(binary, Expr::Int(5), parse(operand).unwrap());
    assert_eq!(parse(&plain).unwrap(), tree, "{plain}");
    value(&plain, five_and_two(binary));
    grouped(&format!("{operand} {op} 5"), &format!("({operand}) {op} 5"));
}

#[test_matrix(
    [Pos, Neg, Not],
    ["[['n',2]]:n", "abs(-2)", "(x=>@x)(2)", "first([x=>@x])(2)"]
)]
fn call_or_field_before_prefix(unary: UnaryOp, operand: &str) {
    let sign = prefix(unary);
    let plain = format!("{sign} {operand}");
    let tree = Expr::unary(unary, parse(operand).unwrap());
    assert_eq!(parse(&plain).unwrap(), tree, "{plain}");
    grouped(&plain, &format!("{sign} ({operand})"));
}

#[test_matrix([Pos, Neg, Not], [" | str()", " | first([_])", " as @值; @值"])]
fn prefix_before_pipe_or_binding(unary: UnaryOp, tail: &str) {
    let sign = prefix(unary);
    grouped(&format!("{sign} 2{tail}"), &format!("({sign} 2){tail}"));
}

fn check_pipe_or_binding(binary: BinaryOp, left: &str) {
    let (op, _) = operator(binary);
    let at = left.len() + 1;
    reject(&format!("{left} {op} 2"), Kind::Syntax, at..at + op.len());
    let valid = format!("({left}) {op} 2");
    let tree = Expr::binary(binary, parse(left).unwrap(), Expr::Int(2));
    assert_eq!(parse(&valid).unwrap(), tree, "{valid}");
    display::round_trip(&tree);
    value(&valid, five_and_two(binary));
}

fn check_lambda_body(binary: BinaryOp) {
    let (op, _) = operator(binary);
    let source = format!("x => @x {op} 2");
    let body = Expr::binary(binary, Expr::LambdaParam("x".into()), Expr::Int(2));
    assert_eq!(
        parse(&source).unwrap(),
        Expr::Lambda {
            options: vec![],
            params: vec![Pattern::Name("x".into())],
            body: Box::new(body),
        },
        "{source}"
    );
    value(&format!("({source})(5)"), five_and_two(binary));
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
