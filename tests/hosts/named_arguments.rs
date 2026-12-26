use helixexpr::{
    Error, Kind,
    Value::{self, *},
    ast::{self, Expr},
    embed::Source,
};
use std::ops::RangeInclusive;
use test_case::test_case;

fn document(text: &str) -> Source<'_> {
    Source::new(text).with_named_arguments(|name| match name {
        "record" | "if" => Some(&["size", "颜色", "min", "pair"]),
        "options" => Some(&["size"]),
        _ => None,
    })
}

fn registry(name: &str) -> Option<RangeInclusive<usize>> {
    match name {
        "record" | "tap" => Some(1..=1),
        "options" => Some(0..=0),
        _ => None,
    }
}

fn pair(key: &str, value: Value) -> Value {
    List([Text(key.into()), value].into())
}

#[test_case("record(10,size=3)" ; "direct")]
#[test_case("10 | record(size=3)" ; "implicit receiver")]
#[test_case("10 | record(_,size=3)" ; "explicit receiver")]
#[test_case("3 | record(10,size=_)" ; "placeholder in named value")]
#[test_case("record(10,size={ 1 as @a; @a+2 })" ; "block")]
#[test_case("record(10,size=[1,2] | map(x=>@x) | sum())" ; "nested pipe")]
fn positional_arity_excludes_the_options_record(source: &str) {
    let p = document(source)
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let out = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "record");
            assert_eq!(args, [Int(10), List([pair("size", Int(3))].into())]);
            Ok(Int(13))
        });
        assert_eq!(out, Ok(Some(Int(13))));
    }
}

#[test]
fn ordered_options_share_bindings_and_keep_positional_arrays_separate() {
    let text = "tap(1) | record([['k',_]], 颜色=tap(2) as @x, size=tap(@x+1), min=_==1, pair=options(size=null))";
    let expr = document(text).program_with_registry(registry).unwrap();
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let mut log = vec![];
        let result = p.eval_with(&[], &mut |name, args| match (name, args) {
            ("tap", [Int(n)]) => {
                log.push(*n);
                Ok(Int(*n))
            }
            ("options", [v]) => Ok(v.clone()),
            ("record", [pos, named]) => {
                assert_eq!(*pos, List([pair("k", Int(1))].into()));
                Ok(named.clone())
            }
            _ => panic!("{name} {args:?}"),
        });
        assert_eq!(log, [1, 2, 3]);
        assert_eq!(
            result,
            Ok(Some(List(
                [
                    pair("颜色", Int(2)),
                    pair("size", Int(3)),
                    pair("min", Bool(true)),
                    pair("pair", List([pair("size", Null)].into())),
                ]
                .into()
            )))
        );
    }
}

#[test]
fn empty_options_are_explicit_only_for_registered_calls() {
    let p = document("if(true, record(tap([])), record(2,size=tap(0)))")
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut calls = vec![];
    let out = p.eval_with(&[], &mut |name, args| {
        calls.push(name.to_owned());
        let empty = List([].into());
        match name {
            "tap" => assert_eq!(args, [empty]),
            "record" => assert_eq!(args, [empty.clone(), empty]),
            _ => panic!("{name}"),
        };
        Ok(args[0].clone())
    });
    assert_eq!(out, Ok(Some(List([].into()))));
    assert_eq!(calls, ["tap", "record"]);
    assert_eq!(
        document("if(true,1,size=2)")
            .program_with_registry(registry)
            .unwrap_err()
            .kind,
        Kind::Syntax
    );
    let p = document("if(3,size=2)")
        .program_with_registry(|n| (n == "if").then_some(1..=1))
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(
        p.eval_with(&[], &mut |_, args| Ok(args[1].clone())),
        Ok(Some(List([pair("size", Int(2))].into())))
    );
}

#[test]
fn prefixes_and_segments_keep_byte_ranges_and_stop_on_the_first_error() {
    let source = "图 record(0,颜色=tap(1),size=int('x'),min=tap(2)); 42";
    let doc = document(source);
    let start = "图 ".len();
    let end = source.find(';').unwrap();
    let (prefix, byte) = doc.prefix_with(start, registry, |_| false).unwrap();
    assert_eq!(byte, end);
    let segments = doc
        .sequence_with(&[start..end + 1, end + 1..source.len()], registry)
        .unwrap();
    for expression in [prefix, segments] {
        let p = expression.bind(&[]).unwrap();
        for p in [&p, &p.optimized()] {
            let mut calls = vec![];
            let err = p
                .eval_with(&[], &mut |name, args| {
                    assert_eq!(name, "tap");
                    calls.push(args[0].clone());
                    Ok(args[0].clone())
                })
                .unwrap_err();
            assert_eq!(err.kind, Kind::Type);
            assert_eq!(&source[err.span], "int");
            assert_eq!(calls, [Int(1)]);
        }
    }
}

#[test_case("record(0,颜色=1,颜色=2)",Kind::Duplicate,"颜色"; "second occurrence")]
#[test_case("record(0,si=1)",Kind::UnknownName,"si"; "no partial matching")]
#[test_case("if(true,1,record(0,Size=1))",Kind::UnknownName,"Size"; "skipped branch")]
#[test_case("record(0,size=1,2)",Kind::Syntax,"2"; "positional after named")]
#[test_case("record(0,size=)",Kind::Syntax,")"; "missing value")]
#[test_case("record(0,size=1,)",Kind::Syntax,")"; "trailing comma")]
#[test_case("record(0,'size'=1)",Kind::Syntax,"="; "unquoted keys only")]
#[test_case("record(0,@size=1)",Kind::Syntax,"="; "reference is not a key")]
#[test_case("record(size=2)",Kind::Arity,"record"; "required positional")]
#[test_case("1 | record(size=_)",Kind::Arity,"record"; "no implicit input with placeholder")]
#[test_case("1 | record(2,size=3)",Kind::Arity,"record"; "implicit counts once")]
#[test_case("record(0,size=3",Kind::Syntax,""; "truncated list")]
#[test_case("1 | @m:record(size=2)",Kind::Syntax,"size"; "host options are not field options")]
fn errors_point_at_the_offending_token(code: &str, kind: Kind, token: &str) {
    let text = format!("'中'; {code}");
    let at = text.rfind(token).unwrap();
    let error = document(&text).program_with_registry(registry).unwrap_err();
    assert_eq!(
        error,
        Error {
            kind,
            span: at..at + token.len()
        }
    );
}

#[test_case("abs(size=1)"; "builtin")]
#[test_case("tap(size=1)"; "positional host")]
#[test_case("(x=>@x)(size=1)"; "postfix application")]
#[test_case("(x=>@x) as @f; @f(size=1)"; "function reference")]
#[test_case("[size=1]"; "array")]
#[test_case("size=1"; "no assignment")]
fn unsupported_targets_reject_names(source: &str) {
    assert_eq!(
        document(source)
            .program_with_registry(registry)
            .unwrap_err()
            .kind,
        Kind::Syntax
    );
}

#[test]
fn syntax_preserves_names_and_value_grouping_without_enabling_calls() {
    let parse_host = |s: &str| {
        document(s)
            .program_with_result_ast(registry)
            .unwrap()
            .1
            .unwrap()
    };
    let tree = parse_host("record(0,颜色=(1+2)*3)");
    let Expr::Call { args, .. } = &tree else {
        panic!()
    };
    assert_eq!(
        args[1],
        Expr::NamedArgument {
            name: "颜色".into(),
            value: Box::new(ast::parse("(1+2)*3").unwrap())
        }
    );
    for source in [
        "record(0,颜色=(1+2)*3)",
        "1 | record(2, size=_, min=_ == 1)",
        "record(0, size=x=>@x+1)",
        "record(0, pair=q(a,b))",
        "record(0, pair=options(size=1), min=true, 颜色='blue')",
        "0 | record(size=1)",
        "record(1, size={ 2; 3 })",
    ] {
        assert_eq!(ast::parse(source).unwrap_err().kind, Kind::Syntax);
        let tree = parse_host(source);
        let written = tree.format();
        assert_eq!(parse_host(&written), tree);
        assert_eq!(tree.header_names(&[]).len(), 1);
        assert_eq!(
            helixexpr::parse_with_registry(source, registry)
                .unwrap_err()
                .kind,
            Kind::Syntax
        );
    }
    let full = "(record(1, // 中\n颜色=2, size=map([3],x=>@x)))";
    for (end, _) in full.char_indices() {
        let s = &full[..end];
        let err = document(s).program_with_registry(registry).expect_err(s);
        assert!(s.get(err.span.clone()).is_some());
        assert_eq!(
            document(s).program_with_result_ast(registry).expect_err(s),
            err
        );
    }
}

#[test]
fn field_pipe_bypasses_the_host_with_the_same_name() {
    let text = "[['record',(x,y)=>@x-@y]] as @m; 5 | @m:record(3)";
    let p = document(text)
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(Int(2))));
    }
}
