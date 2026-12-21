use helixexpr::{Kind, LimitReason, Session, Value::*, parse, parse_with_functions};

#[test]
fn cloned_values_and_closure_captures_keep_the_same_storage() {
    let s = Text("中😀".into());
    let input = List([s.clone()].into());
    let Text(original_text) = &s else {
        unreachable!()
    };
    let List(original_items) = &input else {
        unreachable!()
    };
    let p = parse("x=>@data").unwrap().bind(&["data"]).unwrap();
    let args = [input.clone()];
    for q in [&p, &p.optimized()] {
        let closure = q.capture(&args).unwrap();
        let Some(Lambda(f)) = q.eval(&args).unwrap() else {
            panic!("expected function")
        };
        for v in [
            input.clone(),
            closure.call(Null).unwrap(),
            f.call(vec![Null]).unwrap(),
        ] {
            let List(items) = v else {
                panic!("expected list")
            };
            assert_eq!(items.as_ptr(), original_items.as_ptr());
            let Text(text) = &items[0] else {
                panic!("expected text")
            };
            assert_eq!(text.as_ptr(), original_text.as_ptr());
        }
    }
}

#[test]
fn literals_and_host_arguments_share_text_across_calls_and_results() {
    let e =
        parse_with_functions(r#"map([1,2],i=>echo("中😀"))"#, &[("echo", 1)]).unwrap();
    let p = e.bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let mut copies = Vec::new();
        let result = q
            .eval_with(&[], &mut |_, args| {
                let Text(text) = &args[0] else {
                    panic!("expected text")
                };
                copies.push(text.clone());
                Ok(args[0].clone())
            })
            .unwrap();
        let Some(List(items)) = result else {
            panic!("expected list")
        };
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0].as_ptr(), copies[1].as_ptr());
        for value in items.iter() {
            let Text(text) = value else {
                panic!("expected text")
            };
            assert_eq!(text.as_ptr(), copies[0].as_ptr());
        }
    }
}

#[test]
fn shared_values_still_count_at_every_retained_position() {
    let source = r#"fmt("%(:500000)",0) as @s; if(@1,[@s,@s],[@s]) as @__v; @__v"#;
    let e = parse(source).unwrap();
    let session = || Session::new(&e, &["duplicate"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        let Some(List(first)) = s.eval("", &[Bool(false)], 1, "").unwrap() else {
            panic!()
        };
        let List(retained) = s.get("__v").unwrap() else {
            panic!()
        };
        assert_eq!(first.as_ptr(), retained.as_ptr());
        let err = s.eval_detailed("", &[Bool(true)], 2, "").unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(&source[err.error.span], "@__v");
        assert_eq!(err.limit_reason, Some(LimitReason::Retained));
        let List(retained) = s.get("__v").unwrap() else {
            panic!()
        };
        assert_eq!(first.as_ptr(), retained.as_ptr());
        assert!(s.eval("", &[Bool(false)], 3, "").is_ok());
    }
}

#[test]
fn retained_values_are_inputs_only_once() {
    let e = parse("len(@__s) + len(@1)").unwrap();
    let text = Text("a".repeat(600_000).into());
    let session = || Session::new(&e, &["x"], &[("__s", text.clone())]).unwrap();
    for mut s in [session(), session().optimized()] {
        for i in 1..=2 {
            assert_eq!(
                s.eval("", std::slice::from_ref(&text), i, ""),
                Ok(Some(Int(1_200_000)))
            );
        }
        // Reading the seed is cheap; admitting an oversized external field is not.
        let err = s
            .eval_detailed("", &[Text("b".repeat(1_000_000).into())], 3, "")
            .unwrap_err();
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(err.error.span, 10..11);
        s.rebind(&["y"]).unwrap();
        assert_eq!(s.eval("", &[Null], 4, ""), Ok(Some(Int(600_000))));
    }
}

#[test]
fn logical_sizes_saturate_even_when_the_expression_graph_stays_small() {
    let code = "reduce(range(80),1,(a,x)=>[@a,@a])";
    let p = parse(code).unwrap().bind(&[]).unwrap();
    let input = parse("len(@v)").unwrap().bind(&["v"]).unwrap();
    for q in [&p, &p.optimized()] {
        let Some(List(items)) = q.eval(&[]).unwrap() else {
            panic!("expected list")
        };
        assert_eq!(items.len(), 2);
        let (List(left), List(right)) = (&items[0], &items[1]) else {
            panic!()
        };
        assert_eq!(left.as_ptr(), right.as_ptr());
        let result = List(items);
        assert_eq!(result.expression_text(), Err(Kind::Limit));
        let err = input
            .eval_detailed(std::slice::from_ref(&result))
            .unwrap_err();
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(err.error.span, 0..3);
        let s = Session::new(&parse("@__v").unwrap(), &[], &[("__v", result)]);
        assert!(
            matches!(s, Err(helixexpr::Error {kind: Kind::Limit, span}) if span == (0..4))
        );
    }
}

#[test]
fn a_mutable_copy_changes_only_its_own_slots() {
    use helixexpr::{SharedList, SharedText};
    let text = SharedText::from("a中😀");
    assert_eq!(text.len(), 8);
    assert_eq!(text.char_len(), 3);
    let items: SharedList = [Text(text.clone()), Int(2)].into_iter().collect();
    let mut copy = items.clone().into_vec();
    copy[1] = Null;
    assert_eq!(items.as_slice()[1], Int(2));
    let Text(first) = &copy[0] else { panic!() };
    assert_eq!(first.as_ptr(), text.as_ptr());
    let ptr = items.as_ptr();
    let owned = items.into_vec();
    assert_eq!(owned.as_ptr(), ptr);
}

#[test]
fn comparing_shared_lists_keeps_rust_equality_and_key_order_distinct() {
    use std::cmp::Ordering::*;
    // More than a million logical elements in only twenty arrays.
    let tree = |v: helixexpr::Value| (0..20).fold(v, |v, _| List([v.clone(), v].into()));
    let a = tree(Int(1));
    let b = tree(Int(1));
    assert!(a == b);
    assert_eq!(a.compare(&b), Some(Equal));
    let float = tree(Float(1.0));
    assert!(a != float);
    assert_eq!(a.compare(&float), Some(Equal));
    let nan = tree(Float(f64::NAN));
    assert!(nan != nan.clone());
    assert_eq!(nan.compare(&nan), Some(Equal));

    // Equal subtrees may repeat before the first difference.
    let left = List([a.clone(), a, Int(1)].into());
    let right = List([b.clone(), b, Int(2)].into());
    assert!(left != right);
    assert_eq!(left.compare(&right), Some(Less));
    assert_eq!(right.compare(&left), Some(Greater));
    let function = parse("x=>@x")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    assert_eq!(left.compare(&List([Null, tree(function)].into())), None);
}

#[test]
fn repeated_text_comparisons_distinguish_both_sides() {
    use std::cmp::Ordering::*;
    let a = Text("x".repeat(500_000).into());
    let b = Text("x".repeat(500_000).into());
    let c = Text(format!("{}y", "x".repeat(499_999)).into());
    let left = List([a.clone(), a.clone(), a].into());
    let same = List([b.clone(), b.clone(), b.clone()].into());
    let right = List([b.clone(), b, c].into());
    assert!(left == same);
    assert_eq!(left.compare(&same), Some(Equal));
    assert!(left != right);
    assert_eq!(left.compare(&right), Some(Less));
    assert_eq!(right.compare(&left), Some(Greater));
}

#[test]
fn shared_text_formats_like_a_string() {
    let label = helixexpr::SharedText::from("中😀x");
    assert_eq!(format!("{label:>4.2}"), "  中😀");
    assert_eq!(format!("{label:?}"), r#""中😀x""#);
}

#[test]
fn arrays_and_closures_share_one_depth_limit() {
    let p = parse("x=>@v").unwrap().bind(&["v"]).unwrap();
    for p in [&p, &p.optimized()] {
        let shallow = (0..95).fold(Null, |v, _| List([v].into()));
        let Some(Lambda(f)) = p.eval(std::slice::from_ref(&shallow)).unwrap() else {
            panic!()
        };
        let too_deep = [List([shallow].into())];
        let err = p.eval_detailed(&too_deep).unwrap_err();
        assert_eq!(err.error.span, 3..5);
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Depth));
        assert!(matches!(p.capture(&too_deep), Err(e) if e == err.error));
        let wrap = parse("[@f]").unwrap().bind(&["f"]).unwrap();
        let e = wrap.eval_detailed(&[Lambda(f)]).unwrap_err();
        assert_eq!(e.error.span, 0..1);
        assert_eq!(e.error.kind, Kind::Limit);
        assert_eq!(e.limit_reason, Some(LimitReason::Depth));
    }
}

#[test]
fn rust_concat_checks_the_depth_of_the_new_array() {
    let empty = List([].into());
    let at_limit = (0..96).fold(Null, |v, _| List([v].into()));
    assert_eq!(at_limit.concat(&empty), Ok(at_limit.clone()));
    let over = List([at_limit].into());
    assert_eq!(empty.concat(&over), Err(Kind::Limit));
    assert_eq!(over.concat(&empty), Err(Kind::Limit));
}
