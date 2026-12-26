// Adapt op/range.t to half-open intervals and explicit signed steps.
use super::*;
use helixexpr::Kind;
use test_case::test_case;

#[test_case("range(5,0,step=-2)", &[5,3,1]; "descending past end")]
#[test_case("range(6,0,step=-2)", &[6,4,2]; "exclude exact end")]
#[test_case("range(0,5,step=-1)", &[]; "wrong direction")]
#[test_case("range(2,2,step=-1)", &[]; "equal endpoints")]
#[test_case("range(-3,4,step=3)", &[-3,0,3]; "cross zero")]
#[test_case("range(-9223372036854775807,-9223372036854775808,step=-2)", &[i64::MIN+1]; "stop before underflow")]
#[test_case("range(9223372036854775806,9223372036854775807,step=2)", &[i64::MAX-1]; "stop before overflow")]
#[test_case("range(9223372036854775807,-9223372036854775808,step=-9223372036854775808)", &[i64::MAX,-1]; "minimum step")]
fn integer_range(src: &str, want: &[i64]) {
    check(src, List(want.iter().copied().map(Int).collect()));
}

#[test_case("range(2,2,step=0)",Kind::Domain; "zero step even for empty interval")]
#[test_case("range(0,1000000000)",Kind::Limit; "large allocation")]
#[test_case("range(-9223372036854775808,9223372036854775807)",Kind::Limit; "full signed span")]
fn invalid_range(src: &str, kind: Kind) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let e = q.eval(&[]).unwrap_err();
        assert_eq!((e.kind, e.span), (kind, 0..5));
    }
}

#[test_case("slice([1,2,3],-8,end=2)", &[1,2]; "clip start")]
#[test_case("slice([1,2,3],1,end=-1)", &[2]; "relative end")]
#[test_case("slice([1,2,3],2,end=1)", &[]; "reversed interval")]
#[test_case("slice([1,2,3],-8,end=8)", &[1,2,3]; "clip both")]
#[test_case("slice([],0,end=1)", &[]; "empty input")]
#[test_case("slice(range(0,6),1,end=4)", &[1,2,3]; "generated array")]
fn slice(src: &str, want: &[i64]) {
    check(src, List(want.iter().copied().map(Int).collect()));
}
