//! Date boundaries from CEL-Go timestamp_test.go and round trips from
//! JSONata function-tomillis. Interpret offsets with the documented UTC rules.
use crate::{
    errors::{Stage::Eval, fails_on},
    support::check,
};
use helixexpr::{Kind, Value::*};
use test_case::test_case;

#[test_case("2024-04-31T01:00:00Z"; "invalid day in April")]
#[test_case("2024-01-01T24:00:00Z"; "invalid hour")]
#[test_case("2024-01-01T12:60:00Z"; "invalid minute")]
#[test_case("2024-01-01T00:00:61Z"; "invalid second")]
#[test_case("2024-01-01T00:00:00.Z"; "empty fractional seconds")]
#[test_case("2024-01-01T00:00:00+24:00"; "invalid zone hour")]
#[test_case("2024-01-01T00:00:00-01:60"; "invalid zone minute")]
#[test_case("2024-01-01T00:00:00Zjunk"; "extra text after zone")]
#[test_case("2024-01-01T00:00:00"; "no required zone")]
fn malformed_rfc3339_text_is_rejected_by_both_entry_points(input: &str) {
    for (call, fmt) in [("strftime", "%F"), ("strptime", "%+")] {
        let src = format!("'时刻🧭'; '{input}' | {call}('{fmt}')");
        fails_on(&src, Eval, Kind::Domain, call);
    }
}

#[test_case("2019-W01-1 08:00:00+0800", "%G-W%V-%u %T%z", "2018-12-31 00:00:00.000000000"; "first ISO week starts in previous year")]
#[test_case("2020-W53-7 00:00:00", "%G-W%V-%u %T", "2021-01-03 00:00:00.000000000"; "last ISO week ends in next year")]
#[test_case("0.250000000", "%s%.f", "1970-01-01 00:00:00.250000000"; "fractional seconds at epoch")]
#[test_case("20240229010203.123456789", "%Y%m%d%H%M%S%.f", "2024-02-29 01:02:03.123456789"; "adjacent numeric fields")]
#[test_case("1969-12-31T23:59:59.999999999Z", "%+", "1969-12-31 23:59:59.999999999"; "last nanosecond before epoch")]
fn parse_format_and_reparse_the_same_instant(input: &str, fmt: &str, utc: &str) {
    let src = format!(
        "'{input}' | strptime('{fmt}') as @instant; \
         strftime(@instant,'%F %T%.9f') as @text; \
         [@text, @instant == strptime(@text,'%F %T%.f')]"
    );
    check(&src, List([Text(utc.into()), Bool(true)].into()));
}

#[test_case("2019-W53-1 00:00:00", "%G-W%V-%u %T"; "absent ISO week")]
#[test_case("2019-W00-1 00:00:00", "%G-W%V-%u %T"; "week zero")]
#[test_case("2024-02-29 12:00:00 Fri", "%F %T %a"; "conflicting weekday")]
#[test_case("2024-02-29 12:00:00 061", "%F %T %j"; "conflicting ordinal day")]
#[test_case("1704067201 2024-01-01 00:00:00", "%s %F %T"; "conflicting epoch seconds")]
fn invalid_calendar_fields_are_not_silently_normalized(input: &str, fmt: &str) {
    let src = format!("'时刻🧭'; strptime('{input}','{fmt}')");
    fails_on(&src, Eval, Kind::Domain, "strptime");
}
