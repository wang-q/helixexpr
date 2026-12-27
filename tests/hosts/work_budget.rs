use helixexpr::{Kind, LimitReason, Value, WorkBudget, embed::Source, parse};
use test_case::test_case;

#[test]
fn shared_work_keeps_each_programs_source_and_locals() {
    let body = r#"str:len(fmt("%(:600000)",0))"#;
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
    let first = parse("range(0,600000); int('bad')")
        .unwrap()
        .bind(&[])
        .unwrap();
    let text = "tap(1) as @x;range(0,600000)";
    let split = text.find(';').unwrap() + 1;
    let p = Source::new(text)
        .sequence_with(&[0..split, split..text.len()], |name| {
            (name == "tap").then_some(1..=1)
        })
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut work = WorkBudget::profiled();
    let before = work.remaining();
    let err = first
        .eval_segments_in(&[], &mut |_, _| unreachable!(), &mut work, |_| panic!())
        .unwrap_err();
    assert_eq!(err.error.kind, Kind::Type);
    assert_eq!(err.error.span, 17..20);
    let after = work.remaining();
    assert!(after > 0);
    assert!(before - after >= 600_000);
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
    assert!(work.sites().any(|s| s.span == (0..3) && s.visits == 1));
    assert_eq!(err.limit_reason, Some(LimitReason::Work));
    assert_eq!(&text[err.error.span], "range");
}

#[test]
fn library_work_limits_the_entry_after_its_first_segment() {
    let library = parse(r#"str:len(fmt("%(:600000)",0))"#)
        .unwrap()
        .with_source_id("library")
        .bind(&[])
        .unwrap();
    let text = "@a as @宽;\n// host statement\nstr:len(fmt(\"%(:600000)\",0))";
    let split = text.find(';').unwrap() + 1;
    let resume = text.find("str:len").unwrap();
    let at = text.find("fmt").unwrap();
    let entry = Source::new(text)
        .sequence_with(&[0..split, resume..text.len()], |_| None)
        .unwrap()
        .with_source_id("entry")
        .bind(&["a"])
        .unwrap();
    for (library, entry) in [
        (&library, &entry),
        (&library.optimized(), &entry.optimized()),
    ] {
        let mut work = WorkBudget::default();
        let mut host = |_: &str, _: &[Value]| unreachable!();
        let value = library
            .eval_detailed_in(&[], &mut host, &mut work)
            .unwrap()
            .unwrap();
        assert_eq!(value, Value::Int(600000));
        let mut parts = Vec::new();
        let err = entry
            .eval_segments_in(&[value], &mut host, &mut work, |part| parts.push(part))
            .unwrap_err();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].result, None);
        assert_eq!(parts[0].bindings.get("宽"), Some(&Value::Int(600000)));
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(err.source_id.as_deref(), Some("entry"));
        assert_eq!(err.error.span, at..at + 3);
        assert!(err.frames.is_empty());
    }
}

#[test]
fn remaining_tracks_only_charged_work() {
    let p = parse("range(0,600000)").unwrap().bind(&[]).unwrap();
    let mut readings = Vec::new();
    for program in [&p, &p.optimized()] {
        let mut work = WorkBudget::profiled();
        let start = work.remaining();
        assert_eq!(start, 1_000_000);
        let mut host = |_: &str, _: &[Value]| unreachable!();
        program.eval_detailed_in(&[], &mut host, &mut work).unwrap();
        let after = work.remaining();
        assert!(start - after >= 600_000);
        assert_eq!(work.remaining(), after);
        let err = program
            .eval_bindings_in(&[], &mut host, &mut work)
            .unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.error.span, 0..5);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert!(work.remaining() > 0 && work.remaining() <= after);
        assert_eq!(work.sites().next().unwrap().visits, 2);
        readings.push((after, work.remaining()));
    }
    assert_eq!(readings[0], readings[1]);
}

#[test]
fn profile_groups_repeated_sites_and_excludes_nested_charges() {
    let text = "map([1,2,3], x => len(range(0,@x)))";
    let p = parse(text)
        .unwrap()
        .with_source_id("main")
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut plain = WorkBudget::default();
        let mut work = WorkBudget::profiled();
        let mut host = |_: &str, _: &[Value]| unreachable!();
        let start = work.remaining();
        let expected = program
            .eval_detailed_in(&[], &mut host, &mut plain)
            .unwrap();
        assert_eq!(
            program.eval_detailed_in(&[], &mut host, &mut work).unwrap(),
            expected
        );
        assert_eq!(work.remaining(), plain.remaining());
        assert_eq!(plain.sites().count(), 0);
        let sites: Vec<_> = work.sites().collect();
        assert!(sites.iter().all(|s| s.source_id.as_deref() == Some("main")));
        let outer = sites
            .iter()
            .find(|s| &text[s.span.clone()] == "map")
            .unwrap();
        let inner = sites
            .iter()
            .find(|s| &text[s.span.clone()] == "len")
            .unwrap();
        assert_eq!(inner.visits, 3);
        assert_eq!(outer.visits, 1);
        assert!(outer.inclusive >= outer.exclusive + inner.inclusive);
        assert_eq!(
            sites.iter().map(|s| s.exclusive).sum::<usize>(),
            start - work.remaining()
        );
    }
}

#[test_case("std:map as @m; @m(range(1,4),x=>@x) | take_until(x=>true)",
    "range", 3 + 3; "local alias")]
#[test_case("std:map as @m; window([1,2,3],1) | @m([x]=>@x) | take_until(x=>true)",
    "window", 1 + 7 + 1 + 6 + 1; "implicit input and window destructuring")]
#[test_case("(std:map)(zip([1,2],[3,4]),[x,y]=>@x) | take_until(x=>true)",
    "zip", 1 + 5 + 5 + 6 + 2; "grouped reference and pair destructuring")]
fn prefix_alias_fuses_the_series_and_charges_its_full_cost(
    source: &str,
    producer: &str,
    input_and_unpack: usize,
) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut work = WorkBudget::profiled();
        let start = work.remaining();
        let result = program
            .eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
            .unwrap();
        assert_eq!(result, Some(Value::List([Value::Int(1)].into())));
        // Two calls, two visits, two callback bodies and one result slot.
        assert_eq!(start - work.remaining(), input_and_unpack + 7);
        // A separately materialized series would have its own profile entry.
        assert!(!work.sites().any(|s| &source[s.span.clone()] == producer));
    }
}

#[test]
fn recursive_visits_overlap_only_in_inclusive_work() {
    let text = "((self,n) => if(@n == 0, 1, @n * @self(@self, @n - 1))) as @fact; @fact(@fact, 5)";
    let p = parse(text).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut work = WorkBudget::profiled();
        let start = work.remaining();
        assert_eq!(
            program
                .eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
                .unwrap(),
            Some(Value::Int(120))
        );
        let charged = start - work.remaining();
        let branch = work
            .sites()
            .find(|s| &text[s.span.clone()] == "if")
            .unwrap();
        assert_eq!(branch.visits, 6);
        assert!(branch.inclusive > charged);
        assert!(branch.exclusive > 0);
        assert_eq!(work.sites().map(|s| s.exclusive).sum::<usize>(), charged);
    }
}

#[test]
fn cloned_source_ids_merge_reparsed_sites() {
    let id: std::sync::Arc<str> = "main".into();
    let mut work = WorkBudget::profiled();
    for _ in 0..2 {
        let p = parse("abs(1)")
            .unwrap()
            .with_source_id(id.clone())
            .bind(&[])
            .unwrap();
        p.eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
            .unwrap();
    }
    assert_eq!(work.sites().map(|s| s.visits).collect::<Vec<_>>(), [2]);
}

#[test]
fn builtins_charge_written_positions_and_processed_bytes() {
    for (source, cost) in [
        ("default(0,7)", 2),
        ("default(null,7)", 3),
        ("list(null)", 2),
        ("list(7)", 3),
        ("list([1,2])", 6),
        ("str:reverse('中😀')", 16),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for program in [&p, &p.optimized()] {
            let mut work = WorkBudget::default();
            let start = work.remaining();
            program
                .eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
                .unwrap();
            assert_eq!(start - work.remaining(), cost, "{source}");
        }
    }
}

#[test]
fn profile_charges_a_default_only_when_it_runs() {
    let source = "((x,n=abs(@x))=>@n+@n) as @f; [@f(-3),@f(9,n=5),@f(-4)]";
    let p = parse(source).unwrap().bind(&[]).unwrap();
    let mut costs = vec![];
    for program in [&p, &p.optimized()] {
        let mut work = WorkBudget::profiled();
        let answer = program
            .eval_detailed_in(&[], &mut |_, _| panic!(), &mut work)
            .unwrap();
        assert_eq!(
            answer,
            Some(Value::List(
                [Value::Int(6), Value::Int(10), Value::Int(8)].into()
            ))
        );
        let site = work
            .sites()
            .find(|s| &source[s.span.clone()] == "abs")
            .unwrap();
        assert_eq!(site.visits, 2);
        costs.push(work.remaining());
    }
    assert_eq!(costs[0], costs[1]);
}

#[test]
fn a_default_uses_the_callers_remaining_work() {
    let source = "((x,size=len(range(0,600000)))=>@size) as @f; [@f(0),@f(0)]";
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let err = program.eval_detailed(&[]).unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(&source[err.error.span.clone()], "range");
        let [frame] = &err.frames[..] else {
            panic!("{err:?}")
        };
        let at = source.rfind("@f").unwrap();
        assert_eq!(frame.span, at..at + 2);
    }
}

#[test_case(0; "empty")]
#[test_case(1; "one short")]
#[test_case(2; "exact")]
#[test_case(usize::MAX; "large allowance")]
fn custom_work_preserves_the_first_failure_and_balance(limit: usize) {
    let p = parse("abs(7)").unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        for profile in [false, true] {
            let mut work = WorkBudget::new(limit);
            if profile {
                work = work.with_profile();
            }
            let result =
                program.eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work);
            if limit < 2 {
                let err = result.unwrap_err();
                assert_eq!(err.error.kind, Kind::Limit);
                assert_eq!(err.limit_reason, Some(LimitReason::Work));
                assert_eq!(err.error.span, if limit == 0 { 0..3 } else { 4..5 });
            } else {
                assert_eq!(result.unwrap(), Some(Value::Int(7)));
            }
            assert_eq!(work.remaining(), limit.saturating_sub(2));
            assert_eq!(work.charged(), limit.min(2));
            if !profile {
                assert_eq!(work.sites().count(), 0);
            }
        }
    }
}

#[test]
fn larger_work_is_shared_across_programs_and_profiling_does_not_refill_it() {
    let first = parse("len(range(0,600000))").unwrap().bind(&[]).unwrap();
    let next = parse("len(range(0,400000))").unwrap().bind(&[]).unwrap();
    for (first, next) in [(&first, &next), (&first.optimized(), &next.optimized())] {
        let mut host = |_: &str, _: &[Value]| unreachable!();
        let mut work = WorkBudget::new(1_000_008);
        assert_eq!(
            first.eval_detailed_in(&[], &mut host, &mut work).unwrap(),
            Some(Value::Int(600000))
        );
        let mut work = work.with_profile();
        assert_eq!(work.remaining(), 400_004);
        assert_eq!(
            next.eval_detailed_in(&[], &mut host, &mut work).unwrap(),
            Some(Value::Int(400000))
        );
        assert_eq!(work.remaining(), 0);
        let work = work.with_profile();
        assert_eq!(work.sites().map(|s| s.exclusive).sum::<usize>(), 400_004);
    }
}

#[test]
fn segment_observation_has_its_own_custom_allowance() {
    let source = "(n => @n) as @f;1";
    let split = source.len() - 1;
    let p = Source::new(source)
        .sequence_with(&[0..split, split..source.len()], |_| None)
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut work = WorkBudget::new(1).with_profile();
        let err = program
            .eval_segments_in(&[], &mut |_, _| unreachable!(), &mut work, |_| panic!())
            .unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
        assert_eq!(err.error.span, 6..8);
        assert_eq!(work.remaining(), 1);
        assert_eq!(work.charged(), 0);
    }
}
