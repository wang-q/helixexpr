use helixexpr::{Value::*, parse};
use test_case::test_case;

#[test_case("reverse(reverse(@xs))==@xs"; "reverse twice")]
#[test_case("sort(sort(@xs))==sort(@xs)"; "sort idempotent")]
#[test_case("unique(unique(@xs))==unique(@xs)"; "unique idempotent")]
#[test_case("len(map(@xs,x=>[@x]))==len(@xs)"; "map length")]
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
        let input = [List(xs.into())];
        for q in [&p, &optimized] {
            assert_eq!(q.eval(&input), Ok(Some(Bool(true))), "{input:?}");
        }
    }
}

#[test]
fn utf8_round_trip() {
    let p = parse("unbase64(base64(@s))").unwrap().bind(&["s"]).unwrap();
    let opt = p.optimized();
    for n in (0..=0x10ffff).step_by(997).filter_map(char::from_u32) {
        let input = [Text(format!("🙂{n}\0中").into())];
        for q in [&p, &opt] {
            assert_eq!(q.eval(&input), Ok(Some(input[0].clone())));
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

#[test_case("@__total"; "global")]
#[test_case("@f(2)"; "variable call")]
#[test_case("(x=>@x+1)(2)"; "lambda call")]
#[test_case("first(@fs)(2)"; "returned function")]
fn syntax_round_trip(src: &str) {
    let tree = helixexpr::ast::parse(src).unwrap();
    assert_eq!(helixexpr::ast::parse(&tree.format()).unwrap(), tree);
}
