// Adapt op/numconvert.t precision cases to signed i64 and f64.
use super::*;
use test_case::test_case;

#[test_case("9007199254740993 > 9007199254740992.0"; "positive neighbor")]
#[test_case("-9007199254740993 < -9007199254740992.0"; "negative neighbor")]
#[test_case("9223372036854775807 < 9223372036854775808.0"; "above maximum")]
#[test_case("-9223372036854775808 == -9223372036854775808.0"; "exact minimum")]
#[test_case("-9223372036854775807 > -9223372036854775808.0"; "above minimum")]
#[test_case("9007199254740992.0 < 9007199254740993"; "reversed operands")]
fn mixed_order(src: &str) {
    check(src, Bool(true));
}

#[test_case("contains([9223372036854775807],9223372036854775808.0)",false; "above maximum")]
#[test_case("contains([-9223372036854775808.0],-9223372036854775808)",true; "minimum")]
#[test_case("contains([[-9007199254740993]],[-9007199254740992.0])",false; "nested neighbors")]
fn membership(src: &str, want: bool) {
    check(src, Bool(want));
}

#[test_case("unique([9007199254740992.0,9007199254740992,9007199254740993])",vec![Float(9007199254740992.0),Int(9007199254740993)]; "retain first type")]
#[test_case("unique([-9223372036854775808,-9223372036854775808.0,-9223372036854775807])",vec![Int(i64::MIN),Int(i64::MIN+1)]; "minimum and neighbor")]
fn deduplicate(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}

#[test_case("sort([9223372036854775808.0,9223372036854775807])",vec![Int(i64::MAX),Float(9223372036854775808.0)]; "upper boundary")]
#[test_case("sort([-9223372036854775807,-9223372036854775808.0,-9223372036854775808])",vec![Float(-9223372036854775808.0),Int(i64::MIN),Int(i64::MIN+1)]; "stable lower boundary")]
fn sort(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}
