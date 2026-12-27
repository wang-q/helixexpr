use helixexpr::{Error, Kind, Kind::*, Value, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at, fails_on};
use crate::support::check;

#[test_case("map([1,2],first([x=>@x*2]))", List([Int(2), Int(4)].into()); "map function from list")]
#[test_case(
    "map([1,2],if(true,x=>@x*2,x=>@x+1))",
    List([Int(2), Int(4)].into());
    "map conditional callback"
)]
#[test_case("((f,x)=>@f(@x)) as @apply; @apply((n=>@n+1),3)", Int(4); "apply function argument")]
#[test_case(
    "(a=>(x=>@a+@x)) as @make; @make(10) as @f; @f(5)",
    Int(15);
    "return closure from factory"
)]
#[test_case(
    "map([10,20],a=>(x=>@x+@a)) as @fs; [['add',first(@fs)]] as @ops; @ops:add as @f; [@f(1),map([1,2],last(@fs))]",
    List([Int(11), List([Int(21), Int(22)].into())].into());
    "store closures in list and association"
)]
#[test_case(
    "(f=>(x=>@f(@f(@x)))) as @twice; @twice(x=>@x*2) as @quad; @quad(3)",
    Int(12);
    "twice captures callable"
)]
#[test_case("reduce([2,3],1,first([(a,b)=>@a*@b]))", Int(6); "reduce function from list")]
#[test_case(
    "type(first([x=>int('bad')]))",
    Text("lambda".into());
    "type leaves function body unevaluated"
)]
#[test_case("filter([1,2],first([x=>@x>1]))", List([Int(2)].into()); "filter function from list")]
fn pass_return_select_and_store_functions(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("map([],first([(x,y)=>@x]))", Arity, 0..3; "map binary function from list")]
#[test_case("first([x=>@x]) as @f; @f()", Arity, 22..24; "bound function missing argument")]
#[test_case("first([1]) as @f; @f(2)", Type, 18..20; "call bound integer")]
#[test_case("[x=>@x]==[x=>@x]", Type, 7..9; "equality of function lists")]
#[test_case("sort([x=>@x])", Type, 0..4; "sort functions")]
#[test_case("unique([x=>@x])", Type, 0..6; "unique functions")]
#[test_case("contains([1,x=>@x],1)", Type, 0..8; "contains validates members after a match")]
#[test_case("take(x=>@x,1.5)", Type, 0..4; "invalid receiver precedes fractional cut")]
fn dynamic_errors(source: &str, kind: Kind, span: std::ops::Range<usize>) {
    fails_at(source, Eval, kind, span);
}

#[test]
fn function_outlives_source_and_can_be_passed_to_another_program() {
    let value = {
        let src = String::from("a=>(x=>@x+@a)");
        let Some(Lambda(make)) =
            parse(&src).unwrap().bind(&[]).unwrap().eval(&[]).unwrap()
        else {
            panic!()
        };
        make.call(vec![Int(9)]).unwrap()
    };
    let p = parse("@f(3)").unwrap().bind(&["f"]).unwrap();
    assert_eq!(p.eval(&[value]), Ok(Some(Int(12))));
}

#[test]
fn self_application_is_bounded() {
    fails_at("(f=>@f(@f)) as @loop; @loop(@loop)", Eval, Limit, 4..6);
}

#[test_case("(x=>[@x as @y,@y]) as @f", "@f"; "local binding")]
#[test_case("(x=>@x) as @f; (y=>@f(@y)) as @g", "@g"; "nested parameter")]
#[test_case("(x=>@x | first([_])) as @f", "@f"; "pipe placeholder")]
fn successive_calls_do_not_capture_previous_arguments(definition: &str, value: &str) {
    let source = format!("{definition}; count(map(range(0,100),i=>@f({value})))");
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[]), Ok(Some(Int(100))));
    }
}

#[test]
fn capturing_a_used_function_keeps_external_values_only() {
    let source = "(x=>nth(@x,0)+@offset) as @f; @f(@large); @f";
    let p = parse(source).unwrap().bind(&["offset", "large"]).unwrap();
    let inputs = [
        Int(3),
        List([Int(1), Text("x".repeat(400_000).into())].into()),
    ];
    for q in [&p, &p.optimized()] {
        let arg = List([Int(7)].into());
        let borrowed = q.capture(&inputs).unwrap();
        assert_eq!(borrowed.call(arg.clone()), Ok(Int(10)));
        let Some(Lambda(owned)) = q.eval(&inputs).unwrap() else {
            panic!()
        };
        assert_eq!(owned.call(vec![arg]), Ok(Int(10)));
    }
}

#[test]
fn borrowed_and_owned_captures_charge_the_same_nodes() {
    let p = parse("x=>str:len(@a)").unwrap().bind(&["a"]).unwrap();
    for q in [&p, &p.optimized()] {
        // Input bytes plus one value, the lambda, two body nodes and one capture.
        for n in [499_997, 499_998, 999_995] {
            let fits = [Text("x".repeat(n).into())];
            let borrowed = q.capture(&fits).unwrap();
            let Some(Lambda(owned)) = q.eval(&fits).unwrap() else {
                panic!()
            };
            assert_eq!(borrowed.call(Null), Ok(Int(n as i64)));
            assert_eq!(owned.call(vec![Null]), Ok(Int(n as i64)));
        }
    }
}

#[test_case(999_996, 3..10; "storing the capture")]
#[test_case(999_997, 11..13; "visiting the free variable")]
#[test_case(999_998, 3..10; "visiting the body root")]
#[test_case(999_999, 0..1; "entering the lambda")]
fn capture_exhausts_work_at_the_same_node(bytes: usize, span: std::ops::Range<usize>) {
    let p = parse("x=>str:len(@a)").unwrap().bind(&["a"]).unwrap();
    let input = [Text("x".repeat(bytes).into())];
    let expected = Err(Error { kind: Limit, span });
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&input).map(|_| ()), expected);
        assert_eq!(q.capture(&input).map(|_| ()), expected);
    }
}

#[test]
fn borrowed_and_owned_captures_limit_the_same_chain() {
    let p = parse("x=>@f").unwrap().bind(&["f"]).unwrap();
    for q in [&p, &p.optimized()] {
        let mut f = Null;
        for _ in 0..96 {
            let input = std::slice::from_ref(&f);
            assert_eq!(q.capture(input).unwrap().call(Null), Ok(f.clone()));
            f = q.eval(input).unwrap().expect("function");
        }
        let expected = Err(Error {
            kind: Limit,
            span: 3..5,
        });
        let input = [f];
        assert_eq!(q.eval(&input).map(|_| ()), expected);
        assert_eq!(q.capture(&input).map(|_| ()), expected);
    }
}

// Three value units plus one slot and three nodes. Selection shares the value.
#[test_case(999_992, Ok(Int(42)); "one unit to spare")]
#[test_case(999_993, Ok(Int(42)); "exact fit")]
#[test_case(999_994, Err(10..11); "index literal exceeds remaining budget")]
#[test_case(999_995, Err(7..9); "reading parameter exceeds remaining budget")]
#[test_case(999_996, Err(3..6); "entering body exceeds remaining budget")]
#[test_case(999_997, Err(3..6); "no room to allocate the slot")]
#[test_case(1_000_000, Err(3..6); "argument alone exceeds budget")]
fn borrowed_and_owned_calls_charge_the_whole_argument(
    bytes: usize,
    result: Result<Value, std::ops::Range<usize>>,
) {
    let p = parse("x=>nth(@x,1)").unwrap().bind(&[]).unwrap();
    let expected = result.map_err(|span| Error { kind: Limit, span });
    for q in [&p, &p.optimized()] {
        let borrowed = q.capture(&[]).unwrap();
        let Some(Lambda(owned)) = q.eval(&[]).unwrap() else {
            panic!()
        };
        let arg = List([Text("x".repeat(bytes).into()), Int(42)].into());
        assert_eq!(owned.call(vec![arg.clone()]), expected);
        assert_eq!(borrowed.call(arg), expected);
    }
}

#[test]
fn argument_limits_precede_host_effects() {
    let p = helixexpr::parse_with_functions("x=>ping()", &[("ping", 0)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let borrowed = p.capture(&[]).unwrap();
    let Some(Lambda(owned)) = p.eval(&[]).unwrap() else {
        panic!()
    };
    let mut calls = 0;
    let mut host = |_: &str, _: &[Value]| {
        calls += 1;
        Ok(Int(1))
    };
    let fits = (0..96).fold(Null, |v, _| List([v].into()));
    let arg = List([fits.clone()].into());
    let expected = Err(Error {
        kind: Limit,
        span: 3..7,
    });
    assert_eq!(owned.call_with(vec![arg.clone()], &mut host), expected);
    assert_eq!(borrowed.call_with(arg, &mut host), expected);
    assert_eq!(owned.call_with(vec![fits.clone()], &mut host), Ok(Int(1)));
    assert_eq!(borrowed.call_with(fits, &mut host), Ok(Int(1)));
    assert_eq!(calls, 2);
}

#[test_case("(x=>@x*2)(5)", 10; "direct lambda")]
#[test_case("(a=>(x=>@a+@x)) as @make; @make(10)(5)", 15; "returned lambda")]
#[test_case("pow(first([x=>@x+1])(5),2)", 36; "first then power call")]
#[test_case("[['forward',x=>@x*2+100]] as @scale; @scale:forward(10)", 120; "function field")]
#[test_case("if(true,x=>@x+1,x=>@x-1)(5)", 6; "selected lambda")]
#[test_case("([()=>3] | first())()", 3; "zero argument function from pipe")]
fn postfix_calls(source: &str, expected: i64) {
    helixexpr::ast::parse(source).expect(source);
    check(source, Int(expected));
}

#[test_case("123(3)", Eval, Type; "integer")]
#[test_case("null(3)", Eval, Type; "null")]
#[test_case("'中'(3)", Eval, Type; "unicode text")]
#[test_case("first([x=>@x])()", Eval, Arity; "arity of returned function")]
#[test_case("(x=>@x)()", Check, Arity; "arity of literal lambda")]
fn invalid_postfix_calls(source: &str, stage: Stage, kind: Kind) {
    let at = source.rfind('(').unwrap();
    fails_at(source, stage, kind, at..at + 1);
}

#[test]
fn postfix_call_evaluates_the_condition_once() {
    let p = helixexpr::parse_with_functions("if(tick(),x=>@x,x=>0)(7)", &[("tick", 0)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut calls = 0;
        assert_eq!(
            q.eval_with(&[], &mut |_, _| {
                calls += 1;
                Ok(Bool(true))
            }),
            Ok(Some(Int(7)))
        );
        assert_eq!(calls, 1);
    }
}

#[test_case("if(@f,1,int('bad'))", Int(1); "if condition")]
#[test_case("@f or int('bad')", Bool(true); "or short circuit")]
#[test_case("@f and @f", Bool(true); "and")]
#[test_case("not @f", Bool(false); "not")]
#[test_case("type(default(@f,0))", Text("lambda".into()); "default keeps function")]
#[test_case("filter([1],x=>@f)", List([Int(1)].into()); "filter predicate")]
#[test_case("str(@f)", Text("<lambda>".into()); "str rendering")]
#[test_case(
    "first(sort_by([[['k',2],['f',@f]],[['k',1],['f',@f]]],r=>@r:k)):k",
    Int(1);
    "sort_by independent key"
)]
fn function_data_operations(expr: &str, expected: Value) {
    check(&format!("(x=>int('坏')) as @f; {expr}"), expected);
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
        let v = program.eval(&[]).unwrap().expect("value");
        assert_eq!(v.expression_text().as_deref(), Ok(expected));
        for q in [&convert, &convert.optimized()] {
            assert_eq!(
                q.eval(std::slice::from_ref(&v)),
                Ok(Some(Text(expected.into())))
            );
        }
    }
}

#[test_case("@f == @f", "=="; "equality")]
#[test_case("@f < @f", "<"; "numeric comparison")]
#[test_case("str:lt(@f,@f)", "str:lt"; "text comparison")]
#[test_case("int(@f)", "int"; "int")]
#[test_case("str:upper(@f)", "str:upper"; "upper")]
#[test_case("str:concat('x=',@f)", "str:concat"; "concat")]
#[test_case("join([@f],',')", "join"; "join")]
#[test_case("fmt('%()',@f)", "fmt"; "fmt argument")]
#[test_case("fmt('%(@f)')", "fmt"; "fmt reference")]
#[test_case("fmt('%(:?)',@f)", "fmt"; "fmt debug")]
#[test_case("contains([@f],1)", "contains"; "contains")]
#[test_case("unique([[['f',@f]]])", "unique"; "unique nested list")]
#[test_case("sort_by([1],x=>@f)", "sort_by"; "sort_by key")]
#[test_case("min(@f,2)", "min"; "minimum with function variable")]
#[test_case("max([@f,2])", "max"; "maximum with function variable in list")]
#[test_case("min([@f,2])", "min"; "minimum with function variable in list")]
#[test_case("[@f,2] | max()", "max"; "maximum pipe with function variable")]
#[test_case("max(first([@f]),2)", "max"; "maximum with computed function")]
fn function_conversion_and_comparison_errors(expr: &str, token: &str) {
    let source = format!("(x=>'坏') as @f; {expr}");
    fails_on(&source, Eval, Type, token);
}

#[test]
fn session_keeps_definition_row() {
    let e=parse("if(@__index==1,[[['f',x=>[@x-@a,@__index,@__file]]]],@__fs) as @__fs; first(@__fs):f(@a)").unwrap();
    let new = || helixexpr::Session::new(&e, &["a"], &[]).unwrap();
    for mut s in [new(), new().optimized()] {
        s.eval("", &[Int(100)], 1, "a").unwrap();
        s.rebind(&["b", "a"]).unwrap();
        assert_eq!(
            s.eval("", &[Int(0), Int(120)], 2, "b"),
            Ok(Some(List([Int(20), Int(1), Text("a".into())].into())))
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
        .unwrap()
        .expect("seed function");
    let e = parse("@__index as @__n; (x=>@__f(@x)+1) as @__f; 0").unwrap();
    let mut s = helixexpr::Session::new(&e, &[], &[("__f", seed.clone())]).unwrap();
    for i in 1..96 {
        s.eval("", &[], i, "").unwrap();
    }
    assert_eq!(s.eval("", &[], 96, "").unwrap_err().kind, Limit);
    assert_eq!(s.get("__n"), Some(&Int(95)));
    s.reset();
    assert_eq!(s.get("__f"), Some(&seed));
    let e = parse("@__index as @__n; (x=>[@1,@__f]) as @__f; 0").unwrap();
    let mut s = helixexpr::Session::new(&e, &["a"], &[]).unwrap();
    let fields = [Text("a".repeat(150000).into())];
    for i in 1..=6 {
        s.eval("", &fields, i, "").unwrap();
    }
    let old = s.get("__f").cloned();
    let err = s.eval("", &fields, 7, "").unwrap_err();
    assert_eq!(err.kind, Limit);
    assert_eq!(s.get("__n"), Some(&Int(6)));
    assert_eq!(s.get("__f"), old.as_ref());
}

#[test]
fn dynamic_arity() {
    let p = parse("x=>@x").unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let Some(Lambda(f)) = q.eval(&[]).unwrap() else {
            panic!()
        };
        assert_eq!(
            f.call(vec![]),
            Err(Error {
                kind: Arity,
                span: 3..5
            })
        );
        assert_eq!(format!("{f:?}"), "<lambda>");
    }
}

#[test]
fn type_and_is_list_leave_the_function_body_unevaluated() {
    check(
        "(x=>1%false) as @f; [type(@f),is_list(@f)]",
        List([Text("lambda".into()), Bool(false)].into()),
    );
}

#[test_case("first([x=>@x])", "first", Some(&[4]), 4; "container")]
#[test_case("if(true,x=>@x,x=>0)", "if", Some(&[4]), 4; "conditional")]
#[test_case("(x=>@x) as @__f; @__f", "@__f", Some(&[4]), 4; "session binding")]
#[test_case("1 as @x; @x", "@x", None, 1; "nonfunction")]
#[test_case("(x,y)=>@x+@y", "(", Some(&[3,4]), 7; "binary lambda")]
#[test_case("()=>1", "(", Some(&[]), 1; "nullary lambda")]
fn capture_only_accepts_statically_known_unary_functions(
    source: &str,
    token: &str,
    args: Option<&[i64]>,
    result: i64,
) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    let at = source.rfind(token).unwrap();
    let expected = Error {
        kind: Type,
        span: at..at + token.len(),
    };
    for q in [&p, &p.optimized()] {
        assert_eq!(q.capture(&[]).map(|_| ()).unwrap_err(), expected);
        let value = q.eval(&[]).unwrap().unwrap();
        if let Some(args) = args {
            let Lambda(f) = value else {
                panic!("expected a function for {source}")
            };
            assert_eq!(f.arity(), args.len());
            assert_eq!(
                f.call(args.iter().copied().map(Int).collect()),
                Ok(Int(result))
            );
        } else {
            assert_eq!(value, Int(result));
        }
    }
}

#[test_case("int('坏'); x=>@x", &[], Type, 0..3; "earlier statement")]
#[test_case("x=>@x+@名", &["名"], Arity, 0..10; "missing binding")]
fn capture_checks_prerequisites_before_returning_a_closure(
    source: &str,
    names: &[&str],
    kind: Kind,
    span: std::ops::Range<usize>,
) {
    let p = parse(source).unwrap().bind(names).unwrap();
    let expected = Error { kind, span };
    for q in [&p, &p.optimized()] {
        assert_eq!(q.capture(&[]).map(|_| ()).unwrap_err(), expected);
        assert_eq!(q.eval(&[]).unwrap_err(), expected);
    }
}

#[test]
fn one_list_argument_works_with_both_rust_call_interfaces() {
    let p = parse("[x,y]=>@x*@y").unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let closure = program.capture(&[]).unwrap();
        let Some(Lambda(function)) = program.eval(&[]).unwrap() else {
            panic!()
        };
        assert_eq!(function.arity(), 1);
        let pair = List([Int(2), Int(5)].into());
        assert_eq!(function.call(vec![pair.clone()]), Ok(Int(10)));
        assert_eq!(closure.call(pair), Ok(Int(10)));
        for arg in [Int(2), Null, List([Int(2)].into())] {
            let expected = Err(Error {
                kind: Type,
                span: 0..5,
            });
            assert_eq!(closure.call(arg.clone()), expected);
            assert_eq!(function.call(vec![arg]), expected);
        }
        assert_eq!(
            function.call(vec![Int(2), Int(5)]),
            Err(Error {
                kind: Arity,
                span: 9..10
            })
        );
    }
}
