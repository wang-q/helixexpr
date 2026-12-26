use super::*;
use helixexpr::parse_with_result_ast;
use test_case::test_case;

#[test_case("{1}", Expr::Int(1); "single expression")]
#[test_case("{1;2}", Expr::Block(vec![Expr::Int(1),Expr::Int(2)]); "tail")]
#[test_case("{1;}", Expr::Statements(vec![Expr::Int(1)]); "no tail")]
#[test_case("{1;2;}", Expr::Statements(vec![Expr::Int(1),Expr::Int(2)]); "statements")]
fn braces_enclose_a_program(source: &str, body: Expr) {
    let expected = Expr::Compound(Box::new(body));
    let tree = parse(source).unwrap();
    assert_eq!(tree, expected);
    assert!(tree.statements().is_empty());
    assert_eq!(tree.result_expr(), Some(&expected));
    let source = format!("0; {source}");
    assert_eq!(
        parse_with_result_ast(&source, |_| None).unwrap().1,
        Some(expected)
    );
}

#[test]
fn leaving_a_block_restores_parameter_and_input_names() {
    use Expr::*;
    let tree = parse("x => [{ @x as @x; @x }, @x, { 1 as @y }, @y]").unwrap();
    let Lambda { body, .. } = tree else { panic!() };
    let List(items) = *body else { panic!() };
    let Compound(first) = &items[0] else { panic!() };
    let [Bind { expr, .. }] = first.statements() else {
        panic!()
    };
    assert_eq!(**expr, LambdaParam("x".into()));
    assert_eq!(first.result_expr(), Some(&Variable("x".into())));
    assert_eq!(items[1], LambdaParam("x".into()));
    assert_eq!(items[3], ColumnRef(super::ColumnRef::Name("y".into())));
}

#[test_case("0; {1;2;};", "{ 1; 2; };"; "both semicolons")]
#[test_case("1+({2;3})*4", "1 + { 2; 3 } * 4"; "primary")]
#[test_case("({x=>{@x;@x+1}})(2)", "{ x => { @x; @x + 1 } }(2)"; "function returned by a block")]
#[test_case("{[['id',7]]}:id", r#"{ [["id", 7]] }:id"#; "field")]
#[test_case("x=>{@x+1 as @b;@b*@b}+1", "x => { @x + 1 as @b; @b * @b } + 1"; "lambda extends past block")]
#[test_case("10|max({_;2|pow(_,_)})", "10 | max({ _; 2 | pow(_, _) })"; "nested placeholders")]
#[test_case("{{1 as @a} as @b;@b}", "{ { 1 as @a } as @b; @b }"; "independent bindings")]
fn display_preserves_the_whole_block(source: &str, expected: &str) {
    let tree = parse(source).unwrap();
    assert_eq!(tree.format(), expected);
    display::round_trip(&tree);
}

#[test_case("1+{2;3}*4", "1+({2;3}*4)"; "operand")]
#[test_case("x=>{1;@x}+2", "x=>(({1;@x})+2)"; "arrow")]
#[test_case("{1;[2,3]}|sum() as @s", "(({1;[2,3]})|sum()) as @s"; "pipeline")]
fn grouping(source: &str, explicit: &str) {
    assert_eq!(parse(source).unwrap(), parse(explicit).unwrap());
}

#[test]
fn arrow_body_remains_open_after_a_block() {
    use Expr::*;
    let block = || Compound(Box::new(LambdaParam("x".into())));
    let function = |body| Lambda {
        options: vec![],
        params: vec![helixexpr::ast::Pattern::Name("x".into())],
        body: Box::new(body),
    };
    let add_one = |left| Expr::binary(helixexpr::ast::BinaryOp::Add, left, Int(1));
    let apply = |callee| Apply {
        callee: Box::new(callee),
        args: vec![Int(2)],
    };
    let inner = apply(function(add_one(block())));
    let outer = add_one(apply(function(block())));
    assert_eq!(parse("(x=>{@x}+1)(2)").unwrap(), inner);
    assert_eq!(parse("(x=>{@x})(2)+1").unwrap(), outer);
    display::round_trip(&inner);
    display::round_trip(&outer);
}

#[test_case("{", 1..1; "missing body")]
#[test_case("{1;", 3..3; "missing closing brace")]
#[test_case("{ // 中\n }", 10..11; "comment only")]
#[test_case("{1 2}", 3..4; "missing separator")]
#[test_case("{1\n2}", 3..4; "newline is whitespace")]
#[test_case("{1}{2}", 3..4; "adjacent blocks")]
#[test_case("{(1}", 3..4; "missing parenthesis")]
#[test_case("[{1]", 3..4; "crossed delimiters")]
#[test_case("{1}}", 3..4; "stray brace")]
#[test_case("{1;2} as {@x}", 9..10; "binding target")]
#[test_case("1 | {abs()}", 4..5; "pipe target")]
#[test_case("{1}:{2}", 4..5; "field name")]
#[test_case("(1;2)", 2..3; "parentheses")]
#[test_case("abs(1;2)", 5..6; "arguments")]
#[test_case("[1;2]", 2..3; "list")]
fn malformed(source: &str, span: Range<usize>) {
    reject(source, Kind::Syntax, span);
}

#[test]
fn block_nesting_is_bounded_even_for_reused_literals() {
    let nested = |n| format!("{}1{}", "{".repeat(n), "}".repeat(n));
    display::round_trip(&parse(&nested(96)).unwrap());
    value(&nested(96), Value::Int(1));
    reject(&nested(97), Kind::Limit, 97..98);
    reject(&"{".repeat(4096), Kind::Limit, 97..98);
}

#[test]
fn written_and_executable_depth_limits_are_checked_independently() {
    let sum = "1+".repeat(96) + "1";
    let single = format!("{{ {sum} }}");
    let error = Error {
        kind: Kind::Limit,
        span: 0..1,
    };
    assert_eq!(parse(&single).unwrap_err(), error);
    assert_eq!(parse_with_result_ast(&single, |_| None).unwrap_err(), error);
    value(&single, Value::Int(97));
    reject(&format!("{{ 0; {sum} }}"), Kind::Limit, 0..1);
    reject(&format!("{{ {sum}; }}"), Kind::Limit, 0..1);
}

#[test]
fn result_tree_resumes_after_an_oversized_top_level_statement() {
    let sum = "1+".repeat(96) + "1";
    let source = format!("{{ {sum} }}; 10 as @x; {{ {sum} }}; @x");
    assert_eq!(
        parse(&source).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: 0..1,
        }
    );
    let (expression, tree) = parse_with_result_ast(&source, |_| None).unwrap();
    assert_eq!(tree, Some(Expr::Variable("x".into())));
    let program = expression.bind(&[]).unwrap();
    assert_eq!(program.eval(&[]), Ok(Some(Value::Int(10))));
    assert_eq!(program.optimized().eval(&[]), Ok(Some(Value::Int(10))));
}

#[test]
fn result_tree_still_checks_top_level_statements_for_execution() {
    let sum = "1+".repeat(96) + "1";
    let source = format!("{{ 0; {sum} }}; 7");
    assert_eq!(
        parse_with_result_ast(&source, |_| None).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: 0..1,
        }
    );

    let prefix = format!("{{ {sum} }}; ");
    let source = format!("{prefix}abs(); 7");
    assert_eq!(
        parse_with_result_ast(&source, |_| None).unwrap_err(),
        Error {
            kind: Kind::Arity,
            span: prefix.len()..prefix.len() + 3,
        }
    );
}

#[test]
fn depth_error_in_the_result_points_to_the_result_expression() {
    let sum = "1+".repeat(96) + "1";
    let prefix = format!("'中文'; {{ {sum} }}; ");
    let source = format!("{prefix}{{ {sum} }}");
    assert_eq!(
        parse_with_result_ast(&source, |_| None).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: prefix.len()..prefix.len() + 1,
        }
    );
    value(&source, Value::Int(97));
}

#[test]
fn result_tree_checks_the_depth_of_its_own_statements() {
    let sum = "1+".repeat(95) + "1";
    let source = format!("{{ {{ {{ {sum} }} }}; 7 }}");
    assert_eq!(
        parse_with_result_ast(&source, |_| None).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: 2..3,
        }
    );
    value(&source, Value::Int(7));
}
