use helix_expr::{Kind, Session, Value::*, parse, parse_with_functions};
use test_case::test_case;
mod support;

#[test_case("reverse(reverse(@xs))==@xs";"reverse twice")]
#[test_case("sort(sort(@xs))==sort(@xs)";"sort idempotent")]
#[test_case("unique(unique(@xs))==unique(@xs)";"unique idempotent")]
#[test_case("len(map(@xs,x=>[@x]))==len(@xs)";"map length")]
fn list_properties(source: &str) {
    let p = parse(source).unwrap().bind(&["xs"]).unwrap();
    let optimized = p.optimized();
    for n in 0..781usize {
        let mut k = n;
        let mut xs = vec![];
        while k > 0 {
            k -= 1;
            xs.push(
                [Null, Int(0), Float(0.0), Int(-1), Text("中".into())][k % 5].clone(),
            );
            k /= 5;
        }
        let input = [List(xs)];
        for q in [&p, &optimized] {
            assert_eq!(q.eval(&input), Ok(Bool(true)), "{input:?}");
        }
    }
}

#[test]
fn utf8_round_trip() {
    let p = parse("unbase64(base64(@s))").unwrap().bind(&["s"]).unwrap();
    let opt = p.optimized();
    for n in (0..=0x10ffff).step_by(997).filter_map(char::from_u32) {
        let input = [Text(format!("🙂{n}\0中"))];
        for q in [&p, &opt] {
            assert_eq!(q.eval(&input), Ok(input[0].clone()));
        }
    }
}

#[test_case("+";"add")]
#[test_case("-";"subtract")]
#[test_case("*";"multiply")]
#[test_case("/";"divide")]
#[test_case("%";"remainder")]
#[test_case("**";"power")]
fn folding(op: &str) {
    for a in [
        "-9223372036854775808",
        "-1",
        "-0.0",
        "0",
        "2",
        "9223372036854775807",
        "Inf",
        "NaN",
        "'中'",
    ] {
        for b in ["-1", "0", "1", "2", "0.5", "Inf", "NaN", "false"] {
            let src = format!("({a}) {op} ({b})");
            let p = parse(&src).unwrap().bind(&[]).unwrap();
            let (x, y) = (p.eval(&[]), p.optimized().eval(&[]));
            support::same(&x, &y, &src);
            if let (Ok(Float(x)), Ok(Float(y))) = (x, y)
                && !x.is_nan()
            {
                assert_eq!(x.to_bits(), y.to_bits(), "{src}");
            }
        }
    }
}

#[test]
fn bounded_parser_corpus() {
    let tokens = [
        "@", "半径", "🙂", "'", "\\", "(", ")", "{", "}", ":", ",", "=>", "[", "]", "1",
        "|", ";", "/", "\0", " ",
    ];
    let mut seed = 17u32;
    for n in 0..5000 {
        let mut s = String::new();
        for _ in 0..n % 48 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            s.push_str(tokens[(seed >> 16) as usize % tokens.len()]);
        }
        if let Err(e) = parse(&s) {
            assert!(s.get(e.span.clone()).is_some(), "{s:?}: {e:?}");
        }
    }
}

#[test_case("1+".repeat(200)+"1";"term depth")]
fn depth_limit(src: String) {
    assert_eq!(parse(&src).unwrap_err().kind, Kind::Limit);
}

#[test]
fn depth_limit_counts_nested_additions_not_list_items() {
    let chain = "1+".repeat(96) + "1";
    let sum = format!("sum([{}])", ["1"; 98].join(","));
    for (source, expected) in [(&chain, 97), (&sum, 98)] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Int(expected)));
        }
    }
    let e = parse(&(chain + "+1")).unwrap_err();
    assert_eq!((e.kind, e.span), (Kind::Limit, 193..194));
}

#[test]
fn reject_oversized_seed() {
    let e = parse("@__x").unwrap();
    let err = Session::new(&e, &[], &[("__x", Text("x".repeat(1_000_000)))])
        .err()
        .unwrap();
    assert_eq!((err.kind, err.span), (Kind::Limit, 0..4));
}

#[test]
fn unregistered_at_runtime() {
    let p = parse_with_functions("foo(1)", &[("foo", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(p.eval(&[]).unwrap_err().kind, Kind::UnknownName);
}

#[test]
fn dynamic_arity() {
    let p = parse("x=>@x").unwrap().bind(&[]).unwrap();
    let Lambda(f) = p.eval(&[]).unwrap() else {
        panic!()
    };
    assert_eq!(f.call(vec![]).unwrap_err().kind, Kind::Arity);
    assert_eq!(format!("{f:?}"), "<lambda>");
}

#[test_case("fmt('%(:e)',42)","4.2e1";"integer exponent")]
#[test_case("fmt('%(:E)',42)","4.2E1";"integer upper exponent")]
#[test_case("fmt('%(:+.1E)',4.0)","+4.0E0";"positive float")]
#[test_case("fmt('%(:?)',4.0)","4.0";"debug float")]
fn formatting(src: &str, want: &str) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[]), Ok(Text(want.into())));
    }
}
#[test_case("@__total"; "global")]
#[test_case("@f(2)";"variable call")]
#[test_case("(x=>@x+1)(2)";"lambda call")]
#[test_case("first(@fs)(2)";"returned function")]
fn syntax_round_trip(src: &str) {
    let tree = helix_expr::ast::parse(src).unwrap();
    assert_eq!(helix_expr::ast::parse(&tree.format()).unwrap(), tree);
}

#[test]
fn redundant_parentheses() {
    let src = format!("{}1{}", "(".repeat(200), ")".repeat(200));
    assert_eq!(
        parse(&src).unwrap().bind(&[]).unwrap().eval(&[]),
        Ok(Int(1))
    );
}
