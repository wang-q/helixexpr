// sprintf.t: width, precision and sign handling with HelixExpr templates.
use super::*;
use test_case::test_case;
#[test_case("fmt('%(:+05)',42)","+0042"; "positive sign")]
#[test_case("fmt('%(:05)',-42)","-0042"; "negative sign")]
#[test_case("fmt('%(:#06x)',42)","0x002a"; "prefix before padding")]
#[test_case("fmt('%(:02)',1234)","1234"; "width is minimum")]
#[test_case("fmt('%(:.0)',3.5)","4"; "tie up")]
#[test_case("fmt('%(:.0)',2.5)","2"; "tie down")]
#[test_case("fmt('%(:>4.2)','中🙂文')","  中🙂"; "truncate before padding")]
#[test_case("fmt('%(:.2)','a\0b')","a\0"; "nul counts")]
fn template(src: &str, want: &str) {
    check(src, Text(want.into()));
}
