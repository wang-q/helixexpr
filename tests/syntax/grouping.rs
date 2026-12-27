use super::*;
use Value::{Bool, Float, Int};
use test_case::test_case;

// JSONata parentheses, blocks, variables and lambdas. Only the placement of
// grouping parentheses changes between the two spellings.
#[test_case("[['a',[['b',4]]]]:a:b", "([['a',[['b',4]]]]:a):b", 4; "chained fields")]
#[test_case("[['f',x=>[['n',@x]]]]:f(-3):n | abs()", "((([['f',x=>[['n',@x]]]]:f)(-3)):n) | abs()", 3; "field call field pipe")]
#[test_case("-1 | abs()", "(-1) | abs()", 1; "sign before pipe")]
#[test_case("1 - 3 | abs()", "(1 - 3) | abs()", 2; "subtraction before pipe")]
#[test_case("(x=>y=>@x+@y)(2)(3)", "((x=>(y=>(@x+@y)))(2))(3)", 5; "returned lambda")]
#[test_case("((x)=>@x+1)(2)", "(x=>(@x+1))(2)", 3; "parameter list or group")]
#[test_case("(() => 2)()*3", "((() => 2)())*3", 6; "nullary call before product")]
#[test_case("(x=>@x+1 as @v)(2)", "(x=>((@x+1) as @v))(2)", 3; "binding in body")]
#[test_case("5 as @x; @x+2 as @x; @x", "(5 as @x); ((@x+2) as @x); @x", 7; "group does not open a scope")]
#[test_case("2-3 | abs() as @v; @v", "((2-3) | abs()) as @v; @v", 1; "pipe then bind")]
#[test_case("[1,2] | map(x=>pow(@x,2)) | sum()", "([1,2] | map(x=>pow(@x,2))) | sum()", 5; "left associated pipeline")]
fn grouping_preserves_tree(source: &str, grouped: &str, expected: i64) {
    let tree = parse(source).unwrap();
    assert_eq!(tree, parse(grouped).unwrap());
    display::round_trip(&tree);
    value(source, Value::Int(expected));
    value(grouped, Value::Int(expected));
}

// Like CEL-Go's unparser cases, move parentheses across an operator.
// Choose operands that expose the difference even in the evaluated value.
#[test_case("-2 | abs()", "(-2) | abs()", Int(2), "-(2 | abs())", Int(-2); "which value reaches abs")]
#[test_case("5-8 | abs()", "(5-8) | abs()", Int(3), "5-(8 | abs())", Int(-3); "whole difference or subtrahend")]
#[test_case("5-8 as @x; @x", "(5-8) as @x; @x", Int(-3), "5-(8 as @x); @x", Int(8); "binding target")]
#[test_case("-pow(first([x=>@x])(3),2)", "-(pow(first([x=>@x])(3),2))", Int(-9), "pow(-first([x=>@x])(3),2)", Int(9); "sign on a returned function result")]
#[test_case("-pow([['n',3]]:n,2)", "-(pow([['n',3]]:n,2))", Int(-9), "pow(-[['n',3]]:n,2)", Int(9); "sign on a field")]
#[test_case("pow(2,-pow(2,2))", "pow(2,-(pow(2,2)))", Float(0.0625), "pow(2,pow(-2,2))", Int(16); "signed exponent in a chain")]
#[test_case("-pow(0.0,2)", "-(pow(0.0,2))", Float(-0.0), "pow(-0.0,2)", Float(0.0); "signed zero")]
#[test_case("1e16 + -1e16 + 1.0", "(1e16 + -1e16) + 1.0", Float(1.0), "1e16 + (-1e16 + 1.0)", Float(0.0); "floating addition rounds at each step")]
#[test_case("1e308 * 2.0 * 0.5", "(1e308 * 2.0) * 0.5", Float(f64::INFINITY), "1e308 * (2.0 * 0.5)", Float(1e308); "intermediate floating overflow")]
#[test_case("12 / 3 / 2", "(12 / 3) / 2", Float(2.0), "12 / (3 / 2)", Float(8.0); "non associative division")]
#[test_case("11 % 4 * 2", "(11 % 4) * 2", Int(6), "11 % (4 * 2)", Int(3); "remainder and product")]
#[test_case("not 2 == 1", "not (2 == 1)", Bool(true), "(not 2) == 1", Bool(false); "logical negation of equality")]
#[test_case("not 1 or true", "(not 1) or true", Bool(true), "not (1 or true)", Bool(false); "logical negation ends before or")]
#[test_case("true or false and false", "true or (false and false)", Bool(true), "(true or false) and false", Bool(false); "mixed logical operators")]
#[test_case("[1,6] | map(x=>@x-3 | abs()) | sum()", "([1,6] | map(x=>((@x-3) | abs()))) | sum()", Int(5), "[1,6] | map(x=>@x-(3 | abs())) | sum()", Int(1); "pipe inside lambda body")]
#[test_case("[['f',x=>@x*2]] as @m; 5-8 | @m:f()", "[['f',x=>@x*2]] as @m; (5-8) | @m:f()", Int(-6), "[['f',x=>@x*2]] as @m; 5-(8 | @m:f())", Int(-11); "whole difference enters a field pipe")]
fn moving_parentheses_changes_result(
    plain: &str,
    explicit: &str,
    expected: Value,
    alternate: &str,
    other: Value,
) {
    let tree = parse(plain).unwrap();
    assert_eq!(tree, parse(explicit).unwrap(), "{plain}");
    let other_tree = parse(alternate).unwrap();
    assert_ne!(tree, other_tree, "{alternate}");
    display::round_trip(&tree);
    display::round_trip(&other_tree);
    value(plain, expected.clone());
    value(explicit, expected);
    value(alternate, other);
}

// The suffix cannot attach to the right side of a pipe or to a binding
// name. A group makes the whole result available to the next operation.
#[test_case("[[['n',7]]] | first()", ":n", 7; "field after pipe")]
#[test_case("[['n',8]] as @项", ":n", 8; "field after binding")]
#[test_case("[x=>@x+1] | first()", "(2)", 3; "application after pipe")]
#[test_case("(x=>@x*2) as @倍", "(3)", 6; "application after binding")]
#[test_case("[x=>@x+1] | first(_) as @增", "(5)", 6; "application after bound pipe")]
fn group_before_postfix(left: &str, suffix: &str, expected: i64) {
    reject(
        &format!("{left}{suffix}"),
        Kind::Syntax,
        left.len()..left.len() + 1,
    );
    let grouped = format!("({left}){suffix}");
    let tree = parse(&grouped).unwrap();
    display::round_trip(&tree);
    match tree {
        Expr::Field(base, _) | Expr::Apply { callee: base, .. } => {
            assert_eq!(*base, parse(left).unwrap());
        }
        _ => panic!("expected a postfix expression: {grouped}"),
    }
    value(&grouped, Int(expected));
}

// CEL-Java PrattParserTest combines arithmetic, comparisons and long
// logical runs. Spell out the whole grouping, including our pipe boundary.
#[test_case(
    "1 + 2 * 3 - 1 / 2 == 6 % 1",
    "((1 + (2 * 3)) - (1 / 2)) == (6 % 1)",
    Bool(false); "arithmetic on both sides of equality"
)]
#[test_case(
    "false or true and false or true and true or false and true",
    "((false or (true and false)) or (true and true)) or (false and true)",
    Bool(true); "alternating logical chain"
)]
#[test_case(
    "false or true and (false or true) and false",
    "false or ((true and (false or true)) and false)",
    Bool(false); "disjunction within conjunction"
)]
#[test_case(
    "not -pow([['n',2]]:n,2) * 3 + 5 < -6 and false or true | if(7,8) as @值; @值",
    "((((not ((((-pow([['n',2]]:n, 2)) * 3) + 5) < (-6))) and false) or true) | if(7,8)) as @值; @值",
    Int(7); "from field selection through binding"
)]
#[test_case(
    "(x=>@x-1) as @f; -pow(@f(3),2) + 1 | @f() | abs() as @n; @n",
    "(x=>(@x-1)) as @f; ((((-pow(@f(3), 2)) + 1) | @f()) | abs()) as @n; @n",
    Int(4); "local function as base and pipe target"
)]
#[test_case(
    "pow([['f',x=>y=>[['n',@x-@y]]]]:f(3)(5):n,2)",
    "pow(((([['f',x=>(y=>[['n',(@x-@y)]])]]:f)(3))(5)):n,2)",
    Int(4); "field returning a function returning a field"
)]
#[test_case(
    "2 | max(_+1,3 | max(pow(_,2),4)) | if(_ > 6 and _ < 10,_*2,0)",
    "(2 | max((_+1),(3 | max((pow(_,2)),4)))) | if(((_ > 6) and (_ < 10)),(_*2),0)",
    Int(18); "precedence in nested pipe arguments"
)]
fn mixed_levels(plain: &str, explicit: &str, expected: Value) {
    assert_eq!(parse(plain).unwrap(), parse(explicit).unwrap(), "{plain}");
    value(plain, expected.clone());
    value(explicit, expected);
}

#[test_case("1", "1;"; "single expression")]
#[test_case("1", "1; // 🧭\r\n  "; "trailing comment")]
#[test_case("1 as @x; @x+2", "(1 as @x); (@x+2);"; "grouped sequence")]
#[test_case("x=>@x+1", "x=>@x+1;"; "lambda body")]
#[test_case("1 as @x", "1 as @x;"; "discarded binding is not a mutation target")]
fn semicolon_turns_the_result_expression_into_a_statement(
    source: &str,
    terminated: &str,
) {
    let value = parse(source).unwrap();
    let statements = parse(terminated).unwrap();
    assert_eq!(value.result_expr(), Some(value.last_expr()));
    assert_eq!(statements.last_expr(), value.last_expr());
    assert_eq!(statements.format(), format!("{};", value.format()));
    assert_eq!(statements.result_expr(), None);
    assert!(statements.header_names(&[]).is_empty());
    assert_eq!(statements.header_name(&[]), "");
    assert_eq!(statements.get_mutate_target(), None);
    let items = match value {
        Expr::Block(items) => items,
        expr => vec![expr],
    };
    assert_eq!(statements, Expr::Statements(items));
}

#[test_case("1", &[], Some(Expr::Int(1)); "just a result")]
#[test_case("1;", &[Expr::Int(1)], None; "one statement")]
#[test_case("1; (2) // ;", &[Expr::Int(1)], Some(Expr::Int(2)); "statement then result")]
#[test_case("1; (2); // end", &[Expr::Int(1), Expr::Int(2)], None; "only statements")]
#[test_case("1; (2); null", &[Expr::Int(1), Expr::Int(2)], Some(Expr::Null); "same statements then null")]
fn program_parts(source: &str, statements: &[Expr], result: Option<Expr>) {
    let tree = parse(source).unwrap();
    assert_eq!(tree.statements(), statements);
    assert_eq!(tree.result_expr(), result.as_ref());
    assert_eq!(
        helixexpr::parse(source).unwrap().returns_value(),
        result.is_some()
    );
}

// JSONata parentheses/case007. Check the roots independently of the labels.
#[test]
fn grouping_changes_the_root_operator() {
    let left = "(4 + 2) / 2";
    let right = "4 + 2 / 2";
    let a = parse(left).unwrap();
    let b = parse(right).unwrap();
    assert_eq!(a.format(), left);
    assert_eq!(b.format(), right);
    assert!(matches!(
        a,
        Expr::Binary {
            op: BinaryOp::Div,
            ..
        }
    ));
    assert!(matches!(
        b,
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    value(left, Value::Float(3.0));
    value(right, Value::Float(5.0));
}

#[test]
fn binding_a_result_and_binding_a_lambda_have_different_targets() {
    let result = parse("x=>@x as @y").unwrap();
    let function = parse("(x=>@x) as @y").unwrap();
    assert_eq!(result.get_mutate_target(), None);
    assert_eq!(function.get_mutate_target().as_deref(), Some("y"));
    assert!(matches!(result, Expr::Lambda { body, .. }
        if matches!(body.as_ref(), Expr::Bind { target: Pattern::Name(name), .. } if name == "y")));
    assert!(matches!(function, Expr::Bind { expr, .. }
        if matches!(*expr, Expr::Lambda { .. })));
    value("(x=>@x as @y)(3)", Value::Int(3));
    value("(x=>@x) as @y; @y(3)", Value::Int(3));
}

// Perl t/op/closure.t and JSONata variables. The same name changes roles
// inside the lambda, then resolves to its previous binding after the call.
#[test]
fn parameter_shadowing_ends_at_the_body() {
    let source = "1 as @x; [(x=>[@x,2 as @x,@x])(3),@x]";
    let tree = parse(source).unwrap();
    let Expr::List(items) = tree.last_expr() else {
        panic!("{tree:?}")
    };
    let Expr::Apply { callee, .. } = &items[0] else {
        panic!("{items:?}")
    };
    let Expr::Lambda { body, .. } = callee.as_ref() else {
        panic!("{callee:?}")
    };
    assert_eq!(
        **body,
        Expr::List(vec![
            Expr::LambdaParam("x".into()),
            Expr::Bind {
                expr: Box::new(Expr::Int(2)),
                target: Pattern::Name("x".into())
            },
            Expr::Variable("x".into()),
        ])
    );
    assert_eq!(items[1], Expr::Variable("x".into()));
    use Value::{Int, List};
    value(
        source,
        List([List([Int(3), Int(2), Int(2)].into()), Int(1)].into()),
    );
}

// Adapt the composition cases in JSONata function-applications to our pipes.
// An explicit argument in the inner call must not consume the outer input.
#[test_case("10 | max(2 | pow(_,_))", 0, false, 10; "inner only")]
#[test_case("10 | max(_+1,2 | pow(_,_))", 1, true, 11; "outer before inner")]
#[test_case("10 | max(2 | pow(_,_),_+1)", 0, true, 11; "outer after inner")]
fn nearest_pipe(source: &str, inner: usize, explicit: bool, result: i64) {
    let Expr::Pipe { right, .. } = parse(source).unwrap() else {
        panic!("{source}")
    };
    let (args, has_placeholder) = match *right {
        PipeRight::Call { args, .. } => (args, false),
        PipeRight::CallWithPlaceholder { args, .. } => (args, true),
        PipeRight::Apply { .. } => panic!("expected a named pipe target"),
    };
    assert_eq!(has_placeholder, explicit);
    let Expr::Pipe { right, .. } = &args[inner] else {
        panic!("{args:?}")
    };
    assert_eq!(
        **right,
        PipeRight::CallWithPlaceholder {
            name: "pow".into(),
            args: vec![Expr::Underscore, Expr::Underscore],
        }
    );
    value(source, Value::Int(result));
}
