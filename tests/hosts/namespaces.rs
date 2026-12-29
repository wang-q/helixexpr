use helixexpr::{
    Error, Kind, ReferenceKind, Value::*, WorkBudget, embed::Source,
    parse_with_functions, parse_with_registry,
};
use test_case::test_case;

#[test]
fn host_overrides_short_names_but_never_reserved_namespaces() {
    let source = "[len([1,2]),[1,2] | len(),[1,2] | len(_),std:len([1,2]),[1,2] | std:len(),[1,2] | std:len(_),map([[1,2]],std:len),str:len('上海'),std:if(true,1,item([],0)),std:default(2,item([],0))]";
    let expr = Source::new(source)
        .with_named_arguments(|name| {
            assert!(!name.contains(':'));
            None
        })
        .program_with_registry(|name| {
            assert!(!name.contains(':'), "{name}");
            (name == "len" || name == "if" || name == "default").then_some(1..=1)
        })
        .unwrap();
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        let mut calls = 0;
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "len");
            assert_eq!(args, [List([Int(1), Int(2)].into())]);
            calls += 1;
            Ok(Int(99))
        });
        assert_eq!(calls, 3);
        assert_eq!(
            result,
            Ok(Some(List(
                [
                    Int(99),
                    Int(99),
                    Int(99),
                    Int(2),
                    Int(2),
                    Int(2),
                    List([Int(2)].into()),
                    Int(2),
                    Int(1),
                    Int(2)
                ]
                .into()
            )))
        );
    }
}

#[test_case("std:missing")]
#[test_case("std:upper('a')")]
#[test_case("std:regex_extract")]
#[test_case("str:abs(3)")]
#[test_case("std:env('X')")]
fn reserved_names_cannot_be_supplied_by_hosts(source: &str) {
    let span = 0..source.find('(').unwrap_or(source.len());
    assert_eq!(
        parse_with_registry(source, |_| panic!("reserved name")).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span
        }
    );
}

#[test_case("str:len('上海')", Int(2); "call")]
#[test_case("str:upper('ß')", Text("SS".into()); "uppercase expansion")]
#[test_case("str:regex_extract('a12','a(.*)',group=1)", Text("12".into()); "regex option")]
#[test_case("str:substr('中😀文',1,length=1)", Text("😀".into()); "substring option")]
#[test_case("str:truncate('中文',1,suffix='…')", Text("…".into()); "truncate option")]
#[test_case("map(['上海'],str:len)", List([Int(2)].into()); "reference")]
#[test_case("'上海' | str:len(_)", Int(2); "pipe")]
#[test_case("str:concat('上','海') | str:reverse()", Text("海上".into()); "two text calls")]
#[test_case("str:take('中😀',1)", Text("中".into()); "text cut")]
#[test_case("map(['上海'],str:is_empty)", List([Bool(false)].into()); "text predicate")]
#[test_case("([['len',x=>3]]:len('上海'))", Int(3); "field call")]
#[test_case("date:parse('0','%s')", DateTime("1970-01-01T00:00:00Z".parse().unwrap()); "date parse")]
#[test_case("date:from_rfc3339('1970-01-01T00:00:00Z')", DateTime("1970-01-01T00:00:00Z".parse().unwrap()); "date reader")]
#[test_case("date:format(date:from_rfc3339('1970-01-01T00:00:00Z'),'%F')", Text("1970-01-01".into()); "date format")]
#[test_case("map([date:make(2024,2,date:days_in_month(2024,2))],date:weekday)", List([Int(4)].into()); "calendar callback")]
#[test_case("date:make(2024,3,1) | date:add_seconds(-1) | date:floor('day')", DateTime("2024-02-29T00:00:00Z".parse().unwrap()); "date arithmetic pipe")]
#[test_case("date:year(date:make(2024,2,29))", Int(2024); "date year")]
fn prefix_consumes_qualified_names_before_outer_colon(
    value: &str,
    expected: helixexpr::Value,
) {
    let head = "图形 ";
    let source = format!("{head}{value}:30");
    let doc = Source::new(&source);
    let (expr, end) = doc
        .prefix_with(head.len(), |_| None, |at| source[at..].starts_with(':'))
        .unwrap();
    assert_eq!(&source[end..], ":30");
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(expected.clone())));
    }
}

#[test_case("绘图:记(1,颜色=2,size=null)"; "direct")]
#[test_case("1 | 绘图:记(颜色=2,size=null)"; "pipe")]
#[test_case("绘图:记 as @f; 1 | @f(_,颜色=2,size=null)"; "bound")]
#[test_case("first([绘图:记])(1,颜色=2,size=null)"; "dynamic")]
fn qualified_host_preserves_name_and_option_order(source: &str) {
    let doc = Source::new(source)
        .with_named_arguments(|name| (name == "绘图:记").then_some(&["size", "颜色"]));
    let expr = doc
        .program_with_registry(|name| (name == "绘图:记").then_some(1..=1))
        .unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].kind, ReferenceKind::HostCall("绘图:记"));
    assert_eq!(refs[0].spelling, "绘图:记");
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "绘图:记");
            assert_eq!(
                args,
                [
                    Int(1),
                    List(
                        [
                            List([Text("颜色".into()), Int(2)].into()),
                            List([Text("size".into()), Null].into()),
                        ]
                        .into()
                    )
                ]
            );
            Ok(Int(3))
        });
        assert_eq!(result, Ok(Some(Int(3))));
    }
}

#[test]
fn explicitly_registered_host_callback_and_borrowed_closure_receive_empty_options() {
    let options = |name: &str| -> Option<&'static [&'static str]> {
        (name == "lib:f").then_some(&["width"])
    };
    let registry = |name: &str| (name == "lib:f").then_some(1..=1);
    let mut host = |name: &str, args: &[helixexpr::Value]| {
        assert_eq!(name, "lib:f");
        assert_eq!(args, [Int(1), List([].into())]);
        Ok(Int(2))
    };
    let p = Source::new("map([1],lib:f)")
        .with_named_arguments(options)
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(p.eval_with(&[], &mut host), Ok(Some(List([Int(2)].into()))));
    let p = Source::new("lib:f")
        .with_named_arguments(options)
        .program_with_registry(registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    let f = p.capture(&[]).unwrap();
    assert_eq!(f.option_names().collect::<Vec<_>>(), ["width"]);
    assert_eq!(f.call_with(Int(1), &mut host), Ok(Int(2)));
}

#[test]
fn a_host_reference_needs_a_fixed_signature_and_bounded_resources() {
    assert_eq!(
        parse_with_registry("lib:f", |_| Some(0..=2)).unwrap_err(),
        Error {
            kind: Kind::Type,
            span: 0..5
        }
    );
    assert_eq!(
        parse_with_functions("lib:f", &[("lib:f", usize::MAX)]).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: 0..5
        }
    );
    // A large signature must not expand into a million argument expressions.
    let expr = parse_with_functions("lib:f", &[("lib:f", 1_000_000)]).unwrap();
    assert_eq!(expr.references().len(), 1);
    assert_eq!(
        parse_with_functions("lib:f; lib:f", &[("lib:f", 600_000)]).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: 7..12
        }
    );
}

#[test_case("lib:pair | std:map(null,_)", "std:map"; "host callback through placeholder")]
#[test_case("std:map as @m; @m(null,lib:pair)", "@m"; "host callback through builtin alias")]
fn known_host_callback_arity_survives_passing_a_function(source: &str, target: &str) {
    let at = source.rfind(target).unwrap();
    let lookups = std::cell::Cell::new(0);
    let result = parse_with_registry(source, |name| {
        assert_eq!(name, "lib:pair");
        lookups.set(lookups.get() + 1);
        Some(2..=2)
    });
    assert_eq!(
        result.unwrap_err(),
        Error {
            kind: Kind::Arity,
            span: at..at + target.len()
        }
    );
    assert_eq!(lookups.get(), 1);
}

#[test_case("std:pow | map(null,_)", "map"; "short name overridden by host")]
#[test_case("lib:map as @m; @m(null,std:pow)", "lib:map"; "qualified host alias")]
fn host_functions_named_map_choose_their_own_callback_contract(
    source: &str,
    name: &str,
) {
    let expr = parse_with_functions(source, &[(name, 2)]).unwrap();
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let result = program.eval_with(&[], &mut |called, args| {
            assert_eq!(called, name);
            assert!(matches!(args, [Null, Lambda(f)] if f.arity() == 2));
            Ok(Int(42))
        });
        assert_eq!(result, Ok(Some(Int(42))));
    }
}

#[test]
fn packing_named_arguments_of_a_host_function_charges_work() {
    const KEY: &str =
        "long_option_name_whose_bytes_are_copied_when_the_host_receives_the_pairs";
    let source = format!("lib:f as @f; @f({KEY}=1)");
    let expr = Source::new(&source)
        .with_named_arguments(|_| Some(&[KEY]))
        .program_with_registry(|_| Some(0..=0))
        .unwrap();
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        let mut budget = WorkBudget::default();
        let start = budget.remaining();
        let result = p.eval_detailed_in(&[], &mut |_, _| Ok(Null), &mut budget);
        assert_eq!(result, Ok(Some(Null)));
        assert!(start - budget.remaining() >= KEY.len() + 3);
    }
}

#[test_case("[1,2,3] | std:map(test:tap) | std:take_while(test:keep)", &[1,-1,2,-2]; "adjacent")]
#[test_case("[1,2,3] | std:map(_,test:tap) | std:take_while(_,test:keep)", &[1,-1,2,-2]; "adjacent with placeholders")]
#[test_case("std:map as @m; [1,2,3] | @m(test:tap) | std:take_while(test:keep)", &[1,-1,2,-2]; "local function joins prefix traversal")]
fn namespace_keeps_array_traversal_order(source: &str, expected: &[i64]) {
    let expr =
        parse_with_functions(source, &[("test:tap", 1), ("test:keep", 1)]).unwrap();
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        let mut calls = Vec::new();
        let result = p.eval_with(&[], &mut |name, args| {
            let [Int(x)] = args else { panic!("{args:?}") };
            match name {
                "test:tap" => {
                    calls.push(*x);
                    Ok(Int(*x))
                }
                "test:keep" => {
                    calls.push(-*x);
                    Ok(Bool(*x < 2))
                }
                _ => panic!("{name}"),
            }
        });
        assert_eq!(result, Ok(Some(List([Int(1)].into()))));
        assert_eq!(calls, expected);
    }
}

#[test]
fn returned_host_function_uses_the_invoking_host() {
    let source = "'图'; geo : shift";
    let expr = parse_with_functions(source, &[("geo:shift", 1)]).unwrap();
    assert_eq!(expr.references()[0].spelling, "geo : shift");
    let program = expr.with_source_id("geometry").bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        let Some(Lambda(f)) = p.eval_with(&[], &mut |_, _| panic!()).unwrap() else {
            panic!("expected a function");
        };
        let error = f.call_detailed(vec![Int(1)]).unwrap_err();
        assert_eq!(error.source_id.as_deref(), Some("geometry"));
        assert_eq!(error.error.kind, Kind::UnknownName);
        assert_eq!(error.error.span, source.find("geo").unwrap()..source.len());
        assert_eq!(
            f.call_with(vec![Int(1)], &mut |name, args| {
                assert_eq!(name, "geo:shift");
                assert_eq!(args, [Int(1)]);
                Ok(Int(2))
            }),
            Ok(Int(2))
        );
    }
}

#[test_case("year", 2024)]
#[test_case("month", 2)]
#[test_case("day", 29)]
#[test_case("day_of_year", 60)]
#[test_case("hour", 17)]
#[test_case("minute", 4)]
#[test_case("second", 5)]
fn date_fields_coexist_with_host_short_names(member: &str, expected: i64) {
    let field = format!("date:{member}");
    assert_eq!(helixexpr::builtin_arity(&field), Some(1..=1));
    assert_eq!(helixexpr::builtin_named_arguments(&field), None);
    for alias in [member, &format!("std:{member}")] {
        assert_eq!(helixexpr::builtin_arity(alias), None);
        assert_eq!(
            helixexpr::parse(&format!("{alias}(@t)")).unwrap_err(),
            Error {
                kind: Kind::UnknownName,
                span: 0..alias.len()
            }
        );
    }

    let source = format!(
        "date:from_rfc3339('2024-03-01T01:04:05.250+08:00') as @t; \
         [{member}(@t),{field}(@t),std:map([@t],{field})]"
    );
    let program = parse_with_registry(&source, |name| {
        assert_eq!(name, member);
        Some(1..=1)
    })
    .unwrap()
    .bind(&[])
    .unwrap();
    for program in [&program, &program.optimized()] {
        let result = program.eval_with(&[], &mut |name, _| {
            assert_eq!(name, member);
            Ok(Int(99))
        });
        assert_eq!(
            result,
            Ok(Some(List(
                [Int(99), Int(expected), List([Int(expected)].into())].into()
            )))
        );
    }
}

#[test]
fn date_builtins_ignore_host_registrations_and_old_short_names_remain_host_only() {
    assert_eq!(helixexpr::builtin_arity("date:parse"), Some(2..=2));
    assert_eq!(helixexpr::builtin_arity("date:from_rfc3339"), Some(1..=1));
    assert_eq!(helixexpr::builtin_arity("date:format"), Some(2..=2));
    assert_eq!(helixexpr::builtin_arity("date:make"), Some(3..=3));
    assert_eq!(helixexpr::builtin_arity("date:days_in_month"), Some(2..=2));
    assert_eq!(helixexpr::builtin_arity("date:weekday"), Some(1..=1));
    assert_eq!(helixexpr::builtin_arity("date:add_seconds"), Some(2..=2));
    assert_eq!(helixexpr::builtin_arity("date:floor"), Some(2..=2));
    assert_eq!(helixexpr::builtin_arity("date:now"), None);
    for old in [
        "strptime",
        "strftime",
        "std:strptime",
        "std:strftime",
        "std:date:parse",
    ] {
        assert_eq!(helixexpr::builtin_arity(old), None, "{old}");
    }
    let source = "date:make(2024,2,date:days_in_month(2024,2)) as @end;
        [date:parse('0','%s'),
         date:from_rfc3339('2024-03-01T01:00:00+08:00'),
         date:format(date:from_rfc3339('1970-01-01T00:00:00Z'),'%F'),
         (date:weekday)(@end),
         @end | date:add_seconds(86401) | date:floor('day')]";
    let expr =
        parse_with_registry(source, |name| panic!("date built-in queried host: {name}"))
            .unwrap();
    let program = expr.bind(&[]).unwrap();
    for program in [&program, &program.optimized()] {
        let result = program
            .eval_with(&[], &mut |name, _| panic!("built-in called host: {name}"))
            .unwrap()
            .unwrap();
        assert_eq!(
            result,
            List(
                [
                    DateTime("1970-01-01T00:00:00Z".parse().unwrap()),
                    DateTime("2024-02-29T17:00:00Z".parse().unwrap()),
                    Text("1970-01-01".into()),
                    Int(4),
                    DateTime("2024-03-01T00:00:00Z".parse().unwrap()),
                ]
                .into()
            )
        );
    }

    let old = parse_with_functions("strptime('0','%s')", &[("strptime", 2)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&old, &old.optimized()] {
        let mut calls = 0;
        let result = program.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "strptime");
            assert_eq!(args, [Text("0".into()), Text("%s".into())]);
            calls += 1;
            Ok(Int(99))
        });
        assert_eq!(calls, 1);
        assert_eq!(result, Ok(Some(Int(99))));
    }
}

#[test_case("std:date:parse", 8; "std prefix on date")]
#[test_case("date:missing", 12; "unknown date member")]
fn date_names_have_no_aliases_or_host_fallback(source: &str, end: usize) {
    assert_eq!(
        parse_with_registry(source, |_| Some(0..=0)).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span: 0..end
        }
    );
}

#[cfg(feature = "probability")]
#[test_case("dist:normal_quantile(0.5,sd=2,mean=10)", Float(10.))]
#[test_case("std:map([0.5],dist:normal_quantile)", List([Float(0.)].into()))]
#[test_case("stat:median([1,3])", Float(2.))]
fn probability_prefix(value: &str, expected: helixexpr::Value) {
    let head = "图形 ";
    let source = format!("{head}{value}:30");
    let doc = Source::new(&source).with_named_arguments(|_| panic!("reserved name"));
    let (expr, end) = doc
        .prefix_with(
            head.len(),
            |_| panic!("reserved name"),
            |at| source[at..].starts_with(':'),
        )
        .unwrap();
    assert!(expr.references().is_empty());
    assert_eq!(&source[end..], ":30");
    let p = expr.bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(expected.clone())));
    }
}

#[cfg(feature = "probability")]
#[test_case("dist:other(1)")]
#[test_case("stat:other(1)")]
fn probability_reserves_even_unrecognized_names(source: &str) {
    let error = Source::new(source)
        .with_named_arguments(|_| panic!("reserved name"))
        .program_with_registry(|_| panic!("reserved name"))
        .unwrap_err();
    assert_eq!(
        error,
        Error {
            kind: Kind::UnknownName,
            span: 0..10
        }
    );
}

#[cfg(feature = "probability")]
#[test]
fn probability_rust_calls_forward_sparse_options_and_keep_the_definition() {
    let source = "dist:normal_quantile";
    let p = helixexpr::parse(source)
        .unwrap()
        .with_source_id("quantile")
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let closure = p.capture(&[]).unwrap();
        let Some(Lambda(function)) = p.eval(&[]).unwrap() else {
            panic!()
        };
        let names = ["mean", "sd", "upper_tail"];
        assert_eq!(function.option_names().collect::<Vec<_>>(), names);
        assert_eq!(closure.option_names().collect::<Vec<_>>(), names);
        let opts = [("upper_tail", Bool(true)), ("mean", Int(10))];
        let mut host = |_: &str, _: &[helixexpr::Value]| unreachable!();
        assert_eq!(
            closure.call_with_options(Float(0.5), &opts, &mut host),
            Ok(Float(10.))
        );
        assert_eq!(
            function.call_with_options(vec![Float(0.5)], &opts, &mut host),
            Ok(Float(10.))
        );
        assert_eq!(closure.call(Float(0.5)), Ok(Float(0.)));
        assert_eq!(function.call(vec![Float(0.5)]), Ok(Float(0.)));
        for (name, kind) in [
            ("sd", Kind::Duplicate),
            ("mean", Kind::Type),
            ("x", Kind::UnknownName),
        ] {
            let opts = [("sd", Int(2)), (name, Null)];
            let detail = closure
                .call_detailed_with_options(Float(0.5), &opts, &mut host)
                .unwrap_err();
            assert_eq!(
                detail.error,
                Error {
                    kind,
                    span: 0..source.len()
                }
            );
            assert_eq!(detail.source_id.as_deref(), Some("quantile"));
            assert_eq!(
                function.call_detailed_with_options(vec![Float(0.5)], &opts, &mut host),
                Err(detail)
            );
        }
    }
}
