use helixexpr::{Kind, Value, Value::*, eval_row, parse};
use test_case::test_case;

#[test]
fn drawing_inputs() {
    let p = parse("@x+3 as @偏移; [@偏移*2,@cm,@宽]")
        .unwrap()
        .bind(&["x", "cm", "宽"])
        .unwrap();
    for (x, y) in [(2, 10), (5, 16)] {
        assert_eq!(
            p.eval(&[Int(x), Int(60), Float(12.5)]),
            Ok(Some(List([Int(y), Int(60), Float(12.5)].into())))
        );
    }
}

#[test]
fn row_bindings() {
    let expr = parse(
        "@price*2 as @price; [@price, @total+@price, @index, @file, map([1],x=>@x+@price)]",
    )
    .unwrap();
    for _ in 0..2 {
        let mut total = 0;
        for (i, (names, row)) in [
            (["price", "id"], [100, 7]),
            (["id", "price"], [8, 110]),
            (["price", "id"], [120, 9]),
        ]
        .into_iter()
        .enumerate()
        {
            let p = expr
                .bind(&[names[0], names[1], "total", "index", "file"])
                .unwrap();
            let file = Text(format!("file{i}").into());
            let inputs = [
                Int(row[0]),
                Int(row[1]),
                Int(total),
                Int(i as i64 + 1),
                file.clone(),
            ];
            let price = 200 + i as i64 * 20;
            total += price;
            let result = List(
                [
                    Int(price),
                    Int(total),
                    Int(i as i64 + 1),
                    file,
                    List([Int(price + 1)].into()),
                ]
                .into(),
            );
            assert_eq!(p.eval(&inputs), Ok(Some(result.clone())));
            assert_eq!(p.optimized().eval(&inputs), Ok(Some(result)));
        }
    }
}

#[test]
fn row_positions_are_independent_of_shadowing_and_headers() {
    let e = parse(r#"@price*2 as @price; [@price,@1,@0,@"unit cost",@'1',@__index,map([1],x=>@x+@1)]"#).unwrap();
    for (headers, fields, first) in [
        (["price", "unit cost", "1"], [10, 20, 30], 10),
        (["unit cost", "1", "price"], [20, 30, 10], 20),
    ] {
        let p = e.bind_row(&headers, &["__index"]).unwrap();
        let raw = Text(format!("{:03}\t{}\t{}", fields[0], fields[1], fields[2]).into());
        let input = [
            raw.clone(),
            Int(fields[0]),
            Int(fields[1]),
            Int(fields[2]),
            Int(4),
        ];
        let expected = List(
            [
                Int(20),
                Int(first),
                raw,
                Int(20),
                Int(30),
                Int(4),
                List([Int(first + 1)].into()),
            ]
            .into(),
        );
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&input), Ok(Some(expected.clone())));
        }
    }
}

#[test]
fn quoted_stream_name_requires_a_physical_column_even_without_headers() {
    let expr = parse(r#"@"__x""#).unwrap();
    let err = expr.bind_row(&[], &["__x"]).unwrap_err();
    assert_eq!((err.kind, err.span), (Kind::UnknownName, 0..6));
    let row = expr.bind_row(&["__x"], &["__x"]).unwrap();
    for p in [&row, &row.optimized()] {
        assert_eq!(p.input_indices(), &[1]);
        assert_eq!(p.eval(&[Null, Int(7), Int(42)]), Ok(Some(Int(7))));
    }
}

#[test]
fn invalid_column_references() {
    use helixexpr::Kind::*;
    for s in ["1 as @1", "1 as @'name'", "@1abc", "@-1"] {
        assert_eq!(parse(s).unwrap_err().kind, Syntax, "{s}");
    }
    for (s, kind) in [("@2", Bounds), ("@'单价'", UnknownName)] {
        let e = parse(s)
            .unwrap()
            .bind_row(&["price"], &["__index"])
            .unwrap_err();
        assert_eq!((e.kind, e.span), (kind, 0..s.len()));
    }
    assert_eq!(parse("@1").unwrap().bind(&["1"]).unwrap_err().kind, Bounds);
    assert_eq!(
        parse("@999999999999999999999999").unwrap_err().kind,
        Overflow
    );
}

fn wide_headers() -> Vec<String> {
    (0..1024).map(|i| format!("c{i}")).collect()
}

fn many_column_references() -> String {
    (900..960).rev().map(|i| format!("@c{i},")).collect()
}

#[test]
fn wide_bindings_keep_first_occurrences_and_the_current_layout() {
    let mut names = wide_headers();
    names[300] = "c959".into();
    names[1019] = "c900".into();
    names[1000] = "__tag".into();
    let source = format!("[{}@c900,@'__tag',@'extra',@1]", many_column_references());
    let expr = parse(&source).unwrap();
    assert_eq!(expr.references().len(), 64);
    let headers: Vec<_> = names.iter().map(String::as_str).collect();
    let reversed: Vec<_> = headers.iter().rev().copied().collect();
    for headers in [&headers, &reversed] {
        let p = expr.bind_row(headers, &["extra", "c900"]).unwrap();
        let lookup = |key: &str| headers.iter().position(|&s| s == key).unwrap() + 1;
        let mut positions: Vec<_> =
            (900..960).rev().map(|i| lookup(&format!("c{i}"))).collect();
        positions.extend([lookup("c900"), lookup("__tag"), names.len() + 1, 1]);
        let expected = List(
            positions
                .iter()
                .map(|&i| Int(i as i64))
                .collect::<Vec<_>>()
                .into(),
        );
        positions.sort_unstable();
        positions.dedup();
        assert_eq!(p.input_indices(), positions);
        let values: Vec<_> = (0..=names.len() + 2).map(|i| Int(i as i64)).collect();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&values), Ok(Some(expected.clone())));
        }
    }
}

#[test]
fn wide_session_rebind_preserves_quoted_columns_and_reserved_inputs() {
    let mut names = wide_headers();
    names[111] = "__tag".into();
    names[1001] = "__tag".into();
    let source = format!("[{}@__tag,@'__tag']", many_column_references());
    let expr = parse(&source).unwrap();
    let headers: Vec<_> = names.iter().map(String::as_str).collect();
    let mut session =
        helixexpr::Session::new(&expr, &headers, &[("__tag", Int(-1))]).unwrap();
    let reversed: Vec<_> = headers.iter().rev().copied().collect();
    for (names, tag) in [(&headers, 111), (&reversed, 22)] {
        session.rebind(names).unwrap();
        let fields: Vec<_> = (0..names.len()).map(|i| Int(i as i64)).collect();
        let Some(List(output)) = session.eval("", &fields, 1, "").unwrap() else {
            panic!("expected array");
        };
        assert_eq!(&output.as_slice()[60..], &[Int(-1), Int(tag)]);
    }
}

#[test_case("@'__未知',@2048", Kind::UnknownName, "@'__未知'"; "unknown before bounds")]
#[test_case("@2048,@'__未知'", Kind::Bounds, "@2048"; "bounds before unknown")]
#[test_case("fmt('%(@未知)',@2048)", Kind::Bounds, "@2048"; "explicit arguments before template captures")]
fn wide_binding_reports_the_first_problem(tail: &str, kind: Kind, spelling: &str) {
    let names = wide_headers();
    let headers: Vec<_> = names.iter().map(String::as_str).collect();
    let source = format!(
        "[{},{}]",
        many_column_references().trim_end_matches(','),
        tail
    );
    let at = source.find(spelling).unwrap();
    assert_eq!(
        parse(&source)
            .unwrap()
            .bind_row(&headers, &["__未知"])
            .unwrap_err(),
        helixexpr::Error {
            kind,
            span: at..at + spelling.len()
        },
    );
}

#[test]
fn host_arity_ranges_and_lazy_output() {
    use helixexpr::parse_with_registry;
    let registry = |name: &str| match name {
        "print" | "eprint" => Some(1..=usize::MAX),
        "pair" => Some(1..=2),
        _ => None,
    };
    for source in ["print()", "pair(1,2,3)", "eprint()"] {
        let e = parse_with_registry(source, registry).unwrap_err();
        assert_eq!(
            (e.kind, e.span),
            (Kind::Arity, 0..source.find('(').unwrap())
        );
    }
    let p = parse_with_registry("if(false,eprint(1),print('a',1,[2,3]))", registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut calls = 0;
        let v = q.eval_with(&[], &mut |name, args| {
            calls += 1;
            assert_eq!(name, "print");
            assert_eq!(
                args,
                &[Text("a".into()), Int(1), List([Int(2), Int(3)].into())]
            );
            Ok(args.last().unwrap().clone())
        });
        assert_eq!(calls, 1);
        assert_eq!(v, Ok(Some(List([Int(2), Int(3)].into()))));
    }
}

#[test]
fn host_failure_points_to_call() {
    use helixexpr::{Error, Kind::Domain};

    let p = helixexpr::parse_with_functions("local(1) + 2", &[("local", 1)])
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
                .expect("host result")
                .is_nan()
        );
    }
}

#[test]
fn unregistered_at_runtime() {
    use helixexpr::{Error, parse_with_functions};

    let p = parse_with_functions("foo(1)", &[("foo", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[]),
            Err(Error {
                kind: Kind::UnknownName,
                span: 0..3
            })
        );
    }
}

#[test]
fn row_accumulator_is_owned_by_the_caller() {
    let e = parse("[@__index,@__file,default(@__sum,0)+@1 as @__sum]").unwrap();
    let p = e.bind_row(&["n"], &["__index", "__file", "__sum"]).unwrap();
    for q in [&p, &p.optimized()] {
        let mut total = Null;
        for (i, file, n, sum) in [
            (1, "a.tsv", 10, 10),
            (2, "a.tsv", 20, 30),
            (3, "b.tsv", 30, 60),
        ] {
            let file = Text(file.into());
            let Some(List(row)) = q
                .eval(&[
                    Text(n.to_string().into()),
                    Int(n),
                    Int(i),
                    file.clone(),
                    total,
                ])
                .unwrap()
            else {
                panic!("expected a row")
            };
            assert_eq!(row.as_slice(), [Int(i), file, Int(sum)]);
            total = row[2].clone();
        }
    }
}

#[test]
fn row_projection_follows_each_header_order() {
    let tree = parse("if(@flag,@score+@score,@1)").unwrap();
    for (headers, wanted) in [
        (["score", "flag", "notes"], vec![1, 2]),
        (["notes", "flag", "score"], vec![1, 2, 3]),
    ] {
        let p = tree.bind_row(&headers, &["__file"]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.input_indices(), wanted);
        }
    }
    let p = parse("@0").unwrap().bind_row(&["x"], &[]).unwrap();
    assert_eq!(p.input_indices(), [0]);
    let p = parse("@y").unwrap().bind(&["x", "y"]).unwrap();
    assert_eq!(p.input_indices(), [1]);
}

#[test]
fn canonical_column_numbers_and_name_boundaries() {
    use helixexpr::{Kind::*, ast};
    for source in [
        "@00",
        "@01",
        "@001",
        "@00000000000000000000000000001",
        "@1abc",
        "@1_abc",
        "@1and true",
        "@1eq '1'",
        "@1价格",
    ] {
        assert_eq!(parse(source).unwrap_err().kind, Syntax, "{source}");
        assert_eq!(ast::parse(source).unwrap_err().kind, Syntax, "{source}");
    }
    for source in [
        "str:concat('中',@001)",
        "fmt('中%(@001)')",
        "if(true,1,@001)",
    ] {
        let err = parse(source).unwrap_err();
        assert_eq!((err.kind, &source[err.span]), (Syntax, "@001"));
    }
    let source =
        r#"[@0,@1,@"001",@'1abc',@true,@null,@价格2,@1 and true,fmt("%(@0) %(@1)")]"#;
    let p = parse(source)
        .unwrap()
        .bind_row(&["x", "001", "1abc", "true", "null", "价格2"], &[])
        .unwrap();
    let row = vec![
        Text("row".into()),
        Int(1),
        Int(2),
        Int(3),
        Int(4),
        Int(5),
        Int(6),
    ];
    let mut want = row.clone();
    want.extend([Bool(true), Text("row 1".into())]);
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&row), Ok(Some(List(want.clone().into()))));
    }
    assert_eq!(ast::parse("@'001'").unwrap().format(), r#"@"001""#);
    let p = parse("map([1],true_value=>@true_value+1) | map(notable=>@notable+1)")
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(p.eval(&[]), Ok(Some(List([Int(3)].into()))));
    assert_eq!(
        parse("@Price").unwrap().bind(&["price"]).unwrap_err().kind,
        UnknownName
    );
}

#[test]
fn default_requires_a_bound_input_even_for_accumulators() {
    let expr = parse("default(@__sum,0)+@1 as @__sum").unwrap();
    let err = expr.bind_row(&["value"], &[]).err().unwrap();
    assert_eq!(err.kind, Kind::UnknownName);
    assert_eq!(err.span, 8..14);
    let p = expr.bind_row(&["value"], &["__sum"]).unwrap();
    for q in [&p, &p.optimized()] {
        for (seed, expected) in [(Null, 10), (Int(7), 17)] {
            assert_eq!(
                q.eval(&[Text("10".into()), Int(10), seed]),
                Ok(Some(Int(expected)))
            );
        }
    }
}

// Adapted from the conversion boundaries in CEL conversions.textproto. The
// three Rust accessors deliberately accept different sets of input types.
#[test_case(Int(9_007_199_254_740_993), None, Some(9_007_199_254_740_992.), Some(9_007_199_254_740_993); "integer beyond consecutive doubles")]
#[test_case(Float(-0.), Some(-0.), Some(-0.), Some(0); "minus zero")]
#[test_case(Float(-2.75), Some(-2.75), Some(-2.75), Some(-2); "negative fractional value")]
#[test_case(Float(f64::INFINITY), Some(f64::INFINITY), Some(f64::INFINITY), None; "infinity")]
#[test_case(Float(f64::NAN), Some(f64::NAN), Some(f64::NAN), None; "nan")]
#[test_case(Float(9_223_372_036_854_775_808.), Some(9_223_372_036_854_775_808.), Some(9_223_372_036_854_775_808.), None; "float above signed range")]
#[test_case(Text("2.75".into()), None, None, Some(2); "numeric spelling")]
#[test_case(Text("9223372036854775808".into()), None, None, None; "integer text overflow")]
#[test_case(Text("x".into()), None, None, None; "invalid spelling")]
#[test_case(Bool(true), None, None, Some(1); "boolean")]
#[test_case(Null, None, None, None; "missing")]
#[test_case(List([Int(1)].into()), None, None, None; "singleton list")]
fn numeric_accessors(
    value: Value,
    stored: Option<f64>,
    numeric: Option<f64>,
    integer: Option<i64>,
) {
    assert_eq!(value.as_float().map(f64::to_bits), stored.map(f64::to_bits));
    assert_eq!(value.as_f64().map(f64::to_bits), numeric.map(f64::to_bits));
    assert_eq!(value.as_int(), integer);
}

#[test_case("@missing", &["列"], &["7"], Kind::UnknownName, 0..8; "unknown header")]
#[test_case("@2", &["列"], &["7","8"], Kind::Bounds, 0..2; "missing position before width mismatch")]
#[test_case(" @列 ", &["列"], &["7","8"], Kind::Arity, 0..6; "whole source on wrong width")]
#[test_case("@列; @1", &["列"], &["9223372036854775808"], Kind::Overflow, 0..4; "first header reference")]
#[test_case("@2; @列", &["列","b"], &["9223372036854775808","9223372036854775808"], Kind::Overflow, 4..8; "prepare by column number")]
#[test_case("if(false,@列,7)", &["列"], &["9223372036854775808"], Kind::Overflow, 9..13; "prepare even unselected input")]
fn one_shot_and_prebound_row_errors(
    source: &str,
    headers: &[&str],
    fields: &[&str],
    kind: Kind,
    span: std::ops::Range<usize>,
) {
    let expected = helixexpr::Error { kind, span };
    assert_eq!(
        eval_row(source, fields, Some(headers)).unwrap_err(),
        expected
    );
    match parse(source).unwrap().bind_row(headers, &[]) {
        Err(error) => assert_eq!(error, expected),
        Ok(p) => {
            for program in [&p, &p.optimized()] {
                assert_eq!(program.eval_row(fields).unwrap_err(), expected);
            }
        }
    }
}
