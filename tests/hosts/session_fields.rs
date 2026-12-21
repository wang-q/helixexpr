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
