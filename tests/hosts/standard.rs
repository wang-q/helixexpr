use helixexpr::{
    Error, Kind, Value,
    Value::*,
    parse_with_registry,
    standard::{self, Channel::*, Environment},
};
use test_case::test_case;

#[test]
fn standard_calls_are_lazy_and_ordered() {
    for (src, want, events) in [
        (
            "[1,2,3] | map(x=>print(@x*2)) | sum()",
            Int(12),
            vec![(Stdout, "2\n"), (Stdout, "4\n"), (Stdout, "6\n")],
        ),
        (
            "print(eprint('中'),null,[1,2])",
            List([Int(1), Int(2)].into()),
            vec![(Stderr, "中\n"), (Stdout, "中  [1,2]\n")],
        ),
        ("if(false,eprint(1),version())", Text("test".into()), vec![]),
        ("print(3) | pow(_,_)", Float(27.), vec![(Stdout, "3\n")]),
        (
            "print(1) | max(print(2),print(3))",
            Int(3),
            vec![(Stdout, "1\n"), (Stdout, "2\n"), (Stdout, "3\n")],
        ),
        (
            "print(3) | if(true,print(1),_)",
            Int(1),
            vec![(Stdout, "3\n"), (Stdout, "1\n")],
        ),
        ("if(true,1,print(2))", Int(1), vec![]),
        ("true or print(1)", Bool(true), vec![]),
        ("false and print(1)", Bool(false), vec![]),
        ("print(null)", Null, vec![(Stdout, "\n")]),
    ] {
        let p = parse_with_registry(src, standard::arity)
            .unwrap()
            .bind(&[])
            .unwrap();
        for q in [&p, &p.optimized()] {
            let mut seen = vec![];
            let mut env = Environment::new("test", |ch, line: &str| {
                seen.push((ch, line.to_owned()));
                Ok(())
            });
            assert_eq!(
                q.eval_with(&[], &mut |n, a| env.call(n, a)),
                Ok(Some(want.clone()))
            );
            drop(env);
            assert_eq!(
                seen,
                events
                    .iter()
                    .map(|(ch, s)| (*ch, s.to_string()))
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn printing_returns_the_callable_and_preserves_event_order() {
    let source = "(x=>@x+1) as @f; print(eprint(@f),[@f],[['f',@f]],@f)(4)";
    let p = parse_with_registry(source, standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut events = vec![];
        let mut env = Environment::new("test", |channel, line| {
            events.push((channel, line.to_owned()));
            Ok(())
        });
        assert_eq!(
            q.eval_with(&[], &mut |n, a| env.call(n, a)),
            Ok(Some(Int(5)))
        );
        drop(env);
        assert_eq!(
            events,
            [
                (Stderr, "<lambda>\n".into()),
                (
                    Stdout,
                    "<lambda> [<lambda>] [[\"f\",<lambda>]] <lambda>\n".into()
                ),
            ]
        );
    }
}

#[test]
fn function_display_charges_all_bytes_before_printing() {
    let f = helixexpr::parse("x=>1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .expect("function");
    let mut lengths = vec![];
    let mut env = Environment::new("test", |_, line| {
        lengths.push(line.len());
        Ok(())
    });
    // Exactly nine bytes remain for a bare function and the newline.
    env.call("print", &[Text("x".repeat(999_990).into())])
        .unwrap();
    assert_eq!(
        env.call("eprint", &[List([f.clone()].into())]),
        Err(Kind::Limit)
    );
    assert!(matches!(env.call("eprint", &[f]), Ok(Lambda(_))));
    assert_eq!(env.call("print", &[Null]), Err(Kind::Limit));
    drop(env);
    assert_eq!(lengths, [999_991, 9]);
}

#[test]
fn escaped_output_is_atomic_across_both_channels() {
    let raw = "😀\t\r\n\"\\\0\u{1b}\u{85}";
    let nested = List([Text(raw.into()), Null].into());
    let expected = "中 [\"😀\\t\\r\\n\\\"\\\\\\u0000\\u001b\\u0085\",null]\n";
    let mut events = Vec::new();
    let mut env = Environment::new("test", |channel, line| {
        if channel == Stderr {
            assert_eq!(line, expected);
        }
        events.push((channel, line.len()));
        Ok(())
    });
    // Leave exactly enough bytes for the shorter call, separators included.
    let padding = 1_000_000 - expected.len() - 1;
    env.call("print", &[Text("x".repeat(padding).into())])
        .unwrap();
    assert_eq!(
        env.call("eprint", &[Text("中x".into()), nested.clone()]),
        Err(Kind::Limit)
    );
    assert_eq!(
        env.call("eprint", &[Text("中".into()), nested.clone()]),
        Ok(nested)
    );
    assert_eq!(env.call("print", &[Null]), Err(Kind::Limit));
    drop(env);
    assert_eq!(events, [(Stdout, padding + 1), (Stderr, expected.len())]);
}

#[test]
fn native_environment() {
    let mut env = Environment::native("host");
    let source = "[version(),platform(),env('CARGO_PKG_NAME'),env('HELIXEXPR_MISSING_TEST_VAR'),cwd(),type(date:now())]";
    let p = parse_with_registry(source, standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    #[cfg(not(target_family = "wasm"))]
    let expected = List(
        [
            Text("host".into()),
            Text(std::env::consts::OS.into()),
            Text(env!("CARGO_PKG_NAME").into()),
            Null,
            Text(
                std::env::current_dir()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
                    .into(),
            ),
            Text("datetime".into()),
        ]
        .into(),
    );
    #[cfg(target_family = "wasm")]
    let expected = List(
        [
            Text("host".into()),
            Text("wasm".into()),
            Null,
            Null,
            Null,
            Text("datetime".into()),
        ]
        .into(),
    );
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval_with(&[], &mut |n, a| env.call(n, a)),
            Ok(Some(expected.clone()))
        );
    }
    assert!(matches!(env.call("date:now", &[]), Ok(DateTime(_))));
    assert_eq!(env.call("env", &[Int(1)]), Err(Kind::Type));
    assert_eq!(env.call("print", &[]), Err(Kind::Arity));
    assert_eq!(env.call("other", &[]), Err(Kind::UnknownName));
}

#[test]
fn output_errors_and_budget() {
    let mut env = Environment::new("host", |_, _: &str| {
        Err(std::io::ErrorKind::BrokenPipe.into())
    });
    let p = parse_with_registry("1 + print(2)", standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let err = q.eval_with(&[], &mut |n, a| env.call(n, a)).unwrap_err();
        assert_eq!((err.kind, err.span), (Kind::Io, 4..9));
    }
    let mut env = Environment::new("host", |_, _: &str| Ok(()));
    assert_eq!(
        env.call("print", &[Text("x".repeat(1_000_000).into())]),
        Err(Kind::Limit)
    );
}

#[test]
fn row_inputs_and_custom_clock() {
    let p = parse_with_registry("print(@price*2,date:now())", standard::arity)
        .unwrap()
        .bind_row(&["price"], &[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut lines = String::new();
        let mut env = Environment::new("test", |_, s| {
            lines.push_str(s);
            Ok(())
        });
        let instant = DateTime("2024-02-29T00:00:00Z".parse().unwrap());
        for price in ["2", "3"] {
            let result = q.eval_row_with(&[price], &mut |name, args| match name {
                "date:now" => Ok(instant.clone()),
                _ => env.call(name, args),
            });
            assert_eq!(result, Ok(Some(instant.clone())));
        }
        drop(env);
        assert_eq!(
            lines,
            "4 2024-02-29T00:00:00+00:00\n6 2024-02-29T00:00:00+00:00\n"
        );
    }
}

#[test]
fn first_error_stops_argument_evaluation() {
    let src = "max(print('中'),int('bad'),print(3))";
    let p = parse_with_registry(src, standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut seen = vec![];
        let error = q
            .eval_with(&[], &mut |_, args| {
                seen.push(args[0].clone());
                Ok(args[0].clone())
            })
            .unwrap_err();
        let start = src.find(",int(").unwrap() + 1;
        assert_eq!((error.kind, error.span), (Kind::Type, start..start + 3));
        assert_eq!(seen, [Text("中".into())]);
    }
}

fn options(sep: &str, end: &str) -> Value {
    let pair =
        |key: &str, value: &str| List([Text(key.into()), Text(value.into())].into());
    List([pair("sep", sep), pair("end", end)].into())
}

#[test]
fn named_output_options_control_separator_and_ending() {
    for (source, channel, line, value) in [
        (r#"print("a", 42)"#, Stdout, "a 42\n", Int(42)),
        (r#"print("a", 42, sep="\t")"#, Stdout, "a\t42\n", Int(42)),
        (r#"eprint("a", end="")"#, Stderr, "a", Text("a".into())),
        (
            r#"42 | print("值", _, end="!", sep="=")"#,
            Stdout,
            "值=42!",
            Int(42),
        ),
    ] {
        let p = standard::source(source)
            .unwrap()
            .program_with_registry(standard::arity)
            .unwrap()
            .bind(&[])
            .unwrap();
        for q in [&p, &p.optimized()] {
            let mut events = vec![];
            let mut env = Environment::new("test", |channel, line| {
                events.push((channel, line.to_owned()));
                Ok(())
            });
            assert_eq!(
                q.eval_with(&[], &mut |name, args| env.call_with_options(name, args)),
                Ok(Some(value.clone())),
                "{source}"
            );
            drop(env);
            assert_eq!(events, [(channel, line.to_owned())], "{source}");
        }
    }
}

#[test]
fn positional_and_option_callbacks_never_guess_from_the_last_value() {
    for (source, expected, line) in [
        (
            r#"print([["sep", ","]])"#,
            List([List([Text("sep".into()), Text(",".into())].into())].into()),
            "[[\"sep\",\",\"]]\n",
        ),
        (r#"print([])"#, List([].into()), "[]\n"),
    ] {
        let plain = parse_with_registry(source, standard::arity)
            .unwrap()
            .bind(&[])
            .unwrap();
        let enabled = standard::source(source)
            .unwrap()
            .program_with_registry(standard::arity)
            .unwrap()
            .bind(&[])
            .unwrap();
        for (q, with_options) in [(&plain, false), (&enabled, true)] {
            let mut events = vec![];
            let mut env = Environment::new("test", |channel, line| {
                events.push((channel, line.to_owned()));
                Ok(())
            });
            let result = if with_options {
                q.eval_with(&[], &mut |name, args| env.call_with_options(name, args))
            } else {
                q.eval_with(&[], &mut |name, args| env.call(name, args))
            };
            assert_eq!(result, Ok(Some(expected.clone())), "{source}");
            drop(env);
            assert_eq!(
                events,
                [(Stdout, line.to_owned())],
                "{source} with_options={with_options}"
            );
        }
    }
    let p = standard::source(r#"print("a", end="")"#)
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(
        p.eval(&[]).unwrap_err().kind,
        Kind::UnknownName,
        "plain eval has no output callback"
    );
    assert_eq!(
        parse_with_registry(r#"print("a", end="")"#, standard::arity).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span: 11..14
        },
        "standard::arity alone does not declare options"
    );
    let p = standard::source("version()")
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut env = Environment::new("test", |_, _| Ok(()));
    assert_eq!(
        p.eval_with(&[], &mut |name, args| env.call_with_options(name, args)),
        Ok(Some(Text("test".into())))
    );
}

#[test]
fn output_options_charge_actual_utf8_bytes_on_the_shared_budget() {
    let mut events = vec![];
    let mut env = Environment::new("test", |channel, line| {
        events.push((channel, line.to_owned()));
        Ok(())
    });
    // Leave exactly nine bytes for a message with a three-byte separator
    // and a four-byte ending.
    env.call("print", &[Text("x".repeat(1_000_000 - 10).into())])
        .unwrap();
    assert_eq!(
        env.call_with_options(
            "eprint",
            &[Text("a".into()), Text("b".into()), options("中", "😀")],
        ),
        Ok(Text("b".into()))
    );
    // Empty strings still write one empty message without spending bytes.
    assert_eq!(
        env.call_with_options("print", &[Text("".into()), options("", "")]),
        Ok(Text("".into()))
    );
    // Both channels share the remaining zero bytes; the failed call writes nothing.
    assert_eq!(
        env.call_with_options("eprint", &[Text("x".into()), options("", "")]),
        Err(Kind::Limit)
    );
    drop(env);
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].0, Stdout);
    assert_eq!(events[0].1, format!("{}\n", "x".repeat(1_000_000 - 10)));
    assert_eq!(events[1], (Stderr, "a中b😀".into()));
    assert_eq!(events[2], (Stdout, String::new()));
}

#[test]
fn invalid_options_fail_before_any_partial_output() {
    for source in [r#"print("a", sep=1)"#, r#"eprint("a", end=[])"#] {
        let p = standard::source(source)
            .unwrap()
            .program_with_registry(standard::arity)
            .unwrap()
            .bind(&[])
            .unwrap();
        for q in [&p, &p.optimized()] {
            let mut events = vec![];
            let mut env = Environment::new("test", |channel, line| {
                events.push((channel, line.to_owned()));
                Ok(())
            });
            let error = q
                .eval_with(&[], &mut |name, args| env.call_with_options(name, args))
                .unwrap_err();
            assert_eq!(
                error,
                Error {
                    kind: Kind::Type,
                    span: 0..source.find('(').unwrap(),
                },
                "{source}"
            );
            drop(env);
            assert!(events.is_empty(), "{source}");
        }
    }
    let mut env = Environment::new("host", |_, _: &str| {
        Err(std::io::ErrorKind::BrokenPipe.into())
    });
    let p = standard::source(r#"1 + print(2, sep="\t")"#)
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let error = q
            .eval_with(&[], &mut |name, args| env.call_with_options(name, args))
            .unwrap_err();
        assert_eq!((error.kind, error.span), (Kind::Io, 4..9));
    }
}

#[test]
fn option_errors_follow_host_named_argument_rules() {
    for (source, kind, token) in [
        (r#"print("a", who=1)"#, Kind::UnknownName, "who"),
        (r#"print("a", sep=",", sep="!")"#, Kind::Duplicate, "sep"),
        (r#"print("a", sep=",", 1)"#, Kind::Syntax, "1"),
        (
            r#"if(false, print("a", who=1), 0)"#,
            Kind::UnknownName,
            "who",
        ),
        ("'中'; eprint('a', 未=1)", Kind::UnknownName, "未"),
    ] {
        let at = source.rfind(token).unwrap();
        let expected = Error {
            kind,
            span: at..at + token.len(),
        };
        assert_eq!(
            standard::source(source)
                .unwrap()
                .program_with_registry(standard::arity)
                .unwrap_err(),
            expected,
            "{source}"
        );
        assert_eq!(
            standard::source(source)
                .unwrap()
                .program_with_result_ast(standard::arity)
                .unwrap_err(),
            expected,
            "{source}"
        );
    }
}

#[test]
fn consecutive_calls_without_end_text_concatenate() {
    let source =
        r#"eprint("a", end=""); eprint("b"); print("c", sep="", end=""); print("d");"#;
    let p = standard::source(source)
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut events = vec![];
        let mut env = Environment::new("test", |channel, line| {
            events.push((channel, line.to_owned()));
            Ok(())
        });
        assert_eq!(
            q.eval_with(&[], &mut |name, args| env.call_with_options(name, args)),
            Ok(None)
        );
        drop(env);
        assert_eq!(
            events,
            [
                (Stderr, "a".to_owned()),
                (Stderr, "b\n".to_owned()),
                (Stdout, "c".to_owned()),
                (Stdout, "d\n".to_owned()),
            ]
        );
        let (mut stdout, mut stderr) = (String::new(), String::new());
        for (channel, line) in events {
            match channel {
                Stdout => stdout.push_str(&line),
                Stderr => stderr.push_str(&line),
            }
        }
        assert_eq!(stdout, "cd\n");
        assert_eq!(stderr, "ab\n");
    }
}

#[test]
fn clock_requires_an_exact_zero_argument_optionless_registration() {
    assert_eq!(standard::arity("now"), None);
    assert_eq!(standard::arity("date:now"), Some(0..=0));
    assert_eq!(standard::named_arguments("date:now"), None);
    assert_eq!(helixexpr::builtin_arity("date:now"), None);

    type Options = fn(&str) -> Option<&'static [&'static str]>;
    let no_options: Options = |_| None;
    let empty_options: Options = |_| Some(&[]);
    let zone_options: Options = |_| Some(&["zone"]);
    let cases: [(Option<std::ops::RangeInclusive<usize>>, Options, &str); 8] = [
        (Some(0..=1), no_options, "date:now()"),
        (Some(0..=1), no_options, "date:now as @f; @f()"),
        (Some(1..=1), no_options, "date:now(1)"),
        (Some(0..=0), empty_options, "date:now()"),
        (Some(0..=0), zone_options, "date:now(zone=1)"),
        (None, no_options, "date:now()"),
        (None, zone_options, "date:now()"),
        (None, no_options, "date:now as @f; @f()"),
    ];
    for (arity, options, source) in cases {
        let error = helixexpr::embed::Source::new(source)
            .with_named_arguments(options)
            .program_with_registry(move |name| {
                (name == "date:now").then(|| arity.clone()).flatten()
            })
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
    let error =
        parse_with_registry("date:now()", |name| (name == "now").then_some(0..=0))
            .unwrap_err();
    assert_eq!(
        error,
        Error {
            kind: Kind::UnknownName,
            span: 0..8
        }
    );
}

#[test]
fn disabled_clock_is_unknown_in_calls_pipes_and_branches() {
    for (source, span) in [
        ("date:now()", 0..8),
        ("date:now as @f; @f()", 0..8),
        ("1 | date:now()", 4..12),
        ("if(false,date:now(),42)", 9..17),
    ] {
        assert_eq!(
            helixexpr::parse(source).unwrap_err(),
            Error {
                kind: Kind::UnknownName,
                span
            },
            "{source}"
        );
    }
}

#[test_case("date:now()"; "direct call")]
#[test_case("date:now as @clock; @clock()"; "function value")]
#[test_case("1 | date:now()"; "implicit pipe")]
#[test_case("1 | date:now(_)"; "explicit pipe")]
#[test_case("'中'; if(false,date:now(),42)"; "unselected branch after multibyte text")]
fn exhausted_arity_does_not_enable_the_clock(source: &str) {
    // An exhausted range may still report zero at both endpoints.
    let mut arity = 0usize..=0;
    assert_eq!(arity.find(|_| false), None);
    assert!(arity.is_empty());
    let error =
        parse_with_registry(source, |name| (name == "date:now").then(|| arity.clone()))
            .unwrap_err();
    let start = source.find("date:now").unwrap();
    assert_eq!(error.kind, Kind::UnknownName);
    assert_eq!(error.span, start..start + "date:now".len());
}

#[test]
fn enabled_clock_checks_arguments_before_reading_time() {
    for (source, kind, span) in [
        ("date:now(1)", Kind::Arity, 0..8),
        ("date:now(zone=1)", Kind::UnknownName, 9..13),
        ("date:now(abs())", Kind::Arity, 9..12),
        ("1 | date:now(_)", Kind::Arity, 4..12),
        ("date:now as @f; @f(1)", Kind::Arity, 16..18),
        ("map([1],date:now)", Kind::Arity, 0..3),
    ] {
        assert_eq!(
            parse_with_registry(source, standard::arity).unwrap_err(),
            Error { kind, span },
            "{source}"
        );
    }
    let mut env = Environment::new("test", |_, _| Ok(()));
    assert!(matches!(
        env.call_with_options("date:now", &[]),
        Ok(DateTime(_))
    ));
    assert_eq!(
        env.call_with_options("date:now", &[List([].into())]),
        Err(Kind::Arity)
    );
}

#[test]
fn enabled_clock_reads_once_per_actual_call() {
    let times: [Value; 3] = [
        DateTime("2024-02-29T00:00:00Z".parse().unwrap()),
        DateTime("2024-03-01T00:00:00Z".parse().unwrap()),
        DateTime("2024-03-02T00:00:00Z".parse().unwrap()),
    ];
    for (source, reads, expected) in [
        (
            "date:now as @clock; [@clock(),if(false,date:now(),42),@clock()]",
            2,
            List([times[0].clone(), Int(42), times[1].clone()].into()),
        ),
        ("if(false,date:now(),42)", 0, Int(42)),
        (
            "date:now() as @t; [@t,@t]",
            1,
            List([times[0].clone(), times[0].clone()].into()),
        ),
    ] {
        let expr = parse_with_registry(source, standard::arity).unwrap();
        let program = expr.bind(&[]).unwrap();
        for program in [&program, &program.optimized()] {
            let mut calls = 0;
            let result = program.eval_with(&[], &mut |name, args| {
                assert_eq!(name, "date:now");
                assert!(args.is_empty());
                let value = times[calls].clone();
                calls += 1;
                Ok(value)
            });
            assert_eq!(calls, reads, "{source}");
            assert_eq!(result, Ok(Some(expected.clone())), "{source}");
        }
    }
}
