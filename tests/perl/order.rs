use super::*;
use test_case::test_case;
// sort.t: equal keys and shared Unicode prefixes.
#[test_case("sort_by([3,1,2],x=>0)",vec![3,1,2]; "constant key")]
#[test_case("sort_by([3,2,1,4],x=>@x%2)",vec![2,4,3,1]; "interleaved ties")]
#[test_case("sort_by([3,1,2],x=>if(@x==1,1.0,1))",vec![3,1,2]; "mixed numeric ties")]
fn stable(src: &str, want: Vec<i64>) {
    check(src, List(want.into_iter().map(Int).collect()));
}

#[test]
fn shared_prefix() {
    check(
        "sort(['中🙂','中a','中','中\0'])",
        List(["中", "中\0", "中a", "中🙂"].map(|s| Text(s.into())).into()),
    );
}

#[test_case("str:lt('10','2')"; "lexical digits")]
#[test_case("10 > 2"; "numeric digits")]
#[test_case("str:gt('a\0b','a\0a')"; "suffix after nul")]
#[test_case("str:lt('中','中🙂')"; "proper prefix")]
fn compare(src: &str) {
    check(src, Bool(true));
}

// pow.t and arith2.t: parity, representation boundaries and small exponents.
#[test_case("pow(-3,0)",Int(1); "zero exponent")]
#[test_case("pow(0,0)",Int(1); "zero to zero")]
#[test_case("pow(-3,3)",Int(-27); "odd exponent")]
#[test_case("pow(-3,4)",Int(81); "even exponent")]
#[test_case("pow(-2,63)",Int(i64::MIN); "exact minimum")]
#[test_case("pow(2,63)",Float(2f64.powi(63)); "above maximum")]
#[test_case("pow(-2,-3)",Float(-0.125); "negative exponent")]
fn power(src: &str, want: Value) {
    check(src, want);
}

#[test_case("0.153000e-305 > 0"; "small positive")]
#[test_case("0.1530001e-305 > 0.1530000e-305"; "small difference")]
fn small_numbers(src: &str) {
    check(src, Bool(true));
}
