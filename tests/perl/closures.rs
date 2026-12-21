// Adapt op/closure.t to immutable bindings and definition-time capture.
use super::*;
use test_case::test_case;

#[test_case("1 as @a; (x=>@a) as @f; 2 as @a; [@f(0),@a]",vec![1,2]; "outer rebinding")]
#[test_case("7 as @x; (x=>@x) as @f; [@f(2),@x]",vec![2,7]; "parameter shadows outer")]
#[test_case("7 as @x; (n=>@n as @x) as @f; [@f(2),@x]",vec![2,7]; "local binding stays local")]
#[test_case("(x=>@x+1) as @f; (x=>@f(@x)) as @g; (x=>@x-1) as @f; [@g(5),@f(5)]",vec![6,4]; "captured function survives shadowing")]
fn scope(src: &str, expected: Vec<i64>) {
    check(src, List(expected.into_iter().map(Int).collect()));
}

#[test_case("(a=>(b=>(c=>@a+@c)))(10)(20)(3)",13; "capture through unused parameter")]
#[test_case("(a=>(a=>(x=>@a+@x)))(10)(20)(3)",23; "nearest parameter")]
#[test_case("(a=>(x=>@a:v+@x))([['v',8]])(3)",11; "association list snapshot")]
#[test_case("(a=>(x=>first(@a)+@x))([8])(3)",11; "array snapshot")]
fn nested(src: &str, expected: i64) {
    check(src, Int(expected));
}

#[test_case("(a=>(x=>@a+@x)) as @make; @make(1) as @f; @make(10) as @g; [@f(2),@g(2),@f(2)]",vec![3,12,3]; "interleaved calls")]
#[test_case("map([1,2,3],a=>(x=>@a+@x)) as @fs; map(reverse(@fs),f=>@f(10))",vec![13,12,11]; "each iteration captures its own value")]
#[test_case("(a=>[x=>@a+@x,x=>@a-@x])(10) as @fs; map(@fs,f=>@f(2))",vec![12,8]; "siblings share definition")]
fn independent_calls(src: &str, expected: Vec<i64>) {
    check(src, List(expected.into_iter().map(Int).collect()));
}

#[test]
fn failed_call_preserves_capture() {
    let p = parse("x=>@base+int(@x)").unwrap().bind(&["base"]).unwrap();
    for q in [&p, &p.optimized()] {
        let Some(Lambda(f)) = q.eval(&[Int(10)]).unwrap() else {
            panic!()
        };
        assert_eq!(f.call(vec![Int(2)]), Ok(Int(12)));
        let err = f.call(vec![Text("bad".into())]).unwrap_err();
        assert_eq!((err.kind, err.span), (helixexpr::Kind::Type, 9..12));
        assert_eq!(f.call(vec![Int(3)]), Ok(Int(13)));
    }
}
