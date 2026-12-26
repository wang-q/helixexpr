use helixexpr::{Value::*, parse};
use test_case::test_case;

#[test_case("reverse(reverse(@xs))==@xs"; "reverse twice")]
#[test_case("sort(sort(@xs))==sort(@xs)"; "sort idempotent")]
#[test_case("map(collect_by(@xs,x=>@x),g=>[first(@g),count(last(@g))])==frequency(@xs)"; "collect_by to counts")]
#[test_case("collect_by(@xs,x=>@x)==map(unique(@xs),k=>[@k,filter(@xs,x=>@x==@k)])"; "collect_by preserves order")]
#[test_case("unique(unique(@xs))==unique(@xs)"; "unique idempotent")]
#[test_case("frequency(@xs)==map(unique(@xs),v=>[@v,count(filter(@xs,x=>@x==@v))])"; "counting matches repeated lookup")]
#[test_case("flatten(chunk_by(@xs,x=>@x))==@xs"; "runs preserve every item in order")]
#[test_case("count(chunk_by(@xs,x=>@x))==count(filter(range(0,count(@xs)),i=>@i==0 or item(@xs,@i)!=item(@xs,@i-1)))"; "one run per change")]
#[test_case("window(@xs,2)==zip(@xs,drop(@xs,1))"; "adjacent pairs match shifted zip")]
#[test_case("window(@xs,2,step=1)==window(@xs,2)"; "default step is one")]
#[test_case("window(@xs,2,step=2)==filter(grouped(@xs,2),g=>count(@g)==2)"; "disjoint windows keep only full groups")]
#[test_case("map(window(@xs,2),[a,b]=>[@a,@b])==window(@xs,2)"; "unpack each adjacent pair")]
#[test_case("map(zip(@xs,reverse(@xs)),[a,b]=>[@b,@a])==zip(reverse(@xs),@xs)"; "swap mixed pairs")]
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
    let p = parse("str:unbase64(str:base64(@s))")
        .unwrap()
        .bind(&["s"])
        .unwrap();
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

#[test_case("zip(@x,@y) | map([x,y]=>if(is_null(@x) or is_null(@y),null,@y-@x))", true; "keep positions")]
#[test_case("zip(@x,@y) | map([x,y]=>if(is_null(@x) or is_null(@y),null,@y-@x)) | filter(v=>not is_null(@v))", false; "filter changes")]
#[test_case("zip(@x,@y) | flat_map([x,y]=>if(is_null(@x) or is_null(@y),[],@y-@x))", false; "omit incomplete pairs")]
#[test_case("zip(@x,@y) | filter([x,y]=>not (is_null(@x) or is_null(@y))) | map([x,y]=>@y-@x)", false; "filter pairs")]
fn paired_differences_preserve_row_identity(source: &str, keep_positions: bool) {
    let p = parse(source).unwrap().bind(&["x", "y"]).unwrap();
    let optimized = p.optimized();
    // Independent missing masks include columns of equal length with different gaps.
    for n in 0..=4 {
        for mask in 0..(1u32 << (2 * n)) {
            let mut left = Vec::new();
            let mut right = Vec::new();
            let mut differences = Vec::new();
            for i in 0..n {
                let gaps = (mask >> (2 * i)) & 3;
                left.push(if gaps & 1 == 0 { Int(i) } else { Null });
                right.push(if gaps & 2 == 0 { Int(3 * i - 2) } else { Null });
                if gaps == 0 {
                    differences.push(Int(2 * i - 2));
                } else if keep_positions {
                    differences.push(Null);
                }
            }
            let inputs = [List(left.into()), List(right.into())];
            let expected = Ok(Some(List(differences.into())));
            for program in [&p, &optimized] {
                assert_eq!(program.eval(&inputs), expected, "{inputs:?}");
            }
        }
    }
}
