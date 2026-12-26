use super::*;
use test_case::test_case;

fn reference(name: &str) -> Expr {
    Expr::FunctionRef(name.into())
}

#[test]
fn a_qualified_name_can_denote_a_value_a_call_or_a_pipe_target() {
    for (source, expected) in [
        ("std:abs", reference("std:abs")),
        (
            "std:abs(2)",
            Expr::Call {
                name: "std:abs".into(),
                args: vec![Expr::Int(2)],
            },
        ),
        (
            "(std:abs)(2)",
            Expr::Apply {
                callee: Box::new(reference("std:abs")),
                args: vec![Expr::Int(2)],
            },
        ),
        (
            "2 | std:abs()",
            Expr::Pipe {
                left: Box::new(Expr::Int(2)),
                right: Box::new(PipeRight::Call {
                    name: "std:abs".into(),
                    args: vec![],
                }),
            },
        ),
        (
            "2 | std:abs(_)",
            Expr::Pipe {
                left: Box::new(Expr::Int(2)),
                right: Box::new(PipeRight::CallWithPlaceholder {
                    name: "std:abs".into(),
                    args: vec![Expr::Underscore],
                }),
            },
        ),
        ("date:parse", reference("date:parse")),
        (
            "date:now()",
            Expr::Call {
                name: "date:now".into(),
                args: vec![],
            },
        ),
        (
            "@date:parse",
            Expr::Field(Box::new(Expr::col_name("date")), "parse".into()),
        ),
        (
            "@str:len",
            Expr::Field(Box::new(Expr::col_name("str")), "len".into()),
        ),
    ] {
        assert_eq!(parse(source).unwrap(), expected, "{source}");
        assert_eq!(display::round_trip(&expected), source);
        assert_eq!(expected.header_names(&[]), [source]);
        let (_, result) = helixexpr::parse_with_result_ast(source, |name| {
            assert!(
                name == "date:now",
                "unexpected host name {name} in {source}"
            );
            (name == "date:now").then_some(0..=0)
        })
        .unwrap();
        assert_eq!(result, Some(expected), "{source}");
    }
}

#[test_case("map([1,2],std:abs)", "map([1, 2], std:abs)"; "callback")]
#[test_case("std : // test\n abs (-2)", "std:abs(-2)"; "spacing")]
#[test_case("库:长度 as @f; @f(3)", "库:长度 as @f;@f(3)"; "host name")]
#[test_case("std:window([1,2],1,step=2)", "std:window([1, 2], 1, step=2)"; "option")]
#[test_case("str:len()", "str:len()"; "arity unchecked")]
#[test_case("1|m:f()", "1 | m:f()"; "name unchecked")]
#[test_case("1|m:q (2)", "1 | m:q (2)"; "raw opener")]
#[test_case("@str:len('a')", r#"@str:len("a")"#; "field")]
#[test_case("(str:len)(@s)", "(str:len)(@s)"; "grouped value")]
#[test_case("date:parse('0','%s')", r#"date:parse("0", "%s")"#; "date parse")]
#[test_case("date:from_rfc3339('2024-01-01T00:00:00Z')", r#"date:from_rfc3339("2024-01-01T00:00:00Z")"#; "date reader")]
#[test_case("date:now()", "date:now()"; "date clock")]
fn format_qualified_names(source: &str, formatted: &str) {
    let tree = parse(source).unwrap();
    assert_eq!(display::round_trip(&tree), formatted);
    assert_eq!(tree.header_names(&[]).len(), 1);
}

#[test_case("std:", "", ""; "missing member")]
#[test_case("str:", ":", "len()"; "repeated colon")]
#[test_case("std:", "@中", "()"; "dynamic member")]
#[test_case("std:", "null", ""; "reserved member")]
#[test_case("std:", "'len'", "()"; "quoted member")]
#[test_case("std:abs(", "", ""; "unfinished call")]
#[test_case("std:abs(", "_", ")"; "no partial application")]
#[test_case("map([1],", "abs", ")"; "no bare names")]
#[test_case("2 | std:abs", "", ""; "pipe calls require parentheses")]
#[test_case("date:", "", ""; "date missing member")]
fn reject_incomplete_names_and_ambiguous_shorthand(
    prefix: &str,
    token: &str,
    suffix: &str,
) {
    let at = prefix.len();
    reject(
        &format!("{prefix}{token}{suffix}"),
        Kind::Syntax,
        at..at + token.len(),
    );
}
