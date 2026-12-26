// Adapted from the scenarios in op/join.t, op/reverse.t and op/grep.t.
use super::*;
use test_case::test_case;

#[test_case("join([],',')",""; "empty array")]
#[test_case("join([null,null],'-')","-"; "two empty fields")]
#[test_case("join(['A',null,'B'],'🙂')","A🙂🙂B"; "multibyte separator")]
#[test_case("join([1,2,3],'')","123"; "empty separator")]
#[test_case("join(str:split('::a::::','::'),'::')","::a::::"; "round trip empty fields")]
#[test_case("'a' as @s; join(['b',@s,'e'],',') as @s; @s","b,a,e"; "shadow input")]
fn join(src: &str, want: &str) {
    check(src, Text(want.into()));
}

#[test_case("reverse([])",List([].into()); "empty")]
#[test_case("reverse([null])",List([Null].into()); "singleton")]
#[test_case("reverse([[1,2],null,[3]])",List([List([Int(3)].into()),Null,List([Int(1),Int(2)].into())].into()); "only outer order")]
#[test_case("[1,2] as @xs; [reverse(@xs),@xs]",List([List([Int(2),Int(1)].into()),List([Int(1),Int(2)].into())].into()); "original remains bound")]
#[test_case("str:reverse('ab')",Text("ba".into()); "text argument")]
fn reverse(src: &str, want: Value) {
    check(src, want);
}

#[test_case("join([[1]],',')",4; "nested array")]
#[test_case("join([[['a',1]]],',')",4; "association list element")]
fn invalid_sequence(src: &str, end: usize) {
    let p = parse(src).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let e = q.eval(&[]).unwrap_err();
        assert_eq!((e.kind, e.span), (helixexpr::Kind::Type, 0..end));
    }
}

#[test_case("map([[1,2],[],[3]],x=>len(@x))",vec![Int(2),Int(0),Int(1)]; "map lengths")]
#[test_case("map([1,null],x=>[@x])",vec![List([Int(1)].into()),List([Null].into())]; "map preserves nesting")]
#[test_case("map([],x=>int('bad'))",vec![]; "skip empty input")]
fn map(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}

#[test_case("flat_map([[1],[2]],x=>[@x])",vec![List([Int(1)].into()),List([Int(2)].into())]; "one level only")]
#[test_case("flat_map([1,2,3],x=>if(@x==2,[],@x))",vec![Int(1),Int(3)]; "drop empty result")]
fn flat_map(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}

#[test_case("filter([0,'0','',null],x=>@x)",vec![Text("0".into())]; "text zero is true")]
#[test_case("filter([[1],[],[2]],x=>len(@x))",vec![List([Int(1)].into()),List([Int(2)].into())]; "keep original arrays")]
#[test_case("filter([3,1,3],x=>@x>1)",vec![Int(3),Int(3)]; "duplicates retained")]
fn filter(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}
