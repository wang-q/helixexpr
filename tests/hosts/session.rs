use helixexpr::{Kind, Session, Value::*, parse, parse_with_functions};

#[test]
fn terminated_program_commits_only_successful_rows_including_the_last_binding() {
    let source = "default(@__sum,0)+@v as @__sum; int(@raw) as @__last;";
    let e = parse(source).unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&e, &["v", "raw"], &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        assert_eq!(s.eval_fields(&[b"2", b"7"], 1, "a"), Ok(None));
        assert_eq!(s.get("__sum"), Some(&Int(2)));
        assert_eq!(s.get("__last"), Some(&Int(7)));
        let err = s.eval_fields(&[b"9", b"bad"], 2, "a").unwrap_err();
        let start = source.find("int").unwrap();
        assert_eq!((err.kind, err.span), (Kind::Type, start..start + 3));
        assert_eq!(s.get("__sum"), Some(&Int(2)));
        assert_eq!(s.get("__last"), Some(&Int(7)));
        s.rebind(&["raw", "v"]).unwrap();
        assert_eq!(s.eval_detailed("4\t3", &[Int(4), Int(3)], 2, "b"), Ok(None));
        assert_eq!(s.get("__sum"), Some(&Int(5)));
        assert_eq!(s.get("__last"), Some(&Int(4)));
    }
}

#[test]
fn binding_inside_the_result_list_is_local_to_the_row() {
    let expr = parse("[@__x,@1 as @__x]").unwrap();
    let session = || Session::new(&expr, &["v"], &[("__x", Int(0))]).unwrap();
    for mut s in [session(), session().optimized()] {
        for (line, field, n) in [(1, b"7", 7), (2, b"8", 8)] {
            assert_eq!(
                s.eval_fields(&[field], line, "f"),
                Ok(Some(List([Int(0), Int(n)].into())))
            );
            assert_eq!(s.get("__x"), Some(&Int(0)));
        }
    }
}

#[test]
fn sharing_a_value_is_cheap_but_scanning_it_can_roll_back_a_row() {
    let source = format!(
        r#""{}" as @s; @1 as @__last; len(map(range(0,@1),i=>if(@2,str:wordcount(@s),@s)))"#,
        "a".repeat(1000)
    );
    let at = source.find("str:wordcount").unwrap();
    let expr = parse(&source).unwrap();
    let session = || Session::new(&expr, &["count", "scan"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval_fields(&[b"1002", b"0"], 1, "f"), Ok(Some(Int(1002))));
        let err = s.eval_fields(&[b"1001", b"1"], 2, "f").unwrap_err();
        assert_eq!(
            (err.kind, err.span),
            (Kind::Limit, at..at + "str:wordcount".len())
        );
        assert_eq!(s.get("__last"), Some(&Int(1002)));
        assert_eq!(s.eval_fields(&[b"2", b"1"], 3, "f"), Ok(Some(Int(2))));
        assert_eq!(s.get("__last"), Some(&Int(2)));
    }
}

#[test]
fn commit_last_bindings_only_after_success() {
    let e = parse("default(@__sum,0)+@v as @__sum; @__sum+1 as @__sum; default(@__n,0)+1 as @__n; if(@v<0,int('bad'),@__sum/@__n)").unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&e, &["v"], &[("__sum", Int(4))]).unwrap();
        if optimized {
            s = s.optimized();
        }
        assert_eq!(s.eval("5", &[Int(5)], 1, "a"), Ok(Some(Float(10.0))));
        assert_eq!(
            s.eval("-1", &[Int(-1)], 2, "a").unwrap_err().kind,
            Kind::Type
        );
        assert_eq!(s.get("__sum"), Some(&Int(10)));
        assert_eq!(s.get("__n"), Some(&Int(1)));
        assert_eq!(s.eval("3", &[Int(3)], 3, "a"), Ok(Some(Float(7.0))));
        s.reset();
        assert_eq!(s.get("__sum"), Some(&Int(4)));
        assert_eq!(s.get("__n"), Some(&Null));
    }
}

#[test]
fn rebind_headers_atomically_and_keep_stream_state() {
    let e = parse("default(@__sum,0)+@v as @__sum; [@__sum,@__index,@__file,@0,@1]")
        .unwrap();
    let mut s = Session::new(&e, &["v", "id"], &[]).unwrap();
    s.eval("1\tx", &[Int(1), Null], 1, "a").unwrap();
    assert_eq!(s.rebind(&["id"]).unwrap_err().kind, Kind::UnknownName);
    s.rebind(&["v", "__sum"]).unwrap();
    s.eval("2\tx", &[Int(2), Null], 2, "a").unwrap();
    s.rebind(&["id", "v"]).unwrap();
    assert_eq!(
        s.eval("3\t4", &[Int(3), Int(4)], 3, "b"),
        Ok(Some(List(
            [
                Int(7),
                Int(3),
                Text("b".into()),
                Text("3\t4".into()),
                Int(3)
            ]
            .into()
        )))
    );
    assert_eq!(s.eval("", &[], 4, "b").unwrap_err().kind, Kind::Arity);
    assert_eq!(s.get("__sum"), Some(&Int(7)));
}

#[test]
fn reserved_names_and_nested_targets() {
    for source in ["1 as @__index", "if(true,1 as @__file,0)"] {
        let e = parse(source).unwrap();
        let err = Session::new(&e, &[], &[]).err().unwrap();
        assert_eq!(err.kind, Kind::Duplicate);
        assert!(source[err.span].starts_with("@__"));
    }
    let e=parse("1 as @n; map([1], x => @x as @__local); if(true,1 as @__branch,0); [2 as @__nested]").unwrap();
    let mut s = Session::new(&e, &[], &[]).unwrap();
    s.eval("", &[], 1, "a").unwrap();
    for name in ["n", "__local", "__branch", "__nested"] {
        assert_eq!(s.get(name), None);
    }
}

#[test]
fn outputs_do_not_control_commit() {
    let e = parse_with_functions("default(@__n,0)+1 as @__n; emit(@1)", &[("emit", 1)])
        .unwrap();
    let mut s = Session::new(&e, &["v"], &[]).unwrap();
    let mut calls = 0;
    let mut host = |_: &str, args: &[helixexpr::Value]| {
        calls += 1;
        if args[0] == Int(0) {
            Err(Kind::Io)
        } else {
            Ok(args[0].clone())
        }
    };
    for v in [Null, Bool(false), Float(f64::INFINITY), Float(f64::NAN)] {
        s.eval_with("", &[v], 1, "a", &mut host).unwrap();
    }
    assert_eq!(
        s.eval_with("", &[Int(0)], 1, "a", &mut host)
            .unwrap_err()
            .kind,
        Kind::Io
    );
    assert_eq!(calls, 5);
    assert_eq!(s.get("__n"), Some(&Int(4)));
    assert_eq!(
        Session::new(&e, &["v"], &[]).unwrap().get("__n"),
        Some(&Null)
    );
}

#[test]
fn targets_survive_references_to_earlier_lambda_nodes() {
    let e = parse("(x => @x) as @f; 5 as @__sum; @f; @__sum").unwrap();
    let mut s = Session::new(&e, &[], &[]).unwrap();
    assert_eq!(s.eval("", &[], 1, "a"), Ok(Some(Int(5))));
    assert_eq!(s.get("__sum"), Some(&Int(5)));
}

#[test]
fn seed_validation_and_read_only_inputs() {
    let e = parse("@__seed").unwrap();
    for (name, kind) in [("seed", Kind::UnknownName), ("__index", Kind::Duplicate)] {
        assert_eq!(
            Session::new(&e, &[], &[(name, Null)]).err().unwrap().kind,
            kind
        );
    }
    let mut s = Session::new(&e, &[], &[("__seed", Int(9))]).unwrap();
    assert_eq!(s.eval("", &[], 1, "a"), Ok(Some(Int(9))));
}

#[test]
fn fixed_seeds_and_writes_share_the_same_retention_limit() {
    use helixexpr::{Error, LimitReason};

    let source = "@first as @__a; @last as @__z; @__a";
    let expr = parse(source).unwrap().with_source_id("retention");
    // Each text costs one unit plus its bytes, leaving two units for writes.
    let seed = Text("中".repeat(166_666).into());
    let initial = [
        ("__m", seed.clone()),
        ("__n", seed.clone()),
        ("__z", Int(0)),
    ];
    for optimized in [false, true] {
        let mut s = Session::new(&expr, &["first", "last"], &initial).unwrap();
        if optimized {
            s = s.optimized();
        }
        assert_eq!(s.eval("", &[Int(1), Int(2)], 1, "a"), Ok(Some(Int(1))));
        let at = source.rfind("@__a").unwrap();
        let error = s
            .eval_detailed("", &[Int(3), Text("x".into())], 2, "a")
            .unwrap_err();
        assert_eq!(
            error.error,
            Error {
                kind: Kind::Limit,
                span: at..source.len()
            }
        );
        assert_eq!(error.limit_reason, Some(LimitReason::Retained));
        assert_eq!(error.source_id.as_deref(), Some("retention"));
        assert_eq!(s.get("__a"), Some(&Int(1)));
        assert_eq!(s.get("__z"), Some(&Int(2)));
        assert_eq!(s.get("__m"), Some(&seed));
        assert_eq!(s.get("__n"), Some(&seed));
        s.rebind(&["last", "first"]).unwrap();
        assert_eq!(s.eval("", &[Int(5), Int(4)], 3, "b"), Ok(Some(Int(4))));
        s.reset();
        assert_eq!(s.get("__a"), Some(&Null));
        assert_eq!(s.get("__z"), Some(&Int(0)));
        assert_eq!(s.eval("", &[Int(7), Int(6)], 1, "c"), Ok(Some(Int(6))));
    }
}

#[test]
fn a_read_only_session_can_use_the_full_retention_limit_at_creation() {
    let expression = parse("1").unwrap();
    let seed = Text("a".repeat(999_999).into());
    let mut s = Session::new(&expression, &[], &[("__full", seed.clone())]).unwrap();
    assert_eq!(s.eval("", &[], 1, "a"), Ok(Some(Int(1))));
    assert_eq!(s.get("__full"), Some(&seed));
    let error = Session::new(&expression, &[], &[("__full", seed), ("__extra", Null)])
        .err()
        .unwrap();
    assert_eq!((error.kind, error.span), (Kind::Limit, 0..1));
}

#[test]
fn closures_read_the_binding_visible_at_definition() {
    let expr =
        parse("(x=>@x+@__sum) as @f; @__sum+20 as @__sum; [@f(1),@__sum]").unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&expr, &[], &[("__sum", Int(100))]).unwrap();
        if optimized {
            s = s.optimized();
        }
        for (i, old) in [(1, 100), (2, 120)] {
            assert_eq!(
                s.eval("", &[], i, "a"),
                Ok(Some(List([Int(old + 1), Int(old + 20)].into())))
            );
            assert_eq!(s.get("__sum"), Some(&Int(old + 20)));
        }
    }
}

#[test]
fn escaped_row_functions_keep_their_values_after_retries_and_rebinds() {
    let e =
        parse("@name as @local; default(@__n,0)+int(@n) as @__n; () => [@local,@__n]")
            .unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&e, &["name", "n"], &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        let Some(Lambda(first)) = s.eval_fields(&[b"first", b"2"], 1, "a").unwrap()
        else {
            panic!("expected function");
        };
        assert_eq!(
            s.eval_fields(&[b"discard", b"bad"], 2, "a")
                .unwrap_err()
                .kind,
            Kind::Type,
        );
        assert_eq!(s.get("__n"), Some(&Int(2)));
        s.rebind(&["n", "name"]).unwrap();
        let Some(Lambda(next)) = s.eval_fields(&[b"5", b"next"], 2, "b").unwrap() else {
            panic!("expected function");
        };
        s.reset();
        assert_eq!(s.get("__n"), Some(&Null));
        for (f, text, sum) in [(first, "first", 2), (next, "next", 7)] {
            assert_eq!(
                f.call(vec![]),
                Ok(List([Text(text.into()), Int(sum)].into()))
            );
        }
    }
}

#[test]
fn once_has_no_row_metadata_and_no_state_leak() {
    let source =
        parse("default(@__sum,0)+1 as @__sum; [@__sum,@0,@__file,@__index]").unwrap();
    for _ in 0..2 {
        assert_eq!(
            Session::eval_once_with(&source, &mut |_, _| unreachable!()).unwrap(),
            Some(List([Int(1), Text("".into()), Null, Null].into()))
        );
    }
    let missing = parse("1 + @__missing").unwrap();
    let err = Session::eval_once_with(&missing, &mut |_, _| unreachable!()).unwrap_err();
    assert_eq!(err.kind, Kind::UnknownName);
    assert_eq!(err.span, 4..14);
}

#[test]
fn quoted_columns_rebind_without_capturing_stream_state() {
    let source =
        r#"default(@__sum,0)+1 as @__sum; [@"__sum",@__sum,@"__index",@__index]"#;
    let e = parse(source).unwrap();
    for optimized in [false, true] {
        let mut s = Session::new(&e, &["__index", "__sum"], &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        assert_eq!(
            s.eval_fields(&[b"41", b"42"], 1, "a"),
            Ok(Some(List([Int(42), Int(1), Int(41), Int(1)].into())))
        );
        let error = s.rebind(&["__index"]).unwrap_err();
        assert_eq!(error.kind, Kind::UnknownName);
        assert_eq!(&source[error.span], r#"@"__sum""#);
        s.rebind(&["__sum", "__index"]).unwrap();
        assert_eq!(
            s.eval_fields(&[b"43", b"44"], 2, "b"),
            Ok(Some(List([Int(43), Int(2), Int(44), Int(2)].into())))
        );
    }
}

#[test]
fn empty_name_requires_a_label() {
    let e = helixexpr::eval_row("@''", &["42"], None).unwrap_err();
    assert_eq!(e.kind, Kind::UnknownName);
    assert_eq!(e.span, 0..3);
    assert_eq!(
        helixexpr::eval_row("@''", &["42"], Some(&[""])),
        Ok(Some(Int(42)))
    );
}

#[test]
fn rebind_anonymous_fields_and_keep_state() {
    let source = "default(@__sum,0)+@2 as @__sum; [@'',@__sum,@__index,@__file]";
    let e = parse(source).unwrap();
    for optimized in [false, true] {
        let mut s = Session::new_with_width(&e, &[""], 2, &[]).unwrap();
        if optimized {
            s = s.optimized();
        }
        assert_eq!(
            s.eval_fields(&[b"3", b"5"], 1, "a"),
            Ok(Some(List(
                [Int(3), Int(5), Int(1), Text("a".into())].into()
            )))
        );
        let err = s.rebind_with_width(&["x", "y", ""], 2).unwrap_err();
        assert_eq!(err.kind, Kind::UnknownName);
        assert_eq!(&source[err.span], "@''");
        assert_eq!(
            s.eval_fields(&[b"4", b"1"], 2, "b"),
            Ok(Some(List(
                [Int(4), Int(6), Int(2), Text("b".into())].into()
            )))
        );
        s.rebind_with_width(&["x", ""], 3).unwrap();
        assert_eq!(
            s.eval_fields(&[b"4", b"7", b"8"], 3, "c"),
            Ok(Some(List(
                [Int(7), Int(13), Int(3), Text("c".into())].into()
            )))
        );
    }
}

#[test_case::test_case(usize::MAX; "adding the stream inputs overflows")]
#[test_case::test_case(usize::MAX - 3; "the physical slots cannot fit in a slice")]
#[test_case::test_case(isize::MAX as usize; "extras take the layout past isize max")]
fn unrepresentable_width_is_an_error(width: usize) {
    let e = parse("1").unwrap();
    let mut s = Session::new(&e, &[], &[]).unwrap();
    let err = s.rebind_with_width(&[], width).unwrap_err();
    assert_eq!((err.kind, err.span), (Kind::Limit, 0..1));
    assert_eq!(s.eval_fields(&[], 1, ""), Ok(Some(Int(1))));
    let missing = parse("@missing").unwrap();
    let err = Session::new_with_width(&missing, &[], width, &[])
        .err()
        .unwrap();
    assert_eq!((err.kind, err.span), (Kind::Limit, 0..8));
}

#[test_case::test_case("len(map(range(0,1000),x=>@x))", false; "direct")]
#[test_case::test_case("(x=>@x) as @f; len(map(range(0,1000),@f))", false; "static alias")]
#[test_case::test_case("if(@1>0,x=>@x,x=>@x) as @f; len(map(range(0,1000),@f))", true; "stored")]
fn only_stored_calls_charge_the_full_definition_layout(source: &str, stored: bool) {
    let expr = parse(source).unwrap();
    for optimized in [false, true] {
        let mut session = Session::new_with_width(&expr, &[], 2, &[]).unwrap();
        if optimized {
            session = session.optimized();
        }
        for width in [2, 1024, 2] {
            session.rebind_with_width(&[], width).unwrap();
            let mut fields = vec![Int(7); width];
            fields[0] = Int(42);
            let result = session.eval("", &fields, 1, "");
            if stored && width == 1024 {
                let error = result.unwrap_err();
                assert_eq!((error.kind, error.span), (Kind::Limit, 11..13));
            } else {
                assert_eq!(result, Ok(Some(Int(1000))));
            }
        }
    }
}

#[test]
fn closures_keep_their_own_layout_when_two_input_references_stop_aliasing() {
    let e = parse("x=>[@x,@name,@1]").unwrap();
    for optimized in [false, true] {
        let mut session = Session::new(&e, &["name", "other"], &[]).unwrap();
        if optimized {
            session = session.optimized();
        }
        let mut capture = |names: &[&str], a, b| {
            session.rebind(names).unwrap();
            let Some(Lambda(f)) = session.eval("", &[a, b], 1, "").unwrap() else {
                unreachable!()
            };
            f
        };
        let first = capture(&["name", "other"], Int(1), Int(2));
        let second = capture(&["other", "name"], Int(3), Int(4));
        let third = capture(&["name", "name"], Null, Int(5));
        for (f, a, b) in [
            (first, Int(1), Int(1)),
            (second, Int(4), Int(3)),
            (third, Null, Null),
        ] {
            assert_eq!(f.call(vec![Int(9)]), Ok(List([Int(9), a, b].into())));
        }
    }
}

#[test]
fn destructured_targets_commit_together_after_the_last_step() {
    let source = "[default(@__sum,0)+@1, default(@__n,0)+1] as [@__sum,@__n]; int(@2); [@__sum,@__n]";
    let expr = parse(source).unwrap();
    let session = || Session::new(&expr, &["price", "valid"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(
            s.eval_fields(&[b"10", b"1"], 1, "a"),
            Ok(Some(List([Int(10), Int(1)].into())))
        );
        let error = s.eval_fields(&[b"20", b"bad"], 2, "a").unwrap_err();
        let start = source.find("int").unwrap();
        assert_eq!((error.kind, error.span), (Kind::Type, start..start + 3));
        assert_eq!(s.get("__sum"), Some(&Int(10)));
        assert_eq!(s.get("__n"), Some(&Int(1)));
        assert_eq!(
            s.eval_fields(&[b"30", b"1"], 3, "a"),
            Ok(Some(List([Int(40), Int(2)].into())))
        );
    }
}

#[test]
fn a_bad_list_width_rolls_back_earlier_statements_and_allows_retry() {
    let source = "default(@__n,0)+1 as @__n; @pair as [@__low,@__high]";
    let expr = parse(source).unwrap();
    let session = || Session::new(&expr, &["pair"], &[]).unwrap();
    let start = source.find('[').unwrap();
    for mut s in [session(), session().optimized()] {
        let initial = List([Int(1), Int(7)].into());
        assert_eq!(
            s.eval("", std::slice::from_ref(&initial), 1, "a"),
            Ok(Some(initial))
        );
        let err = s.eval("", &[List([Int(2)].into())], 2, "a").unwrap_err();
        assert_eq!((err.kind, err.span), (Kind::Type, start..source.len()));
        assert_eq!(s.get("__n"), Some(&Int(1)));
        assert_eq!(s.get("__low"), Some(&Int(1)));
        assert_eq!(s.get("__high"), Some(&Int(7)));
        let retry = List([Int(2), Int(8)].into());
        assert_eq!(
            s.eval("", std::slice::from_ref(&retry), 2, "a"),
            Ok(Some(retry))
        );
        assert_eq!(s.get("__n"), Some(&Int(2)));
        assert_eq!(s.get("__low"), Some(&Int(2)));
        assert_eq!(s.get("__high"), Some(&Int(8)));
    }
}

#[test]
fn mixed_targets_export_only_the_last_outer_binding_of_each_name() {
    let source =
        "1 as @__b; [2,3,4] as [@__a,@x,@__b]; 5 as @__a; [6,7] as [@__c,@__b] | sum();";
    let expr = parse(source).unwrap();
    let session = || Session::new(&expr, &[], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval_fields(&[], 1, "a"), Ok(None));
        assert_eq!(s.get("__a"), Some(&Int(5)));
        assert_eq!(s.get("__b"), Some(&Int(4)));
        assert_eq!(s.get("__c"), None);
        assert_eq!(s.get("x"), None);
    }
}

#[test_case::test_case("[1,2] as [@x,@__index]", 13..21; "outer index")]
#[test_case::test_case("[1,2] as [@x,@__file] | sum()", 13..20; "nested file")]
fn reserved_list_target_points_to_the_name(source: &str, span: std::ops::Range<usize>) {
    let expr = parse(source).unwrap();
    let err = Session::new(&expr, &[], &[]).err().unwrap();
    assert_eq!((err.kind, err.span), (Kind::Duplicate, span));
}

#[test]
fn over_capacity_rolls_back_all_destructured_targets_across_rebinds() {
    let source = "[@first,@last] as [@__a,@__z]; @__a";
    let expr = parse(source).unwrap();
    let seed = Text("中".repeat(166_666).into());
    let initial = [("__m", seed.clone()), ("__n", seed), ("__z", Int(0))];
    let session = || Session::new(&expr, &["first", "last"], &initial).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval("", &[Int(1), Int(2)], 1, "a"), Ok(Some(Int(1))));
        let e = s
            .eval_detailed("", &[Int(3), Text("x".into())], 2, "a")
            .unwrap_err();
        assert_eq!(e.error.kind, Kind::Limit);
        assert_eq!(e.error.span, source.rfind("@__a").unwrap()..source.len());
        assert_eq!(e.limit_reason, Some(helixexpr::LimitReason::Retained));
        assert_eq!(s.get("__a"), Some(&Int(1)));
        assert_eq!(s.get("__z"), Some(&Int(2)));
        s.rebind(&["last", "first"]).unwrap();
        assert_eq!(s.eval("", &[Int(5), Int(4)], 3, "b"), Ok(Some(Int(4))));
        assert_eq!(s.get("__z"), Some(&Int(5)));
        s.reset();
        assert_eq!(s.get("__a"), Some(&Null));
        assert_eq!(s.get("__z"), Some(&Int(0)));
    }
}

#[test]
fn a_saved_default_keeps_its_row_across_rebinding_and_failed_calls() {
    let source = "default(@__f,(x,step=int(@v))=>@x+@step) as @__f;
        @__index as @__last;
        if(@override,@__f(10,step=int(@v)),@__f(10))";
    let expression = parse(source).unwrap();
    let session = || Session::new(&expression, &["v", "override"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval_fields(&[b"3", b"0"], 1, "a"), Ok(Some(Int(13))));
        s.rebind(&["override", "v"]).unwrap();
        assert_eq!(s.eval_fields(&[b"0", b"8"], 2, "b"), Ok(Some(Int(13))));
        let error = s.eval_fields(&[b"1", b"bad"], 3, "b").unwrap_err();
        let at = source.rfind("int").unwrap();
        assert_eq!((error.kind, error.span), (Kind::Type, at..at + 3));
        assert_eq!(s.get("__last"), Some(&Int(2)));
        assert_eq!(s.eval_fields(&[b"1", b"8"], 3, "b"), Ok(Some(Int(18))));
        assert_eq!(s.eval_fields(&[b"0", b"9"], 4, "b"), Ok(Some(Int(13))));
    }
}
