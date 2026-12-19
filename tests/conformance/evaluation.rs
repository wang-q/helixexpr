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
