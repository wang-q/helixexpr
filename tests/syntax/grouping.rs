use super::*;
use test_case::test_case;

// JSONata parentheses, blocks, variables and lambdas. Only the placement of
// grouping parentheses changes between the two spellings.
#[test_case("[['a',[['b',4]]]]:a:b", "([['a',[['b',4]]]]:a):b", 4; "chained fields")]
#[test_case("[['f',x=>[['n',@x]]]]:f(-3):n | abs()", "((([['f',x=>[['n',@x]]]]:f)(-3)):n) | abs()", 3; "field call field pipe")]
#[test_case("-1 | abs()", "(-1) | abs()", 1; "sign before pipe")]
#[test_case("1 - 3 | abs()", "(1 - 3) | abs()", 2; "subtraction before pipe")]
#[test_case("(x=>y=>@x+@y)(2)(3)", "((x=>(y=>(@x+@y)))(2))(3)", 5; "returned lambda")]
#[test_case("((x)=>@x+1)(2)", "(x=>(@x+1))(2)", 3; "parameter list or group")]
#[test_case("(() => 2)()**3", "((() => 2)())**3", 8; "nullary call before power")]
#[test_case("(x=>@x+1 as @v)(2)", "(x=>((@x+1) as @v))(2)", 3; "binding in body")]
#[test_case("5 as @x; @x+2 as @x; @x", "(5 as @x); ((@x+2) as @x); @x", 7; "group does not open a scope")]
#[test_case("2-3 | abs() as @v; @v", "((2-3) | abs()) as @v; @v", 1; "pipe then bind")]
#[test_case("[1,2] | map(x=>@x**2) | sum()", "([1,2] | map(x=>@x**2)) | sum()", 5; "left associated pipeline")]
fn grouping_preserves_tree(source: &str, grouped: &str, expected: i64) {
    assert_eq!(parse(source).unwrap(), parse(grouped).unwrap());
    value(source, Value::Int(expected));
    value(grouped, Value::Int(expected));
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

// JSONata parentheses/case007. Display labels omit grouping, so comparing
// labels cannot catch a reader that drops a necessary pair of parentheses.
#[test]
fn grouping_changes_the_root_operator() {
    let left = "(4 + 2) / 2";
    let right = "4 + 2 / 2";
    let a = parse(left).unwrap();
    let b = parse(right).unwrap();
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
        if matches!(body.as_ref(), Expr::Bind { name, .. } if name == "y")));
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
                name: "x".into()
            },
            Expr::Variable("x".into()),
        ])
    );
    assert_eq!(items[1], Expr::Variable("x".into()));
    use Value::{Int, List};
    value(
        source,
        List(vec![List(vec![Int(3), Int(2), Int(2)]), Int(1)]),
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
