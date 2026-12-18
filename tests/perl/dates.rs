use super::*;
use test_case::test_case;
#[test_case("strftime(strptime('2000-02-29 12:00:00','%F %T'),'%j')",Text("060".into()); "divisible by four hundred")]
#[test_case("strftime(strptime('1900-03-01 00:00:00','%F %T'),'%j')",Text("060".into()); "common century")]
#[test_case("strftime(strptime('2000-03-01 00:00:00','%F %T'),'%j')",Text("061".into()); "leap march")]
#[test_case("strftime('1970-01-01T00:00:00Z','%F')",Text("1970-01-01".into()); "epoch")]
#[test_case("strftime('2024-01-01T00:15:00+05:30','%F %T')",Text("2023-12-31 18:45:00".into()); "previous year")]
#[test_case("strftime('2023-12-31T23:45:00-03:30','%F %T')",Text("2024-01-01 03:15:00".into()); "next year")]
#[test_case("strptime('2024-01-01 01:00:00 +0100','%F %T %z')==strptime('2024-01-01 00:00:00','%F %T')",Bool(true); "same instant")]
fn calendar(src: &str, want: Value) {
    check(src, want);
}
use helix_expr::Kind::*;
#[test_case("strptime('1900-02-29 00:00:00','%F %T')",Domain,0,8; "century")]
#[test_case("strptime('2100-02-29 00:00:00','%F %T')",Domain,0,8; "future century")]
#[test_case("strptime('2024-04-31 00:00:00','%F %T')",Domain,0,8; "april")]
#[test_case("strptime('2024-00-01 00:00:00','%F %T')",Domain,0,8; "month zero")]
#[test_case("strptime('2024-01-00 00:00:00','%F %T')",Domain,0,8; "day zero")]
fn errors(src: &str, kind: helix_expr::Kind, start: usize, end: usize) {
    check_error(src, kind, start..end);
}
