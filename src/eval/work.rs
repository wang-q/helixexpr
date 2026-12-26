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

#[test_case(4, 4, 40..41, &[1]; "options list before its pairs")]
#[test_case(5, 5, 15..18, &[1]; "first pair before its value")]
#[test_case(11, 10, 15..18, &[1,2]; "first pair after its value")]
#[test_case(12, 12, 28..31, &[1,2]; "second pair before its value")]
#[test_case(20, 19, 40..41, &[1,2,3]; "options list after both pairs")]
#[test_case(21, 21, 0..5, &[1,2,3,1]; "outer result after the callback")]
fn named_host_arguments_keep_their_work_sites(
    work: usize,
    used: usize,
    span: std::ops::Range<usize>,
    events: &[i64],
) {
    let source = "event(event(1),宽=event(2),高=event(3))";
    let p = crate::embed::Source::new(source)
        .with_named_arguments(|n| (n == "event").then_some(&["高", "宽"]))
        .program_with_registry(|n| (n == "event").then_some(1..=1))
        .unwrap()
        .bind(&[])
        .unwrap();
    // The inner calls receive empty option lists without additional work.
    // Each written option adds a key, a pair and two list elements.
    for program in [&p, &p.optimized()] {
        let result = observe(program, &[], work);
        assert_eq!(result.used, used);
        assert_eq!(
            result.events,
            events.iter().copied().map(Int).collect::<Vec<_>>()
        );
        let error = result.result.unwrap_err();
        assert_eq!(
            error.error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
        assert_eq!(error.limit_reason, Some(LimitReason::Work));
        assert_eq!(
            observe(program, &[], 22),
            Observation {
                used: 22,
                result: Ok(Some(Int(1))),
                events: vec![Int(1), Int(2), Int(3), Int(1)],
            }
        );
    }
}

#[test_case(10, 10, None; "end of a plain segment")]
#[test_case(11, 10, None; "part of a two byte scalar")]
#[test_case(13, 12, None; "part of a newline escape")]
#[test_case(14, 14, None; "after the newline escape")]
#[test_case(17, 14, None; "part of a four byte scalar")]
#[test_case(18, 18, None; "after the four byte scalar")]
#[test_case(19, 19, None; "before the closing bracket")]
#[test_case(20, 20, Some(r#"["中aé\n😀"]"#); "full quoted text")]
fn quoted_output_charges_each_scalar_when_a_segment_does_not_fit(
    work: usize,
    used: usize,
    rendered: Option<&str>,
) {
    let source = r#"str(["中aé\n😀"])"#;
    let p = script(source).bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let result = match rendered {
            Some(text) => Ok(Some(Text(text.into()))),
            None => Err(DetailedError {
                error: Error {
                    kind: Kind::Limit,
                    span: 0..3,
                },
                source_id: Some("work".into()),
                frames: vec![],
                truncated: false,
                limit_reason: Some(LimitReason::Work),
            }),
        };
        assert_eq!(
            observe(q, &[], work),
            Observation {
                used,
                result,
                events: vec![]
            }
        );
    }
}

#[test_case(6, 6, false; "opening quote only")]
#[test_case(7, 7, false; "one byte of the escape")]
#[test_case(8, 8, false; "escape without closing quote")]
#[test_case(10, 10, true; "fully quoted scalar")]
fn two_byte_escapes_preserve_partial_charges(work: usize, used: usize, succeeds: bool) {
    for (source, display) in [
        (r#"str(['"'])"#, r#"["\""]"#),
        (r#"str(['\\'])"#, r#"["\\"]"#),
    ] {
        let p = script(source).bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            let outcome = observe(q, &[], work);
            assert_eq!(outcome.used, used, "{source}");
            assert!(outcome.events.is_empty());
            if succeeds {
                assert_eq!(outcome.result, Ok(Some(Text(display.into()))));
            } else {
                let error = outcome.result.unwrap_err();
                assert_eq!(
                    error.error,
                    Error {
                        kind: Kind::Limit,
                        span: 0..3
                    }
                );
                assert_eq!(error.limit_reason, Some(LimitReason::Work));
            }
        }
    }
}

#[test_case(18, 4, false; "input scan does not fit")]
#[test_case(27, 19, false; "selected prefix does not fit")]
#[test_case(30, 28, false; "suffix does not fit after charging the prefix")]
#[test_case(31, 31, true; "fits exactly")]
fn truncate_charges_the_utf8_prefix_before_the_suffix(
    work: usize,
    used: usize,
    succeeds: bool,
) {
    let source = "str:truncate('中a😀aaaaaaa',5,suffix='中')";
    let p = script(source).bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let result = if succeeds {
            Ok(Some(Text("中a😀a中".into())))
        } else {
            Err(DetailedError {
                error: Error {
                    kind: Kind::Limit,
                    span: 0..12,
                },
                source_id: Some("work".into()),
                frames: vec![],
                truncated: false,
                limit_reason: Some(LimitReason::Work),
            })
        };
        assert_eq!(
            observe(q, &[], work),
            Observation {
                used,
                events: vec![],
                result,
            }
        );
    }
}

#[test_case(0, 0, "any", false, false; "outer operation")]
#[test_case(1, 1, "range", false, false; "range call")]
#[test_case(2, 2, "0", false, false; "origin")]
#[test_case(3, 3, "3", false, false; "endpoint")]
#[test_case(6, 4, "range", false, false; "pay for the complete range before iteration")]
#[test_case(7, 7, "any", true, false; "first visit")]
#[test_case(8, 8, "event", true, false; "host node")]
#[test_case(9, 9, "true", true, false; "host argument")]
#[test_case(10, 10, "event", true, true; "host result after effect")]
fn range_before_short_circuit(
    work: usize,
    used: usize,
    token: &str,
    visited: bool,
    called: bool,
) {
    let source = "any(range(0,3),x=>event(true))";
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
            observe(program, &[], 11),
            Observation {
                used: 11,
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
#[test_case("str:regex_extract('中','(中)',group=0)", 4+5+3+3, Text("中".into()), vec![]; "whole match")]
#[test_case("str:regex_extract('中','(中)',group=2)", 4+5+3, Null, vec![]; "absent capture still scans")]
#[test_case("str:regex_replace('中a中','中','b')", 4+3+7+1+2+3, Text("bab".into()), vec![]; "literal replacement")]
#[test_case("str:regex_match(event('中'),event('中'))", 5+4+4+3+3, Bool(true), vec![Text("中".into()),Text("中".into())]; "dynamic pattern")]
#[test_case("str:regex_extract(event('a'),event('(a)'),group=event(1))", 7+2+4+1+3+1+1, Text("a".into()), vec![Text("a".into()),Text("(a)".into()),Int(1)]; "three regex arguments in order")]
#[test_case("str:concat(event('a'),event('b'),event('c'),event('d'))", 9+4*2+4, Text("abcd".into()), vec![Text("a".into()),Text("b".into()),Text("c".into()),Text("d".into())]; "variadic arguments in order")]
#[test_case("len(range(0,event(4)))", 5+1+4, Int(4), vec![Int(4)]; "consume the range length")]
#[test_case("len(x=>event(@x))", 1, Int(1), vec![]; "count known lambda without capture")]
#[test_case("is_empty(x=>event(@x))", 1, Bool(false), vec![]; "a known lambda is one item")]
#[test_case("std:is_empty(str:reverse)", 1, Bool(false), vec![]; "a registered function is one item")]
#[test_case("str:is_empty('中😀')", 2, Bool(false), vec![]; "text emptiness needs no scan")]
#[test_case("std:len(str:len)", 1, Int(1), vec![]; "count registered function without capture")]
#[test_case("std:len(event('上海'))", 3+1+6, Int(1), vec![Text("上海".into())]; "count whole text after evaluation")]
#[test_case("first(window([1,2,3],2))", 7+3+2*3, List([Int(1),Int(2)].into()), vec![]; "first pays for overlapping tail")]
#[test_case("map(window([1,2,3],2),w=>sum(@w))", 7+3+2*3+2*6, List([Int(3),Int(5)].into()), vec![]; "charge all windows before map")]
#[test_case("any(window([1,2,3],2),w=>event(true))", 7+3+2*3+1+3, Bool(true), vec![Bool(true)]; "charge skipped windows before event")]
#[test_case("first(zip([1,2],[3,4]))", 8+4+2*3, List([Int(1),Int(3)].into()), vec![]; "first pays for all pairs")]
#[test_case("any(zip([1,2],[3,4]),p=>event(true))", 8+4+2*3+1+3, Bool(true), vec![Bool(true)]; "charge all pairs before event")]
#[test_case("map(range(0,3),x=>@x)", 4+3+3*3, List([Int(0),Int(1),Int(2)].into()), vec![]; "integer range callback")]
#[test_case("map(range(0.0,3),x=>@x)", 4+3+3*3, List([Float(0.),Float(1.),Float(2.)].into()), vec![]; "float range callback uses actual values")]
#[test_case("map([0,1,2],x=>@x)", 5+3+3*3, List([Int(0),Int(1),Int(2)].into()), vec![]; "materialized array callback")]
#[test_case("filter(range(0,3),x=>true)", 4+3+3*3, List([Int(0),Int(1),Int(2)].into()), vec![]; "constant predicate still visits each index")]
#[test_case("sum(range(5,-2,step=-2))", 5+2+4+4, Int(8), vec![]; "materialize before aggregating")]
#[test_case("len(str:split('中,😀,',','))", 4+10+4+5+1, Int(3), vec![]; "trailing empty field")]
#[test_case("str:substr('中a😀',1,length=2)", 4+8+5, Text("a😀".into()), vec![]; "substring scans bytes and charges only the selected output")]
#[test_case("str:substr('中a😀',0)", 3+8+8, Text("中a😀".into()), vec![]; "full substring retains its output charge")]
#[test_case("str:substr('中a😀',9)", 3+8, Text("".into()), vec![]; "empty substring still charges for the scan")]
#[test_case("first(str:split('中😀',''))", 4+7+4+5, Text("中".into()), vec![]; "first pays for the tail")]
#[test_case("str:split('中😀','') | count()", 4+7+4+5, Int(2), vec![]; "scalar count through a pipe")]
#[test_case("last(str:split(event('a,b'),event(',')))", 6+4+2+4+4, Text("b".into()), vec![Text("a,b".into()),Text(",".into())]; "text and delimiter once in order")]
#[test_case("concat(null,[1,2])", 5+2+2, List([Int(1),Int(2)].into()), vec![]; "missing first array does not change the copy charge")]
#[test_case("first(str:split(str:concat('',''),','))", 6+1+1, Text("".into()), vec![]; "empty result of text concatenation still splits once")]
#[test_case("len(concat([1,2],null,[3,4,5]))", 2+5+1+7+5, Int(5), vec![]; "null between arrays")]
#[test_case("[['中',1],['中',2]]:中", 1+3+2*5+2+3, Int(1), vec![]; "first key still checks every pair")]
#[test_case("reduce(range(0,2),event(5),(a,x)=>event(@x))", 4+2+3+2*(1+3), Int(1), vec![Int(5),Int(0),Int(1)]; "seed and steps in order")]
#[test_case("scan([1,2,99],0,(s,x)=>event(@s+@x)) | take_until(x=>event(-@x)<=-3)",
    10+2*(6+8+1), List([Int(1),Int(3)].into()), vec![Int(1),Int(-1),Int(3),Int(-3)]; "include the stopping item")]
#[test_case("scan([1,2,99],0,(s,x)=>event(@s+@x)) | take_while(x=>event(-@x)>-3)",
    10+2*(6+8)+1, List([Int(1)].into()), vec![Int(1),Int(-1),Int(3),Int(-3)]; "exclude the stopping item")]
#[test_case("[1,2,99] | map(x=>event(@x)) | filter(_, x=>event(@x)==2) \
    | scan(0,(s,x)=>event(@s+@x)) | take_until(x=>true)",
    15+2*(4+6)+6+3, List([Int(2)].into()), vec![Int(1),Int(1),Int(2),Int(2),Int(2)]; "linked array steps charge reached visits")]
#[test_case("[1,9] | flat_map(x=>[event(@x),@x+1]) | filter(x=>event(@x)>1) \
    | take_until(x=>true)",
    8+10+2*6+3, List([Int(2)].into()), vec![Int(1),Int(1),Int(2)]; "charge the expansion and only reached downstream visits")]
#[test_case("[1,2] as [@x,@y]", 1+5+2, List([Int(1),Int(2)].into()), vec![]; "binding charges each extracted item")]
#[test_case("[1,2] as [@x,@y]; @y", 1+5+2+1, Int(2), vec![]; "discarded array still checks its width")]
#[test_case("([x,y]=>0)([1,2])", 1+5+2+1, Int(0), vec![]; "direct call checks unused arguments")]
#[test_case("map([[1,2]],[x,y]=>0)", 1+7+1+2+1+1, List([Int(0)].into()), vec![]; "callback with constant body")]
#[test_case("map([[1,2]],[x,y]=>@x)", 1+7+1+2+1+1, List([Int(1)].into()), vec![]; "callback reads first item")]
#[test_case("map([[1,2]],[x,y]=>@y)", 1+7+1+2+1+1, List([Int(2)].into()), vec![]; "callback reads second item")]
#[test_case("any(zip([1,2],[3,4]),[x,y]=>event(true))", 8+4+2*3+1+2+3, Bool(true), vec![Bool(true)]; "unpack only the first generated pair")]
#[test_case("any(window([1,2,3],2),[x,y]=>event(true))", 7+3+2*3+1+2+3, Bool(true), vec![Bool(true)]; "unpack only the first window")]
#[test_case("{ event(1) as @n; @n }", 3+1, Int(1), vec![Int(1)]; "move statement result in a block")]
#[test_case("{ event(1) as @n }", 3+1, Int(1), vec![Int(1)]; "tail binding evaluates as an expression")]
#[test_case("{{ event(1); event(2) } as @x; { event(@x); }}", 3*3, Null, vec![Int(1),Int(2),Int(2)]; "resume and discard the outer block")]
#[test_case("{ (x=>event(@x)); }", 0, Null, vec![]; "unused lambda in a block")]
fn replay_at_every_budget(source: &str, work: usize, value: Value, events: Vec<Value>) {
    check_replay(source, work, value, events, 1);
}

#[test]
fn explicit_prefix_step_prepares_its_left_side_before_entering_the_call() {
    let source = "[event(1)] | map(x=>@x) | filter(_,x=>@x) | take_until(x=>true)";
    let program = script(source).bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        // The preparation reaches the host, but cannot pay for its return.
        let outcome = observe(p, &[], 7);
        assert_eq!(outcome.used, 7);
        assert_eq!(outcome.events, [Int(1)]);
        let error = outcome.result.unwrap_err();
        assert_eq!(
            error.error,
            Error {
                kind: Kind::Limit,
                span: 1..6
            }
        );
        assert_eq!(error.limit_reason, Some(LimitReason::Work));
        assert!(error.frames.is_empty());
    }
}

#[test]
fn nested_callbacks_record_each_visit_to_the_same_host_site() {
    let source = "map(range(0,2),x=>first(map(range(0,2),y=>event(@x+@y))))";
    let events = vec![Int(0), Int(1), Int(1), Int(2)];
    // Each map and range costs six units. Each inner step costs seven
    // including its visit, the host result and the output slot.
    let work = 6 + 2 * (1 + 1 + 6 + 2 * 7 + 1);
    check_replay(
        source,
        work,
        List([Int(0), Int(1)].into()),
        events.clone(),
        1,
    );
    let p = script(source).bind(&[]).unwrap();
    let frame = |span, index| CallFrame {
        source_id: Some("work".into()),
        span,
        callback: Some(Callback {
            name: "map".into(),
            index,
        }),
    };
    for program in [&p, &p.optimized()] {
        // Stop just after the effect and before charging its return value.
        for (visit, limit) in [19, 26, 42, 49].into_iter().enumerate() {
            let actual = observe(program, &[], limit);
            assert_eq!(actual.used, limit);
            assert_eq!(actual.events, events[..=visit]);
            let error = actual.result.unwrap_err();
            assert_eq!(
                error.error,
                Error {
                    kind: Kind::Limit,
                    span: 42..47
                }
            );
            assert_eq!(
                error.frames,
                [frame(24..27, visit % 2), frame(0..3, visit / 2)]
            );
        }
    }
}

// A failed charge leaves earlier charges intact. In particular a query
// selecting the first field must still charge later, unselected fields.
#[test_case("first(str:split('中,😀',','))", 12, 4, 6..15; "scan before the first field")]
#[test_case("first(window([1,2,3],2))", 15, 10, 6..12; "all overlapping slots charged together")]
#[test_case("first(zip([1,2],[3,4]))", 17, 12, 6..9; "all zipped slots charged together")]
#[test_case("first(str:split('中,😀',','))", 16, 13, 6..15; "incomplete first field")]
#[test_case("first(str:split('中,😀',','))", 21, 17, 6..15; "incomplete last field")]
#[test_case("len(str:split('中😀',''))", 19, 15, 4..13; "incomplete last scalar")]
#[test_case("concat([1,2],null,[3,4,5])", 15, 14, 0..6; "incomplete first array")]
#[test_case("concat([1,2],null,[3,4,5])", 18, 16, 0..6; "incomplete final array")]
#[test_case("[1,2] as [@x,@y]", 7, 6, 9..16; "binding must pay for both items")]
#[test_case("map(zip([1,2],[3,4]),[x,y]=>@x)", 20, 19, 21..26; "callback must pay for both items")]
fn partial_charges(
    source: &str,
    work: usize,
    used: usize,
    span: std::ops::Range<usize>,
) {
    let p = script(source).bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let actual = observe(program, &[], work);
        assert_eq!(actual.used, used);
        let error = actual.result.unwrap_err();
        assert_eq!(error.limit_reason, Some(LimitReason::Work));
        assert_eq!(
            error.error,
            Error {
                kind: Kind::Limit,
                span: span.clone()
            }
        );
    }
}

#[test_case(106, 104, LimitReason::Work; "zip cannot pay for the pair")]
#[test_case(107, 107, LimitReason::Depth; "zip paid for the pair but it is too deep")]
fn zip_charges_before_checking_result_depth(
    work: usize,
    used: usize,
    reason: LimitReason,
) {
    // The input uses 96 units, the six nodes and two list slots use eight,
    // then zip needs three more. Nesting the input twice exceeds MAX_DEPTH.
    let inputs = [(0..95).fold(Null, |v, _| List([v].into()))];
    let p = script("first(zip([@d],[0]))").bind(&["d"]).unwrap();
    for program in [&p, &p.optimized()] {
        let actual = observe(program, &inputs, work);
        assert_eq!(actual.used, used);
        let error = actual.result.unwrap_err();
        assert_eq!(error.limit_reason, Some(reason));
        assert_eq!(
            error.error,
            Error {
                kind: Kind::Limit,
                span: 6..9
            }
        );
    }
}

#[test]
fn concat_validates_every_argument_before_charging_for_copies() {
    let p = script("concat([1,2],event(0))").bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let actual = observe(program, &[], 1 + 5 + 3);
        assert_eq!(actual.events, [Int(0)]);
        assert_eq!(actual.used, 9);
        assert_eq!(
            actual.result.unwrap_err().error,
            Error {
                kind: Kind::Type,
                span: 0..6
            }
        );
    }
}

#[test_case("sum(map(@xs,x=>event(@x)))"; "aggregate eager values")]
#[test_case("@xs | map(x=>event(@x)) | mean()"; "mean with implicit pipeline")]
#[test_case("zip(@xs,[2,3]) | map([a,b]=>event(@a*@b)) | sum()"; "pairs without materializing rows")]
#[test_case("sum(map(@xs,x=>if(event(@x)==2,int('坏'),'bad')))"; "callback failure before invalid aggregate")]
#[test_case("sum(map(@xs,{event(0); x=>event(@x)}))"; "dynamically prepared callback")]
#[test_case("sum(map(@xs,x=>{event(@x); reduce(range(0,96),null,(a,i)=>[@a])}))"; "depth check follows mapping")]
fn direct_map_aggregates_preserve_work_and_failures(source: &str) {
    let direct = script(source);
    let mut materialized = script(source);
    assert_eq!(
        std::sync::Arc::get_mut(&mut materialized.terms)
            .unwrap()
            .materialize_map_outputs(),
        1
    );
    let direct = direct.bind(&["xs"]).unwrap();
    let materialized = materialized.bind(&["xs"]).unwrap();
    for inputs in [
        Null,
        List([Int(1), Int(2)].into()),
        List([Float(1.), Null, Int(2)].into()),
        List([Text("甲".into()), Int(2)].into()),
    ] {
        let inputs = std::slice::from_ref(&inputs);
        for (direct, materialized) in [
            (&direct, &materialized),
            (&direct.optimized(), &materialized.optimized()),
        ] {
            let used = observe(materialized, inputs, 5000).used;
            for limit in 0..=used + 1 {
                assert_eq!(
                    observe(direct, inputs, limit),
                    observe(materialized, inputs, limit),
                    "{source}: work {limit}, input {inputs:?}"
                );
            }
        }
    }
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
    let source = "map(['a','b'],x=>str:regex_match(@x,@p))";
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
        let start = source.find("str:regex_match").unwrap();
        assert_eq!(
            failure.error,
            Error {
                kind: Kind::Limit,
                span: start..start + "str:regex_match".len()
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
#[test_case("first(range(0,1))", 12..13; "range endpoint")]
#[test_case("first(window([1],1))", 14..15; "window input element")]
#[test_case("first(str:split('中',','))", 16..21; "split source")]
#[test_case("all(range(0,1),x=>true)", 10..11; "range before callback")]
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

#[test_case("map([1,2],x=>str:regex_match('a',@p))", false; "completed")]
#[test_case("any([1,2],x=>str:regex_match('a',@p))", false; "short circuit")]
#[test_case("map([1,2],x=>str:regex_match('a',@p) and int('bad'))", true; "callback error")]
#[test_case("map([1,2],x=>str:regex_extract('a',@p,group=-1))", true; "invalid group")]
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

#[test]
fn observation_failure_preserves_the_execution_allowance() {
    let text = "(n => @n) as @f;1";
    let end = text.len() - 1;
    let program = crate::embed::Source::new(text)
        .sequence_with(&[0..end, end..text.len()], |_| None)
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut work = WorkBudget {
        remaining: LIMIT,
        observation: 0,
        ..WorkBudget::profiled()
    };
    let err = program
        .eval_segments_in(&[], &mut no_host, &mut work, |_| panic!())
        .unwrap_err();
    assert_eq!(err.limit_reason, Some(LimitReason::Work));
    assert_eq!(work.observation, 0);
    assert!(work.remaining() > LIMIT / 2);
    assert_eq!(work.sites().count(), 0);
}

#[test]
fn intermediate_exports_share_observation_work_across_programs() {
    fn segmented(text: &str) -> Program<'_> {
        let split = text.find(';').unwrap() + 1;
        crate::embed::Source::new(text)
            .sequence_with(&[0..split, split..text.len()], |_| None)
            .unwrap()
            .bind(&[])
            .unwrap()
    }

    let first = segmented("(n => @n) as @f;1");
    let second = segmented("(x => @x) as @g;2");
    // One lambda evaluation and one visit to its body.
    let mut work = WorkBudget {
        observation: 2,
        ..WorkBudget::profiled()
    };
    first
        .eval_segments_in(&[], &mut no_host, &mut work, |_| {})
        .unwrap();
    assert_eq!(work.observation, 0);
    assert!(work.remaining() > 0);
    assert_eq!(work.sites().count(), 0);
    let err = second
        .eval_segments_in(&[], &mut no_host, &mut work, |_| panic!())
        .unwrap_err();
    assert_eq!(err.error.kind, Kind::Limit);
    assert_eq!(err.limit_reason, Some(LimitReason::Work));
    assert_eq!(err.error.span, 1..2); // The lambda starts at x.
    assert_eq!(work.sites().count(), 0);

    let plain = parse("1 + 2").unwrap().bind(&[]).unwrap();
    assert_eq!(
        plain
            .eval_detailed_in(&[], &mut no_host, &mut work)
            .unwrap(),
        Some(Int(3))
    );
    assert!(work.sites().any(|s| s.span == (2..3) && s.visits == 1));
    let mut parts = Vec::new();
    second
        .eval_segments_in(&[], &mut no_host, &mut WorkBudget::default(), |part| {
            parts.push(part)
        })
        .unwrap();
    assert_eq!(parts.len(), 2);
    assert!(matches!(parts[0].bindings.get("g"), Some(Lambda(_))));
    assert_eq!(parts[1].result, Some(Int(2)));
}
