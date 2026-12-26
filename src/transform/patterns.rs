//! Count actual compiler entries independently of the scope implementation.
use crate::{Value::Text, parse};
use test_case::test_case;

thread_local! {
    pub(super) static COMPILES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test_case("str:regex_match('a',@p)", 3; "standalone")]
#[test_case("map(['a'],x=>str:regex_match(@x,@p))", 3; "one item")]
#[test_case("map([],x=>str:regex_match(@x,@p))", 0; "empty")]
#[test_case("if(false,map(range(0,4),x=>str:regex_match('a',@p)),0)", 0; "unselected")]
#[test_case("map(range(0,4),x=>str:regex_match('a','a'))", 1; "literal shared across rows")]
#[test_case("map(range(0,4),x=>str:regex_match('a',@p))", 3; "input per traversal")]
#[test_case("map(range(0,4),x=>str:regex_extract('a',@p))", 3; "extract")]
#[test_case("map(range(0,4),x=>str:regex_replace('a',@p,'b'))", 3; "replace")]
#[test_case("map(range(0,4),x=>str:regex_match('a',str:concat(@p,'')))", 12; "computed pattern")]
#[test_case("map(range(0,4),x=>[str:regex_match('a',@p),str:regex_extract('a',@q)])", 24; "alternating inputs")]
#[test_case("map(range(0,4),x=>[str:regex_match('a',@p),str:regex_extract('a',@p)])", 3; "one input across operations")]
#[test_case("map(range(0,4),x=>str:regex_match('a',@p)); map(range(0,4),x=>str:regex_match('a',@p))", 6; "sibling traversals")]
#[test_case("map(range(0,2),x=>map(range(0,4),y=>str:regex_match('a',@p)))", 3; "nested traversals")]
fn compilations_across_three_rows(source: &str, expected: usize) {
    let expr = parse(source).unwrap();
    let p = expr.bind(&["p", "q"]).unwrap();
    COMPILES.set(0);
    for (a, b) in [("a", "b"), ("b", "a"), ("b", "a")] {
        p.eval(&[Text(a.into()), Text(b.into())]).unwrap();
    }
    assert_eq!(COMPILES.get(), expected);
}
