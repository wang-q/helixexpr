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

#[test_case("1969-12-31T23:59:59Z", "%s", "-1"; "one second before epoch")]
#[test_case("1970-01-01T00:00:00Z", "%s", "0"; "epoch")]
#[test_case("1970-01-01T00:00:01Z", "%s", "1"; "one second after epoch")]
#[test_case("1969-12-31T23:59:59.999999999Z", "%s%.9f", "-1.999999999"; "last nanosecond before epoch")]
#[test_case("1969-12-31T23:59:59.250Z", "秒%%s=%s%.3f%:z尾", "秒%s=-1.250+00:00尾"; "literals fractions and offset")]
#[test_case("1969-12-31T23:59:59Z", "%F %T %z %s", "1969-12-31 23:59:59 +0000 -1"; "matching calendar fields before timestamp")]
#[test_case("1969-12-31T23:59:59Z", "%s %s", "-1 -1"; "matching repeated timestamp fields")]
#[test_case("1970-01-01T00:00:01Z", "前%s中%s尾", "前1中1尾"; "literals between positive timestamps")]
#[test_case("1969-12-31T23:59:59Z", "前%-s中%0s尾", "前-1中-00000001尾"; "literals between negative timestamps")]
#[test_case("1970-01-01T00:00:00Z", "%%s:%F %T", "%s:1970-01-01 00:00:00"; "literal percent and s before a calendar date")]
fn epoch_seconds_round_trip(utc: &str, fmt: &str, text: &str) {
    let src = format!(
        "strptime('{utc}','%+') as @instant; \
         strftime(@instant,'{fmt}') as @text; \
         [@text, @instant == strptime(@text,'{fmt}')]"
    );
    check(&src, List([Text(text.into()), Bool(true)].into()));
}

#[test_case("1970-01-01 00:59:59 +0100 -1", "%F %T %z %s"; "local time after epoch")]
#[test_case("\u{2003}-0001", "%s"; "leading whitespace and zeroes")]
#[test_case("-1", "%_s"; "padding modifier")]
fn negative_epoch_seconds_follow_the_format(input: &str, fmt: &str) {
    let src =
        format!("strptime('{input}','{fmt}') == strptime('1969-12-31T23:59:59Z','%+')");
    check(&src, Bool(true));
}

#[test]
fn literal_minus_in_the_format_does_not_negate_epoch_seconds() {
    check(
        "strptime('-1','-%s') == strptime('1970-01-01T00:00:01Z','%+')",
        Bool(true),
    );
}

#[test_case("-", "%s"; "no digits")]
#[test_case("- 1", "%s"; "space after sign")]
#[test_case("--1", "%s"; "two signs")]
#[test_case("+1", "%s"; "plus sign remains invalid")]
#[test_case("-１", "%s"; "non ASCII digit")]
#[test_case("-1尾", "%s"; "unconsumed text")]
#[test_case("-9223372036854775809", "%s"; "below the integer range")]
#[test_case("-9223372036854775808", "%s"; "below the calendar range")]
#[test_case("-1 0", "%s %s"; "conflicting timestamp fields")]
#[test_case("0 -1", "%s %s"; "conflicting negative timestamp field")]
#[test_case("-1 1970-01-01 00:00:00", "%s %F %T"; "conflicting calendar fields")]
#[test_case("-1 +2400", "%s %z"; "invalid offset")]
#[test_case("-1 UTC", "%s %Z"; "timezone name remains invalid")]
#[test_case("1970-01-01 00:00:01 1 UTC", "%F %T %s %Z"; "zone name after calendar fields and positive timestamp")]
#[test_case("1/", "%s/%"; "incomplete specifier after a positive timestamp")]
fn invalid_epoch_seconds_and_formats_fail(input: &str, fmt: &str) {
    let src = format!("'时刻🧭'; strptime('{input}','{fmt}')");
    fails_on(&src, Eval, Kind::Domain, "strptime");
}

#[test]
fn earliest_epoch_second_is_valid() {
    let earliest = chrono::DateTime::<chrono::Utc>::MIN_UTC;
    let timestamp = earliest.timestamp();
    check(&format!("strptime('{timestamp}','%s')"), DateTime(earliest));
}

#[test_case(0, "+0000"; "UTC")]
#[test_case(-3600, "-0100"; "local offset")]
fn leap_second_before_the_earliest_local_time_is_out_of_range(offset: i64, zone: &str) {
    let timestamp = chrono::DateTime::<chrono::Utc>::MIN_UTC.timestamp() - offset;
    let src = format!("'时刻🧭'; strptime('{timestamp} 60 {zone}','%s %S %z')");
    fails_on(&src, Eval, Kind::Domain, "strptime");
}

#[test_case("%s%.f", "2016-12-31T23:59:59.250+00:00"; "epoch seconds omit the leap second")]
#[test_case("%+", "2016-12-31T23:59:60.250+00:00"; "RFC 3339 preserves the leap second")]
fn leap_second_representation_depends_on_the_format(fmt: &str, read_back: &str) {
    let src = format!(
        "strftime('2016-12-31T23:59:60.250Z','{fmt}') \
         | strptime('{fmt}') | strftime('%+')"
    );
    check(&src, Text(read_back.into()));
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
