use helix_expr::{Error, Kind, Value, Value::*, parse, parse_with_functions};
use test_case::test_case;

#[test_case("emit(1) | max(_,_,emit(2))", Int(2), vec![1,2]; "one left value")]
#[test_case("emit(1) | if(true,emit(2),_)", Int(2), vec![1,2]; "unused placeholder")]
#[test_case("emit(0) and emit(1)", Bool(false), vec![0]; "short circuit and")]
#[test_case("emit(1) or emit(0)", Bool(true), vec![1]; "short circuit or")]
#[test_case("default(emit(1),emit(2))", Int(1), vec![1,2]; "eager default")]
#[test_case("if(emit(1),emit(2),emit(3))", Int(2), vec![1,2]; "lazy if")]
#[test_case("{z:emit(1),a:emit(2)}:a", Int(2), vec![1,2]; "source field order")]
#[test_case("first([(a,b)=>[@a,@b]]) as @f; emit(1) | @f(emit(2))", List(vec![Int(1),Int(2)]), vec![1,2]; "dynamic implicit pipe")]
#[test_case("first([(a,b)=>[@a,@b]]) as @f; emit(1) | @f(emit(2),_)", List(vec![Int(2),Int(1)]), vec![1,2]; "dynamic explicit pipe")]
#[test_case("sort_by([3,1,2],x=>emit(@x))", List(vec![Int(1),Int(2),Int(3)]), vec![3,1,2]; "keys in original order")]
#[test_case("take_while([1,0,2],x=>emit(@x))", List(vec![Int(1)]), vec![1,0]; "stop on first false")]
#[test_case("map(null,emit(8) as @x); @x", Int(8), vec![8]; "bind callback argument even on null")]
#[test_case("null.filter(emit(2))", Null, vec![2]; "method on null")]
#[test_case("null | map(emit(2))", Null, vec![2]; "implicit pipe on null")]
#[test_case("null | map(_,emit(8) as @x); @x", Int(8), vec![8]; "explicit pipe keeps callback argument binding")]
#[test_case("null | map(emit(8) as @x); @x", Int(8), vec![8]; "implicit pipe keeps callback argument binding")]
#[test_case("emit(1) | reduce(null,emit(2),emit(_+2))", Int(2), vec![1,2,3]; "explicit pipe before initial value and callback")]
#[test_case("reduce(null,emit(1),last([emit(2),(a,x)=>emit(3)]))", Int(1), vec![1,2]; "null skips only the reducer body")]
#[test_case("map([],last([emit(1),x=>emit(2)]))", List(vec![]), vec![1]; "empty array evaluates callback once")]
#[test_case("map([emit(1),emit(2)],last([emit(3),x=>emit(@x+3)]))", List(vec![Int(4),Int(5)]), vec![1,2,3,4,5]; "callback once before elements")]
#[test_case("reduce([1,2],emit(3),last([emit(8),(a,x)=>emit(@a+@x)]))", Int(6), vec![3,8,4,6]; "reducer once before elements")]
#[test_case("if(true,null,map(null,emit(1)))", Null, vec![]; "if skips the whole call")]
fn events(source: &str, expected: Value, order: Vec<i64>) {
    let p = parse_with_functions(source, &[("emit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut events = vec![];
        let result = program.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "emit");
            let [Int(x)] = args else { panic!("{args:?}") };
            events.push(*x);
            Ok(Int(*x))
        });
        assert_eq!(result, Ok(expected.clone()), "{source}");
        assert_eq!(events, order, "{source}");
    }
}

#[test_case("map")]
#[test_case("filter")]
#[test_case("filter_index")]
#[test_case("flat_map")]
#[test_case("partition")]
#[test_case("take_while")]
#[test_case("sort_by")]
#[test_case("reduce")]
fn null_input_rebinds_the_closure_on_each_iteration(name: &str) {
    let (initial, params, args) = if name == "reduce" {
        ("0,", "(a,x)", "0,0")
    } else {
        ("", "x", "0")
    };
    let source = format!(
        "map([[],null],xs=>last([\
            {name}(@xs,{initial}first([{params}=>is_null(@xs)]) as @f),\
            @f({args})\
        ]))"
    );
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[]),
            Ok(List(vec![Bool(false), Bool(true)])),
            "{source}"
        );
    }
}

#[test_case("map(int('bad'),emit(2))", Kind::Type, "int", vec![]; "input fails before callback")]
#[test_case("reduce(null,int('bad'),emit(2))", Kind::Type, "int", vec![]; "initial value fails before callback")]
#[test_case("'中'; null | reduce(emit(1),int('bad')); emit(2)", Kind::Type, "int", vec![1]; "callback failure after initial value")]
#[test_case("map(null,range(1000001))", Kind::Limit, "range", vec![]; "callback construction exceeds budget")]
#[test_case("null.map(emit(1)+int('坏')); emit(2)", Kind::Type, "int", vec![1]; "method reports failure inside callback argument")]
#[test_case("map([],emit(1))", Kind::Type, "map", vec![1]; "empty array validates callback after evaluating it")]
#[test_case("reduce([],emit(1),last([emit(2),x=>@x]))", Kind::Arity, "reduce", vec![1,2]; "empty array validates reducer arity")]
fn higher_order_call_stops_at_first_error(
    source: &str,
    kind: Kind,
    token: &str,
    order: Vec<i64>,
) {
    let p = parse_with_functions(source, &[("emit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let start = source.find(token).unwrap();
    for program in [&p, &p.optimized()] {
        let mut events = vec![];
        let result = program.eval_with(&[], &mut |_, args| {
            let [Int(x)] = args else { panic!("{args:?}") };
            events.push(*x);
            Ok(Int(*x))
        });
        assert_eq!(events, order, "{source}");
        assert_eq!(
            result,
            Err(Error {
                kind,
                span: start..start + token.len()
            }),
            "{source}"
        );
    }
}

#[test_case("1 as @f; emit(1) | @f()", Kind::Type; "noncallable implicit")]
#[test_case("1 as @f; emit(1) | @f(_)", Kind::Type; "noncallable explicit")]
#[test_case("first([()=>0]) as @f; emit(1) | @f()", Kind::Arity; "dynamic arity implicit")]
#[test_case("first([()=>0]) as @f; emit(1) | @f(_)", Kind::Arity; "dynamic arity explicit")]
#[test_case("1 as @f; emit(1) | @f(emit(2))", Kind::Type; "reject target before other arguments")]
fn pipe_evaluates_left_before_checking_dynamic_target(source: &str, kind: Kind) {
    let p = parse_with_functions(source, &[("emit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut events = vec![];
        let err = program
            .eval_with(&[], &mut |_, args| {
                events.push(args[0].clone());
                Ok(args[0].clone())
            })
            .unwrap_err();
        assert_eq!(events, [Int(1)]);
        let at = source.rfind("@f").unwrap();
        assert_eq!(
            err,
            Error {
                kind,
                span: at..at + 2
            }
        );
    }
}

#[test_case("1 as @f; int('bad') | @f()"; "implicit argument")]
#[test_case("1 as @f; int('bad') | @f(_)"; "explicit argument")]
fn pipe_reports_the_first_error(source: &str) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[]),
            Err(Error {
                kind: Kind::Type,
                span: 9..12
            })
        );
    }
}

// The dynamically obtained function and its caller each fit the parse
// depth limit. The actual call stack includes both depths.
#[test_case(47, Ok(Int(-49)); "last valid level")]
#[test_case(48, Err(Error {kind: Kind::Limit, span: 11..12}); "first excess leaf")]
#[test_case(49, Err(Error {kind: Kind::Limit, span: 12..13}); "first excess operation")]
fn folded_calls_obey_runtime_depth(outer: usize, expected: Result<Value, Error>) {
    let source = format!(
        "first([()=>{}1]) as @f; {}@f()",
        "1+".repeat(48),
        "-".repeat(outer)
    );
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), expected);
    }
}

#[test_case(usize::MAX as u128, Kind::Arity; "missing format argument")]
#[test_case(usize::MAX as u128 + 1, Kind::Bounds; "format position too large")]
fn format_position_is_checked_at_evaluation(position: u128, kind: Kind) {
    let source = format!("fmt(\"%({position})\",1)");
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), Err(Error { kind, span: 0..3 }));
    }
}
