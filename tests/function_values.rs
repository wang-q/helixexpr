use helix_expr::{Kind::*, Value::*, parse};
use test_case::test_case;

#[test]
fn pass_return_select_and_store_functions() {
    for (src, want) in [
        ("map([1,2],first([x=>@x*2]))", List(vec![Int(2), Int(4)])),
        (
            "map([1,2],if(true,x=>@x*2,x=>@x+1))",
            List(vec![Int(2), Int(4)]),
        ),
        ("((f,x)=>@f(@x)) as @apply; @apply((n=>@n+1),3)", Int(4)),
        ("(a=>(x=>@a+@x)) as @make; @make(10) as @f; @f(5)", Int(15)),
        (
            "map([10,20],a=>(x=>@x+@a)) as @fs; [['add',first(@fs)]] as @ops; @ops:add as @f; [@f(1),map([1,2],last(@fs))]",
            List(vec![Int(11), List(vec![Int(21), Int(22)])]),
        ),
        (
            "(f=>(x=>@f(@f(@x)))) as @twice; @twice(x=>@x*2) as @quad; @quad(3)",
            Int(12),
        ),
        ("reduce([2,3],1,first([(a,b)=>@a*@b]))", Int(6)),
        ("type(first([x=>int('bad')]))", Text("lambda".into())),
        ("filter([1,2],first([x=>@x>1]))", List(vec![Int(2)])),
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(want.clone()), "{src}");
        }
    }
}

#[test]
fn dynamic_errors() {
    for (src, kind) in [
        ("map([],first([(x,y)=>@x]))", Arity),
        ("first([x=>@x]) as @f; @f()", Arity),
        ("first([1]) as @f; @f(2)", Type),
        ("[x=>@x]==[x=>@x]", Type),
        ("sort([x=>@x])", Type),
        ("unique([x=>@x])", Type),
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]).unwrap_err().kind, kind, "{src}");
        }
    }
}

#[test]
fn function_outlives_source_and_can_be_passed_to_another_program() {
    let value = {
        let src = String::from("a=>(x=>@x+@a)");
        let Lambda(make) = parse(&src).unwrap().bind(&[]).unwrap().eval(&[]).unwrap()
        else {
            panic!()
        };
        make.call(vec![Int(9)]).unwrap()
    };
    let p = parse("@f(3)").unwrap().bind(&["f"]).unwrap();
    assert_eq!(p.eval(&[value]), Ok(Int(12)));
}

#[test]
fn self_application_is_bounded() {
    let p = parse("(f=>@f(@f)) as @loop; @loop(@loop)")
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(p.eval(&[]).unwrap_err().kind, Limit);
}

#[test]
fn postfix_calls() {
    for (s, v) in [
        ("(x=>@x*2)(5)", 10),
        ("(a=>(x=>@a+@x)) as @make; @make(10)(5)", 15),
        ("first([x=>@x+1])(5)**2", 36),
        (
            "[['forward',x=>@x*2+100]] as @scale; @scale:forward(10)",
            120,
        ),
        ("if(true,x=>@x+1,x=>@x-1)(5)", 6),
        ("[()=>3].first()()", 3),
    ] {
        let p = parse(s).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Int(v)), "{s}");
        }
        assert!(helix_expr::ast::parse(s).is_ok());
    }
    for (s, k) in [
        ("123(3)", Type),
        ("null(3)", Type),
        ("'中'(3)", Type),
        ("first([x=>@x])()", Arity),
        ("(x=>@x)()", Arity),
    ] {
        let start = s.rfind('(').unwrap();
        let err = parse(s)
            .and_then(|e| e.bind(&[]))
            .and_then(|p| p.eval(&[]))
            .unwrap_err();
        assert_eq!((err.kind, err.span), (k, start..start + 1));
    }
    let p = helix_expr::parse_with_functions("if(tick(),x=>@x,x=>0)(7)", &[("tick", 0)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut calls = 0;
    assert_eq!(
        p.eval_with(&[], &mut |_, _| {
            calls += 1;
            Ok(Bool(true))
        }),
        Ok(Int(7))
    );
    assert_eq!(calls, 1);
}

#[test]
fn function_data_operations() {
    let prefix = "(x=>int('坏')) as @f; ";
    for (expr, want) in [
        ("if(@f,1,int('bad'))", Int(1)),
        ("@f or int('bad')", Bool(true)),
        ("@f and @f", Bool(true)),
        ("not @f", Bool(false)),
        ("type(default(@f,0))", Text("lambda".into())),
        ("filter([1],x=>@f)", List(vec![Int(1)])),
        ("str(@f)", Text("<lambda>".into())),
        (
            "first(sort_by([[['k',2],['f',@f]],[['k',1],['f',@f]]],r=>@r:k)):k",
            Int(1),
        ),
        ("min([@f,2])", Int(2)),
        ("max([@f,2])", Int(2)),
    ] {
        let src = format!("{prefix}{expr}");
        let p = parse(&src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(want.clone()), "{expr}");
        }
    }
}

#[test_case("@f", "<lambda>"; "function")]
#[test_case("[@f]", "[<lambda>]"; "list")]
#[test_case("[['f',@f]]", r#"[["f",<lambda>]]"#; "association list")]
#[test_case("[[['g',@f]],'<lambda>',null]", r#"[[["g",<lambda>]],"<lambda>",null]"#; "nested and literal text")]
fn explicit_function_text(expr: &str, expected: &str) {
    // Rendering the closure must neither execute its body nor expose its capture.
    let src = format!("'坏' as @s; (x=>int(@s)) as @f; {expr}");
    let p = parse(&src).unwrap().bind(&[]).unwrap();
    let convert = parse("str(@v)").unwrap().bind(&["v"]).unwrap();
    for program in [&p, &p.optimized()] {
        let v = program.eval(&[]).unwrap();
        assert_eq!(v.expression_text().as_deref(), Ok(expected));
        for q in [&convert, &convert.optimized()] {
            assert_eq!(q.eval(std::slice::from_ref(&v)), Ok(Text(expected.into())));
        }
    }
}

#[test]
fn function_conversion_and_comparison_errors() {
    let prefix = "(x=>'坏') as @f; ";
    for expr in [
        "@f == @f",
        "@f < @f",
        "@f lt @f",
        "int(@f)",
        "upper(@f)",
        "concat('x=',@f)",
        "join([@f],',')",
        "fmt('%()',@f)",
        "fmt('%(@f)')",
        "fmt('%(:?)',@f)",
        "contains([@f],1)",
        "unique([[['f',@f]]])",
        "sort_by([1],x=>@f)",
    ] {
        let src = format!("{prefix}{expr}");
        let p = parse(&src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            let e = q.eval(&[]).unwrap_err();
            assert_eq!(e.kind, Type, "{expr}");
            let token = expr.split_once('(').map_or_else(
                || expr.split_whitespace().nth(1).unwrap(),
                |(name, _)| name,
            );
            assert_eq!(&src[e.span], token, "{expr}");
        }
    }
}

#[test]
fn session_keeps_definition_row() {
    let e=parse("if(@__index==1,[[['f',x=>[@x-@a,@__index,@__file]]]],@__fs) as @__fs; first(@__fs):f(@a)").unwrap();
    let new = || helix_expr::Session::new(&e, &["a"], &[]).unwrap();
    for mut s in [new(), new().optimized()] {
        s.eval("", &[Int(100)], 1, "a").unwrap();
        s.rebind(&["b", "a"]).unwrap();
        assert_eq!(
            s.eval("", &[Int(0), Int(120)], 2, "b"),
            Ok(List(vec![Int(20), Int(1), Text("a".into())]))
        );
        s.reset();
        assert_eq!(s.get("__fs"), Some(&Null));
    }
}

#[test]
fn session_capture_limits_are_atomic() {
    let seed = parse("x=>@x")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap();
    let e = parse("@__index as @__n; (x=>@__f(@x)+1) as @__f; 0").unwrap();
    let mut s = helix_expr::Session::new(&e, &[], &[("__f", seed.clone())]).unwrap();
    for i in 1..96 {
        s.eval("", &[], i, "").unwrap();
    }
    assert_eq!(s.eval("", &[], 96, "").unwrap_err().kind, Limit);
    assert_eq!(s.get("__n"), Some(&Int(95)));
    s.reset();
    assert_eq!(s.get("__f"), Some(&seed));
    let e = parse("@__index as @__n; (x=>[@1,@__f]) as @__f; 0").unwrap();
    let mut s = helix_expr::Session::new(&e, &["a"], &[]).unwrap();
    let fields = [Text("a".repeat(150000))];
    for i in 1..=6 {
        s.eval("", &fields, i, "").unwrap();
    }
    let old = s.get("__f").cloned();
    let err = s.eval("", &fields, 7, "").unwrap_err();
    assert_eq!(err.kind, Limit);
    assert_eq!(s.get("__n"), Some(&Int(6)));
    assert_eq!(s.get("__f"), old.as_ref());
}
