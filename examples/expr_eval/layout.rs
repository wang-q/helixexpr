//! Independent controls for parsing, header binding and session reuse.
use super::{first_use, measure, repeat};
use helixexpr::{Session, Value::Int, parse};
use std::{fmt::Write, hint::black_box};

pub fn run() {
    scopes();
    headers();
    branches();
    session_seeds();
}

fn scopes() {
    for (count, repeats) in [(8, 1_000), (256, 200), (8_192, 20)] {
        for (label, input) in [("local", false), ("external", true)] {
            let mut source = "11 as @a0;".to_owned();
            for i in 1..count {
                let name = if input {
                    "input".to_owned()
                } else {
                    format!("a{}", i - 1)
                };
                write!(source, "@{name} as @a{i};").unwrap();
            }
            write!(source, "@a{}", count - 1).unwrap();
            let parse_script = || parse(black_box(&source)).unwrap();
            let expr = parse_script();
            assert_eq!(expr.references().len(), if input { count - 1 } else { 0 });
            assert_eq!(
                expr.bind(&["input"]).unwrap().eval(&[Int(7)]),
                Ok(Some(Int(if input { 7 } else { 11 }))),
            );
            repeat(&format!("scope/{label}/{count}"), repeats, parse_script);
        }
    }
}

fn headers() {
    for (label, width, count, repeats) in [
        ("narrow", 10, 8, 8_000),
        ("first", 1_024, 128, 4_000),
        ("tail", 1_024, 64, 750),
        ("tail", 4_096, 2_048, 20),
    ] {
        let names: Vec<_> = (0..width).map(|i| format!("col{i:05}")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let indices: Vec<_> = (width - count..width).rev().collect();
        let mut source = String::from("[");
        for &i in &indices {
            let col = if label == "first" { 0 } else { i };
            write!(source, "@{},", names[col]).unwrap();
        }
        source.pop();
        source.push(']');
        let expr = parse(&source).unwrap();
        let bind = || expr.bind_row(black_box(&names), &[]).unwrap();
        let p = bind();
        let fields: Vec<_> = (0..width).map(|i| i.to_string()).collect();
        let fields: Vec<_> = fields.iter().map(String::as_str).collect();
        let expected: Vec<_> = indices
            .into_iter()
            .map(|i| Int(if label == "first" { 0 } else { i as i64 }))
            .collect();
        assert_eq!(
            p.eval_row(&fields),
            Ok(Some(helixexpr::Value::List(expected.into())))
        );
        repeat(&format!("headers/{label}/{width}/{count}"), repeats, bind);
    }
}

fn branches() {
    let mut calls = String::new();
    for i in 0..32 {
        if i > 0 {
            calls.push(',');
        }
        write!(
            calls,
            "str:regex_match('abc123','[A-Za-z]+[0-9]{{3}}(x{i})?')"
        )
        .unwrap();
    }
    for (label, condition) in [("literal", "false"), ("from_input", "@flag")] {
        let source = format!("if({condition},[{calls}],7)");
        let prepare = || parse(&source).unwrap().bind(&["flag"]).unwrap();
        let p = prepare();
        let input = [helixexpr::Value::Bool(false)];
        assert_eq!(p.eval(&input), Ok(Some(Int(7))));
        assert_eq!(p.optimized().eval(&input), Ok(Some(Int(7))));
        first_use(&format!("fold/{label}"), prepare, |p| p.optimized());
    }
}

fn session_seeds() {
    for count in [0, 32, 8_192] {
        let names: Vec<_> = (0..count).map(|i| format!("__seed{i:05}")).collect();
        let initial: Vec<_> =
            names.iter().map(|name| (name.as_str(), Int(10))).collect();
        for (label, source, writes) in [
            ("read", "@1+3", false),
            ("write", "@1 as @__result; @__result+3", true),
        ] {
            let expr = parse(source).unwrap();
            let mut session = Session::new(&expr, &["n"], &initial).unwrap();
            let fields: &[&[u8]] = &[b"7"];
            let mut eval = || session.eval_fields(black_box(fields), 1, "").unwrap();
            assert_eq!(eval(), Some(Int(10)));
            measure(&format!("seeds/{label}/{count}"), eval);
            if writes {
                assert_eq!(session.get("__result"), Some(&Int(7)));
            }
        }
    }
}
