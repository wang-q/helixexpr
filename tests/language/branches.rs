use helixexpr::{Error, Kind::*, Value, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage::*, fails_on};
use crate::support::check;

// Perl t/op/cond.t exercises both literal and runtime conditions.
#[test_case("not 2 == 1"; "not after comparison")]
#[test_case("not not true"; "double negation")]
#[test_case("true or false and false"; "or after and")]
#[test_case("true or 1%false > 0"; "or skips remainder")]
#[test_case("5 == 5.0"; "equal mixed numbers")]
#[test_case("9007199254740993 > 9007199254740992.0"; "large integer above float")]
#[test_case("9223372036854775807 < 9223372036854775808.0"; "maximum integer below float")]
#[test_case("-1 > -1.5"; "negative integer above fraction")]
#[test_case("3 != 4"; "unequal integers")]
#[test_case("2 <= 2 and 3 >= 2"; "both inclusive bounds")]
fn branches(source: &str) {
    check(source, Bool(true));
}

#[test_case("false and (9223372036854775807 + 1)", Bool(false); "and skips overflow")]
#[test_case("false and 2**63 > 1", Bool(false); "and skips power")]
#[test_case("if(true, 7, 1 % false)", Int(7); "if skips remainder")]
fn short_circuit(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn unselected_branch_requires_bound_inputs() {
    fails_on("if(true, 7, @missing)", Bind, UnknownName, "@missing");
}

#[test]
fn selected_branch_can_change_after_an_error() {
    let p = parse("if(@flag, 7, 1 % false)")
        .unwrap()
        .bind(&["flag"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        for flag in [true, false, true] {
            assert_eq!(
                program.eval(&[Bool(flag)]),
                if flag {
                    Ok(Some(Int(7)))
                } else {
                    Err(Error {
                        kind: Type,
                        span: 15..16,
                    })
                }
            );
        }
    }
}

#[test_case(Float(f64::MIN_POSITIVE), true; "small positive float")]
#[test_case(Text("0".into()), true; "text zero")]
#[test_case(List([Null].into()), true; "nonempty list")]
#[test_case(List([List([Text("x".into()), Null].into())].into()), true; "association")]
#[test_case(Null, false; "null")]
#[test_case(Float(-0.0), false; "negative zero")]
#[test_case(Int(0), false; "integer zero")]
#[test_case(Text(String::new().into()), false; "empty text")]
#[test_case(List([].into()), false; "empty list")]
fn table_conditions_short_circuit_at_runtime(value: Value, truthy: bool) {
    let p = parse("if(@x,1,1%false)").unwrap().bind(&["x"]).unwrap();
    let expected = if truthy {
        Ok(Some(Int(1)))
    } else {
        Err(Error {
            kind: Type,
            span: 9..10,
        })
    };
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(std::slice::from_ref(&value)), expected);
    }
}

#[test]
fn null_fallback_evaluates_the_source_once_and_only_requests_a_missing_value() {
    let p = helixexpr::parse_with_functions(
        "read() | if(is_null(_), fallback(), _)",
        &[("read", 0), ("fallback", 0)],
    )
    .unwrap()
    .bind(&[])
    .unwrap();
    for program in [&p, &p.optimized()] {
        for input in [
            Int(0),
            Bool(false),
            Text("".into()),
            List([].into()),
            Null,
            Int(1),
        ] {
            let mut calls = Vec::new();
            let result = program.eval_with(&[], &mut |name, _| {
                calls.push(name.to_owned());
                Ok(if name == "read" {
                    input.clone()
                } else {
                    Int(9)
                })
            });
            if input == Null {
                assert_eq!(calls, ["read", "fallback"]);
                assert_eq!(result, Ok(Some(Int(9))));
            } else {
                assert_eq!(calls, ["read"]);
                assert_eq!(result, Ok(Some(input)));
            }
        }
    }
}

#[test_case("null | if(is_null(_),null,nth(_,1.5)) | if(is_null(_),9,_)", Int(9); "skip one call and continue")]
#[test_case("0 | if(is_null(_),int('bad'),_)", Int(0); "skip a failing fallback")]
#[test_case("null | list() | if(is_null(_),9,_)", List([].into()); "conversion before fallback")]
#[test_case("null | if(is_null(_),9,_) | list()", List([Int(9)].into()); "fallback before conversion")]
fn null_branch_in_pipeline(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("0 | if(is_null(_),unknown(),_)", Check, UnknownName, "unknown"; "unselected call")]
#[test_case("0 | if(is_null(_),@missing,_)", Bind, UnknownName, "@missing"; "unselected input")]
#[test_case("int('bad') | if(is_null(_),9,_)", Eval, Type, "int"; "source error")]
#[test_case("null | if(is_null(_),int('bad'),_)", Eval, Type, "int"; "selected fallback error")]
fn null_branch_diagnostics(
    source: &str,
    stage: crate::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}
