//! CEL's regex_ext and CEL-C++ regex_precompilation_optimization_test.cc
//! suggest the inputs. HelixExpr uses Rust's capture syntax and replaces all matches.
use crate::support::check;
use helixexpr::{Error, Kind, Session, Value, Value::*, parse};
use test_case::test_case;

#[test_case("", Text("中".into()); "implicit whole match")]
#[test_case(",group=0", Text("中".into()); "explicit whole match")]
#[test_case(",group=1", Null; "other branch")]
#[test_case(",group=2", Text("中".into()); "participating group")]
#[test_case(",group=3", Text("".into()); "empty group")]
#[test_case(",group=4", Null; "outside the pattern")]
#[test_case(",group=9223372036854775807", Null; "larger than a wasm index")]
fn extract_uses_the_first_match(group: &str, expected: Value) {
    check(
        &format!("str:regex_extract('!中a','(a)|(中)()'{group})"),
        expected,
    );
}

#[test_case("a中bc中!", "(中)", "", "abc!"; "delete both matches")]
#[test_case("a中bc中!", "(中)", "😀", "a😀bc😀!"; "literal with unused capture")]
#[test_case("a中bc中!", "(中)", "$$", "a$bc$!"; "escaped dollar requires expansion")]
#[test_case("abc", "b*", "Z", "ZaZcZ"; "next empty match skips the previous end")]
#[test_case("abc", "c?$", "Z", "abZ"; "no second replacement at end")]
#[test_case("aa", "^a", "X", "Xa"; "start anchor does not restart")]
#[test_case("a\n中\n", "(?m)^", "|", "|a\n|中\n|"; "empty final line")]
#[test_case("a😀b", "x*", "Z", "ZaZ😀ZbZ"; "empty matches advance by scalar")]
#[test_case("e\u{301}", "x*", "_", "_e_\u{301}_"; "combining mark is its own scalar")]
#[test_case("a-中文😀", r"\b", "|", "|a|-|中文|😀"; "unicode word boundaries")]
#[test_case("中a b", r"\b\w", "X", "Xa X"; "consuming match at word boundary")]
#[test_case("1234567890", "(1)(2)(3)(4)(5)(6)(7)(8)(9)(0)", "$10-${10}a-$1-$11", "0-0a-1-"; "two digit capture and missing group")]
#[test_case("a中a", "(?P<n_1>a)|(?P<n>中)", "$n_1-$n!", "a-!-中!a-!"; "alternating named captures")]
#[test_case("中", "(?P<x>中)", "$x甲${x}x-$xx", "中甲中x-"; "unbraced name only absorbs ASCII")]
#[test_case("12", "([0-9])", "$$$1$$", "$1$$2$"; "literal dollars around a capture")]
#[test_case("🦀🦀", "(🦀)", "$0$1", "🦀🦀🦀🦀"; "adjacent multibyte matches")]
fn replace_with_literal_computed_and_input_patterns(
    subject: &str,
    pattern: &str,
    template: &str,
    expected: &str,
) {
    let want = Text(expected.into());
    check(
        &format!("str:regex_replace('{subject}','{pattern}','{template}')"),
        want.clone(),
    );
    check(
        &format!(
            "str:concat('','{pattern}') | str:regex_replace('{subject}',_,'{template}')"
        ),
        want.clone(),
    );
    let p = parse("@s | str:regex_replace(@pattern,@template)")
        .unwrap()
        .bind(&["s", "pattern", "template"])
        .unwrap();
    let input = [
        Text(subject.into()),
        Text(pattern.into()),
        Text(template.into()),
    ];
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&input), Ok(Some(want.clone())), "{input:?}");
    }
}

#[test_case("str:regex_match('中2',@p)", [Bool(true), Bool(false), Bool(true), Bool(true)]; "match")]
#[test_case("'中2' | str:regex_extract(@p,group=1)", [Text("中".into()), Null, Text("2".into()), Text("中".into())]; "extract")]
#[test_case("@p | str:regex_replace('中2',_, '<$1>')", [Text("<中>2".into()), Text("中2".into()), Text("中<2>".into()), Text("<中>2".into())]; "replace")]
fn callbacks_use_the_current_pattern_within_one_evaluation(
    call: &str,
    expected: [Value; 4],
) {
    let source = format!("map(['(中)','(x)','([0-9])','(中)'],p=>{call})");
    check(&source, List(expected.into()));
}

#[test]
fn one_traversal_can_read_both_captured_and_current_patterns() {
    let source = "if(@__index==1,x=>str:regex_match(@x,@p),@__f) as @__f; \
                  map(['a','b'],x=>[@__f(@x),str:regex_match(@x,@p)])";
    let expr = parse(source).unwrap();
    let mut rows = Session::new(&expr, &["p"], &[]).unwrap();
    let pair = |old: bool, new: bool| List([Bool(old), Bool(new)].into());
    let expected = |a: bool, b: bool| Some(List([pair(true, a), pair(false, b)].into()));
    assert_eq!(rows.eval_fields(&[b"a"], 1, ""), Ok(expected(true, false)));
    rows.rebind(&["other", "p"]).unwrap();
    assert_eq!(
        rows.eval_fields(&[b"a", b"b"], 2, ""),
        Ok(expected(false, true))
    );
    let start = source.rfind("str:regex_match").unwrap();
    assert_eq!(
        rows.eval_fields(&[b"a", b"("], 3, ""),
        Err(Error {
            kind: Kind::Domain,
            span: start..start + "str:regex_match".len()
        })
    );
    assert_eq!(
        rows.eval_fields(&[b"b", b"a"], 3, ""),
        Ok(expected(true, false))
    );
}

#[test_case("str:regex_match(@s,@p)", Bool(true), Bool(false), Bool(true); "match")]
#[test_case("@s | str:regex_extract(@p,group=1)", Text("中".into()), Null, Text("2".into()); "capture")]
#[test_case("@p | str:regex_replace(@s,_, '<$1>')", Text("<中>2<中>".into()), Text("中2中".into()), Text("中<2>中".into()); "replace")]
fn changing_the_pattern_after_success_failure_and_no_match(
    source: &str,
    first: Value,
    missing: Value,
    second: Value,
) {
    let expr = parse(source).unwrap();
    assert!(expr.regex_warnings().is_empty());
    let p = expr.bind(&["s", "p"]).unwrap();
    let start = source.find("str:regex_").unwrap();
    let end = start + source[start..].find('(').unwrap();
    for program in [&p, &p.optimized()] {
        let eval =
            |pattern: &str| program.eval(&[Text("中2中".into()), Text(pattern.into())]);
        assert_eq!(eval("(中)"), Ok(Some(first.clone())));
        assert_eq!(
            eval("["),
            Err(Error {
                kind: Kind::Domain,
                span: start..end
            })
        );
        assert_eq!(eval("(x)"), Ok(Some(missing.clone())));
        assert_eq!(eval("([0-9])"), Ok(Some(second.clone())));
        assert_eq!(eval("(中)"), Ok(Some(first.clone())));
    }
}
