use helixexpr::{Kind, Kind::*, Value, Value::*, parse, parse_with_functions};
use std::ops::Range;
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at};
use crate::support::check;

#[test_case("10 as @x; @x * 2 as @x; @x + 3 as @x; @x", Int(23); "successive rebinding")]
#[test_case("1+2*3 as @x", Int(7); "arithmetic before binding")]
#[test_case(
    "[1,2,3] as @xs; @xs | sum() as @total; [count(@xs),@total]",
    List([Int(3), Int(6)].into());
    "capture pipeline result"
)]
#[test_case(
    "[1 as @x, @x+1 as @x, @x]",
    List([Int(1), Int(2), Int(2)].into());
    "list elements see earlier bindings"
)]
#[test_case("str:upper('hi' as @s); @s", Text("hi".into()); "argument binding")]
#[test_case("3 as @a; @a as @b; @a+@b", Int(6); "alias keeps original name")]
#[test_case(
    "3 as @x; [@x+(5 as @x),@x,(7 as @x)+@x]",
    List([Int(8), Int(5), Int(14)].into());
    "a binding on either side affects only later reads"
)]
#[test_case(
    "10 as @x; (n=>@n+@x) as @f; 'text' as @x; @f(1)",
    Int(11);
    "closure retains shadowed integer"
)]
#[test_case(
    "10 as @x; map([1,2],x=>@x+1 as @x); @x",
    Int(10);
    "lambda parameter shadows outer name"
)]
#[test_case("1 as @x; if(true,2 as @x,1/0 as @x); @x", Int(1); "branch binding local to branch")]
#[test_case("false and (1/0 as @x); true", Bool(true); "short circuit skips binding")]
#[test_case("(x=>@x+1) as @f; @f(3 as @f); @f", Int(3); "callee before argument rebinding")]
#[test_case(
    "(x=>@x+1) as @f; (x=>@f(@x)*2) as @f; @f(3)",
    Int(8);
    "rebound function calls earlier definition"
)]
#[test_case(
    "1 as @a; [@a, 'text' as @a, @a]",
    List([Int(1), Text("text".into()), Text("text".into())].into());
    "list captures before type change"
)]
#[test_case("2 as @ascent; @ascent", Int(2); "as prefix in name")]
fn binding_is_an_expression(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("3 as @equal; @equal", Int(3); "operator prefix")]
#[test_case("2 as @notice; @notice+1 as @truex; max(abs(-3),min(5,@truex))", Int(3); "keyword prefixes")]
#[test_case("7 as @x; item(map([2], x => @x),0)+@x", Int(9); "outer name after map")]
#[test_case(
    "map([2], x=>@x+1) as @y; 4 as @v; map(@y,z=>@z+@v)",
    List([Int(7)].into());
    "closure over later binding"
)]
fn name_resolution(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("let x=1; @x", 0..3; "let declaration")]
#[test_case("1 as x", 5..6; "bare target")]
#[test_case("1 as", 4..4; "missing target")]
#[test_case("1 as @", 6..6; "incomplete reference")]
#[test_case("1 as @@x", 6..7; "double at sign")]
fn invalid_binding_syntax(source: &str, span: Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test_case("1 as @x;", None; "terminated binding")]
#[test_case("1 as @x; @x + 2;", None; "all steps terminated")]
#[test_case("null; // 🧭\r\n", None; "terminated null and trailing comment")]
#[test_case("null // ;", Some(Null); "comment does not terminate null")]
#[test_case("';'", Some(Text(";".into())); "quoted semicolon")]
#[test_case("q(;)", Some(Text(";".into())); "raw semicolon")]
#[test_case("(return=>@return)(42)", Some(Int(42)); "return stays an identifier")]
fn program_result(source: &str, expected: Option<Value>) {
    let expr = parse(source).unwrap();
    assert_eq!(expr.returns_value(), expected.is_some());
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.returns_value(), expected.is_some());
        assert_eq!(program.eval(&[]), Ok(expected.clone()));
        assert_eq!(program.eval_detailed(&[]), Ok(expected.clone()));
    }
}

#[test]
fn terminated_lambda_is_not_a_returned_closure() {
    let p = parse("x=>@x;").unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), Ok(None));
        let error = program.capture(&[]).err().unwrap();
        assert_eq!((error.kind, error.span), (Kind::Type, 0..1));
    }
}

#[test_case("@x as @x", 0..2; "read before binding")]
#[test_case("if(false,1 as @x,2); @x", 21..23; "unselected branch")]
#[test_case("true or (false as @x); @x", 23..25; "right operand of or")]
#[test_case("map([1],x=>@x as @y); @y", 22..24; "lambda body")]
fn out_of_scope_reference(source: &str, span: Range<usize>) {
    fails_at(source, Bind, UnknownName, span);
}

#[test]
fn closure_captures_the_visible_input_binding() {
    let p = parse("@x*2 as @x; (n=>@n+@x) as @f; 0 as @x; @f")
        .unwrap()
        .bind(&["x"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.capture(&[Int(5)]).unwrap().call(Int(1)),
            Ok(Int(11))
        );
    }
}

#[test]
fn intermediate_value_runs_once() {
    let p =
        parse_with_functions("tick() as @x; @x | abs() as @y; @x+@y", &[("tick", 0)])
            .unwrap()
            .bind(&[])
            .unwrap();
    for q in [&p, &p.optimized()] {
        let mut calls = 0;
        assert_eq!(
            q.eval_with(&[], &mut |_, _| {
                calls += 1;
                Ok(Int(-2))
            }),
            Ok(Some(Int(0)))
        );
        assert_eq!(calls, 1);
    }
}

#[test_case(
    "(x=>@x*2) as @abs; [abs(-3),@abs(-3),-3 | abs(),-3 | @abs()]",
    List([Int(3), Int(-6), Int(3), Int(-6)].into());
    "abs and its namesake in direct calls and pipes"
)]
#[test_case("((c,a,b)=>@a) as @if; if(true,1,int('bad'))", Int(1); "if remains lazy")]
#[test_case("(x=>@x*2) as @f; @f as @g; 3 | @g()", Int(6); "pipe to function alias")]
#[test_case("((a,b)=>@a-@b) as @f; 2 | @f(5,_)", Int(3); "placeholder in binary function call")]
fn lambda_variables_never_replace_named_functions(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("(x=>@x) as @f; f(3)", Check, UnknownName, "f"; "bare call")]
#[test_case("(x=>@x) as @f; 3 | f()", Check, UnknownName, "f"; "piped call")]
#[test_case("(x=>@x) as @f; (3).f()", Grammar, Syntax, "."; "dot cannot call a bound name")]
#[test_case("(x=>@x) as @倍; @倍()", Check, Arity, "@倍"; "unicode callee arity")]
#[test_case("@missing(3)", Bind, UnknownName, "@missing"; "unbound callee")]
#[test_case("1 as @f; @f(3)", Eval, Type, "@f"; "integer callee")]
#[test_case(
    "((c,a,b)=>@a) as @if; @if(true,1,int('bad'))",
    Eval, Type, "int";
    "function variable evaluates arguments"
)]
fn call_resolution_errors(source: &str, stage: Stage, kind: Kind, token: &str) {
    let at = source.rfind(token).unwrap();
    fails_at(source, stage, kind, at..at + token.len());
}

#[test]
fn host_and_function_variable_share_a_name() {
    let p = parse_with_functions(
        "(x=>@x*2) as @width; [width(3),@width(3)]",
        &[("width", 1)],
    )
    .unwrap()
    .bind(&[])
    .unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval_with(&[], &mut |_, _| Ok(Int(10))),
            Ok(Some(List([Int(10), Int(6)].into())))
        );
    }
}

#[test_case("@01(3)", 0..3; "direct call")]
#[test_case("3 | @01()", 4..7; "piped call")]
fn invalid_column_callee(source: &str, span: Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test]
fn format_variable_call() {
    assert_eq!(helixexpr::ast::parse("@f(3)").unwrap().format(), "@f(3)");
}

// Perl t/op/closure.t and tva LambdaValue.captured_vars.
#[test]
fn captured_rows() {
    let p = parse("@price*2 as @base; x => map([1,2], y => @x+@y+@base+@price)")
        .unwrap()
        .bind(&["price"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let first = program.capture(&[Int(10)]).unwrap();
        let second = program.capture(&[Int(20)]).unwrap();
        assert_eq!(second.call(Int(1)), Ok(List([Int(62), Int(63)].into())));
        assert_eq!(first.call(Int(1)), Ok(List([Int(32), Int(33)].into())));
        assert_eq!(first.call(Int(2)), Ok(List([Int(33), Int(34)].into())));
    }
}

#[test_case("(x=>@x*@x) as @square; [2,3] | map(@square)", List([Int(4), Int(9)].into()); "map")]
#[test_case("(x=>@x*@x) as @square; @square(5)", Int(25); "direct call")]
fn bound_square_function(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn unused_columns_are_not_captured() {
    let p = parse("@price+1 as @base; x=>@x+@base")
        .unwrap()
        .bind(&["price", "unused"])
        .unwrap();
    let c = p
        .capture(&[Int(4), Text("x".repeat(1_000_001).into())])
        .unwrap();
    assert_eq!(c.call(Int(1)), Ok(Int(6)));
}

#[test]
fn nested_capture_preserves_outer_lambda_and_row_inputs() {
    let p = parse(concat!(
        "100 as @x; (n=>@n+@price) as @f; ",
        "(x=>map([1],y=>[@f(@x+@y),@1,@__index,@__file,9 as @x,@x])) as @g; ",
        "0 as @price; @g",
    ))
    .unwrap()
    .bind_row(&["price"], &["__index", "__file"])
    .unwrap();
    for q in [&p, &p.optimized()] {
        let capture = |n, i, file: &str| {
            q.capture(&[Null, Int(n), Int(i), Text(file.into())])
                .unwrap()
        };
        let a = capture(10, 1, "a");
        let b = capture(20, 2, "b");
        for (c, n, i, file) in [(&b, 20, 2, "b"), (&a, 10, 1, "a")] {
            assert_eq!(
                c.call(Int(2)),
                Ok(List(
                    [List(
                        [
                            Int(n + 3),
                            Int(n),
                            Int(i),
                            Text(file.into()),
                            Int(9),
                            Int(9)
                        ]
                        .into()
                    )]
                    .into()
                ))
            );
        }
    }
}

#[test_case("3 as @a as @b"; "two targets")]
#[test_case("3 as @a | abs() as @b"; "after pipe")]
#[test_case("[1 as @a as @b]"; "in list")]
#[test_case("x=>@x as @a as @b"; "in lambda")]
fn single_binding_per_pipe_expression(source: &str) {
    let at = source.rfind("as").unwrap();
    fails_at(source, Grammar, Syntax, at..at + 2);
}

#[test_case("(3 as @a) as @b"; "grouped binding")]
#[test_case("3 as @a | abs()"; "bind before pipe")]
#[test_case("3 as @a; @a as @b"; "bind again in next expression")]
fn separate_binding_expressions(source: &str) {
    check(source, Int(3));
}

#[test_case("1 as @x + 1", 8..9; "addition after binding")]
#[test_case("1 as @x > 0", 8..9; "comparison after binding")]
#[test_case("1 as @x.upper()", 7..8; "method after binding")]
#[test_case("1 | abs() + 1", 10..11; "addition after pipe")]
#[test_case("1 | abs().abs()", 9..10; "method after pipe")]
#[test_case("1 as @名 | abs() and true", 18..21; "and after unicode binding and pipe")]
fn pipe_and_binding_need_grouping(source: &str, span: Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test_case("(1 as @x) + 1"; "binding in addition")]
#[test_case("(1 | abs()) + 1"; "pipe in addition")]
#[test_case("1 | abs() as @x | abs(); @x + 1"; "reuse bound pipe result")]
fn grouped_pipeline_operands(source: &str) {
    check(source, Int(2));
}
