//! Reuse a compiled expression with separate inputs and hosts, as in
//! JSONata's implementation-tests.js and CEL-Go's env_test.go.
use helixexpr::{Error, Kind, ParseCache, Value::*, parse_with_functions};

#[test]
fn cache_reuse_and_clear_leave_existing_bindings_and_positions_intact() {
    let original = "if(@flag, @number, int('坏'))";
    let revised = format!("\u{3000}\n{original}");
    let mut cache = ParseCache::default();
    let program = cache
        .parse(original)
        .unwrap()
        .clone()
        .with_source_id("original")
        .bind(&["flag", "number"])
        .unwrap();
    let reversed = cache
        .parse(original)
        .unwrap()
        .clone()
        .with_source_id("reversed")
        .bind(&["number", "flag"])
        .unwrap()
        .optimized();
    assert_eq!(cache.len(), 1);
    let edited = cache
        .parse(&revised)
        .unwrap()
        .clone()
        .with_source_id("edited")
        .bind(&["flag", "number"])
        .unwrap()
        .optimized();
    assert_eq!(cache.len(), 2);
    cache.clear();
    assert!(cache.is_empty());
    let recycled = cache
        .parse(original)
        .unwrap()
        .bind(&["flag", "number"])
        .unwrap();
    assert_eq!(cache.len(), 1);
    for (p, source, id, reverse) in [
        (program, original, Some("original"), false),
        (reversed, original, Some("reversed"), true),
        (edited, &revised, Some("edited"), false),
        (recycled, original, None, false),
    ] {
        let at = source.find("int(").unwrap();
        let inputs = |flag, n| {
            let mut values = [Bool(flag), Int(n)];
            if reverse {
                values.swap(0, 1);
            }
            values
        };
        assert_eq!(p.eval(&inputs(true, 17)), Ok(Some(Int(17))));
        let detail = p.eval_detailed(&inputs(false, 18)).unwrap_err();
        assert_eq!(
            detail.error,
            Error {
                kind: Kind::Type,
                span: at..at + 3
            }
        );
        assert_eq!(detail.source_id.as_deref(), id);
        assert!(detail.frames.is_empty());
        assert_eq!(p.eval(&inputs(true, 19)), Ok(Some(Int(19))));
    }
}

#[test]
fn a_host_can_reenter_the_same_program_after_binding_a_local() {
    let src = "@行 as @saved; [@saved,probe(@saved),@saved]";
    let p = parse_with_functions(src, &[("probe", 1)])
        .unwrap()
        .with_source_id("row")
        .bind(&["行"])
        .unwrap();
    let at = src.find("probe").unwrap();
    for q in [&p, &p.optimized()] {
        let mut calls = vec![];
        let result = q.eval_detailed_with(&[Int(10)], &mut |name, args| {
            assert_eq!(name, "probe");
            calls.extend_from_slice(args);
            let err = q
                .eval_detailed_with(&[Int(20)], &mut |_, nested| {
                    calls.extend_from_slice(nested);
                    Err(Kind::Io)
                })
                .unwrap_err();
            assert_eq!(
                err.error,
                Error {
                    kind: Kind::Io,
                    span: at..at + 5
                }
            );
            assert_eq!(err.source_id.as_deref(), Some("row"));
            assert!(err.frames.is_empty());
            let nested = q
                .eval_with(&[Int(30)], &mut |_, nested| {
                    calls.extend_from_slice(nested);
                    Ok(Int(31))
                })
                .unwrap();
            Ok(nested.unwrap())
        });
        let inner = List([Int(30), Int(31), Int(30)].into());
        assert_eq!(result, Ok(Some(List([Int(10), inner, Int(10)].into()))));
        assert_eq!(calls, [Int(10), Int(20), Int(30)]);
    }
}

#[cfg(not(target_family = "wasm"))]
mod concurrent {
    use super::*;
    use helixexpr::{Session, parse};
    use std::{sync::Barrier, thread};

    fn together(run: impl Fn(i64) + Sync) {
        let start = Barrier::new(4);
        thread::scope(|scope| {
            for id in 1..=4 {
                let (run, start) = (&run, &start);
                scope.spawn(move || {
                    start.wait();
                    run(id);
                });
            }
        });
    }

    #[test]
    fn workers_share_literal_members_but_keep_their_own_patterns() {
        let keys = (0..128)
            .rev()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let source = format!(
            "[contains([{keys}],@n),filter_index(['1','2','3','4'],x=>str:regex_match(@x,@p))]"
        );
        let expr = parse(&source).unwrap();
        together(|id| {
            let p = if id % 2 == 0 {
                expr.bind(&["n", "p"]).unwrap().optimized()
            } else {
                expr.bind(&["p", "n"]).unwrap()
            };
            for n in [id, 128 + id, 127, 0].into_iter().cycle().take(32) {
                let mut input = [Int(n), Text(id.to_string().into())];
                if id % 2 != 0 {
                    input.reverse();
                }
                let wanted = List([Bool(n < 128), List([Int(id - 1)].into())].into());
                assert_eq!(p.eval(&input), Ok(Some(wanted)));
            }
        });
    }

    #[test]
    fn first_optimization_shares_only_script_data_across_workers() {
        let src = "if(@ok,[str:upper('shared'),fmt('id=%()',@v)],int(@v))";
        let tree = parse(src).unwrap();
        let prepared = std::sync::OnceLock::new();
        together(|id| {
            let label = format!("worker-{id}");
            let mut columns = ["ok", "v"];
            let mut input = [Bool(true), Int(id)];
            if id % 2 == 0 {
                columns.reverse();
                input.reverse();
            }
            let plain = tree
                .clone()
                .with_source_id(label.as_str())
                .bind(&columns)
                .unwrap();
            let p = plain.optimized();
            let Some(List(values)) = p.eval(&input).unwrap() else {
                panic!()
            };
            let expected = [Text("SHARED".into()), Text(format!("id={id}").into())];
            assert_eq!(values.as_slice(), expected);
            assert_eq!(plain.eval(&input), Ok(Some(List(expected.into()))));
            let Text(shared) = &values[0] else { panic!() };
            let first = prepared.get_or_init(|| shared.clone());
            assert_eq!(first.as_ptr(), shared.as_ptr());
            let detail = p
                .eval_detailed(&[Text("".into()), Text("".into())])
                .unwrap_err();
            assert_eq!(detail.source_id.as_deref(), Some(label.as_str()));
            assert_eq!(detail.error.kind, Kind::Type);
            assert_eq!(&src[detail.error.span], "int");
        });
    }

    #[test]
    fn cached_patterns_keep_matches_and_errors_local_to_each_evaluation() {
        let src = "probe(@id) as @v; [str:regex_extract(@s,'^([0-9]+):',group=1),\
                   if(@fail,str:regex_match(@s,'('),true),@v]";
        let at = src.find("str:regex_match").unwrap();
        for optimize in [false, true] {
            // A fresh program lets all workers start with a cold pattern cache.
            let mut p = parse_with_functions(src, &[("probe", 1)])
                .unwrap()
                .bind(&["s", "id", "fail"])
                .unwrap();
            if optimize {
                p = p.optimized();
            }
            together(|id| {
                let mut calls = 0;
                for fail in [id % 2 == 0, id % 2 != 0, false] {
                    let args = [Text(format!("{id}:中").into()), Int(id), Bool(fail)];
                    let actual = p.eval_with(&args, &mut |name, values| {
                        assert_eq!(name, "probe");
                        assert_eq!(values, [Int(id)]);
                        calls += 1;
                        Ok(Int(id + 100))
                    });
                    if fail {
                        assert_eq!(
                            actual,
                            Err(Error {
                                kind: Kind::Domain,
                                span: at..at + "str:regex_match".len()
                            })
                        );
                    } else {
                        let row =
                            [Text(id.to_string().into()), Bool(true), Int(id + 100)];
                        assert_eq!(actual, Ok(Some(List(row.into()))));
                    }
                }
                assert_eq!(calls, 3);
            });
        }
    }

    #[test]
    fn the_same_closure_uses_the_host_of_each_caller() {
        let p = parse_with_functions("x=>[host(@x),@base,@x]", &[("host", 1)])
            .unwrap()
            .bind(&["base"])
            .unwrap();
        for q in [&p, &p.optimized()] {
            let borrowed = q.capture(&[Int(7)]).unwrap();
            let Some(Lambda(owned)) = q.eval(&[Int(7)]).unwrap() else {
                panic!()
            };
            together(|id| {
                let mut calls = 0;
                let mut host = |_: &str, args: &[helixexpr::Value]| {
                    assert_eq!(args, [Int(id)]);
                    calls += 1;
                    Ok(Int(id * 100 + calls))
                };
                assert_eq!(
                    borrowed.call_with(Int(id), &mut host),
                    Ok(List([Int(id * 100 + 1), Int(7), Int(id)].into()))
                );
                assert_eq!(
                    owned.call_with(vec![Int(id)], &mut host),
                    Ok(List([Int(id * 100 + 2), Int(7), Int(id)].into()))
                );
            });
        }
    }

    #[test]
    fn separate_sessions_share_code_but_rebind_and_reset_independently() {
        let tree = parse("@__sum+@n as @__sum; @__sum").unwrap();
        together(|id| {
            let mut s = Session::new(&tree, &["n", "x"], &[("__sum", Int(id))]).unwrap();
            if id % 2 == 0 {
                s = s.optimized();
            }
            assert_eq!(
                s.eval("", &[Int(2), Int(10)], 1, "a"),
                Ok(Some(Int(id + 2)))
            );
            s.rebind(&["x", "n"]).unwrap();
            assert_eq!(
                s.eval("", &[Int(2), Int(10)], 2, "b"),
                Ok(Some(Int(id + 12)))
            );
            s.reset();
            assert_eq!(
                s.eval("", &[Int(2), Int(10)], 3, "b"),
                Ok(Some(Int(id + 10)))
            );
        });
    }
}

#[test]
fn constant_replay_is_opt_in_across_independent_layouts_and_labels() {
    use helixexpr::{Value, parse};
    let expr = parse("if(@ok,str:upper('same'),int(@value))").unwrap();
    let first = expr
        .clone()
        .with_source_id("a")
        .bind(&["ok", "value"])
        .unwrap();
    let second = expr.with_source_id("b").bind(&["value", "ok"]).unwrap();
    let input = [Bool(true), Text("x".into())];
    let reversed = [input[1].clone(), input[0].clone()];
    let optimized = first.optimized();
    let other = second.optimized();
    let value = |p: &helixexpr::Program<'_>, row: &[Value]| {
        let Some(Text(s)) = p.eval(row).unwrap() else {
            unreachable!()
        };
        assert_eq!(s.as_str(), "SAME");
        s
    };
    let a = value(&optimized, &input);
    let b = value(&other, &reversed);
    assert_eq!(a.as_ptr(), b.as_ptr());
    assert_ne!(a.as_ptr(), value(&first, &input).as_ptr());
    assert_ne!(a.as_ptr(), value(&second, &reversed).as_ptr());
    for (program, args, label) in [
        (optimized, [Bool(false), Text("x".into())], "a"),
        (other, [Text("x".into()), Bool(false)], "b"),
    ] {
        let detail = program.eval_detailed(&args).unwrap_err();
        assert_eq!(detail.source_id.as_deref(), Some(label));
        assert_eq!((detail.error.kind, detail.error.span), (Kind::Type, 25..28));
    }
}
