use helixexpr::{
    Kind, LimitReason, Session, Value, Value::*, parse, parse_with_functions,
};
use test_case::test_case;

// CEL-Rust context.rs tests whether a borrowed string survives composite
// expressions. Check both shared types for operations that select an input.
#[test_case("if(@flag,@v,null)"; "conditional")]
#[test_case("default(null,@v)"; "default")]
#[test_case("item([0,@v],1)"; "array item")]
#[test_case("[['key',@v]]:key"; "field access")]
#[test_case("lookup([['key',@v]],'key')"; "lookup")]
#[test_case("first(map([@v],x=>@x))"; "callback parameter")]
#[test_case("first(map([1],x=>@v))"; "callback capture")]
#[test_case("[0,@v] as [@x,@y]; @y"; "destructured target")]
#[test_case("first(map([[@v,0]],[x,y]=>@x))"; "destructured callback")]
#[test_case("first(map(zip([0],[@v]),[x,y]=>()=>@y))()"; "capture from zipped row")]
#[test_case("first(map(window([@v,0],2),[x,y]=>@x))"; "parameter from window")]
#[test_case("first([x=>@v])(0)"; "dynamic closure")]
#[test_case("@v | if(@flag,_,null)"; "pipe placeholder")]
fn reusing_a_value_preserves_its_storage_through_composite_expressions(source: &str) {
    let plain = parse(source).unwrap().bind(&["flag", "v"]).unwrap();
    let optimized = plain.optimized();
    let string = Text("输入🧭".into());
    let array = List([Int(9), string.clone()].into());
    for value in [string, array] {
        let args = [Bool(true), value.clone()];
        for q in [&plain, &optimized] {
            let actual = q.eval(&args).unwrap().expect(source);
            assert_eq!(actual, value, "{source}");
            assert!(same_storage(&value, &actual), "{source} copied {value:?}");
        }
    }
}

fn same_storage(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Text(a), Text(b)) => std::ptr::eq(a.as_str(), b.as_str()),
        (List(a), List(b)) => a.as_ptr() == b.as_ptr(),
        _ => false,
    }
}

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
    let e = parse("str:len(@__s) + str:len(default(@1,''))").unwrap();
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
        assert_eq!(err.error.span, 14..15);
        s.rebind(&["y"]).unwrap();
        assert_eq!(s.eval("", &[Null], 4, ""), Ok(Some(Int(600_000))));
    }
}

#[test]
fn expression_text_counts_escaped_bytes_and_starts_fresh_after_failure() {
    use helixexpr::Value;
    // Each control character produces six bytes. Quotes and brackets add four.
    let payload = "\u{1b}".repeat(166_666);
    let fits = List([Text(payload.clone().into())].into());
    let over = List([Text(format!("{payload}x").into())].into());
    assert_eq!(Value::EXPRESSION_TEXT_LIMIT, 1_000_000);
    for _ in 0..2 {
        assert!(matches!(over.expression_text(), Err(Kind::Limit)));
        let text = fits.expression_text().unwrap();
        assert_eq!(text.len(), Value::EXPRESSION_TEXT_LIMIT);
        assert!(text.starts_with(r#"["\u001b"#));
        assert!(text.ends_with(r#"\u001b"]"#));
    }
}

#[test]
fn logical_sizes_saturate_even_when_the_expression_graph_stays_small() {
    let code = "reduce(range(0,80),1,(a,x)=>[@a,@a])";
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

#[test]
fn consuming_a_shared_list_preserves_the_other_reader_and_its_text() {
    use helixexpr::{SharedList, SharedText, Value};
    let text = SharedText::from("e\u{301}\0中");
    let items: SharedList = [Text(text.clone()), Null, Int(5)].into();
    let view: &[Value] = items.as_ref();
    let raw: &str = text.as_ref();
    assert_eq!(raw, "e\u{301}\0中");
    assert_eq!(text.char_len(), 4);
    let mut owned = items.clone().into_iter();
    assert_eq!(owned.next_back(), Some(Int(5)));
    let Some(Text(head)) = owned.next() else {
        panic!()
    };
    assert_eq!(head.as_ptr(), raw.as_ptr());
    assert_eq!(owned.collect::<Vec<_>>(), [Null]);
    assert_eq!(view, [Text(text), Null, Int(5)]);
    assert_eq!(
        items.into_iter().rev().collect::<Vec<_>>()[..2],
        [Int(5), Null]
    );
}

#[test]
fn initial_state_reserves_one_slot_per_distinct_unseeded_target() {
    let source = "1 as @__n; 2 as @__n; @__n";
    let e = parse(source).unwrap();
    let seed = |n| ("__unchanged", Text("x".repeat(n).into()));
    let mut s = Session::new(&e, &[], &[seed(999_998)]).unwrap();
    assert_eq!(s.get("__n"), Some(&Null));
    assert_eq!(s.eval("", &[], 1, ""), Ok(Some(Int(2))));
    let Err(err) = Session::new(&e, &[], &[seed(999_999)]) else {
        panic!("new target must also fit");
    };
    assert_eq!(err.kind, Kind::Limit);
    assert_eq!(err.span, 2..4);
}

#[test]
fn a_closure_retains_one_copy_per_capture_and_each_export_counts_again() {
    let source = "default(@__n,0)+1 as @__n; @v as @__v; \
        (x=>str:len(@v)+str:len(@v)+@x) as @__f; @__f";
    let expr = parse(source).unwrap();
    let new = || Session::new(&expr, &["v"], &[("__seed", Text("中".into()))]).unwrap();
    // The unchanged seed costs four units and the counter costs one.
    // Add a function, a captured string and another slot for the same string.
    let bytes = (1_000_000 - 4 - 1 - 1 - 2) / 2;
    for mut s in [new(), new().optimized()] {
        let input = Text("x".repeat(bytes).into());
        let Some(Lambda(saved)) =
            s.eval("", std::slice::from_ref(&input), 1, "a").unwrap()
        else {
            panic!()
        };
        assert_eq!(saved.call(vec![Int(3)]), Ok(Int(2 * bytes as i64 + 3)));
        s.rebind(&["other", "v"]).unwrap();
        let report = s
            .eval_detailed("", &[Null, Text("x".repeat(bytes + 1).into())], 2, "b")
            .unwrap_err();
        assert_eq!(report.error.kind, Kind::Limit);
        assert_eq!(
            report.error.span,
            source.rfind("@__f").unwrap()..source.len()
        );
        assert_eq!(report.limit_reason, Some(LimitReason::Retained));
        assert_eq!(s.get("__v"), Some(&input));
        assert_eq!(s.get("__n"), Some(&Int(1)));
        assert_eq!(s.get("__f"), Some(&Lambda(saved.clone())));
        let Some(Lambda(retry)) = s
            .eval_fields(&[b"unused", "文".as_bytes()], 2, "b")
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(retry.call(vec![Int(3)]), Ok(Int(5)));
        assert_eq!(s.get("__n"), Some(&Int(2)));
        s.reset();
        for name in ["__f", "__n", "__v"] {
            assert_eq!(s.get(name), Some(&Null));
        }
        assert_eq!(s.get("__seed"), Some(&Text("中".into())));
        assert_eq!(saved.call(vec![Int(0)]), Ok(Int(2 * bytes as i64)));
        assert_eq!(retry.call(vec![Int(0)]), Ok(Int(2)));
    }
}

#[test]
fn nested_values_from_the_host_check_depth_before_size_and_leave_the_session_reusable() {
    let source = "default(@__n,0)+1 as @__n; len(make())";
    let expr = parse_with_functions(source, &[("make", 0)]).unwrap();
    let new = || Session::new(&expr, &[], &[]).unwrap();
    let nest = |count: usize, leaf| (0..count).fold(leaf, |v, _| List([v].into()));
    let deep = nest(97, Text("x".repeat(1_000_000).into()));
    let large = nest(96, Text("x".repeat(1_000_000).into()));
    for mut session in [new(), new().optimized()] {
        for (value, reason) in [(&deep, LimitReason::Depth), (&large, LimitReason::Work)]
        {
            let err = session
                .eval_detailed_with("", &[], 1, "", &mut |_, _| Ok(value.clone()))
                .unwrap_err();
            let start = source.find("make").unwrap();
            assert_eq!(err.error.kind, Kind::Limit);
            assert_eq!(err.error.span, start..start + 4);
            assert_eq!(err.limit_reason, Some(reason));
            assert_eq!(session.get("__n"), Some(&Null));
        }
        assert_eq!(
            session.eval_with("", &[], 1, "", &mut |_, _| Ok(nest(96, Null))),
            Ok(Some(Int(1)))
        );
        assert_eq!(session.get("__n"), Some(&Int(1)));
    }
}

#[test]
fn list_evaluates_once_and_reuses_array_storage() {
    let p = parse_with_functions("list(make())", &[("make", 0)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let array = List([Int(1), Null].into());
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = program
            .eval_with(&[], &mut |_, _| {
                calls += 1;
                Ok(array.clone())
            })
            .unwrap()
            .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(result, array);
        assert!(same_storage(&array, &result));
    }
}
