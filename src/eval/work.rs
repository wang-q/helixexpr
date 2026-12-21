//! Check small work budgets without filling the input with padding.
use super::*;
use crate::{CallFrame, Callback, Value::*, parse_with_registry};
use test_case::test_case;

#[derive(Debug, PartialEq)]
struct Observation {
    used: usize,
    result: Result<Option<Value>, DetailedError>,
    events: Vec<Value>,
}

// Record both sides of a host call: the effect happens before its result is charged.
fn observe(program: &Program<'_>, inputs: &[Value], work: usize) -> Observation {
    let mut events = Vec::new();
    let mut used = 0;
    let result = EvalState::detailed(&program.code, |state| {
        state.remaining = work;
        let result = program.eval_in(
            inputs,
            &mut |name, args| {
                assert_eq!(name, "event");
                events.push(args[0].clone());
                Ok(args[0].clone())
            },
            state,
        );
        used = work - state.remaining;
        result
    });
    Observation {
        used,
        result,
        events,
    }
}

fn script(source: &str) -> crate::Expression<'_> {
    parse_with_registry(source, |name| (name == "event").then_some(1..=1))
        .unwrap()
        .with_source_id("work")
}

#[test_case(0, 0, "any", false, false; "outer operation")]
#[test_case(1, 1, "range", false, false; "range call")]
#[test_case(2, 2, "3", false, false; "endpoint")]
#[test_case(5, 3, "range", false, false; "pay for the complete range before iteration")]
#[test_case(6, 6, "any", true, false; "first visit")]
#[test_case(7, 7, "event", true, false; "host node")]
#[test_case(8, 8, "true", true, false; "host argument")]
#[test_case(9, 9, "event", true, true; "host result after effect")]
fn range_before_short_circuit(
    work: usize,
    used: usize,
    token: &str,
    visited: bool,
    called: bool,
) {
    let source = "any(range(3),x=>event(true))";
    let p = script(source).bind(&[]).unwrap();
    let start = source.find(token).unwrap();
    let expected = Observation {
        used,
        events: if called { vec![Bool(true)] } else { vec![] },
        result: Err(DetailedError {
            error: Error {
                kind: Kind::Limit,
                span: start..start + token.len(),
            },
            source_id: Some("work".into()),
            frames: if visited {
                vec![CallFrame {
                    source_id: Some("work".into()),
                    span: 0..3,
                    callback: Some(Callback {
                        name: "any".into(),
                        index: 0,
                    }),
                }]
            } else {
                vec![]
            },
            truncated: false,
            limit_reason: Some(LimitReason::Work),
        }),
    };
    for program in [&p, &p.optimized()] {
        assert_eq!(observe(program, &[], work), expected);
        assert_eq!(
            observe(program, &[], 10),
            Observation {
                used: 10,
                events: vec![Bool(true)],
                result: Ok(Some(Bool(true)))
            }
        );
    }
}

#[test_case("contains(['中',1],event(1))", 5+2+1+1+6+1, Bool(true), vec![Int(1)]; "list construction and a multibyte key")]
#[test_case("contains([],event(4))", 4+1+1+1, Bool(false), vec![Int(4)]; "empty list still evaluates the target")]
#[test_case("4 as @x; @x+@x", 1+3, Int(8), vec![]; "two reads of one local slot")]
#[test_case("event(4) as @x; @x>0", 3+3, Bool(true), vec![Int(4)]; "local and literal after a host call")]
#[test_case("regex_extract('中','(中)',0)", 4+5+3+3, Text("中".into()), vec![]; "whole match")]
#[test_case("regex_extract('中','(中)',2)", 4+5+3, Null, vec![]; "absent capture still scans")]
#[test_case("regex_replace('中a中','中','b')", 4+3+7+1+2+3, Text("bab".into()), vec![]; "literal replacement")]
#[test_case("len(range(event(4)))", 4+1+4, Int(4), vec![Int(4)]; "consume the range length")]
#[test_case("reduce(range(2),event(5),(a,x)=>event(@x))", 3+2+3+2*(1+3), Int(1), vec![Int(5),Int(0),Int(1)]; "seed and steps in order")]
fn replay_at_every_budget(source: &str, work: usize, value: Value, events: Vec<Value>) {
    check_replay(source, work, value, events, 1);
}

fn check_replay(
    source: &str,
    work: usize,
    value: Value,
    events: Vec<Value>,
    runs: usize,
) {
    let p = script(source).bind(&[]).unwrap();
    let expected = Observation {
        used: work,
        result: Ok(Some(value)),
        events,
    };
    for _ in 0..runs {
        assert_eq!(observe(&p, &[], work), expected);
    }
    let optimized = p.optimized();
    for limit in 0..work {
        let cold = script(source).bind(&[]).unwrap();
        let failure = observe(&cold, &[], limit);
        let error = failure.result.as_ref().unwrap_err();
        assert_eq!(error.error.kind, Kind::Limit);
        assert_eq!(error.limit_reason, Some(LimitReason::Work));
        for program in [&p, &optimized] {
            assert_eq!(observe(program, &[], limit), failure, "work {limit}");
            assert_eq!(observe(program, &[], work), expected);
        }
    }
}

#[test]
fn rebind_uses_the_new_pattern_and_charges_it_on_each_visit() {
    let source = "map(['a','b'],x=>regex_match(@x,@p))";
    let expr = script(source);
    let left = expr.bind(&["p", "unused"]).unwrap();
    let right = expr.bind(&["unused", "p"]).unwrap().optimized();
    let inputs = [Text("a".into()), Text("(b)".into())];
    for (program, bytes, first) in
        [(&left, 1, true), (&right, 3, false), (&left, 1, true)]
    {
        // Input, map and list, then visit, match nodes, pattern, subject and storage.
        let work = (1 + bytes) + 6 + 2 * (1 + 3 + bytes + 1 + 1);
        let expected = Observation {
            used: work,
            events: vec![],
            result: Ok(Some(List([Bool(first), Bool(!first)].into()))),
        };
        assert_eq!(observe(program, &inputs, work), expected);
        let failure = observe(program, &inputs, work - 2).result.unwrap_err();
        let start = source.find("regex_match").unwrap();
        assert_eq!(
            failure.error,
            Error {
                kind: Kind::Limit,
                span: start..start + 11
            }
        );
        assert_eq!(failure.frames[0].callback.as_ref().unwrap().index, 1);
        assert_eq!(observe(program, &inputs, work), expected);
    }
}

#[test]
fn repeated_membership_preserves_the_first_failure_at_every_budget() {
    let keys = (0..64).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    let source = format!("contains([{keys}],event(64))");
    // Enter contains, build the list, evaluate the host argument and charge
    // its result, then charge the complete array and the target.
    let work = 1 + (1 + 64 * 2) + 3 + (1 + 64) + 1;
    check_replay(&source, work, Bool(false), vec![Int(64)], 32);
}

#[test_case(1, 5..6; "operator")]
#[test_case(2, 0..5; "input")]
#[test_case(3, 6..7; "literal")]
fn eager_operands_enter_left_to_right(limit: usize, span: std::ops::Range<usize>) {
    let p = script("@值x>0").bind(&["值x"]).unwrap();
    for program in [&p, &p.optimized()] {
        let actual = observe(program, &[Int(3)], limit);
        assert_eq!(actual.used, limit);
        assert_eq!(
            actual.result.unwrap_err().error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(observe(program, &[Int(3)], 4).result, Ok(Some(Bool(true))));
    }
}

#[test_case("contains([0],0)", 10..11; "cached list element")]
#[test_case("first(range(1))", 12..13; "range endpoint")]
#[test_case("all(range(1),x=>true)", 10..11; "range before callback")]
#[test_case("1+2", 0..1; "folded binary operands")]
fn warmed_calls_keep_depth_errors_at_the_original_child(
    source: &str,
    span: std::ops::Range<usize>,
) {
    let program = script(source).bind(&[]).unwrap();
    let optimized = program.optimized();
    assert!(program.eval(&[]).is_ok());
    for p in [&program, &optimized] {
        let code = &p.code;
        let mut budget = EvalState::new(32);
        let depth = MAX_DEPTH + 1 - code.last_term().depth;
        let error = run(
            code,
            code.result.unwrap(),
            &mut [],
            &mut budget,
            &mut no_host,
            depth,
        )
        .unwrap_err();
        assert_eq!(
            error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(32 - budget.remaining, code.last_term().depth);
    }
}

#[test_case("map([1,2],x=>regex_match('a',@p))", false; "completed")]
#[test_case("any([1,2],x=>regex_match('a',@p))", false; "short circuit")]
#[test_case("map([1,2],x=>regex_match('a',@p) and int('bad'))", true; "callback error")]
#[test_case("map([1,2],x=>regex_extract('a',@p,-1))", true; "invalid group")]
fn traversal_releases_the_input_pattern(source: &str, fails: bool) {
    let p = script(source).bind(&["p"]).unwrap();
    let mut state = EvalState::new(256);
    let result = p.eval_in(&[Text("a".into())], &mut no_host, &mut state);
    assert_eq!(result.is_err(), fails);
    assert!(matches!(
        state.loop_pattern,
        crate::transform::LoopPattern::Inactive
    ));
}
