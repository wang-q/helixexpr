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
#[test_case("zip([1,2],[3])",List(vec![List(vec![Int(1),Int(3)])]); "short right")]
#[test_case("zip([1],[2,3])",List(vec![List(vec![Int(1),Int(2)])]); "short left")]
#[test_case("zip([],[1])",List(vec![]); "empty left")]
#[test_case("zip([null],[1])",List(vec![List(vec![Null,Int(1)])]); "null field")]
fn pairing(src: &str, want: Value) {
    check(src, want);
}
#[test_case("unique([null,0,'0',false,null])",List(vec![Null,Int(0),Text("0".into()),Bool(false)]); "types")]
#[test_case("unique([3,2,3,1,2])",List(vec![Int(3),Int(2),Int(1)]); "first appearance")]
#[test_case("unique([[1],[1.0],[]])",List(vec![List(vec![Int(1)]),List(vec![])]); "nested")]
fn distinct(src: &str, want: Value) {
    check(src, want);
}
#[test_case("take([1,2],-9)",List(vec![]); "negative take beyond")]
#[test_case("drop([1,2],-9)",List(vec![Int(1),Int(2)]); "negative drop beyond")]
#[test_case("take([1,2,3],-1)",List(vec![Int(1),Int(2)]); "negative take")]
#[test_case("drop([1,2,3],-1)",List(vec![Int(3)]); "negative drop")]
fn ends(src: &str, want: Value) {
    check(src, want);
}
