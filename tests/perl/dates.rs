use super::*;
use test_case::test_case;
#[test_case("date:format(date:parse('2000-02-29 12:00:00','%F %T'),'%j')",Text("060".into()); "divisible by four hundred")]
#[test_case("date:format(date:parse('1900-03-01 00:00:00','%F %T'),'%j')",Text("060".into()); "common century")]
#[test_case("date:format(date:parse('2000-03-01 00:00:00','%F %T'),'%j')",Text("061".into()); "leap march")]
#[test_case("date:from_rfc3339('1970-01-01T00:00:00Z') | date:format('%F')",Text("1970-01-01".into()); "epoch")]
#[test_case("date:from_rfc3339('2024-01-01T00:15:00+05:30') | date:format('%F %T')",Text("2023-12-31 18:45:00".into()); "previous year")]
#[test_case("date:from_rfc3339('2023-12-31T23:45:00-03:30') | date:format('%F %T')",Text("2024-01-01 03:15:00".into()); "next year")]
#[test_case("date:parse('2024-01-01 01:00:00 +0100','%F %T %z')==date:parse('2024-01-01 00:00:00','%F %T')",Bool(true); "same instant")]
fn calendar(src: &str, want: Value) {
    check(src, want);
}
use helixexpr::Kind::*;
#[test_case("date:parse('1900-02-29 00:00:00','%F %T')",Domain,0,10; "century")]
#[test_case("date:parse('2100-02-29 00:00:00','%F %T')",Domain,0,10; "future century")]
#[test_case("date:parse('2024-04-31 00:00:00','%F %T')",Domain,0,10; "april")]
#[test_case("date:parse('2024-00-01 00:00:00','%F %T')",Domain,0,10; "month zero")]
#[test_case("date:parse('2024-01-00 00:00:00','%F %T')",Domain,0,10; "day zero")]
fn errors(src: &str, kind: helixexpr::Kind, start: usize, end: usize) {
    check_error(src, kind, start..end);
}
