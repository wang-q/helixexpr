//! The positional count does not depend on which options are supplied.
use crate::{
    errors::{Stage::*, fails_at, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*, ast, builtin_arity, parse_with_functions};
use test_case::test_case;

#[test_case("range", "0", "6", "step", "2", List([Int(0), Int(2), Int(4)].into()))]
#[test_case("str:regex_extract", "'x42'", "'x([0-9]+)'", "group", "1", Text("42".into()))]
#[test_case("slice", "[1,2,3]", "0", "end", "2", List([Int(1), Int(2)].into()))]
#[test_case("str:substr", "'中a😀'", "1", "length", "1", Text("a".into()))]
#[test_case("str:truncate", "'abcd'", "3", "suffix", "'…'", Text("ab…".into()))]
#[test_case("window", "[1,2,3]", "2", "step", "2", List([List([Int(1),Int(2)].into())].into()))]
fn named_only(
    name: &str,
    first: &str,
    second: &str,
    key: &str,
    value: &str,
    expected: Value,
) {
    assert_eq!(builtin_arity(name), Some(2..=2));
    for source in [
        format!("{name}({first},{second},{key}={value})"),
        format!("{first} | {name}({second},{key}={value})"),
        format!("{first} | {name}(_,{second},{key}={value})"),
        format!("{second} | {name}({first},_,{key}={value})"),
        format!("{value} | {name}({first},{second},{key}=_)"),
    ] {
        check(&source, expected.clone());
        let tree = ast::parse(&source).unwrap();
        assert_eq!(ast::parse(&tree.format()), Ok(tree));
    }
    for call in [
        format!("{name}({first},{second},{value})"),
        format!("{first} | {name}({second},{value})"),
        format!("{first} | {name}({key}=_)"),
        format!("{name}({first},{key}={value})"),
    ] {
        fails_on(&format!("'中'; if(false,{call},1)"), Check, Arity, name);
    }
    let duplicate = format!("'中'; {name}({first},{second},{key}=0,{key}=1)");
    let start = duplicate.rfind(key).unwrap();
    fails_at(&duplicate, Grammar, Duplicate, start..start + key.len());
    let wrong = format!("'中'; {name}({first},{second},错=1)");
    fails_on(&wrong, Check, UnknownName, "错");
    let overridden = format!("{name}({first},{second},{key}={value})");
    let host = [(name, 2)];
    if name.starts_with("str:") {
        parse_with_functions(&overridden, &host).unwrap();
        return;
    }
    let error = parse_with_functions(&overridden, &host).unwrap_err();
    assert_eq!(error.kind, UnknownName);
    assert_eq!(&overridden[error.span], key);
}

#[test_case("std:range", "0,3", "step", "2", List([Int(0),Int(1),Int(2)].into()))]
#[test_case("str:regex_extract", "'x42','x([0-9]+)'", "group", "1", Text("x42".into()))]
#[test_case("std:slice", "[1,2,3],1", "end", "2", List([Int(2),Int(3)].into()))]
#[test_case("str:substr", "'中a😀',1", "length", "1", Text("a😀".into()))]
#[test_case("str:truncate", "'abcdef',4", "suffix", "'…'", Text("a...".into()))]
#[test_case("std:window", "[1,2,3],2", "step", "2", List([List([Int(1),Int(2)].into()), List([Int(2),Int(3)].into())].into()))]
fn registered_value_distinguishes_omission_from_explicit_null(
    full: &str,
    args: &str,
    key: &str,
    value: &str,
    omitted: Value,
) {
    for target in [full.to_owned(), format!("first([{full}])")] {
        let calls = format!("{target} as @f; @f({args},{key}={value}); ");
        check(&format!("{calls}@f({args})"), omitted.clone());
        fails_on(&format!("{calls}@f({args},{key}=null)"), Eval, Type, full);
    }
}

#[test_case("range(4)")]
#[test_case("4 | range()")]
#[test_case("4 | range(_)")]
#[test_case("range(4,step=2)")]
fn range_requires_a_start_and_end(source: &str) {
    fails_on(source, Check, Arity, "range");
}

#[test_case("4 | range(0,_)")]
#[test_case("range(0 as @lo,@lo+4)")]
fn explicit_origin(source: &str) {
    check(source, List([Int(0), Int(1), Int(2), Int(3)].into()));
}
