use super::*;
use test_case::test_case;
#[test_case("sum([])",Int(0); "empty sum")]
#[test_case("mean([])",Null; "empty mean")]
#[test_case("min([null,null])",Null; "all missing min")]
#[test_case("max([null,null])",Null; "all missing max")]
#[test_case("sum([9007199254740993,1,-9007199254740993])",Int(1); "cancel")]
#[test_case("mean([null,4,6,null])",Float(5.0); "ignore missing")]
#[test_case("sum([Inf,-Inf])",Float(f64::NAN); "opposite infinities")]
fn aggregate(src: &str, want: Value) {
    check(src, want);
}
#[test_case("reduce([],9,(a,b)=>int('bad'))",Int(9); "empty skips body")]
#[test_case("reduce([3,2],10,(a,b)=>@a-@b)",Int(5); "left subtraction")]
#[test_case("reduce([3,2],18,(a,b)=>@a/@b)",Float(3.0); "left division")]
#[test_case("reduce([4],3,(a,b)=>@a*@b)",Int(12); "singleton uses seed")]
fn reduce(src: &str, want: Value) {
    check(src, want);
}
#[test_case("zip([1,2],[3])",List([List([Int(1),Int(3)].into())].into()); "short right")]
#[test_case("zip([1],[2,3])",List([List([Int(1),Int(2)].into())].into()); "short left")]
#[test_case("zip([],[1])",List([].into()); "empty left")]
#[test_case("zip([null],[1])",List([List([Null,Int(1)].into())].into()); "null field")]
fn pairing(src: &str, want: Value) {
    check(src, want);
}
#[test_case("unique([null,0,'0',false,null])",List([Null,Int(0),Text("0".into()),Bool(false)].into()); "types")]
#[test_case("unique([3,2,3,1,2])",List([Int(3),Int(2),Int(1)].into()); "first appearance")]
#[test_case("unique([[1],[1.0],[]])",List([List([Int(1)].into()),List([].into())].into()); "nested")]
fn distinct(src: &str, want: Value) {
    check(src, want);
}
#[test_case("take([1,2],-9)",List([].into()); "negative take beyond")]
#[test_case("drop([1,2],-9)",List([Int(1),Int(2)].into()); "negative drop beyond")]
#[test_case("take([1,2,3],-1)",List([Int(1),Int(2)].into()); "negative take")]
#[test_case("drop([1,2,3],-1)",List([Int(3)].into()); "negative drop")]
fn ends(src: &str, want: Value) {
    check(src, want);
}
