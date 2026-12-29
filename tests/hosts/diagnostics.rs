use helixexpr::{
    CallFrame, Callback, DetailedError, Error, EvaluationReason, FormatError, Kind,
    LimitReason, NumericError, NumericTarget, Session, Value, Value::*, parse,
    parse_with_functions,
};
use std::ops::Range;
use test_case::test_case;

#[test_case(
    "'前'; fmt('中%[',1)", Kind::Syntax, 7..10,
    EvaluationReason::Format { problem: FormatError::MissingClose(']'), template_offset: Some(3) };
    "Unicode format placeholder"
)]
#[test_case(
    "fmt('%(',int('private'))", Kind::Type, 9..12,
    EvaluationReason::NumericConversion { target: NumericTarget::Integer, problem: NumericError::InvalidText };
    "conversion precedes invalid format"
)]
#[test_case("[2] as [@x,@y]", Kind::Type, 7..14, EvaluationReason::ListLength { expected: 2, actual: 1 }; "list binding width")]
#[test_case("([价,量]=>0)(3)", Kind::Type, 1..10, EvaluationReason::ExpectedList("int"); "non-list argument")]
#[test_case("('中')(2)", Kind::Type, 7..8, EvaluationReason::NotCallable("string"); "unicode literal before application")]
#[test_case("null()", Kind::Type, 4..5, EvaluationReason::NotCallable("null"); "null call target")]
#[test_case("[1,2](0)", Kind::Type, 5..6, EvaluationReason::NotCallable("list"); "array as a function")]
#[test_case("1 as @f; @f(int('bad'))", Kind::Type, 9..11, EvaluationReason::NotCallable("int"); "target before explicit arguments")]
#[test_case("1 as @f; 2 | @f()", Kind::Type, 13..15, EvaluationReason::NotCallable("int"); "implicit pipe target")]
#[test_case("1 as @f; 2 | @f(_,int('bad'))", Kind::Type, 13..15, EvaluationReason::NotCallable("int"); "explicit pipe target")]
#[test_case(
    "1 as @f; int('bad') | @f()", Kind::Type, 9..12,
    EvaluationReason::NumericConversion { target: NumericTarget::Integer, problem: NumericError::InvalidText };
    "pipe input before non-callable target"
)]
#[test_case("map([],false)", Kind::Type, 0..3, EvaluationReason::NotCallable("bool"); "invalid callback on empty input")]
#[test_case("map([1],x=>2(@x))", Kind::Type, 12..13, EvaluationReason::NotCallable("int"); "non-callable inside callback")]
#[test_case(
    "fmt('%(:999979)中中%[',0)", Kind::Limit, 0..3,
    EvaluationReason::Limit(LimitReason::Work);
    "literal output limit precedes malformed field"
)]
#[test_case(
    "fmt('%(:999979)%[',0)", Kind::Syntax, 0..3,
    EvaluationReason::Format { problem: FormatError::MissingClose(']'), template_offset: Some(10) };
    "malformed field after affordable output"
)]
#[test_case(
    "range(0,1000001)", Kind::Limit, 0..5, EvaluationReason::Limit(LimitReason::Work);
    "work limit"
)]
#[test_case(
    "(f=>@f(@f)) as @loop; @loop(@loop)", Kind::Limit, 4..6,
    EvaluationReason::Limit(LimitReason::Depth);
    "recursion depth"
)]
fn evaluation_reasons_preserve_the_first_error(
    source: &str,
    kind: Kind,
    span: Range<usize>,
    reason: EvaluationReason,
) {
    let expression = parse(source).unwrap();
    let expected = Error { kind, span };
    let once = Session::eval_once_with_reason(&expression, &mut |_, _| unreachable!())
        .unwrap_err();
    assert_eq!(once.error, expected);
    assert_eq!(once.reason, Some(reason));
    for optimize in [false, true] {
        let session = Session::new(&expression, &[], &[]).unwrap();
        let mut session = if optimize {
            session.optimized()
        } else {
            session
        };
        assert_eq!(
            session.eval_fields(&[], 1, "rows"),
            Err(Error {
                kind,
                span: expected.span.clone(),
            })
        );
        let report = session
            .eval_fields_with_reason(
                &[],
                1,
                "rows",
                |_, _| unreachable!(),
                &mut |_, _| unreachable!(),
            )
            .unwrap_err();
        assert_eq!(report.error, expected);
        assert_eq!(report.reason, Some(reason));
    }
}

#[test_case("@0", 0..2, EvaluationReason::FieldEncoding { column: 2 }; "invalid bytes in whole row")]
#[test_case("@2", 0..2, EvaluationReason::FieldEncoding { column: 2 }; "invalid bytes in referenced column")]
#[test_case("@1", 0..2, EvaluationReason::FieldConversion { column: 1 }; "custom parser rejection")]
fn field_errors_identify_the_column_without_saving_its_bytes(
    source: &str,
    span: Range<usize>,
    reason: EvaluationReason,
) {
    let expr = parse(source).unwrap();
    let mut session = Session::new_with_width(&expr, &[], 2, &[]).unwrap();
    let mut parsed = Vec::new();
    let report = session
        .eval_fields_with_reason(
            &[b"private-data", b"\xff"],
            1,
            "rows",
            |column, _| {
                parsed.push(column);
                Err(Kind::Type)
            },
            &mut |_, _| unreachable!(),
        )
        .unwrap_err();
    assert_eq!(
        report.error,
        Error {
            kind: Kind::Type,
            span
        }
    );
    assert_eq!(report.reason, Some(reason));
    assert_eq!(
        parsed.len(),
        usize::from(matches!(reason, EvaluationReason::FieldConversion { .. }))
    );
    assert!(!format!("{report:?}").contains("private-data"));
}

#[test]
fn callback_type_is_only_reported_when_a_function_is_required() {
    let eval = |source| {
        Session::eval_once_with_reason(
            &parse(source).unwrap(),
            &mut |_, _| unreachable!(),
        )
    };
    assert_eq!(eval("map(null,1)"), Ok(Some(Null)));
    let report = eval("map(1,2)").unwrap_err();
    assert_eq!(
        report.error,
        Error {
            kind: Kind::Type,
            span: 0..3
        }
    );
    assert_eq!(report.reason, None);
}

#[test]
fn a_limit_from_the_host_has_no_inferred_reason() {
    let expr = parse_with_functions("emit(1); emit(2)", &[("emit", 1)]).unwrap();
    let mut calls = Vec::new();
    let report = Session::eval_once_with_reason(&expr, &mut |_, args| {
        calls.extend_from_slice(args);
        if args == [Int(2)] {
            Err(Kind::Limit)
        } else {
            Ok(Null)
        }
    })
    .unwrap_err();
    assert_eq!(
        report.error,
        Error {
            kind: Kind::Limit,
            span: 9..13
        }
    );
    assert_eq!(report.reason, None);
    assert_eq!(calls, [Int(1), Int(2)]);
}

fn frame(
    source: &str,
    span: Range<usize>,
    callback: Option<(&str, usize)>,
) -> CallFrame {
    CallFrame {
        source_id: Some(source.into()),
        span,
        callback: callback.map(|(name, index)| Callback {
            name: name.into(),
            index,
        }),
    }
}

#[test_case(r#"map(["1","bad"],x=>int(@x))"#, 19..22; "single expression")]
#[test_case(r#"map(["1","bad"],值=>{ @值; int(@值); 7 })"#, 29..32; "statement inside a block")]
fn a_callback_error_adds_the_zero_based_index_to_the_original_error(
    source: &str,
    span: Range<usize>,
) {
    let p = parse(source)
        .unwrap()
        .with_source_id("prices")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail,
            DetailedError {
                error: Error {
                    kind: Kind::Type,
                    span: span.clone()
                },
                source_id: Some("prices".into()),
                frames: vec![frame("prices", 0..3, Some(("map", 1)))],
                truncated: false,
                limit_reason: None,
            }
        );
        assert_eq!(program.eval(&[]), Err(detail.error));
    }
}

#[test]
fn nested_callback_frames_start_with_the_failed_item_and_omit_values() {
    let p = parse("map(@xs,x=>scan(@x,0,(a,y)=>@a+int(@y)))")
        .unwrap()
        .with_source_id("invoice")
        .bind(&["xs"])
        .unwrap();
    let fields = [List(
        [
            List([Int(1)].into()),
            List([Int(2), Int(3), Text("private-field".into())].into()),
        ]
        .into(),
    )];
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&fields).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Type,
                span: 31..34
            }
        );
        assert_eq!(
            detail.frames,
            [
                frame("invoice", 11..15, Some(("scan", 2))),
                frame("invoice", 0..3, Some(("map", 1))),
            ]
        );
        assert!(!format!("{detail:?}").contains("private-field"));
    }
}

fn external_function(source: &str, id: Option<&str>, optimized: bool) -> Value {
    let expr = parse(source).unwrap();
    let expr = if let Some(id) = id {
        expr.with_source_id(id)
    } else {
        expr
    };
    let p = expr.bind(&[]).unwrap();
    if optimized {
        p.optimized().eval(&[]).unwrap().expect("function")
    } else {
        p.eval(&[]).unwrap().expect("function")
    }
}

#[test_case("x=>int('bad')",Some("first"); "first definition")]
#[test_case("x=>int('zzz')",Some("second"); "same error span different definition")]
#[test_case("x=>int('zzz')",None; "anonymous definition never borrows caller id")]
fn function_keeps_its_origin_after_the_source_and_program_are_dropped(
    source: &str,
    id: Option<&str>,
) {
    let p = parse("@f(1)")
        .unwrap()
        .with_source_id("caller")
        .bind(&["f"])
        .unwrap();
    for optimized in [false, true] {
        let inputs = [external_function(&String::from(source), id, optimized)];
        for program in [&p, &p.optimized()] {
            let detail = program.eval_detailed(&inputs).unwrap_err();
            assert_eq!(detail.source_id.as_deref(), id);
            assert_eq!(
                detail.error,
                Error {
                    kind: Kind::Type,
                    span: 3..6
                }
            );
            assert_eq!(detail.frames, [frame("caller", 0..2, None)]);
            assert_eq!(program.eval(&inputs), Err(detail.error));
        }
    }
}

#[test]
fn a_nested_function_can_fail_in_a_third_source() {
    let inner = external_function("x=>int('bad')", Some("inner"), false);
    let outer = parse("x=>@inner(@x)")
        .unwrap()
        .with_source_id("outer")
        .bind(&["inner"])
        .unwrap()
        .eval(&[inner])
        .unwrap()
        .expect("outer function");
    let p = parse("map([1,2],@f)")
        .unwrap()
        .with_source_id("caller")
        .bind(&["f"])
        .unwrap();
    let detail = p.eval_detailed(&[outer]).unwrap_err();
    assert_eq!(detail.source_id.as_deref(), Some("inner"));
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Type,
            span: 3..6
        }
    );
    assert_eq!(
        detail.frames,
        [
            frame("outer", 3..9, None),
            frame("caller", 0..3, Some(("map", 0))),
        ]
    );
}

#[test]
fn a_local_function_reports_the_reference_at_the_call_site() {
    let p = parse("(x=>int(@x)) as @f; @f('bad')")
        .unwrap()
        .with_source_id("local")
        .bind(&[])
        .unwrap();
    let detail = p.eval_detailed(&[]).unwrap_err();
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Type,
            span: 4..7
        }
    );
    assert_eq!(detail.frames, [frame("local", 20..22, None)]);
}

#[test]
fn argument_errors_do_not_claim_a_callback_ran() {
    let p = parse("map([int('bad')],x=>@x)").unwrap().bind(&[]).unwrap();
    let detail = p.eval_detailed(&[]).unwrap_err();
    assert_eq!(detail.source_id, None);
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Type,
            span: 5..8
        }
    );
    assert!(detail.frames.is_empty());
}

#[test]
fn effects_happen_once_before_a_callback_fails() {
    let p = parse_with_functions(
        r#"emit(0); map([1,0,2],x=>if(emit(@x),@x,int("bad")))"#,
        &[("emit", 1)],
    )
    .unwrap()
    .with_source_id("effects")
    .bind(&[])
    .unwrap();
    for program in [&p, &p.optimized()] {
        let mut events = Vec::new();
        let detail = program
            .eval_detailed_with(&[], &mut |_, args| {
                events.push(args[0].clone());
                Ok(args[0].clone())
            })
            .unwrap_err();
        assert_eq!(events, [Int(0), Int(1), Int(0)]);
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Type,
                span: 39..42
            }
        );
        assert_eq!(detail.frames, [frame("effects", 9..12, Some(("map", 1)))]);
    }
}

#[test_case("range(0,1000001)",LimitReason::Work,0..5; "range exceeds work budget")]
#[test_case("'中'; range(0,1000001);",LimitReason::Work,7..12; "terminated step exceeds work budget")]
#[test_case("fmt('%(:999996)中中',0)",LimitReason::Work,0..3; "formatter runs out of space")]
#[test_case("fmt('%(:.65536)',1.0)",LimitReason::Precision,0..3; "independent float precision limit")]
#[test_case("str:regex_match('x','a{1000000}')",LimitReason::RegexSize,0..15; "regex compiler size limit")]
#[test_case("len(fmt('%(:999984)',0)); len(fmt('%(:03)',1))",LimitReason::Work,34..42; "replay stops at the template literal")]
#[test_case("len(fmt('%(:999983)',0)); len(fmt('%(:03)',1))",LimitReason::Work,43..44; "replay stops at the format argument")]
#[test_case("len(fmt('%(:999982)',0)); len(fmt('%(:03)',1))",LimitReason::Work,30..33; "replay reaches the renderer")]
#[test_case("len(range(0,999991)); std:map as @映; map([],x=>0) | @映(_,x=>0) | take_until(x=>true)",
    LimitReason::Work, 54..58; "entering the alias before its placeholder")]
#[test_case("len(range(0,999990)); std:map as @映; map([],x=>0) | @映(_,x=>0) | take_until(x=>true)",
    LimitReason::Work, 59..60; "reading the placeholder before the alias body")]
#[test_case("std:map as @m; @m(window(range(0,2000),1000),x=>@x) | take_until(x=>true)",
    LimitReason::Work, 18..24; "checking all windows before starting the alias")]
fn limits_keep_the_original_span_and_record_only_the_known_reason(
    source: &str,
    reason: LimitReason,
    span: Range<usize>,
) {
    let p = parse(source)
        .unwrap()
        .with_source_id("limits")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(detail.source_id.as_deref(), Some("limits"));
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(detail.limit_reason, Some(reason));
        assert_eq!(program.eval(&[]), Err(detail.error));
        assert!(detail.frames.is_empty());
    }
}

#[test]
fn recursion_keeps_a_bounded_path_of_innermost_calls() {
    let p = parse("(f=>@f(@f)) as @loop; @loop(@loop)")
        .unwrap()
        .with_source_id("recursive")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Limit,
                span: 4..6
            }
        );
        assert_eq!(detail.limit_reason, Some(LimitReason::Depth));
        assert!(detail.truncated);
        assert_eq!(detail.frames, vec![frame("recursive", 4..6, None); 16]);
        assert_eq!(program.eval(&[]), Err(detail.error));
    }
}

#[test]
fn a_host_limit_has_no_inferred_reason() {
    let p = parse_with_functions("any([1,2],x=>emit(@x))", &[("emit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut calls = 0;
    let detail = p
        .eval_detailed_with(&[], &mut |_, _| {
            calls += 1;
            Err(Kind::Limit)
        })
        .unwrap_err();
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Limit,
            span: 13..17
        }
    );
    assert_eq!(detail.limit_reason, None);
    assert_eq!(detail.frames[0].callback.as_ref().unwrap().index, 0);
    assert_eq!(calls, 1);
    assert_eq!(
        p.eval_detailed_with(&[], &mut |_, _| Ok(Bool(true))),
        Ok(Some(Bool(true)))
    );
}

// Four nodes, plus one unit and the bytes of the host's return value.
#[test_case(999_995, Ok(Int(999_995)); "exact fit")]
#[test_case(999_996, Err(Error { kind: Kind::Limit, span: 8..12 }); "one byte over")]
fn host_result_uses_the_remaining_budget(size: usize, expected: Result<Value, Error>) {
    let expected = expected.map(Some);
    let p = parse_with_functions("str:len(make(1,2))", &[("make", 2)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let mut make = |name: &str, args: &[Value]| {
            assert_eq!(name, "make");
            assert_eq!(args, [Int(1), Int(2)]);
            calls += 1;
            Ok(Text("x".repeat(size).into()))
        };
        let detail = program.eval_detailed_with(&[], &mut make);
        if let Err(error) = &detail {
            assert_eq!(error.limit_reason, Some(LimitReason::Work));
        }
        assert_eq!(detail.map_err(|d| d.error), expected);
        assert_eq!(program.eval_with(&[], &mut make), expected);
        assert_eq!(calls, 2);
    }
}

#[test_case("'中'; @data", 7..12; "returned input")]
#[test_case("'中'; @data; // end", 7..12; "discarded input")]
fn input_budget_errors_point_to_the_last_expression(source: &str, span: Range<usize>) {
    let p = parse(source).unwrap().bind(&["data"]).unwrap();
    let inputs = [Text("x".repeat(1_000_000).into())];
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&inputs).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(detail.limit_reason, Some(LimitReason::Work));
        assert_eq!(program.eval(&inputs), Err(detail.error));
    }
}

#[test_case("@1 as @__b; emit(1); 0", 21..22, Some(Int(0)); "with a result")]
#[test_case("@1 as @__b; emit(1);", 12..16, None; "without a result")]
fn a_failed_commit_keeps_state_and_does_not_repeat_callbacks(
    source: &str,
    span: Range<usize>,
    expected: Option<Value>,
) {
    let expr = parse_with_functions(source, &[("emit", 1)])
        .unwrap()
        .with_source_id("row");
    let seed = Text("x".repeat(999_997).into());
    for optimized in [false, true] {
        let session = Session::new(&expr, &["a"], &[("__a", seed.clone())]).unwrap();
        let mut session = if optimized {
            session.optimized()
        } else {
            session
        };
        let mut calls = 0;
        let mut emit = |_: &str, _: &[Value]| {
            calls += 1;
            Ok(Null)
        };
        let detail = session
            .eval_detailed_with("", &[Text("abc".into())], 1, "a", &mut emit)
            .unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(detail.source_id.as_deref(), Some("row"));
        assert_eq!(detail.limit_reason, Some(LimitReason::Retained));
        assert_eq!(session.get("__b"), Some(&Null));
        let report = session
            .eval_fields_with_reason(
                &[b"abc"],
                1,
                "a",
                |_, text| Value::parse_field(text),
                &mut emit,
            )
            .unwrap_err();
        assert_eq!(report.error, detail.error);
        assert_eq!(
            report.reason,
            Some(EvaluationReason::Limit(LimitReason::Retained))
        );
        assert_eq!(session.get("__b"), Some(&Null));
        assert_eq!(
            session.eval_fields_with_reason(
                &[b"3"],
                2,
                "a",
                |_, text| Value::parse_field(text),
                &mut emit
            ),
            Ok(expected.clone())
        );
        assert_eq!(calls, 3);
        assert_eq!(session.get("__b"), Some(&Int(3)));
    }
}

#[test]
fn direct_rust_calls_preserve_their_definition_and_callback_frames() {
    let p = parse("xs=>map(@xs,x=>int(@x))")
        .unwrap()
        .with_source_id("convert")
        .bind(&[])
        .unwrap();
    let closure = p.capture(&[]).unwrap();
    let Some(Lambda(function)) = p.eval_detailed(&[]).unwrap() else {
        panic!()
    };
    let argument = List([Int(1), Text("bad".into())].into());
    let detail = closure.call_detailed(argument.clone()).unwrap_err();
    assert_eq!(detail.source_id.as_deref(), Some("convert"));
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Type,
            span: 15..18
        }
    );
    assert_eq!(detail.frames, [frame("convert", 4..7, Some(("map", 1)))]);
    assert_eq!(function.call_detailed(vec![argument]), Err(detail));
}

#[test_case("group_by(['ok',1],@key)","group_by", "x=>@x",1; "group key type belongs to caller")]
#[test_case("collect_by([1,2],@key)", "collect_by", "x=>if(@x==2,[[y=>@y]],@x)",1; "nested grouping key type belongs to caller")]
#[test_case("chunk_by([1,2],@key)", "chunk_by", "x=>if(@x==2,y=>@y,@x)",1; "chunk key type belongs to caller")]
#[test_case("sort_by([1,2],@key)", "sort_by", "x=>if(@x==2,y=>@y,@x)",1; "sort key type belongs to caller")]
fn invalid_key_from_a_foreign_function_is_rejected_at_the_operation(
    source: &str,
    operation: &str,
    definition: &str,
    index: usize,
) {
    let p = parse(source)
        .unwrap()
        .with_source_id("orders")
        .bind(&["key"])
        .unwrap();
    let fields = [external_function(definition, Some("key"), true)];
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&fields).unwrap_err();
        let span = 0..operation.len();
        assert_eq!(detail.source_id.as_deref(), Some("orders"));
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Type,
                span: span.clone()
            }
        );
        assert_eq!(
            detail.frames,
            [frame("orders", span, Some((operation, index)))]
        );
        assert_eq!(program.eval(&fields), Err(detail.error));
    }
}

#[test]
fn dynamic_reducer_error_is_located_in_its_definition() {
    let field = external_function("(a,x)=>@a+int(@x)", Some("reducer"), false);
    let p = parse("scan([1,'bad'],0,@f)")
        .unwrap()
        .with_source_id("rows")
        .bind(&["f"])
        .unwrap();
    let detail = p.eval_detailed(&[field]).unwrap_err();
    assert_eq!(detail.source_id.as_deref(), Some("reducer"));
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Type,
            span: 10..13
        }
    );
    assert_eq!(detail.frames, [frame("rows", 0..4, Some(("scan", 1)))]);
}

#[test]
fn errors_in_earlier_steps_and_nested_host_evaluations_stay_separate() {
    let p = parse_with_functions("all([1],x=>nested(@x)); 0", &[("nested", 1)])
        .unwrap()
        .with_source_id("outer")
        .bind(&[])
        .unwrap();
    let inner = parse("int('bad')")
        .unwrap()
        .with_source_id("inner")
        .bind(&[])
        .unwrap();
    let outer = p
        .eval_detailed_with(&[], &mut |_, _| {
            let detail = inner.eval_detailed(&[]).unwrap_err();
            assert_eq!(detail.source_id.as_deref(), Some("inner"));
            assert_eq!(
                detail.error,
                Error {
                    kind: Kind::Type,
                    span: 0..3
                }
            );
            assert!(detail.frames.is_empty());
            Err(Kind::Io)
        })
        .unwrap_err();
    assert_eq!(outer.source_id.as_deref(), Some("outer"));
    assert_eq!(
        outer.error,
        Error {
            kind: Kind::Io,
            span: 11..17
        }
    );
    assert_eq!(outer.frames, [frame("outer", 0..3, Some(("all", 0)))]);
}

#[test]
fn the_input_limit_precedes_callback_execution() {
    let p = parse("map(@xs,x=>int(@x))")
        .unwrap()
        .with_source_id("row")
        .bind(&["xs"])
        .unwrap();
    let too_deep = (0..97).fold(Null, |v, _| List([v].into()));
    for (value, reason) in [
        (too_deep, LimitReason::Depth),
        (Text("x".repeat(1_000_000).into()), LimitReason::Work),
    ] {
        let detail = p.eval_detailed(&[value]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Limit,
                span: 0..3
            }
        );
        assert_eq!(detail.limit_reason, Some(reason));
        assert!(detail.frames.is_empty());
    }
}

#[test]
fn an_overdeep_value_is_rejected_at_construction_before_commit() {
    let expr = parse("[@1] as @__v; 0").unwrap();
    let mut session = Session::new(&expr, &["x"], &[]).unwrap();
    let value = (0..96).fold(Null, |v, _| List([v].into()));
    let detail = session.eval_detailed("", &[value], 1, "a").unwrap_err();
    assert_eq!(
        detail.error,
        Error {
            kind: Kind::Limit,
            span: 0..1
        }
    );
    assert_eq!(detail.limit_reason, Some(LimitReason::Depth));
    assert_eq!(session.get("__v"), Some(&Null));
}

// A failure injected after one successful visit must be attributed to the
// callback definition. The frame, in contrast, belongs to the pipeline.
#[test_case("all", "x", "true")]
#[test_case("any", "x", "false")]
#[test_case("filter", "x", "true")]
#[test_case("filter_index", "x", "true")]
#[test_case("flat_map", "x", "[]")]
#[test_case("group_by", "x", "'中'")]
#[test_case("collect_by", "x", "['中']")]
#[test_case("chunk_by", "x", "'中'")]
#[test_case("map", "x", "@x")]
#[test_case("partition", "x", "false")]
#[test_case("reduce", "(a,x)", "@a+@x")]
#[test_case("scan", "(a,x)", "@a+@x")]
#[test_case("sort_by", "x", "@x")]
#[test_case("take_until", "x", "false")]
#[test_case("take_while", "x", "true")]
fn foreign_callback_failure_keeps_both_sources(name: &str, params: &str, result: &str) {
    let definition = format!("'定义'; {params}=>if(record(@x),{result},null)");
    let body = parse_with_functions(&definition, &[("record", 1)])
        .unwrap()
        .with_source_id("definition")
        .bind(&[])
        .unwrap();
    let seed = if params == "x" { "" } else { "5," };
    let source = format!("'调用'; [8,9,10] | {name}({seed}@f)");
    let call = parse(&source)
        .unwrap()
        .with_source_id("caller")
        .bind(&["f"])
        .unwrap();
    let start = definition.find("record").unwrap();
    let site = source.find(name).unwrap();
    let expected = DetailedError {
        error: Error {
            kind: Kind::Io,
            span: start..start + "record".len(),
        },
        source_id: Some("definition".into()),
        frames: vec![frame("caller", site..site + name.len(), Some((name, 1)))],
        limit_reason: None,
        truncated: false,
    };
    for body in [&body, &body.optimized()] {
        let args = [body.eval(&[]).unwrap().unwrap()];
        for program in [&call, &call.optimized()] {
            let mut seen = Vec::new();
            let mut visit = |called: &str, values: &[Value]| {
                assert_eq!(called, "record");
                seen.extend_from_slice(values);
                if values == [Int(9)] {
                    Err(Kind::Io)
                } else {
                    Ok(Bool(true))
                }
            };
            assert_eq!(
                program.eval_with(&args, &mut visit).unwrap_err(),
                expected.error
            );
            assert_eq!(
                program.eval_detailed_with(&args, &mut visit).unwrap_err(),
                expected
            );
            assert_eq!(seen, [Int(8), Int(9), Int(8), Int(9)]);
        }
    }
}

#[test_case(
    "'调用'; scan([1,'坏',99],0,@f) | take_until(x=>@x>=3)",
    "(s,x)=>@s+int(@x)", "scan"; "the second step fails"
)]
#[test_case(
    "'调用'; scan([1,2,99],0,(s,x)=>@s+@x) | take_until(@f)",
    "x=>if(@x==1,false,int('坏'))", "take_until"; "the second predicate fails"
)]
#[test_case(
    "'调用'; filter([0,1,'坏',99],x=>@x!=0) | map(_, @f) | take_until(x=>false)",
    "x=>int(@x)", "map"; "the map index excludes filtered items"
)]
#[test_case(
    "'调用'; flat_map([[1,'坏'],[99]],x=>@x) | filter(@f) | take_until(x=>false)",
    "x=>int(@x)>0", "filter"; "the filter index includes expanded items"
)]
fn prefix_pipeline_preserves_the_failing_callback_origin(
    source: &str,
    definition: &str,
    name: &str,
) {
    let start = definition.find("int").unwrap();
    let site = source.find(name).unwrap();
    let expected = DetailedError {
        error: Error {
            kind: Kind::Type,
            span: start..start + 3,
        },
        source_id: Some("definition".into()),
        frames: vec![frame("caller", site..site + name.len(), Some((name, 1)))],
        limit_reason: None,
        truncated: false,
    };
    let p = parse(source)
        .unwrap()
        .with_source_id("caller")
        .bind(&["f"])
        .unwrap();
    for optimize_definition in [false, true] {
        let args = [external_function(
            definition,
            Some("definition"),
            optimize_definition,
        )];
        for program in [&p, &p.optimized()] {
            assert_eq!(program.eval(&args).unwrap_err(), expected.error);
            assert_eq!(program.eval_detailed(&args).unwrap_err(), expected);
        }
    }
}

#[test_case("abs(mark(1))", &[1]; "one argument")]
#[test_case("pow(mark(1),mark(2))", &[1,2]; "eager second argument")]
#[test_case("pow(mark(1),mark(2))", &[1]; "failure before second argument")]
#[test_case("concat(mark(1),mark(2),mark(3))", &[1,2,3]; "variadic fallback")]
#[test_case("str:concat(mark(1),mark(2),mark(3))", &[1,2,3]; "variadic text before type check")]
#[test_case("str:contains(mark(1),mark(2))", &[1,2]; "substring search before type check")]
fn eager_builtin_stops_at_the_first_failing_argument(source: &str, expected: &[i64]) {
    let p = parse_with_functions(source, &[("mark", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let start = source
        .match_indices("mark")
        .nth(expected.len() - 1)
        .unwrap()
        .0;
    for q in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let report = q
            .eval_detailed_with(&[], &mut |_, args| {
                let [Int(n)] = args else { unreachable!() };
                calls.push(*n);
                if calls.len() == expected.len() {
                    Err(Kind::Domain)
                } else {
                    Ok(Int(*n))
                }
            })
            .unwrap_err();
        assert_eq!(calls, expected);
        assert_eq!(
            report.error,
            Error {
                kind: Kind::Domain,
                span: start..start + 4
            }
        );
        assert!(report.frames.is_empty());
    }
}

#[test_case("中%% %(:.90)", "x", Kind::Limit, EvaluationReason::Limit(LimitReason::Work); "precision after literal output")]
#[test_case("中%% %(:90)", "x", Kind::Limit, EvaluationReason::Limit(LimitReason::Work); "width after literal output")]
#[test_case("中%% %(:90.q!)", "x", Kind::Limit, EvaluationReason::Limit(LimitReason::Work); "width before malformed precision")]
#[test_case("中%% %(:X)", "x", Kind::Type, EvaluationReason::Format{problem:FormatError::UnsupportedSpecifier("string"), template_offset:Some(6)}; "type failure at decoded byte offset")]
fn literal_formats_check_current_budget_and_values_after_a_successful_row(
    template: &str,
    field: &str,
    kind: Kind,
    reason: EvaluationReason,
) {
    let source = format!("len(@1); fmt('{template}',@2)");
    let expression = parse(&source).unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&expression, &["", ""], &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        let first = s.eval_fields(&[b"warm", b"42"], 1, "");
        if template.contains('!') {
            assert_eq!(first.unwrap_err().kind, Kind::Syntax);
        } else {
            assert!(first.is_ok(), "{first:?}");
        }
        let long = "a".repeat(999_900);
        let failure = s
            .eval_fields_with_reason(
                &[long.as_bytes(), field.as_bytes()],
                2,
                "",
                |_, s| Value::parse_field(s),
                &mut |_, _| unreachable!(),
            )
            .unwrap_err();
        assert_eq!((failure.error.kind, failure.error.span), (kind, 9..12));
        assert_eq!(failure.reason, Some(reason));
    }
}

#[test]
fn a_foreign_parameter_mismatch_points_to_the_definition_and_the_callers_row() {
    let p = parse("map([[2,5],[3]],@f)")
        .unwrap()
        .with_source_id("caller")
        .bind(&["f"])
        .unwrap();
    for optimized in [false, true] {
        let inputs = [external_function("[价,量]=>0", Some("prices"), optimized)];
        for program in [&p, &p.optimized()] {
            let detail = program.eval_detailed(&inputs).unwrap_err();
            assert_eq!(detail.source_id.as_deref(), Some("prices"));
            assert_eq!(
                detail.error,
                Error {
                    kind: Kind::Type,
                    span: 0..9
                }
            );
            assert_eq!(detail.frames, [frame("caller", 0..3, Some(("map", 1)))]);
            assert_eq!(program.eval(&inputs), Err(detail.error));
        }
    }
}
#[test]
fn alias_callback_error_keeps_inner_span_and_call_stack() {
    let source = "std:map as @m; @m([0],x=>item([],0)) | take_until(x=>true)";
    let p = parse(source)
        .unwrap()
        .with_source_id("alias")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Bounds,
                span: 25..29,
            }
        );
        assert_eq!(detail.source_id.as_deref(), Some("alias"));
        assert_eq!(
            detail.frames,
            [
                frame("alias", 0..7, Some(("map", 0))),
                frame("alias", 15..17, None),
            ]
        );
        assert_eq!(program.eval(&[]), Err(detail.error));
    }
}

#[test]
fn alias_arity_error_happens_after_arguments_and_keeps_wrapper_frame() {
    let base = "std:map as @m; @m([emit(1)],first([std:pow]))";
    for source in [base.to_owned(), format!("{base} | take_until(x=>true)")] {
        let p = parse_with_functions(&source, &[("emit", 1)])
            .unwrap()
            .with_source_id("alias")
            .bind(&[])
            .unwrap();
        for program in [&p, &p.optimized()] {
            let mut events = Vec::new();
            let detail = program
                .eval_detailed_with(&[], &mut |_, args| {
                    events.push(args[0].clone());
                    Ok(args[0].clone())
                })
                .unwrap_err();
            assert_eq!(events, [Int(1)], "{source}");
            assert_eq!(
                detail.error,
                Error {
                    kind: Kind::Arity,
                    span: 0..7,
                }
            );
            assert_eq!(detail.source_id.as_deref(), Some("alias"));
            assert_eq!(detail.frames, [frame("alias", 15..17, None)], "{source}");
        }
    }
}

#[test_case("std:take_until as @t; [1,2] | @t(x=>item([],0))", 30..32, 36..40; "plain array")]
#[test_case("std:take_until as @t; map([1,2],x=>@x) | @t(x=>item([],0))", 41..43, 47..51; "prefix pipeline")]
fn consumer_alias_keeps_inner_callback_frame_and_wrapper_frame(
    source: &str,
    site: Range<usize>,
    failure: Range<usize>,
) {
    let p = parse(source)
        .unwrap()
        .with_source_id("alias")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Bounds,
                span: failure.clone(),
            }
        );
        assert_eq!(detail.source_id.as_deref(), Some("alias"));
        assert_eq!(
            detail.frames,
            [
                frame("alias", 0..14, Some(("take_until", 0))),
                frame("alias", site.clone(), None),
            ]
        );
        assert_eq!(program.eval(&[]), Err(detail.error));
    }
}

#[test_case("std:take_until as @t; [1] | @t(0)", 28..30; "plain array")]
#[test_case("std:take_until as @t; map([1],x=>item([],0)) | @t(_,0)", 47..49; "before the first map callback")]
fn consumer_alias_predicate_type_error_keeps_wrapper_frame(
    source: &str,
    site: Range<usize>,
) {
    let p = parse(source)
        .unwrap()
        .with_source_id("alias")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let detail = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Type,
                span: 0..14,
            }
        );
        assert_eq!(detail.source_id.as_deref(), Some("alias"));
        assert_eq!(detail.frames, [frame("alias", site.clone(), None)]);
        assert_eq!(program.eval(&[]), Err(detail.error));
    }
}

#[test_case("take_until"; "include the stopping item")]
#[test_case("take_while"; "include the last matching item")]
fn consumer_alias_reports_depth_when_collecting_the_result(name: &str) {
    let source = format!(
        "std:{name} as @t; map([0],x=>reduce(range(0,96),null,(a,i)=>[@a])) | @t(x=>true)"
    );
    let p = parse(&source)
        .unwrap()
        .with_source_id("alias")
        .bind(&[])
        .unwrap();
    let expected = DetailedError {
        error: Error {
            kind: Kind::Limit,
            span: 0..14,
        },
        source_id: Some("alias".into()),
        frames: vec![frame("alias", 73..75, None)],
        truncated: false,
        limit_reason: Some(LimitReason::Depth),
    };
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval_detailed(&[]).unwrap_err(), expected);
        assert_eq!(program.eval(&[]).unwrap_err(), expected.error);
    }
}

#[cfg(feature = "probability")]
#[test]
fn probability_error_reports_the_failed_callback_index() {
    let p = parse("map([0.5,-1,0.9],dist:normal_quantile)")
        .unwrap()
        .with_source_id("plot")
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let detail = p.eval_detailed(&[]).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Domain,
                span: 17..37
            }
        );
        assert_eq!(detail.source_id.as_deref(), Some("plot"));
        assert_eq!(detail.frames, [frame("plot", 0..3, Some(("map", 1)))]);
    }
}
