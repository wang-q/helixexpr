use super::*;
use helix_expr::Kind::{self, *};
use test_case::test_case;

#[test_case("map([{v:null},{v:1}],r=>@r:v)",List(vec![Null,Int(1)]); "explicit null retains position")]
#[test_case("map([{v:{n:2}}],r=>@r:v:n)",List(vec![Int(2)]); "nested field singleton")]
#[test_case("map([1],x=>{y:@x+1})",List(vec![Record([("y".into(),Int(2))].into())]); "singleton record")]
#[test_case("map([],x=>{y:@x})",List(vec![]); "empty projection")]
fn projection(src: &str, want: Value) {
    check(src, want);
}

#[test_case("len(unique([{a:1,b:2},{b:2,a:1}]))",1; "field order")]
#[test_case("len(unique([{a:null},{}]))",2; "missing differs from null")]
#[test_case("len(unique([{a:[1,2]},{a:[2,1]}]))",2; "array order matters")]
#[test_case("len(unique([{a:{x:1}},{a:{x:1.0}}]))",1; "nested numeric equality")]
fn distinct(src: &str, n: i64) {
    check(src, Int(n));
}

#[test_case("contains([{a:1,b:[2]}],{b:[2.0],a:1})",true; "full match")]
#[test_case("contains([{a:1,b:2}],{a:1})",false; "partial record")]
#[test_case("{a:null}=={}",false; "explicit field")]
fn structural_comparison(src: &str, want: bool) {
    check(src, Bool(want));
}

#[test_case("map([{x:1},{}],r=>@r:x)",UnknownName,21,22; "missing field after success")]
#[test_case("map([{x:1},2],r=>@r:x)",Type,20,21; "scalar after record")]
#[test_case("sort_by([{a:1}],r=>@r)",Type,0,7; "record key even on singleton")]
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
