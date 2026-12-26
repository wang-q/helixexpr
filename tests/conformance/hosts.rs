use helixexpr::{
    Error, Kind, Session, Value::*, parse, parse_with_functions, parse_with_registry,
    standard,
};
use std::cell::Cell;
use test_case::test_case;

#[test]
fn typed_and_table_inputs_agree_after_field_inference() {
    let expr = parse("[@price,@qty,@price*@qty,@note,@label]").unwrap();
    let names = ["price", "qty", "note", "label"];
    let named = expr.bind(&names).unwrap();
    let row = expr.bind_row(&names, &[]).unwrap();
    let values = [Int(10), Float(2.5), Null, Text("null".into())];
    let result =
        List([Int(10), Float(2.5), Float(25.), Null, Text("null".into())].into());
    for p in [&named, &named.optimized()] {
        assert_eq!(p.eval(&values), Ok(Some(result.clone())));
    }
    for p in [&row, &row.optimized()] {
        assert_eq!(
            p.eval_row(&["010", "2.5", "", "null"]),
            Ok(Some(result.clone()))
        );
    }
}

#[test_case("", Null; "empty field")]
#[test_case("9223372036854775808x", Text("9223372036854775808x".into()); "unit after long digits")]
#[test_case("-9223372036854775809元", Text("-9223372036854775809元".into()); "signed with unicode suffix")]
#[test_case("+9223372036854775808 ", Text("+9223372036854775808 ".into()); "trailing whitespace")]
fn a_non_numeric_field_is_not_an_overflow(input: &str, expected: helixexpr::Value) {
    let expr = parse("@1").unwrap();
    let field = expr.bind_row(&["value"], &[]).unwrap();
    for p in [&field, &field.optimized()] {
        assert_eq!(p.eval_row(&[input]), Ok(Some(expected.clone())));
    }
    let expr = parse("int(@value)").unwrap();
    let named = expr.bind(&["value"]).unwrap();
    for p in [&named, &named.optimized()] {
        assert_eq!(
            p.eval(&[Text(input.into())]),
            Err(Error {
                kind: Kind::Type,
                span: 0..3
            })
        );
    }
}

#[test]
fn every_referenced_column_is_prepared_before_the_first_event() {
    let source = "emit(1); if(true,@2,@1)";
    let expr = parse_with_functions(source, &[("emit", 1)]).unwrap();
    let row = expr.bind_row(&["a", "b"], &[]).unwrap();
    let at = source.find("@1").unwrap();
    for p in [&row, &row.optimized()] {
        let err = p
            .eval_row_with(
                &["9223372036854775808", "9223372036854775808"],
                &mut |_, _| panic!("unexpected event"),
            )
            .unwrap_err();
        assert_eq!(
            err,
            Error {
                kind: Kind::Overflow,
                span: at..at + 2
            }
        );
    }
}

#[test_case(r#"fmt("中%(@值)",@值)"#; "written argument before template reference")]
#[test_case(r#"fmt("中%(@值)")"#; "template reference alone")]
fn first_input_reference_in_a_format_call(source: &str) {
    let at = source.rfind("@值").unwrap();
    let span = at..at + "@值".len();
    let expr = parse(source).unwrap();
    let missing = expr.bind(&[]).unwrap_err();
    assert_eq!(
        (missing.kind, missing.span),
        (Kind::UnknownName, span.clone())
    );

    let row = expr.bind_row(&["值"], &[]).unwrap();
    let overflow = "9223372036854775808";
    let expected = Err(Error {
        kind: Kind::Overflow,
        span,
    });
    let session = || Session::new(&expr, &["值"], &[]).unwrap();
    for p in [&row, &row.optimized()] {
        assert_eq!(p.eval_row(&[overflow]), expected);
    }
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval_fields(&[overflow.as_bytes()], 1, "a"), expected);
    }
}

#[test]
fn host_if_shares_argument_bindings_with_later_reads() {
    let source = "if(true,2 as @x,@x); @x";
    let expr = parse_with_functions(source, &[("if", 3)]).unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].kind, helixexpr::ReferenceKind::HostCall("if"));
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "if");
            calls.push(args.to_vec());
            Ok(args[2].clone())
        });
        assert_eq!(calls, [vec![Bool(true), Int(2), Int(2)]]);
        assert_eq!(result, Ok(Some(Int(2))));
    }
}

#[test_case("if(false,2 as @x,3); @x"; "ordinary")]
#[test_case("false | if(2 as @x,3); @x"; "implicit pipe")]
#[test_case("false | if(_,2 as @x,3); @x"; "explicit pipe")]
fn if_uses_one_lookup_for_scope_and_dispatch(source: &str) {
    let queries = Cell::new(0);
    let expr = parse_with_registry(source, |name| {
        assert_eq!(name, "if");
        queries.set(queries.get() + 1);
        (queries.get() == 1).then_some(3..=3)
    })
    .unwrap();
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "if");
            assert_eq!(args, [Bool(false), Int(2), Int(3)]);
            calls += 1;
            Ok(args[2].clone())
        });
        assert_eq!((queries.get(), calls, result), (1, 1, Ok(Some(Int(2)))));
    }
}

#[test]
fn nested_if_calls_resolve_independently() {
    let queries = Cell::new(0);
    let expr = parse_with_registry("if(true,if(false,2,3),int('bad'))", |name| {
        if name != "if" {
            return None;
        }
        queries.set(queries.get() + 1);
        (queries.get() == 2).then_some(3..=3)
    })
    .unwrap();
    assert_eq!(queries.get(), 2);
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "if");
            assert_eq!(args, [Bool(false), Int(2), Int(3)]);
            calls += 1;
            Ok(args[1].clone())
        });
        assert_eq!((calls, result), (1, Ok(Some(Int(2)))));
    }
}

#[test_case("if(missing())", Kind::UnknownName, 3..10; "unknown argument call")]
#[test_case("false | if(abs())", Kind::Arity, 11..14; "inner arity")]
#[test_case("if(true,1,2)", Kind::Arity, 0..2; "host signature overrides builtin")]
fn host_if_checks_its_arity_after_its_arguments(
    source: &str,
    kind: Kind,
    span: std::ops::Range<usize>,
) {
    let err = parse_with_functions(source, &[("if", 4)]).unwrap_err();
    assert_eq!(err, Error { kind, span });
}

#[test]
fn explicit_if_is_an_ordinary_host_call() {
    let source = "if(true,1,int('bad'))";
    let builtin = parse(source).unwrap().bind(&[]).unwrap();
    for p in [&builtin, &builtin.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(Int(1))));
    }
    let p = parse_with_functions(source, &[("if", 3)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let err = p
            .eval_with(&[], &mut |_, _| panic!("arguments incomplete"))
            .unwrap_err();
        assert_eq!(
            err,
            Error {
                kind: Kind::Type,
                span: 10..13
            }
        );
    }
}

#[test_case("3.q ()", "q", 1, 1; "registered name")]
#[test_case("'%(@missing)'.fmt(7)", "fmt", 2, 13; "overridden builtin")]
fn registering_a_function_does_not_enable_dot_calls(
    source: &str,
    name: &str,
    arity: usize,
    dot: usize,
) {
    assert_eq!(
        parse_with_functions(source, &[(name, arity)]).unwrap_err(),
        Error {
            kind: Kind::Syntax,
            span: dot..dot + 1,
        }
    );
}

#[test_case("fmt('%(@missing)',7)"; "ordinary")]
#[test_case("'%(@missing)' | fmt(7)"; "implicit pipe")]
#[test_case("7 | fmt('%(@missing)',_)"; "explicit pipe")]
fn overridden_fmt_receives_the_literal_without_capture(source: &str) {
    let p = parse_with_functions(source, &[("fmt", 2)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "fmt");
            assert_eq!(args, [Text("%(@missing)".into()), Int(7)]);
            calls += 1;
            Ok(Int(42))
        });
        assert_eq!(result, Ok(Some(Int(42))));
        assert_eq!(calls, 1);
    }
}

#[test]
fn list_pipe_and_application_syntax_do_not_call_the_host() {
    let source = "first([x=>@x+1]) as @f; \
        [list(1),pipe(2,3),apply(4),pipe_apply(5),6 | default(_,0),(x=>@x+1)(7),8 | @f()]";
    let names = [("list", 1), ("pipe", 2), ("apply", 1), ("pipe_apply", 1)];
    let p = parse_with_functions(source, &names)
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let result = p.eval_with(&[], &mut |name, args| {
            calls.push((name.to_owned(), args.to_vec()));
            Ok(Int(0))
        });
        assert_eq!(
            result,
            Ok(Some(List([0, 0, 0, 0, 6, 8, 9].map(Int).to_vec().into())))
        );
        assert_eq!(
            calls,
            [
                ("list".into(), vec![Int(1)]),
                ("pipe".into(), vec![Int(2), Int(3)]),
                ("apply".into(), vec![Int(4)]),
                ("pipe_apply".into(), vec![Int(5)]),
            ]
        );
    }
}

#[test]
fn standard_environment_separates_events_from_the_result() {
    use standard::Channel::{Stderr, Stdout};
    let source = "print(version(),eprint('乙')); if(false,print(3),42)";
    let p = parse_with_registry(source, standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut events = Vec::new();
        let mut env = standard::Environment::new("sample", |channel, line| {
            events.push((channel, line.to_owned()));
            Ok(())
        });
        let result = p.eval_with(&[], &mut |name, args| env.call(name, args));
        drop(env);
        assert_eq!(result, Ok(Some(Int(42))));
        assert_eq!(
            events,
            [(Stderr, "乙\n".into()), (Stdout, "sample 乙\n".into())]
        );
    }
}

#[test_case(false; "ordinary")]
#[test_case(true; "optimized")]
fn a_failed_callback_argument_discards_pending_state(optimized: bool) {
    let source = "default(@__n,0)+1 as @__n; map(null,int(@v) as @__x); [@__n,@__x]";
    let expr = parse(source).unwrap();
    let mut session = Session::new(&expr, &["v"], &[]).unwrap();
    if optimized {
        session = session.optimized();
    }
    assert_eq!(
        session.eval_fields(&[b"7"], 1, "a"),
        Ok(Some(List([Int(1), Int(7)].into())))
    );
    assert_eq!(session.get("__x"), None);
    let at = source.find("int").unwrap();
    assert_eq!(
        session.eval_fields(&[b"bad"], 2, "a"),
        Err(Error {
            kind: Kind::Type,
            span: at..at + 3
        })
    );
    assert_eq!(session.get("__n"), Some(&Int(1)));
    assert_eq!(
        session.eval_fields(&[b"9"], 3, "a"),
        Ok(Some(List([Int(2), Int(9)].into())))
    );
}

#[test_case(false; "ordinary")]
#[test_case(true; "optimized")]
fn invalid_input_keeps_argument_events_but_discards_pending_state(optimized: bool) {
    let source = "default(@__n,0)+1 as @__n; reduce(@xs,emit(@__n),(s,x)=>@s+@x)";
    let expr = parse_with_functions(source, &[("emit", 1)]).unwrap();
    let mut session = Session::new(&expr, &["xs"], &[]).unwrap();
    if optimized {
        session = session.optimized();
    }
    let mut events = vec![];
    let mut emit = |_: &str, args: &[helixexpr::Value]| {
        events.push(args[0].clone());
        Ok(args[0].clone())
    };
    assert_eq!(
        session.eval_fields_with(&[b""], 1, "a", &mut emit),
        Ok(Some(Int(1)))
    );
    let at = source.find("reduce").unwrap();
    assert_eq!(
        session.eval_fields_with(&[b"bad"], 2, "a", &mut emit),
        Err(Error {
            kind: Kind::Type,
            span: at..at + 6
        })
    );
    assert_eq!(session.get("__n"), Some(&Int(1)));
    assert_eq!(
        session.eval_fields_with(&[b""], 3, "a", &mut emit),
        Ok(Some(Int(2)))
    );
    assert_eq!(events, [Int(1), Int(2), Int(2)]);
}

#[test_case(false; "ordinary")]
#[test_case(true; "optimized")]
fn a_format_limit_stops_output_and_commit_after_rebinding(optimized: bool) {
    let source = r#"@值 as @__v; if(@值,len(fmt("%(:.999981)","a")),0); emit(@__v)"#;
    let expr = parse_with_functions(source, &[("emit", 1)]).unwrap();
    let session = Session::new(&expr, &["值"], &[]).unwrap();
    let mut session = if optimized {
        session.optimized()
    } else {
        session
    };
    let mut events = vec![];
    let mut emit = |_: &str, args: &[helixexpr::Value]| {
        events.push(args[0].clone());
        Ok(args[0].clone())
    };
    assert_eq!(
        session.eval_fields_with(&[b"0"], 1, "a", &mut emit),
        Ok(Some(Int(0)))
    );
    session.rebind(&["id", "值"]).unwrap();
    let at = source.find("fmt").unwrap();
    assert_eq!(
        session.eval_fields_with(&[b"", b"aa"], 2, "b", &mut emit),
        Err(Error {
            kind: Kind::Limit,
            span: at..at + 3
        })
    );
    assert_eq!(session.get("__v"), Some(&Int(0)));
    assert_eq!(
        session.eval_fields_with(&[b"", b"1"], 3, "b", &mut emit),
        Ok(Some(Int(1)))
    );
    assert_eq!(events, [Int(0), Int(1)]);
}

#[test_case(false; "ordinary")]
#[test_case(true; "optimized")]
fn rebind_and_commit_are_independent(optimized: bool) {
    let expr = parse("default(@__n,0)+@v as @__n").unwrap();
    let session = Session::new(&expr, &["v"], &[]).unwrap();
    let mut session = if optimized {
        session.optimized()
    } else {
        session
    };
    assert_eq!(session.get("__n"), Some(&Null));
    assert_eq!(session.eval_fields(&[b"2"], 1, "a"), Ok(Some(Int(2))));
    let err = session.eval_fields(&[b"x"], 2, "a").unwrap_err();
    assert_eq!(
        err,
        Error {
            kind: Kind::Type,
            span: 15..16
        }
    );
    assert_eq!(session.get("__n"), Some(&Int(2)));
    let err = session.rebind(&["other"]).unwrap_err();
    assert_eq!(
        err,
        Error {
            kind: Kind::UnknownName,
            span: 16..18
        }
    );
    assert_eq!(session.eval_fields(&[b"3"], 3, "a"), Ok(Some(Int(5))));
    session.rebind(&["other", "v"]).unwrap();
    assert_eq!(session.eval_fields(&[b"", b"4"], 4, "b"), Ok(Some(Int(9))));
    session.reset();
    assert_eq!(session.get("__n"), Some(&Null));
    assert_eq!(session.eval_fields(&[b"", b"4"], 5, "c"), Ok(Some(Int(4))));
}

#[test_case("@v", Some(Null); "return a missing field")]
#[test_case("@v;", None; "discard a missing field")]
fn row_result(source: &str, expected: Option<helixexpr::Value>) {
    let names = ["v"];
    let e = parse(source).unwrap();
    let p = e.bind_row(&names, &[]).unwrap();
    assert_eq!(
        helixexpr::eval_row(source, &[""], Some(&names)),
        Ok(expected.clone())
    );
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval_row(&[""]), Ok(expected.clone()));
        assert_eq!(
            program.eval_row(&["9223372036854775808"]),
            Err(Error {
                kind: Kind::Overflow,
                span: 0..2
            })
        );
    }
}

// A closure retains the resolution of its bare calls, while the caller
// supplies the implementation for calls resolved as host functions.
#[test_case("@abs(-2)", Int(2), Int(12); "direct reference")]
#[test_case("-2 | @abs()", Int(2), Int(12); "implicit pipe")]
#[test_case("-2 | @abs(_)", Int(2), Int(12); "explicit pipe")]
#[test_case("[['f',@abs]] as @m; @m:f(-2)", Int(2), Int(12); "field")]
#[test_case("map([-2],@abs)", List([Int(2)].into()), List([Int(12)].into()); "callback")]
fn closure_resolution_across_registries(
    body: &str,
    builtin: helixexpr::Value,
    hosted: helixexpr::Value,
) {
    let definition = "x=>abs(@x)";
    for registered in [false, true] {
        let factory = parse_with_registry(definition, |name| {
            (registered && name == "abs").then_some(1..=1)
        })
        .unwrap()
        .bind(&[])
        .unwrap();
        let source = format!("if(@probe,abs(-2),{{ {body} }})");
        let consumer = parse_with_registry(&source, |name| {
            (!registered && name == "abs").then_some(1..=1)
        })
        .unwrap()
        .bind(&["abs", "probe"])
        .unwrap();
        for factory in [&factory, &factory.optimized()] {
            let inputs = [factory.eval(&[]).unwrap().unwrap(), Bool(false)];
            for p in [&consumer, &consumer.optimized()] {
                let probe = [inputs[0].clone(), Bool(true)];
                assert_eq!(
                    p.eval_with(&probe, &mut |name, args| {
                        assert_eq!(name, "abs");
                        assert_eq!(args, [Int(-2)]);
                        Ok(Int(12))
                    }),
                    Ok(Some(Int(if registered { 2 } else { 12 })))
                );
                let mut calls = 0;
                let actual = p
                    .eval_with(&inputs, &mut |name, args| {
                        assert_eq!(name, "abs");
                        assert_eq!(args, [Int(-2)]);
                        calls += 1;
                        Ok(Int(12))
                    })
                    .unwrap();
                assert_eq!(
                    actual.as_ref(),
                    Some(if registered { &hosted } else { &builtin })
                );
                assert_eq!(calls, usize::from(registered));
                if registered {
                    assert_eq!(
                        p.eval(&inputs),
                        Err(Error {
                            kind: Kind::UnknownName,
                            span: 3..6
                        })
                    );
                } else {
                    assert_eq!(p.eval(&inputs).unwrap().as_ref(), Some(&builtin));
                }
            }
        }
    }
}

#[test_case("default(1,emit(9))", false; "direct")]
#[test_case("1 | default(emit(9))", false; "implicit first argument")]
#[test_case("1 | default(_,emit(9))", false; "explicit first argument")]
#[test_case("emit(9) | default(1,_)", true; "left operand is already evaluated")]
fn overriding_default_changes_only_the_named_call(body: &str, eager_left: bool) {
    let source = format!("((x,y)=>@x) as @default; [{body},@default(1,emit(8))]");
    for registered in [false, true] {
        let expr = parse_with_registry(&source, |name| match name {
            "default" if registered => Some(2..=2),
            "emit" => Some(1..=1),
            _ => None,
        })
        .unwrap();
        let p = expr.bind(&[]).unwrap();
        for program in [&p, &p.optimized()] {
            let mut events = vec![];
            let result = program.eval_with(&[], &mut |name, args| {
                match name {
                    "emit" => events.push(args[0].clone()),
                    "default" => {
                        assert_eq!(args, [Int(1), Int(9)]);
                        events.push(Text("default".into()));
                    }
                    _ => unreachable!(),
                }
                Ok(args[0].clone())
            });
            assert_eq!(result, Ok(Some(List([Int(1), Int(1)].into()))));
            let expected = if registered {
                vec![Int(9), Text("default".into()), Int(8)]
            } else if eager_left {
                vec![Int(9), Int(8)]
            } else {
                vec![Int(8)]
            };
            assert_eq!(events, expected);
        }
    }
}
