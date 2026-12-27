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

#[test_case("record(10)", None; "omitted")]
#[test_case("record(10,size=null)", Some(Null); "explicit null")]
#[test_case("record(10,size=3)", Some(Int(3)); "direct")]
#[test_case("10 | record(size=3)", Some(Int(3)); "implicit receiver")]
#[test_case("10 | record(_,size=3)", Some(Int(3)); "explicit receiver")]
#[test_case("3 | record(10,size=_)", Some(Int(3)); "placeholder in named value")]
#[test_case("record(10,size={ 1 as @a; @a+2 })", Some(Int(3)); "block")]
#[test_case("record(10,size=[1,2] | map(x=>@x) | sum())", Some(Int(3)); "nested pipe")]
fn positional_arity_excludes_the_options_record(source: &str, size: Option<Value>) {
    let expected = List([Int(10), size.clone().unwrap_or(Int(2))].into());
    let options = List(size.into_iter().map(|v| pair("size", v)).collect());
    for target in ["record", "@record", "@m:record"] {
        let call = source.replace("record", target);
        let text = format!(
            "((x,size=2)=>[@x,@size]) as @record; [['record',@record]] as @m; {call}"
        );
        let p = document(&text)
            .program_with_registry(registry)
            .unwrap()
            .bind(&[])
            .unwrap();
        for p in [&p, &p.optimized()] {
            let mut calls = 0;
            let out = p.eval_with(&[], &mut |name, args| {
                calls += 1;
                assert_eq!(name, "record");
                assert_eq!(args, [Int(10), options.clone()]);
                let [x, List(pairs)] = args else { panic!() };
                let size = match pairs.as_slice() {
                    [] => Int(2),
                    [List(pair)] => pair[1].clone(),
                    _ => panic!(),
                };
                Ok(List([x.clone(), size].into()))
            });
            assert_eq!(calls, usize::from(target == "record"));
            assert_eq!(out, Ok(Some(expected.clone())), "{call}");
        }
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

#[test_case("window(range(0,4,step=2),1,宽=2)"; "direct")]
#[test_case("2 | window(range(0,4,step=_),1,宽=_)"; "repeated placeholder")]
fn a_host_override_keeps_its_own_options_across_nested_calls(source: &str) {
    let doc = Source::new(source).with_named_arguments(|name| match name {
        "window" => Some(&["宽"]),
        // An option declaration alone does not override a built-in.
        "range" => Some(&["宽"]),
        _ => None,
    });
    let queries = std::cell::RefCell::new(Vec::new());
    let expr = doc
        .program_with_registry(|name| {
            queries.borrow_mut().push(name.to_owned());
            (name == "window").then_some(2..=2)
        })
        .unwrap();
    assert_eq!(*queries.borrow(), ["window", "range"]);
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let out = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "window");
            assert_eq!(
                args,
                [
                    List([Int(0), Int(2)].into()),
                    Int(1),
                    List([pair("宽", Int(2))].into())
                ]
            );
            Ok(args[0].clone())
        });
        assert_eq!(out, Ok(Some(List([Int(0), Int(2)].into()))));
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
            .unwrap_err(),
        Error {
            kind: Kind::Arity,
            span: 0..2
        }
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
#[test_case("(x=>@x)(1,size=1)",Kind::UnknownName,"size"; "postfix application")]
#[test_case("(x=>@x) as @f; @f(1,size=1)",Kind::UnknownName,"size"; "function reference")]
#[test_case("abs(size=1)",Kind::Arity,"abs"; "builtin missing argument")]
#[test_case("tap(size=1)",Kind::Arity,"tap"; "host missing argument")]
#[test_case("abs(0,size=1)",Kind::UnknownName,"size"; "positional builtin")]
#[test_case("tap(0,size=1)",Kind::UnknownName,"size"; "positional host")]
#[test_case("missing(错=1)",Kind::UnknownName,"missing"; "unknown callee")]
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

#[test_case("range(0,错=2)", Kind::Arity, "range"; "positional before name")]
#[test_case("range(0,4,错=2)", Kind::UnknownName, "错"; "unknown name")]
#[test_case("0 | range(4,错=2)", Kind::UnknownName, "错"; "implicit receiver")]
#[test_case("0 | range(_,4,错=2)", Kind::UnknownName, "错"; "explicit receiver")]
#[test_case("0 | range(4,错=_)", Kind::Arity, "range"; "placeholder in option")]
#[test_case("range(错=abs())", Kind::Arity, "abs"; "inner call before outer arity")]
#[test_case("range(0,4,错=1,step=abs())", Kind::Arity, "abs"; "later inner call before first name")]
#[test_case("range(0,4,错=1,另=2)", Kind::UnknownName, "错"; "first unknown name")]
#[test_case("range(0,4,错=1,错=2)", Kind::Duplicate, "错"; "duplicate before name lookup")]
#[test_case("range(0,4,错=1,2)", Kind::Syntax, "2"; "misplaced positional before name lookup")]
fn equivalent_signatures_report_the_same_first_error(call: &str, kind: Kind, key: &str) {
    let registry = |n: &str| (n == "host").then_some(2..=2);
    let names: helixexpr::embed::NamedArguments = |n| (n == "host").then_some(&["step"]);
    for name in ["range", "host", "@f"] {
        let call = call.replace("range", name);
        let key = key.replace("range", name);
        let code = format!("{{ ((x,y,step=1)=>@x) as @f; if(false,{call},42) }}");
        let at = code.find(&call).unwrap() + call.rfind(&key).unwrap();
        let expected = |offset: usize| Error {
            kind,
            span: offset + at..offset + at + key.len(),
        };
        let syntax = ast::parse(&code);
        if matches!(kind, Kind::Syntax | Kind::Duplicate) {
            assert_eq!(syntax.unwrap_err(), expected(0), "{code}");
        } else {
            let tree = syntax.expect(&code);
            assert_eq!(ast::parse(&tree.format()), Ok(tree));
        }
        let doc = Source::new(&code).with_named_arguments(names);
        assert_eq!(
            doc.program_with_registry(registry).unwrap_err(),
            expected(0),
            "{code}"
        );
        assert_eq!(
            doc.program_with_result_ast(registry).unwrap_err(),
            expected(0),
            "{code}"
        );
        let text = format!("图 {code} width=30");
        let start = "图 ".len();
        let end = start + code.len();
        let doc = Source::new(&text).with_named_arguments(names);
        assert_eq!(
            doc.prefix_with(start, registry, |i| i == end + 1)
                .unwrap_err(),
            expected(start),
            "{text}"
        );
        assert_eq!(
            doc.sequence_with(std::slice::from_ref(&(start..end)), registry)
                .unwrap_err(),
            expected(start),
            "{text}"
        );
    }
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
    for (source, first_unknown) in [
        ("record(0,颜色=(1+2)*3)", "颜色"),
        ("1 | record(2, size=_, min=_ == 1)", "size"),
        ("record(0, size=x=>@x+1)", "size"),
        ("record(0, pair=q(a,b))", "pair"),
        (
            "record(0, pair=options(size=1), min=true, 颜色='blue')",
            "size",
        ),
        ("0 | record(size=1)", "size"),
        ("record(1, size={ 2; 3 })", "size"),
    ] {
        let tree = parse_host(source);
        assert_eq!(ast::parse(source).as_ref(), Ok(&tree));
        let written = tree.format();
        assert_eq!(parse_host(&written), tree);
        assert_eq!(tree.header_names(&[]).len(), 1);
        assert_eq!(ast::parse(&written), Ok(tree));
        let error = helixexpr::parse_with_registry(source, registry).unwrap_err();
        assert_eq!(error.kind, Kind::UnknownName);
        assert_eq!(&source[error.span], first_unknown);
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

#[test_case("1 | @m:record(size=2)", Kind::UnknownName, "size"; "host schema is not inherited")]
#[test_case("tap(1) | @m:record(错=tap(2))", Kind::UnknownName, "错"; "implicit receiver first")]
#[test_case("tap(1) | @m:record(_,错=tap(2))", Kind::UnknownName, "错"; "explicit receiver first")]
#[test_case("@m:record(tap(1),错=tap(2))", Kind::UnknownName, "错"; "name before positional side effects")]
#[test_case("@m:record(tap(1),tap(2),错=tap(3))", Kind::Arity, "("; "extra positional before name")]
#[test_case("tap(1) | @m:record(tap(2),错=tap(3))", Kind::Arity, "("; "implicit receiver counts")]
#[test_case("tap(1) | @m:record(错=_)", Kind::Arity, "("; "placeholder suppresses receiver")]
fn a_dynamic_call_checks_its_own_signature_before_explicit_arguments(
    source: &str,
    kind: Kind,
    token: &str,
) {
    let text = format!("[['record',(x,key=2)=>@x]] as @m; {source}");
    let p = document(&text)
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let mut seen = Vec::new();
        let error = p
            .eval_with(&[], &mut |_, args| {
                seen.push(args[0].clone());
                Ok(args[0].clone())
            })
            .unwrap_err();
        let call = text.find("@m:record").unwrap() + "@m:record".len();
        let start = call + text[call..].find(token).unwrap();
        assert_eq!(
            error,
            Error {
                kind,
                span: start..start + token.len()
            }
        );
        assert_eq!(
            seen,
            if source.starts_with("tap") {
                vec![Int(1)]
            } else {
                vec![]
            }
        );
    }
}

#[test]
fn owned_and_borrowed_functions_keep_defaults_and_accept_rust_overrides() {
    let text = "(x,比例=tap(@base),offset=@比例+1)=>[@x,@比例,@offset]";
    let expr = document(text).program_with_registry(registry).unwrap();
    assert_eq!(
        expr.references()
            .iter()
            .map(|r| r.spelling)
            .collect::<Vec<_>>(),
        ["tap", "@base"]
    );
    let p = expr.bind(&["base"]).unwrap();
    for p in [&p, &p.optimized()] {
        let c = p.capture(&[Int(3)]).unwrap();
        let Some(Lambda(f)) = p.eval(&[Int(3)]).unwrap() else {
            panic!()
        };
        assert_eq!(f.arity(), 1);
        assert_eq!(f.option_names().collect::<Vec<_>>(), ["比例", "offset"]);
        assert_eq!(c.option_names().collect::<Vec<_>>(), ["比例", "offset"]);
        let mut seen = Vec::new();
        let mut tap = |name: &str, args: &[Value]| {
            assert_eq!(name, "tap");
            seen.push(args[0].clone());
            Ok(args[0].clone())
        };
        for (opts, expected) in [
            (vec![], [Int(4), Int(3), Int(4)]),
            (vec![("比例", Int(7))], [Int(4), Int(7), Int(8)]),
            (
                vec![("offset", Int(5)), ("比例", Null)],
                [Int(4), Null, Int(5)],
            ),
        ] {
            let expected = List(expected.into());
            assert_eq!(
                c.call_with_options(Int(4), &opts, &mut tap),
                Ok(expected.clone())
            );
            assert_eq!(
                f.call_with_options(vec![Int(4)], &opts, &mut tap),
                Ok(expected)
            );
        }
        assert_eq!(seen, [Int(3), Int(3)]);
    }
}

#[test_case("x", Kind::UnknownName; "private positional name")]
#[test_case("另", Kind::UnknownName; "unknown key")]
#[test_case("增", Kind::Duplicate; "duplicate key")]
#[test_case("限", Kind::Limit; "option values are charged")]
fn direct_rust_option_errors_do_not_run_callbacks(name: &str, kind: Kind) {
    let text = "(x,增=1,限=2)=>tap(@x)";
    let p = document(text)
        .program_with_registry(registry)
        .unwrap()
        .with_source_id("definition")
        .bind(&[])
        .unwrap();
    let c = p.capture(&[]).unwrap();
    let Some(Lambda(f)) = p.eval(&[]).unwrap() else {
        panic!()
    };
    let value = if name == "限" {
        Text("a".repeat(1_000_001).into())
    } else {
        Null
    };
    let opts = [("增", Int(1)), (name, value)];
    let detail = c
        .call_detailed_with_options(Int(1), &opts, &mut |_, _| panic!())
        .unwrap_err();
    assert_eq!(detail.source_id.as_deref(), Some("definition"));
    let start = text.find("tap").unwrap();
    assert_eq!(
        detail.error,
        Error {
            kind,
            span: start..start + 3
        }
    );
    assert_eq!(
        f.call_detailed_with_options(vec![Int(1)], &opts, &mut |_, _| panic!()),
        Err(detail)
    );
}

#[test_case("((x,步长=1)=>@x+@步长)(2,步长=4)",6; "direct lambda")]
#[test_case("2 | @convert(步长=4)",6; "enclosing function")]
#[test_case("4 | @convert(2,步长=_)",6; "enclosing placeholder")]
#[test_case("2 | @m:convert(步长=4)",6; "field and host delimiter")]
fn embedded_options_stop_at_the_host_boundary(code: &str, expected: i64) {
    let text = format!("图 {code} width=30");
    let begin = "图 ".len();
    let end = begin + code.len();
    let doc = document(&text);
    let arity = |n: &str| (n == "convert").then_some(1);
    let (prefix, at) = doc
        .prefix_in(begin, arity, registry, |i| i == end + 1)
        .unwrap();
    assert_eq!(at, end);
    let segments = doc
        .sequence_in(std::slice::from_ref(&(begin..end)), arity, registry)
        .unwrap();
    let p = helixexpr::parse("(x,步长=1)=>@x+@步长")
        .unwrap()
        .bind(&[])
        .unwrap();
    let f = p.eval(&[]).unwrap().unwrap();
    let m = List([pair("convert", f.clone())].into());
    for e in [prefix, segments] {
        let p = e.bind(&["convert", "m"]).unwrap();
        for p in [&p, &p.optimized()] {
            assert_eq!(p.eval(&[f.clone(), m.clone()]), Ok(Some(Int(expected))));
        }
    }
}

#[test]
fn options_do_not_change_the_arity_exported_to_nested_scopes() {
    let text = "((x,step=1)=>@x+@step) as @f; 3 | @f(step=2)";
    let at = text.find(';').unwrap() + 1;
    let expression = document(text)
        .sequence_with(&[0..at, at + 1..text.len()], registry)
        .unwrap();
    assert_eq!(
        expression.declarations(0).collect::<Vec<_>>(),
        [("f", Some(1))]
    );
    assert_eq!(expression.bind(&[]).unwrap().eval(&[]), Ok(Some(Int(5))));
}

#[test]
fn date_now_rejects_empty_and_declared_option_lists() {
    let empty: fn(&str) -> Option<&'static [&'static str]> = |_| Some(&[]);
    let zone: fn(&str) -> Option<&'static [&'static str]> = |_| Some(&["zone"]);
    for (options, source) in [(empty, "date:now()"), (zone, "date:now(zone=1)")] {
        let error = Source::new(source)
            .with_named_arguments(options)
            .program_with_registry(|name| (name == "date:now").then_some(0..=0))
            .unwrap_err();
        assert_eq!(
            error,
            Error {
                kind: Kind::UnknownName,
                span: 0..8
            },
            "{source}"
        );
    }
}
const HOST_OPTIONS: &[&str] = &["size"];

fn host_program(text: &str) -> Result<helixexpr::Expression<'_>, helixexpr::Error> {
    Source::new(text)
        .with_named_arguments(|name| (name == "lib:record").then_some(HOST_OPTIONS))
        .program_with_registry(|name| (name == "lib:record").then_some(1..=1))
}

#[test]
fn placeholder_call_targets_use_registered_signatures() {
    let p = host_program("lib:record as @r; @r | if(false,_(1,size=2),0)")
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval_with(&[], &mut |_, _| panic!("unselected branch")),
            Ok(Some(Int(0)))
        );
    }
    for (source, kind, token) in [
        (
            "lib:record as @r; @r | if(false,_(1,bad=2),0)",
            Kind::UnknownName,
            "bad",
        ),
        (
            "lib:record as @r; @r | if(false,_(1,2),0)",
            Kind::Arity,
            "(",
        ),
    ] {
        let error = host_program(source).unwrap_err();
        let at = source.rfind(token).unwrap();
        assert_eq!(
            error,
            Error {
                kind,
                span: at..at + token.len(),
            },
            "{source}"
        );
    }
}
