use helixexpr::{
    Evaluation, Kind, LimitReason, Value, Value::*, parse, parse_with_functions,
    parse_with_result_ast,
};
use std::collections::BTreeMap;
use test_case::test_case;

#[test_case("10 as @半径;", None; "statement")]
#[test_case("10 as @半径", Some(Int(10)); "binding in the result")]
#[test_case("10 as @半径; null", Some(Null); "explicit null")]
#[test_case("10 as @半径; { 3 as @半径; }", Some(Null); "discarded block result")]
fn bindings_are_separate_from_the_result(source: &str, result: Option<Value>) {
    let plain = parse(source).unwrap().bind(&[]).unwrap();
    for p in [&plain, &plain.optimized()] {
        let output: Evaluation = p.eval_bindings(&[]).unwrap();
        assert_eq!(output.result, result);
        assert_eq!(output.result, p.eval(&[]).unwrap());
        assert_eq!(output.bindings, BTreeMap::from([("半径".into(), Int(10))]));
    }
}

#[test]
fn only_the_last_visible_locals_are_returned() {
    let source = "
        [@input, null] as [@x, @empty];
        if(true as @condition, 8 as @yes, 9 as @no);
        true and (3 as @right);
        false or (4 as @other);
        map([1], x => { @x as @body; @body });
        { 12 as @x; @x };
        @x + 1 as @x;
        [@x as @__last, @x + 1 as @y] | first() as @head";
    let (tree, _) = parse_with_result_ast(source, |_| None).unwrap();
    let p = tree.bind(&["input", "unused"]).unwrap();
    for p in [&p, &p.optimized()] {
        for n in [3, 8] {
            let output = p.eval_bindings(&[Int(n), Int(0)]).unwrap();
            assert_eq!(output.result, Some(Int(n + 1)));
            assert_eq!(
                output.bindings,
                BTreeMap::from([
                    ("x".into(), Int(n + 1)),
                    ("empty".into(), Null),
                    ("condition".into(), Bool(true)),
                    ("__last".into(), Int(n + 1)),
                    ("y".into(), Int(n + 2)),
                    ("head".into(), Int(n + 1)),
                ])
            );
        }
    }
}

#[test]
fn escaped_functions_keep_the_values_from_their_own_invocation() {
    let functions = {
        let src = String::from(
            "@x + 1 as @x; (n => @n + @x) as @f; @f as @alias; 20 as @x; @f",
        );
        let p = parse(&src).unwrap().bind(&["x"]).unwrap();
        [p.clone(), p.optimized()].map(|p| {
            [9, 14].map(|n| {
                let output = p.eval_bindings(&[Int(n)]).unwrap();
                assert_eq!(output.bindings["x"], Int(20));
                assert_eq!(output.bindings["f"], output.bindings["alias"]);
                assert_eq!(output.result.as_ref(), Some(&output.bindings["f"]));
                output.bindings["f"].clone()
            })
        })
    };
    let call = parse("@f(1)").unwrap().bind(&["f"]).unwrap();
    for [first, second] in functions {
        assert_eq!(call.eval(&[second]), Ok(Some(Int(16))));
        assert_eq!(call.eval(&[first]), Ok(Some(Int(11))));
    }
}

#[test]
fn a_terminated_definition_keeps_its_source_in_the_next_program() {
    let definition = "(行 => int(@行)) as @read; @read as @alias;";
    let caller = "@read('错') as @n;";
    let call = parse(caller)
        .unwrap()
        .with_source_id("call")
        .bind(&["read"])
        .unwrap();
    let outputs = {
        let source = String::from(definition);
        let p = parse(&source)
            .unwrap()
            .with_source_id("definition")
            .bind(&[])
            .unwrap();
        [
            p.eval_bindings(&[]).unwrap(),
            p.optimized().eval_bindings(&[]).unwrap(),
        ]
    };
    for output in outputs {
        assert_eq!(output.result, None);
        assert_eq!(output.bindings["read"], output.bindings["alias"]);
        for p in [&call, &call.optimized()] {
            let input = std::slice::from_ref(&output.bindings["read"]);
            let detail = p.eval_bindings(input).unwrap_err();
            assert_eq!(detail.error.kind, Kind::Type);
            assert_eq!(detail.source_id.as_deref(), Some("definition"));
            assert_eq!(&definition[detail.error.span], "int");
            assert_eq!(detail.frames.len(), 1);
            assert_eq!(detail.frames[0].source_id.as_deref(), Some("call"));
            assert_eq!(&caller[detail.frames[0].span.clone()], "@read");
        }
    }
}

#[test]
fn an_expression_without_locals_only_returns_its_result() {
    let p = parse("{ @width as @w; @w * 2 }")
        .unwrap()
        .bind(&["width"])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let output = p.eval_bindings(&[Int(3)]).unwrap();
        assert_eq!(output.result, Some(Int(6)));
        assert!(output.bindings.is_empty());
    }
}

#[test]
fn callbacks_run_once_and_use_the_registered_scope_rules() {
    let source = "if(true, 2 as @n, @n + 3) as @sum; log(@sum) as @out";
    let p = parse_with_functions(source, &[("if", 3), ("log", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let output = p
            .eval_bindings_with(&[], &mut |name, args| {
                calls.push(name.to_owned());
                Ok(args.last().unwrap().clone())
            })
            .unwrap();
        assert_eq!(calls, ["if", "log"]);
        assert_eq!(output.bindings["n"], Int(2));
        assert_eq!(output.bindings["sum"], Int(5));
        assert_eq!(output.bindings["out"], Int(5));
        assert_eq!(output.result, Some(Int(5)));
    }
}

#[test]
fn failures_preserve_the_first_diagnostic_and_do_not_replay_calls() {
    let src = "record(@x) as @值; int('坏'); record(2)";
    let p = parse_with_functions(src, &[("record", 1)])
        .unwrap()
        .with_source_id("drawing")
        .bind(&["x"])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let err = p
            .eval_bindings_with(&[Int(1)], &mut |_, args| {
                calls.push(args[0].clone());
                Ok(Null)
            })
            .unwrap_err();
        assert_eq!(calls, [Int(1)]);
        assert_eq!(err.source_id.as_deref(), Some("drawing"));
        assert_eq!(err.error.kind, Kind::Type);
        assert_eq!(&src[err.error.span.clone()], "int");
        assert_eq!(
            err,
            p.eval_detailed_with(&[Int(1)], &mut |_, _| Ok(Null))
                .unwrap_err()
        );
        assert_eq!(
            p.eval_bindings(&[]).unwrap_err(),
            p.eval_detailed(&[]).unwrap_err()
        );
    }
}

#[test_case(r#"str:len(fmt("%(:999974)中中",0))"#; "last unit of work")]
#[test_case("reduce(range(0,96),null,(a,x)=>[@a])"; "maximum array depth")]
fn exporting_a_slot_does_not_wrap_or_reevaluate_its_value(source: &str) {
    let expected = parse(source)
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    let step = format!("{source} as @v;");
    let p = parse(&step).unwrap().bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let output = p.eval_bindings(&[]).unwrap();
        assert_eq!(output.result, None);
        assert_eq!(output.bindings["v"], expected);
    }
}

#[test]
fn only_visible_functions_need_capture_budget() {
    let source = r#"str:len(fmt("%(:999974)中中",0)); (n => @n) as @f;"#;
    let p = parse(source)
        .unwrap()
        .with_source_id("boundary")
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&[]), Ok(None));
        let err = p.eval_bindings(&[]).unwrap_err();
        assert_eq!(err.source_id.as_deref(), Some("boundary"));
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(&source[err.error.span], "n");
    }
    let step = r#"(n => @n) as @f; str:len(fmt("%(:999974)中中",0)) as @f;"#;
    let p = parse(step).unwrap().bind(&[]).unwrap();
    assert_eq!(p.eval_bindings(&[]).unwrap().bindings["f"], Int(999976));
}
