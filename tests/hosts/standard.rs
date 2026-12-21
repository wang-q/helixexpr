use helixexpr::{
    Kind,
    Value::*,
    parse_with_registry,
    standard::{self, Channel::*, Environment},
};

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
    let source = "[version(),platform(),env('CARGO_PKG_NAME'),env('HELIXEXPR_MISSING_TEST_VAR'),cwd(),type(now())]";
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
    assert!(matches!(env.call("now", &[]), Ok(DateTime(_))));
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
    let p = parse_with_registry("print(@price*2,now())", standard::arity)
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
                "now" => Ok(instant.clone()),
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
