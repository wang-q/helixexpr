use super::*;
use helixexpr::Kind::{self, *};
use test_case::test_case;

// function-lookup cases 000, 001 and 003. Project rows explicitly with map.
#[test_case("lookup([['Account Name','Firefly']],'Account Name')", Text("Firefly".into()); "space in key")]
#[test_case(
    "'Product Name' as @key;
     [[['Product Name','Bowler Hat']],[['Product Name','Trilby hat']],
      [['Product Name','Bowler Hat']],[['Product Name','Cloak']]] as @products;
     map(@products,p=>lookup(@p,@key))",
    List(["Bowler Hat", "Trilby hat", "Bowler Hat", "Cloak"].map(|s| Text(s.into())).to_vec().into());
    "product names in order with duplicates"
)]
#[test_case("[['gust',null]] as @r; [lookup(@r,'gust'),assoc(@r,'gust'),assoc(@r,'missing')]",
    List([Null,List([Text("gust".into()),Null].into()),Null].into()); "present null and missing")]
fn lookup(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("map([[['v',null]],[['v',1]]],r=>@r:v)",List([Null,Int(1)].into()); "explicit null retains position")]
#[test_case("map([[['v',[['n',2]]]]],r=>@r:v:n)",List([Int(2)].into()); "nested field singleton")]
#[test_case("map([1],x=>[['y',@x+1]])",List([List([List([Text("y".into()),Int(2)].into())].into())].into()); "singleton association list")]
#[test_case("map([],x=>[['y',@x]])",List([].into()); "empty projection")]
#[test_case("map([[['x',1]],[]],r=>@r:x)",List([Int(1),Null].into()); "missing field after success")]
#[test_case("sort_by([[['a',1]]],r=>@r)",List([List([List([Text("a".into()),Int(1)].into())].into())].into()); "association list key on singleton")]
fn projection(src: &str, want: Value) {
    check(src, want);
}

#[test_case("len(unique([[['a',1],['b',2]],[['b',2],['a',1]]]))",2; "field order")]
#[test_case("len(unique([[['a',null]],[]]))",2; "missing differs from null")]
#[test_case("len(unique([[['a',[1,2]]],[['a',[2,1]]]]))",2; "array order matters")]
#[test_case("len(unique([[['a',[['x',1]]]],[['a',[['x',1.0]]]]]))",1; "nested numeric equality")]
fn distinct(src: &str, n: i64) {
    check(src, Int(n));
}

#[test_case("contains([[['a',1],['b',[2]]]],[['b',[2.0]],['a',1]])",false; "reordered pairs")]
#[test_case("contains([[['a',1],['b',[2]]]],[['a',1],['b',[2.0]]])",true; "full match")]
#[test_case("contains([[['a',1],['b',2]]],[['a',1]])",false; "partial match")]
#[test_case("[['a',null]]==[]",false; "explicit field")]
fn structural_comparison(src: &str, want: bool) {
    check(src, Bool(want));
}

#[test_case("map([[['x',1]],2],r=>@r:x)",Type,24,25; "scalar after association list")]
// function-lookup case 002 has no result in JSONata.
#[test_case("lookup([858383,858236,858383,345664],'Product Name')",Type,0,6; "product ids are not pairs")]
#[test_case("lookup([[['Product Name','Cloak']]],'Product Name')",Type,0,6; "no implicit projection")]
#[test_case("sort_by([[['a',x=>@x]]],r=>@r)",Type,0,7; "function in key even on singleton")]
#[test_case("map([],3)",Type,0,3; "empty input still needs callback")]
#[test_case("map([1],(x,y)=>@x)",Arity,0,3; "map arguments")]
#[test_case("reduce([1],0,x=>@x)",Arity,0,6; "reducer arguments")]
fn errors(src: &str, kind: Kind, start: usize, end: usize) {
    for optimized in [false, true] {
        let err = parse(src)
            .and_then(|e| e.bind(&[]))
            .and_then(|p| {
                if optimized {
                    p.optimized().eval(&[])
                } else {
                    p.eval(&[])
                }
            })
            .unwrap_err();
        assert_eq!((err.kind, err.span), (kind, start..end));
    }
}
