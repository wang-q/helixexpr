use helixexpr::{Kind, Session, Value, parse};

#[test]
fn conversion_is_selective_and_atomic() {
    let tree = parse("@1 as @__x").unwrap();
    let mut s = Session::new(&tree, &["x", "y"], &[]).unwrap();
    assert_eq!(
        s.eval_fields(&[b"3", b"\xff"], 1, "a"),
        Ok(Some(Value::Int(3)))
    );
    let err = s
        .eval_fields(&[b"9223372036854775808", b""], 2, "a")
        .unwrap_err();
    assert_eq!(err.kind, Kind::Overflow);
    assert_eq!(err.span, 0..2);
    assert_eq!(s.get("__x"), Some(&Value::Int(3)));
}

#[test]
fn custom_parser_sees_referenced_columns_once_in_physical_order() {
    use Value::*;
    let src = r#"[@0,@编号,@2,@1,@__index]"#;
    let e = parse(src).unwrap();
    for optimized in [false, true] {
        let mut s = Session::new_with_width(&e, &["编号"], 3, &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        let mut seen = vec![];
        let result = s.eval_fields_with_parser(
            &[b"01", b"3", b"ignored"],
            7,
            "a",
            |column, field| {
                seen.push((column, field.to_owned()));
                match column {
                    1 => Ok(Text(field.to_owned().into())),
                    _ => Value::parse_field(field),
                }
            },
            &mut |_, _| unreachable!(),
        );
        assert_eq!(seen, [(1, "01".to_owned()), (2, "3".to_owned())]);
        assert_eq!(
            result,
            Ok(Some(List(
                [
                    Text("01\t3\tignored".into()),
                    Text("01".into()),
                    Int(3),
                    Text("01".into()),
                    Int(7)
                ]
                .into()
            )))
        );
    }
}

#[test_case::test_case(b"bad", Kind::Domain; "conversion")]
#[test_case::test_case(b"\xff", Kind::Type; "invalid utf8")]
fn field_parser_failure_does_not_run_the_program_or_commit(bad: &[u8], kind: Kind) {
    let src = "print(@编号) as @__id";
    let expr = helixexpr::parse_with_registry(src, helixexpr::standard::arity).unwrap();
    let mut s = Session::new(&expr, &["编号", "other"], &[]).unwrap();
    let mut events = vec![];
    let mut evaluate = |s: &mut Session<'_>, field: &[u8]| {
        s.eval_fields_with_parser(
            &[field, b"\xff"],
            1,
            "a",
            |_, s| {
                if s == "bad" {
                    Err(Kind::Domain)
                } else {
                    Ok(Value::Text(s.into()))
                }
            },
            &mut |_, args| {
                events.push(args[0].clone());
                Ok(args[0].clone())
            },
        )
    };
    let first = evaluate(&mut s, b"001").unwrap().expect("initial result");
    let err = evaluate(&mut s, bad).unwrap_err();
    assert_eq!((err.kind, err.span), (kind, 6..13));
    assert_eq!(s.get("__id"), Some(&first));
    let retry = evaluate(&mut s, b"002").unwrap().expect("retry result");
    assert_eq!(s.get("__id"), Some(&retry));
    assert_eq!(events, [first, retry]);
}

#[test_case::test_case("any([1,0],x=>if(@x,1,@1))")]
#[test_case::test_case("all([0,1],x=>if(@x,@1,0))")]
fn a_short_circuit_cannot_skip_field_preparation(source: &str) {
    let tree = parse(source).unwrap();
    for optimized in [false, true] {
        let session = Session::new(&tree, &["n"], &[]).unwrap();
        let mut session = if optimized {
            session.optimized()
        } else {
            session
        };
        let err = session
            .eval_fields(&[b"9223372036854775808"], 1, "a")
            .unwrap_err();
        assert_eq!(err.kind, Kind::Overflow);
        let start = source.find("@1").unwrap();
        assert_eq!(err.span, start..start + 2);
    }
}

#[test_case::test_case(1; "too few fields")]
#[test_case::test_case(3; "too many fields")]
fn width_errors_precede_decoding_and_do_not_change_the_session(width: usize) {
    let source = "  @名 as @__v; @__v  ";
    let expr = parse(source).unwrap();
    let new =
        || Session::new(&expr, &["名", "other"], &[("__v", Value::Int(7))]).unwrap();
    let fields = vec![&b"\xff"[..]; width];
    for mut session in [new(), new().optimized()] {
        let report = session
            .eval_fields_with_reason(
                &fields,
                1,
                "rows",
                |_, _| unreachable!(),
                &mut |_, _| unreachable!(),
            )
            .unwrap_err();
        assert_eq!(report.error.kind, Kind::Arity);
        assert_eq!(report.error.span, 0..source.len());
        assert_eq!(report.reason, None);
        let err = session
            .eval_detailed("", &vec![Value::Null; width], 1, "rows")
            .unwrap_err();
        assert_eq!(err.error, report.error);
        assert!(err.frames.is_empty());
        assert_eq!(session.get("__v"), Some(&Value::Int(7)));
        assert_eq!(
            session.eval_fields(&[b"9", b"\xff"], 1, "rows"),
            Ok(Some(Value::Int(9)))
        );
        assert_eq!(session.get("__v"), Some(&Value::Int(9)));
    }
}

mod text_rows {
    use super::*;
    use helixexpr::{EvaluationReason, TextRow, Value::*, parse_with_functions};
    use std::{borrow::Cow, cell::RefCell};

    struct Row<'a> {
        width: usize,
        line: Option<&'a str>,
        reads: RefCell<Vec<usize>>,
    }

    impl TextRow for Row<'_> {
        fn width(&self) -> usize {
            self.width
        }

        fn field(&self, column: usize) -> Option<Cow<'_, str>> {
            self.reads.borrow_mut().push(column);
            match column {
                1 => Some(Cow::Borrowed("3")),
                2 => Some(Cow::Borrowed("")),
                3 => Some(Cow::Owned("01".to_owned())),
                _ => None,
            }
        }

        fn as_tsv(&self) -> Option<&str> {
            self.line
        }
    }

    #[test]
    fn one_read_per_referenced_position_before_effects_and_commit() {
        let e =
            parse_with_functions("push(0); @值 as @__n; if(true,@3,@1)", &[("push", 1)])
                .unwrap();
        let mut s = Session::new_with_width(&e, &["", "", "值"], 1024, &[]).unwrap();
        let row = Row {
            width: 1024,
            line: None,
            reads: RefCell::default(),
        };
        for fail in [true, false] {
            let mut conversions = Vec::new();
            let mut calls = 0;
            let result = s.eval_text_with_reason(
                &row,
                1,
                "",
                |i, x| {
                    conversions.push(i);
                    if fail && i == 3 {
                        Err(Kind::Overflow)
                    } else {
                        Value::parse_field(x)
                    }
                },
                &mut |_, _| {
                    calls += 1;
                    Ok(Null)
                },
            );
            assert_eq!(row.reads.take(), [1, 3]);
            assert_eq!(conversions, [1, 3]);
            if fail {
                let problem = result.unwrap_err();
                assert_eq!(
                    (problem.error.kind, problem.error.span),
                    (Kind::Overflow, 9..13)
                );
                assert_eq!(
                    problem.reason,
                    Some(EvaluationReason::FieldConversion { column: 3 })
                );
                assert_eq!(calls, 0);
                assert_eq!(s.get("__n"), Some(&Null));
            } else {
                assert_eq!(result, Ok(Some(Int(1))));
                assert_eq!(s.get("__n"), Some(&Int(1)));
                assert_eq!(calls, 1);
            }
        }
    }

    #[test_case::test_case(Some("3\t\t01"), &[3]; "borrowed")]
    #[test_case::test_case(None, &[1,2,3,3]; "joined")]
    fn whole_record_never_converts_unreferenced_fields(
        line: Option<&str>,
        reads: &[usize],
    ) {
        let expr = parse("[@0,@3]").unwrap();
        let mut s = Session::new_with_width(&expr, &[], 3, &[]).unwrap();
        let row = Row {
            width: 3,
            line,
            reads: RefCell::default(),
        };
        let result = s.eval_text_with_reason(
            &row,
            1,
            "",
            |i, text| {
                assert_eq!(i, 3);
                Value::parse_field(text)
            },
            &mut |_, _| unreachable!(),
        );
        assert_eq!(row.reads.take(), reads);
        assert_eq!(
            result,
            Ok(Some(List([Text("3\t\t01".into()), Int(1)].into())))
        );
    }

    #[test]
    fn width_is_checked_before_reading_and_encoding_errors_blame_the_request() {
        let e = parse("@3; @0").unwrap();
        let mut s = Session::new_with_width(&e, &[], 4, &[]).unwrap();
        let mut row = Row {
            width: usize::MAX,
            line: None,
            reads: RefCell::default(),
        };
        let mut eval = |row: &Row<'_>| {
            s.eval_text_with_reason(
                row,
                1,
                "",
                |_, _| unreachable!(),
                &mut |_, _| unreachable!(),
            )
            .unwrap_err()
        };
        let error = eval(&row);
        assert_eq!((error.error.kind, error.error.span), (Kind::Arity, 0..6));
        assert!(row.reads.take().is_empty());
        row.width = 4;
        let error = eval(&row);
        assert_eq!((error.error.kind, error.error.span), (Kind::Type, 4..6));
        assert_eq!(
            error.reason,
            Some(EvaluationReason::FieldEncoding { column: 4 })
        );
    }
}

#[test]
fn conversion_errors_precede_even_an_oversized_earlier_input() {
    let expr = parse("0; [@2,@1]").unwrap();
    let mut session = Session::new(&expr, &["", ""], &[]).unwrap();
    let fields = &[b"a".as_slice(), b"9223372036854775808"];
    let error = session
        .eval_fields_with_parser(
            fields,
            1,
            "",
            |i, text| {
                if i == 1 {
                    Ok(Value::Text("a".repeat(1_000_000).into()))
                } else {
                    Value::parse_field(text)
                }
            },
            &mut |_, _| unreachable!(),
        )
        .unwrap_err();
    assert_eq!((error.kind, error.span), (Kind::Overflow, 4..6));
}
