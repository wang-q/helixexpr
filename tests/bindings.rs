use helix_expr::{Kind::*, Value::*, parse, parse_with_functions};

#[test]
fn binding_is_an_expression() {
    for (s, want) in [
        ("10 as @x; @x * 2 as @x; @x + 3 as @x; @x", Int(23)),
        ("1+2*3 as @x", Int(7)),
        (
            "[1,2,3] as @xs | sum() as @total; [count(@xs),@total]",
            List(vec![Int(3), Int(6)]),
        ),
        (
            "[1 as @x, @x+1 as @x, @x]",
            List(vec![Int(1), Int(2), Int(2)]),
        ),
        ("('hi' as @s).upper(); @s", Text("hi".into())),
        ("3 as @a as @b; @a+@b", Int(6)),
        ("10 as @x; (n=>@n+@x) as @f; 'text' as @x; f(1)", Int(11)),
        ("10 as @x; map([1,2],x=>@x+1 as @x); @x", Int(10)),
        ("1 as @x; if(true,2 as @x,1/0 as @x); @x", Int(1)),
        ("false and (1/0 as @x); true", Bool(true)),
        ("(x=>@x+1) as @f; f(3 as @f); @f", Int(3)),
        ("(x=>@x+1) as @f; (x=>f(@x)*2) as @f; f(3)", Int(8)),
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
    let p = parse_with_functions("tick() as @x | abs() as @y; @x+@y", &[("tick", 0)])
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
