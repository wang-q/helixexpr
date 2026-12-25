use helixexpr::{Kind, LimitReason, Value, WorkBudget, embed::Source, parse};

#[test]
fn shared_work_keeps_each_programs_source_and_locals() {
    let body = r#"len(fmt("%(:600000)",0))"#;
    let init = parse(body)
        .unwrap()
        .with_source_id("init")
        .bind(&[])
        .unwrap();
    let text = format!("@宽 + {body}");
    let main = parse(&text)
        .unwrap()
        .with_source_id("main")
        .bind(&["宽"])
        .unwrap();
    for (init, main) in [(&init, &main), (&init.optimized(), &main.optimized())] {
        let mut work = WorkBudget::default();
        let a = init
            .eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
            .unwrap()
            .unwrap();
        assert_eq!(a, Value::Int(600000));
        let err = main
            .eval_bindings_in(
                std::slice::from_ref(&a),
                &mut |_, _| unreachable!(),
                &mut work,
            )
            .unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(err.source_id.as_deref(), Some("main"));
        assert_eq!(&text[err.error.span], "fmt");
        assert!(err.frames.is_empty());
        assert_eq!(main.eval(&[a]).unwrap(), Some(Value::Int(1200000)));
    }
}

#[test]
fn failed_calls_still_charge_work_and_segments_stop_at_first_error() {
    let first = parse("range(600000); int('bad')")
        .unwrap()
        .bind(&[])
        .unwrap();
    let text = "tap(1) as @x;range(600000)";
    let split = text.find(';').unwrap() + 1;
    let p = Source::new(text)
        .sequence_with(&[0..split, split..text.len()], |name| {
            (name == "tap").then_some(1..=1)
        })
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut work = WorkBudget::default();
    let err = first
        .eval_segments_in(&[], &mut |_, _| unreachable!(), &mut work, |_| panic!())
        .unwrap_err();
    assert_eq!(err.error.kind, Kind::Type);
    let mut calls = 0;
    let mut parts = 0;
    let err = p
        .eval_segments_in(
            &[],
            &mut |_, v| {
                calls += 1;
                Ok(v[0].clone())
            },
            &mut work,
            |_| parts += 1,
        )
        .unwrap_err();
    assert_eq!((calls, parts), (1, 1));
    assert_eq!(err.limit_reason, Some(LimitReason::Work));
    assert_eq!(&text[err.error.span], "range");
}
