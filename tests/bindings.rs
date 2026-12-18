use helix_expr::{Kind::*, Value::*, parse, parse_with_functions};

#[test]
fn binding_is_an_expression() {
    for (s, want) in [
        ("10 as @x; @x * 2 as @x; @x + 3 as @x; @x", Int(23)),
        ("1+2*3 as @x", Int(7)),
        (
            "[1,2,3] as @xs; @xs | sum() as @total; [count(@xs),@total]",
            List(vec![Int(3), Int(6)]),
        ),
        (
            "[1 as @x, @x+1 as @x, @x]",
            List(vec![Int(1), Int(2), Int(2)]),
        ),
        ("('hi' as @s).upper(); @s", Text("hi".into())),
        ("3 as @a; @a as @b; @a+@b", Int(6)),
        ("10 as @x; (n=>@n+@x) as @f; 'text' as @x; @f(1)", Int(11)),
        ("10 as @x; map([1,2],x=>@x+1 as @x); @x", Int(10)),
        ("1 as @x; if(true,2 as @x,1/0 as @x); @x", Int(1)),
        ("false and (1/0 as @x); true", Bool(true)),
        ("(x=>@x+1) as @f; @f(3 as @f); @f", Int(3)),
        ("(x=>@x+1) as @f; (x=>@f(@x)*2) as @f; @f(3)", Int(8)),
        (
            "1 as @a; [@a, 'text' as @a, @a]",
            List(vec![Int(1), Text("text".into()), Text("text".into())]),
        ),
        ("2 as @ascent; @ascent", Int(2)),
    ] {
        let p = parse(s).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(want.clone()), "{s}");
        }
    }
}

#[test]
fn scope_and_errors() {
    for s in [
        "let x=1; @x",
        "1 as x",
        "1 as",
        "1 as @",
        "1 as @@x",
        "1 as @x;",
    ] {
        assert_eq!(parse(s).unwrap_err().kind, Syntax, "{s}");
    }
    for s in [
        "@x as @x",
        "if(false,1 as @x,2); @x",
        "true or (false as @x); @x",
        "map([1],x=>@x as @y); @y",
    ] {
        let e = parse(s).unwrap().bind(&[]).unwrap_err();
        assert_eq!(e.kind, UnknownName);
        assert_eq!(
            e.span.start,
            if s.starts_with('@') { 0 } else { s.len() - 2 }
        );
    }
    let p = parse("@x*2 as @x; (n=>@n+@x) as @f; 0 as @x; @f")
        .unwrap()
        .bind(&["x"])
        .unwrap();
    assert_eq!(p.capture(&[Int(5)]).unwrap().call(Int(1)), Ok(Int(11)));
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
            Ok(Int(0))
        );
        assert_eq!(calls, 1);
    }
}

#[test]
fn lambda_variables_never_replace_named_functions() {
    for (source, want) in [
        (
            "(x=>@x*2) as @abs; [abs(-3),@abs(-3),(-3).abs(),-3 | abs()]",
            List(vec![Int(3), Int(-6), Int(3), Int(3)]),
        ),
        ("((c,a,b)=>@a) as @if; if(true,1,int('bad'))", Int(1)),
        ("(x=>@x*2) as @f; @f as @g; 3 | @g()", Int(6)),
        ("((a,b)=>@a-@b) as @f; 2 | @f(5,_)", Int(3)),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(want.clone()), "{source}");
        }
    }
    for (source, kind, token) in [
        ("(x=>@x) as @f; f(3)", UnknownName, "f"),
        ("(x=>@x) as @f; 3 | f()", UnknownName, "f"),
        ("(x=>@x) as @f; (3).f()", UnknownName, "f"),
        ("(x=>@x) as @倍; @倍()", Arity, "@倍"),
        ("@missing(3)", UnknownName, "@missing"),
        ("1 as @f; @f(3)", Type, "@f"),
        ("((c,a,b)=>@a) as @if; @if(true,1,int('bad'))", Type, "int"),
    ] {
        let err = parse(source)
            .and_then(|e| e.bind(&[]))
            .and_then(|p| p.eval(&[]))
            .unwrap_err();
        assert_eq!(err.kind, kind);
        assert_eq!(&source[err.span], token);
    }
    let p = parse_with_functions(
        "(x=>@x*2) as @width; [width(3),@width(3)]",
        &[("width", 1)],
    )
    .unwrap()
    .bind(&[])
    .unwrap();
    assert_eq!(
        p.eval_with(&[], &mut |_, _| Ok(Int(10))),
        Ok(List(vec![Int(10), Int(6)]))
    );
    for source in ["@01(3)", "3 | @01()"] {
        assert_eq!(helix_expr::ast::parse(source).unwrap_err().kind, Syntax);
        assert_eq!(parse(source).unwrap_err().kind, Syntax);
    }
    assert_eq!(helix_expr::ast::parse("@f(3)").unwrap().format(), "@f(3)");
}

#[test]
fn nested_capture_preserves_outer_lambda_and_row_inputs() {
    let p=parse("100 as @x; (n=>@n+@price) as @f; (x=>map([1],y=>[@f(@x+@y),@1,@__index,@__file,9 as @x,@x])) as @g; 0 as @price; @g").unwrap()
        .bind_row(&["price"],&["__index","__file"]).unwrap();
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
                Ok(List(vec![List(vec![
                    Int(n + 3),
                    Int(n),
                    Int(i),
                    Text(file.into()),
                    Int(9),
                    Int(9)
                ])]))
            );
        }
    }
}

#[test]
fn single_binding_per_pipe_expression() {
    for source in [
        "3 as @a as @b",
        "3 as @a | abs() as @b",
        "[1 as @a as @b]",
        "x=>@x as @a as @b",
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error.kind, Syntax);
        assert_eq!(error.span.start, source.rfind("as").unwrap());
        assert_eq!(helix_expr::ast::parse(source).unwrap_err(), error);
    }
    for source in ["(3 as @a) as @b", "3 as @a | abs()", "3 as @a; @a as @b"] {
        assert_eq!(
            parse(source).unwrap().bind(&[]).unwrap().eval(&[]),
            Ok(Int(3))
        );
    }
}

#[test_case::test_case("1 as @x + 1", 8)]
#[test_case::test_case("1 as @x > 0", 8)]
#[test_case::test_case("1 as @x.upper()", 7)]
#[test_case::test_case("1 | abs() + 1", 10)]
#[test_case::test_case("1 | abs().abs()", 9)]
#[test_case::test_case("1 as @名 | abs() and true", 18)]
fn pipe_and_binding_need_grouping(source: &str, start: usize) {
    let err = parse(source).unwrap_err();
    assert_eq!(err.kind, Syntax);
    assert_eq!(err.span.start, start);
    assert_eq!(helix_expr::ast::parse(source).unwrap_err(), err);
}

#[test]
fn grouped_pipeline_operands() {
    for source in [
        "(1 as @x) + 1",
        "(1 | abs()) + 1",
        "1 | abs() as @x | abs(); @x + 1",
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        assert_eq!(p.eval(&[]), Ok(Int(2)));
        assert_eq!(p.optimized().eval(&[]), Ok(Int(2)));
    }
}
