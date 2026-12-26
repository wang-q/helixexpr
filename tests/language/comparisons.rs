//! Pairwise comparisons, adapted from CEL conformance comparisons.textproto,
//! CEL-Java ComparisonFunctionsTest and CEL-C++ comparison_functions_test.cc.
use crate::{
    errors::{Stage::Eval, fails_on},
    support::{check, values},
};
use helixexpr::{Error, Kind, Value, Value::*, parse};
use std::cmp::Ordering;
use test_case::test_case;

// Each row is one equivalence class of sort keys, in ascending order.
// In particular the integer neighbors were not converted to f64 to rank them.
fn ordered_keys() -> Vec<Vec<Value>> {
    vec![
        vec![Null],
        vec![Bool(false)],
        vec![Bool(true)],
        vec![Float(f64::NEG_INFINITY)],
        vec![Float(-9_223_372_036_854_777_856.0)],
        vec![Int(i64::MIN), Float(-9_223_372_036_854_775_808.0)],
        vec![Int(i64::MIN + 1)],
        vec![Int(-9_007_199_254_740_993)],
        vec![Int(-9_007_199_254_740_992), Float(-9_007_199_254_740_992.0)],
        vec![Float(-1.5)],
        vec![Int(-1)],
        vec![Float(-f64::from_bits(1))],
        vec![Float(-0.0), Int(0), Float(0.0)],
        vec![Float(f64::from_bits(1))],
        vec![Int(1), Float(1.0)],
        vec![Float(1.5)],
        vec![Int(9_007_199_254_740_992), Float(9_007_199_254_740_992.0)],
        vec![Int(9_007_199_254_740_993)],
        vec![Float(9_223_372_036_854_774_784.0)],
        vec![Int(i64::MAX)],
        vec![Float(9_223_372_036_854_775_808.0)],
        vec![Float(f64::INFINITY)],
        vec![
            Float(f64::NAN),
            Float(f64::from_bits(0xfff8_0000_0000_0042)),
        ],
        vec![Text("".into())],
        vec![Text("\0".into())],
        vec![Text("1".into())],
        vec![Text("10".into())],
        vec![Text("2".into())],
        vec![Text("e\u{301}".into())],
        vec![Text("é".into())],
        vec![Text("中".into())],
        vec![Text("中文".into())],
        vec![Text("\u{e000}".into())],
        vec![Text("😀".into())],
        vec![List([].into())],
        vec![List([Null].into())],
        vec![List([Int(1)].into()), List([Float(1.0)].into())],
        vec![List([Int(1), Null].into())],
        vec![List([List([Null].into())].into())],
        vec![
            DateTime("2000-01-01T00:00:00Z".parse().unwrap()),
            DateTime("1999-12-31T19:00:00-05:00".parse().unwrap()),
        ],
        vec![DateTime("2000-01-01T00:00:00.000000001Z".parse().unwrap())],
    ]
}

fn pairs(mut check: impl FnMut(&Value, &Value, Ordering)) {
    let groups = ordered_keys();
    for (i, left) in groups.iter().enumerate() {
        for (j, right) in groups.iter().enumerate() {
            for a in left {
                for b in right {
                    check(a, b, i.cmp(&j));
                }
            }
        }
    }
}

fn number(v: &Value) -> bool {
    matches!(v, Int(_) | Float(_))
}

fn nan(v: &Value) -> bool {
    matches!(v, Float(x) if x.is_nan())
}

#[test_case("=="; "value equality")]
#[test_case("!="; "value inequality")]
#[test_case("<"; "less")]
#[test_case("<="; "less or equal")]
#[test_case(">"; "greater")]
#[test_case(">="; "greater or equal")]
fn comparisons_by_value(op: &str) {
    let source = format!("@甲 {op} @乙");
    let p = parse(&source).unwrap().bind(&["甲", "乙"]).unwrap();
    let optimized = p.optimized();
    pairs(|a, b, order| {
        let unordered = nan(a) || nan(b);
        let equals = order.is_eq() && !unordered;
        let can_order =
            number(a) && number(b) || matches!((a, b), (DateTime(_), DateTime(_)));
        let expected = match op {
            "==" => Ok(Some(Bool(equals))),
            "!=" => Ok(Some(Bool(!equals))),
            _ if !can_order => Err(Error {
                kind: Kind::Type,
                span: 5..5 + op.len(),
            }),
            "<" => Ok(Some(Bool(!unordered && order.is_lt()))),
            "<=" => Ok(Some(Bool(!unordered && order.is_le()))),
            ">" => Ok(Some(Bool(!unordered && order.is_gt()))),
            ">=" => Ok(Some(Bool(!unordered && order.is_ge()))),
            _ => unreachable!(),
        };
        for program in [&p, &optimized] {
            assert_eq!(
                program.eval(&[a.clone(), b.clone()]),
                expected,
                "{a:?} {op} {b:?}"
            );
        }
    });
}

#[test]
fn repeated_literal_membership_uses_exact_keys_across_bindings() {
    let numbers = (1..=128)
        .map(|i| (i * 37 % 129).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let source =
        format!("contains([{numbers},null,true,0,1.0,NaN,9007199254740993,'中'],@key)");
    let expr = parse(&source).unwrap();
    let left = expr.bind(&["key", "unused"]).unwrap();
    let right = expr.bind(&["unused", "key"]).unwrap().optimized();
    for _ in 0..32 {
        assert_eq!(left.eval(&[Int(129), Null]), Ok(Some(Bool(false))));
    }
    for (key, found) in [
        (Float(-0.0), true),
        (Float(1.0), true),
        (Int(37), true),
        (Float(f64::NAN), true),
        (Int(9_007_199_254_740_993), true),
        (Float(9_007_199_254_740_992.0), false),
        (Bool(true), true),
        (Bool(false), false),
        (Null, true),
        (Text("中".into()), true),
        (Text("1".into()), false),
        (List([Int(1)].into()), false),
    ] {
        let expected = Ok(Some(Bool(found)));
        assert_eq!(left.eval(&[key.clone(), Null]), expected);
        assert_eq!(right.eval(&[Null, key]), expected);
    }
}

#[test_case(false; "top level")]
#[test_case(true; "inside a shared sublist")]
fn keys_distinguish_equality_membership_and_stable_order(nested: bool) {
    let source = "[@a==@b,contains([@a],@b),unique([@a,@b]),sort([@a,@b]),\
         sort_by([@a,@b],x=>@x),chunk_by([@a,@b],x=>@x),frequency([@a,@b]),\
         collect_by([@a,@b],x=>@x)]";
    let p = parse(source).unwrap().bind(&["a", "b"]).unwrap();
    let optimized = p.optimized();
    let wrap = |v: &Value| {
        if nested {
            List([Int(7), v.clone()].into())
        } else {
            v.clone()
        }
    };
    pairs(|a, b, order| {
        let equal = order.is_eq() && !(nan(a) || nan(b));
        let args = [wrap(a), wrap(b)];
        assert_eq!(args[0].compare(&args[1]), Some(order), "{args:?}");
        let distinct = if order.is_eq() {
            List([args[0].clone()].into())
        } else {
            List(args.clone().into())
        };
        let mut sorted = args.clone();
        if order.is_gt() {
            sorted.reverse();
        }
        let sorted = List(sorted.into());
        let chunks = if order.is_eq() {
            List([List(args.clone().into())].into())
        } else {
            List(args.clone().map(|v| List([v].into())).into())
        };
        let counts = if order.is_eq() {
            List([List([args[0].clone(), Int(2)].into())].into())
        } else {
            List(args.clone().map(|v| List([v, Int(1)].into())).into())
        };
        let collected = if order.is_eq() {
            List([List([args[0].clone(), List(args.clone().into())].into())].into())
        } else {
            List(
                args.clone()
                    .map(|v| List([v.clone(), List([v].into())].into()))
                    .into(),
            )
        };
        let expected = List(
            [
                Bool(equal),
                Bool(order.is_eq()),
                distinct,
                sorted.clone(),
                sorted,
                chunks,
                counts,
                collected,
            ]
            .into(),
        );
        for program in [&p, &optimized] {
            let actual = program.eval(&args).unwrap().unwrap();
            assert!(
                values::equivalent(&actual, &expected),
                "{args:?}: got {actual:?}, expected {expected:?}"
            );
        }
    });
}

// Key validation must not stop at the first mismatch, a shared pointer,
// a membership hit or a collection too small to need a comparison.
#[test_case("@r == [2,[]]", "=="; "left after mismatch")]
#[test_case("[2,[]] != @r", "!="; "right after mismatch")]
#[test_case("[] == @r", "=="; "different lengths")]
#[test_case("@r != null", "!="; "different types")]
#[test_case("@r == @r", "=="; "same shared value")]
#[test_case("contains([],@r)", "contains"; "empty haystack")]
#[test_case("contains([2,@r],2)", "contains"; "already found")]
#[test_case("unique([@r])", "unique"; "single distinct item")]
#[test_case("frequency([@r])", "frequency"; "single counted item")]
#[test_case("sort([@r])", "sort"; "nothing to reorder")]
#[test_case("sort_by([1],n=>@r)", "sort_by"; "invalid projected key")]
#[test_case("chunk_by([1],n=>@r)", "chunk_by"; "invalid key even for a single item")]
#[test_case("collect_by([1],n=>@r)", "collect_by"; "invalid first group key")]
fn nested_functions_in_keys(expression: &str, token: &str) {
    let source = format!("['甲',[[x=>@x]]] as @r; {expression}");
    fails_on(&source, Eval, Kind::Type, token);
}

#[test]
fn stable_sort_can_move_functions_as_payload() {
    check(
        "map([21,12,13],n=>[floor(@n/10),x=>@n+@x]) as @rows; \
         sort_by(@rows,r=>first(@r)) as @sorted; \
         [map(@sorted,r=>last(@r)(100)),map(@rows,r=>last(@r)(0))]",
        List(
            [
                List([Int(112), Int(113), Int(121)].into()),
                List([Int(21), Int(12), Int(13)].into()),
            ]
            .into(),
        ),
    );
}

#[test_case("min", Ordering::Less)]
#[test_case("max", Ordering::Greater)]
fn extrema_keep_the_first_tie_and_propagate_nan(name: &str, preferred: Ordering) {
    let source = format!("[{name}(@a,@b),{name}([@a,null,@b]),{name}(@a,[@b])]");
    let p = parse(&source).unwrap().bind(&["a", "b"]).unwrap();
    let optimized = p.optimized();
    pairs(|a, b, order| {
        if !(number(a) && number(b) || matches!((a, b), (DateTime(_), DateTime(_)))) {
            return;
        }
        let chosen = if nan(b) || !nan(a) && order.reverse() == preferred {
            b
        } else {
            a
        };
        let expected = List(vec![chosen.clone(); 3].into());
        let input = [a.clone(), b.clone()];
        for program in [&p, &optimized] {
            let actual = program.eval(&input).unwrap().unwrap();
            assert!(
                values::equivalent(&actual, &expected),
                "{input:?}: got {actual:?}, expected {expected:?}"
            );
        }
    });
}

#[test_case("str:eq")]
#[test_case("str:ne")]
#[test_case("str:lt")]
#[test_case("str:le")]
#[test_case("str:gt")]
#[test_case("str:ge")]
#[test_case("str:min")]
#[test_case("str:max")]
fn text_comparisons_require_two_strings(name: &str) {
    let source = format!("{name}(@甲,@乙)");
    let p = parse(&source).unwrap().bind(&["甲", "乙"]).unwrap();
    let optimized = p.optimized();
    pairs(|a, b, order| {
        let expected = match (a, b) {
            (Text(_), Text(_)) => Ok(Some(match name {
                "str:eq" => Bool(order.is_eq()),
                "str:ne" => Bool(order.is_ne()),
                "str:lt" => Bool(order.is_lt()),
                "str:le" => Bool(order.is_le()),
                "str:gt" => Bool(order.is_gt()),
                "str:ge" => Bool(order.is_ge()),
                "str:min" => if order.is_gt() { b } else { a }.clone(),
                "str:max" => if order.is_lt() { b } else { a }.clone(),
                _ => unreachable!(),
            })),
            _ => Err(Error {
                kind: Kind::Type,
                span: 0..name.len(),
            }),
        };
        for program in [&p, &optimized] {
            assert_eq!(
                program.eval(&[a.clone(), b.clone()]),
                expected,
                "{name}({a:?}, {b:?})"
            );
        }
    });
    fails_on(
        &format!("{name}('a',x=>int('bad'))"),
        Eval,
        Kind::Type,
        name,
    );
}

// Preserve the scalar spellings used by scripts that opt into conversion.
#[test_case("str:eq")]
#[test_case("str:ne")]
#[test_case("str:lt")]
#[test_case("str:le")]
#[test_case("str:gt")]
#[test_case("str:ge")]
fn explicit_scalar_text_comparisons(name: &str) {
    let inputs = [
        (Int(10), "10"),
        (Float(2.0), "2"),
        (Float(-0.0), "-0"),
        (Float(f64::NAN), "NaN"),
        (Bool(true), "true"),
        (Text("true".into()), "true"),
        (Text("2".into()), "2"),
        (Text("2\0".into()), "2\0"),
        (Text("é".into()), "é"),
        (Text("e\u{301}".into()), "e\u{301}"),
        (
            DateTime("2000-01-01T01:00:00+01:00".parse().unwrap()),
            "2000-01-01T00:00:00+00:00",
        ),
        (
            Text("2000-01-01T00:00:00+00:00".into()),
            "2000-01-01T00:00:00+00:00",
        ),
    ];
    let source = format!("{name}(str(@甲),str(@乙))");
    let p = parse(&source).unwrap().bind(&["甲", "乙"]).unwrap();
    for program in [&p, &p.optimized()] {
        for (a, x) in &inputs {
            for (b, y) in &inputs {
                let expected = match name {
                    "str:eq" => x == y,
                    "str:ne" => x != y,
                    "str:lt" => x < y,
                    "str:le" => x <= y,
                    "str:gt" => x > y,
                    "str:ge" => x >= y,
                    _ => unreachable!(),
                };
                assert_eq!(
                    program.eval(&[a.clone(), b.clone()]),
                    Ok(Some(Bool(expected))),
                    "{name}(str({a:?}), str({b:?}))"
                );
            }
        }
    }
}
