use helix_expr::{
    Error,
    Kind::*,
    Value::{self, *},
    parse,
};

fn both(s: &str) -> Result<Value, Error> {
    let p = parse(s)?.bind(&[])?;
    let r = p.eval(&[]);
    assert_eq!(r, p.optimized().eval(&[]), "{s}");
    r
}

// Perl t/op/pow.t 29-44 and tva tests/cli_expr_docs.rs.
#[test]
fn arithmetic() {
    for (s, v) in [
        ("2 ** 3 ** 2", Int(512)),
        ("-3**2", Int(-9)),
        ("(-3)**2", Int(9)),
        ("-3**0", Int(-1)),
        ("(-3)**0", Int(1)),
        ("2**-2", Float(0.25)),
        ("9007199254740993%2", Int(1)),
        ("5%2", Int(1)),
        ("10%3", Int(1)),
        ("-5%3", Int(-2)),
        ("5.5%2", Float(1.5)),
        ("1+2**3*4", Int(33)),
        ("2**63", Float(2f64.powi(63))),
        ("3**34", Int(16677181699666569)),
        ("2**1024", Float(f64::INFINITY)),
        ("(-2)**9007199254740993", Float(f64::NEG_INFINITY)),
        ("(-1)**9007199254740993", Int(-1)),
        ("sum([9223372036854775807,1,-1])", Int(i64::MAX)),
        ("sum([-9223372036854775808,-1,1])", Int(i64::MIN)),
        (
            "mean([9223372036854775807,1,-9223372036854775808])",
            Float(0.0),
        ),
        ("min(2.0,3)", Float(2.0)),
        ("max(2.0,2)", Float(2.0)),
        ("max(2,2.0)", Int(2)),
        ("(-2)**63", Int(i64::MIN)),
    ] {
        assert_eq!(both(s), Ok(v), "{s}");
    }
    for (s, k) in [("9223372036854775807*2", Overflow), ("1***2", Syntax)] {
        assert_eq!(both(s).unwrap_err().kind, k, "{s}");
    }
    assert_eq!(both("@半径").unwrap_err().span, 0..7);
    assert_eq!(both("false and 2**63 > 1"), Ok(Bool(false)));
    assert_eq!(both("9223372036854775807 * 2").unwrap_err().span, 20..21);
}

#[test]
fn strings() {
    for (s, v) in [
        (r#"concat("a",1 + 2)"#, Text("a3".into())),
        ("concat(1, 2 + 3)", Text("15".into())),
        (r#""001" ne 1"#, Bool(true)),
        ("10 lt 2", Bool(true)),
        ("2 ge 2", Bool(true)),
        ("q(abc) eq 'abc'", Bool(true)),
        ("concat(q(a // b), // hi\n q(c))", Text("a // bc".into())),
        ("3 as @equal; @equal", Int(3)),
        ("[3,2,1].sort().first()", Int(1)),
    ] {
        assert_eq!(both(s), Ok(v), "{s}");
    }
    assert_eq!(both("1 lt 2 eq true").unwrap_err().kind, Syntax);
}

// Perl t/op/closure.t and tva LambdaValue.captured_vars.
#[test]
fn captured_rows() {
    let p = parse("@price*2 as @base; x => map([1,2], y => @x+@y+@base+@price)")
        .unwrap()
        .bind(&["price"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let first = program.capture(&[Int(10)]).unwrap();
        let second = program.capture(&[Int(20)]).unwrap();
        assert_eq!(second.call(Int(1)), Ok(List(vec![Int(62), Int(63)])));
        assert_eq!(first.call(Int(1)), Ok(List(vec![Int(32), Int(33)])));
        assert_eq!(first.call(Int(2)), Ok(List(vec![Int(33), Int(34)])));
    }
    assert_eq!(
        both("(x=>@x*@x) as @square; [2,3] | map(@square)"),
        Ok(List(vec![Int(4), Int(9)]))
    );
    assert_eq!(both("(x=>@x*@x) as @square; @square(5)"), Ok(Int(25)));
}

#[test]
fn budget_matches() {
    let p = parse("map(@data,x=>@x+(1+2))")
        .unwrap()
        .bind(&["data"])
        .unwrap();
    let args = [List(vec![Int(1); 130000])];
    let err = p.eval(&args).unwrap_err();
    assert_eq!(err.kind, Limit);
    assert_eq!(p.optimized().eval(&args), Err(err));
}

#[test]
fn unused_columns_are_not_captured() {
    let p = parse("@price+1 as @base; x=>@x+@base")
        .unwrap()
        .bind(&["price", "unused"])
        .unwrap();
    let c = p.capture(&[Int(4), Text("x".repeat(1_000_001))]).unwrap();
    assert_eq!(c.call(Int(1)), Ok(Int(6)));
}

#[test]
fn sort_once_per_row_and_borrow_columns() {
    let n = 4096;
    let p = helix_expr::parse_with_functions(
        "sort_by(@rows,i=>key(item(@keys,@i)))",
        &[("key", 1)],
    )
    .unwrap()
    .bind(&["rows", "keys"])
    .unwrap();
    let args = [
        List((0..n).map(Int).collect()),
        List((0..n).rev().map(Int).collect()),
    ];
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let sorted = program
            .eval_with(&args, &mut |_, v| {
                calls += 1;
                Ok(v[0].clone())
            })
            .unwrap();
        assert_eq!(calls, n);
        assert_eq!(sorted, args[1]);
    }
}

#[test]
fn host_failure_points_to_call() {
    let p = helix_expr::parse_with_functions("local(1) + 2", &[("local", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval_with(&[], &mut |_, _| Err(Domain)),
            Err(Error {
                kind: Domain,
                span: 0..5
            })
        );
        assert!(
            program
                .eval_with(&[], &mut |_, _| Ok(Float(f64::NAN)))
                .unwrap()
                .is_nan()
        );
    }
}

#[test]
fn consecutive_pluses_are_arithmetic() {
    for (src, want) in [
        ("1++2", Int(3)),
        ("1 ++ 2", Int(3)),
        ("1 + +2", Int(3)),
        ("1+++2", Int(3)),
        ("++2", Int(2)),
        ("+2.0", Float(2.0)),
        ("2**+3", Int(8)),
        ("-2**2", Int(-4)),
        ("2 as @x; [++@x,@x]", List(vec![Int(2), Int(2)])),
        ("concat(1,2+3)", Text("15".into())),
        ("'++'", Text("++".into())),
    ] {
        assert_eq!(both(src), Ok(want), "{src}");
    }
    for src in ["+'001'", "+true", "+null", "+[1]", "'中' ++ '文'"] {
        let at = src.rfind('+').unwrap();
        assert_eq!(
            both(src).unwrap_err(),
            Error {
                kind: Type,
                span: at..at + 1
            },
            "{src}"
        );
    }
}

#[test]
fn diagnostic_spans_in_original_utf8_source() {
    for (source, kind, span, token) in [
        (r#""中"; "abc" / 2"#, Type, 13..14, "/"),
        (r#""中"; range(0,3,0)"#, Domain, 7..12, "range"),
        (
            r#""中"; replace_nth([1],2,3)"#,
            Bounds,
            7..18,
            "replace_nth",
        ),
    ] {
        let error = both(source).unwrap_err();
        assert_eq!(&source[error.span.clone()], token);
        assert_eq!(error, Error { kind, span });
    }
    for (source, span) in [("!", 0..1), ("!true", 0..1), (r#""中"; !true"#, 7..8)] {
        let expected = Error { kind: Syntax, span };
        assert_eq!(both(source).unwrap_err(), expected);
        assert_eq!(helix_expr::ast::parse(source).unwrap_err(), expected);
    }
    assert_eq!(both(r#""!" != "中" // !"#), Ok(Bool(true)));
}
