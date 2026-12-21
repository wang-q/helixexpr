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
    fn cached_patterns_keep_matches_and_errors_local_to_each_evaluation() {
        let src = "probe(@id) as @v; [regex_extract(@s,'^([0-9]+):',1),\
                   if(@fail,regex_match(@s,'('),true),@v]";
        let at = src.find("regex_match").unwrap();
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
                                span: at..at + 11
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
