//! Date boundaries from CEL-Go timestamp_test.go and round trips from
//! JSONata function-tomillis. Interpret offsets with the documented UTC rules.
use crate::{
    errors::{
        Stage::{self, Check, Eval},
        fails_at_call, fails_on,
    },
    support::check,
};
use helixexpr::{Error, Kind, Kind::*, Value, Value::*, standard};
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
#[test_case("2024-03-01T01:00:00+08"; "missing offset minutes")]
fn malformed_rfc3339_text_is_rejected_by_both_entry_points(input: &str) {
    for (call, suffix) in [("date:from_rfc3339", "()"), ("date:parse", "('%+')")] {
        let src = format!("'时刻🧭'; '{input}' | {call}{suffix}");
        fails_on(&src, Eval, Kind::Domain, call);
    }
}

#[test_case("2024-03-01T01:00:00+08:00", "2024-02-29T17:00:00Z", true; "offset with colon")]
#[test_case("2024-03-01T01:00:00+0800", "2024-02-29T17:00:00Z", false; "compact offset")]
#[test_case("2024-03-01T01:00:00UTC", "2024-03-01T01:00:00Z", false; "UTC suffix")]
#[test_case("2024-03-01 01:00:00Z", "2024-03-01T01:00:00Z", true; "space separator")]
fn percent_plus_accepts_more_zone_spellings_than_rfc3339(
    input: &str,
    utc: &str,
    accepts_rfc3339: bool,
) {
    let expected = DateTime(utc.parse().unwrap());
    check(&format!("date:parse('{input}','%+')"), expected.clone());
    let source = format!("date:from_rfc3339('{input}')");
    if accepts_rfc3339 {
        check(&source, expected);
    } else {
        fails_on(&source, Eval, Kind::Domain, "date:from_rfc3339");
    }
}

#[test_case("2019-W01-1 08:00:00+0800", "%G-W%V-%u %T%z", "2018-12-31 00:00:00.000000000"; "first ISO week starts in previous year")]
#[test_case("2020-W53-7 00:00:00", "%G-W%V-%u %T", "2021-01-03 00:00:00.000000000"; "last ISO week ends in next year")]
#[test_case("0.250000000", "%s%.f", "1970-01-01 00:00:00.250000000"; "fractional seconds at epoch")]
#[test_case("20240229010203.123456789", "%Y%m%d%H%M%S%.f", "2024-02-29 01:02:03.123456789"; "adjacent numeric fields")]
#[test_case("1969-12-31T23:59:59.999999999Z", "%+", "1969-12-31 23:59:59.999999999"; "last nanosecond before epoch")]
fn parse_format_and_reparse_the_same_instant(input: &str, fmt: &str, utc: &str) {
    let src = format!(
        "'{input}' | date:parse('{fmt}') as @instant; \
         date:format(@instant,'%F %T%.9f') as @text; \
         [@text, @instant == date:parse(@text,'%F %T%.f')]"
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
        "date:parse('{utc}','%+') as @instant; \
         date:format(@instant,'{fmt}') as @text; \
         [@text, @instant == date:parse(@text,'{fmt}')]"
    );
    check(&src, List([Text(text.into()), Bool(true)].into()));
}

#[test_case("1970-01-01 00:59:59 +0100 -1", "%F %T %z %s"; "local time after epoch")]
#[test_case("\u{2003}-0001", "%s"; "leading whitespace and zeroes")]
#[test_case("-1", "%_s"; "padding modifier")]
fn negative_epoch_seconds_follow_the_format(input: &str, fmt: &str) {
    let src = format!(
        "date:parse('{input}','{fmt}') == date:parse('1969-12-31T23:59:59Z','%+')"
    );
    check(&src, Bool(true));
}

#[test]
fn literal_minus_in_the_format_does_not_negate_epoch_seconds() {
    check(
        "date:parse('-1','-%s') == date:parse('1970-01-01T00:00:01Z','%+')",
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
    let src = format!("'时刻🧭'; date:parse('{input}','{fmt}')");
    fails_on(&src, Eval, Kind::Domain, "date:parse");
}

#[test]
fn earliest_epoch_second_is_valid() {
    let earliest = chrono::DateTime::<chrono::Utc>::MIN_UTC;
    let timestamp = earliest.timestamp();
    check(
        &format!("date:parse('{timestamp}','%s')"),
        DateTime(earliest),
    );
}

#[test_case(0, "+0000"; "UTC")]
#[test_case(-3600, "-0100"; "local offset")]
fn leap_second_before_the_earliest_local_time_is_out_of_range(offset: i64, zone: &str) {
    let timestamp = chrono::DateTime::<chrono::Utc>::MIN_UTC.timestamp() - offset;
    let src = format!("'时刻🧭'; date:parse('{timestamp} 60 {zone}','%s %S %z')");
    fails_on(&src, Eval, Kind::Domain, "date:parse");
}

#[test_case("%s%.f", "2016-12-31T23:59:59.250+00:00"; "epoch seconds omit the leap second")]
#[test_case("%+", "2016-12-31T23:59:60.250+00:00"; "RFC 3339 preserves the leap second")]
fn leap_second_representation_depends_on_the_format(fmt: &str, read_back: &str) {
    let src = format!(
        "date:from_rfc3339('2016-12-31T23:59:60.250Z') \
         | date:format('{fmt}') | date:parse('{fmt}') | date:format('%+')"
    );
    check(&src, Text(read_back.into()));
}

#[test_case("2019-W53-1 00:00:00", "%G-W%V-%u %T"; "absent ISO week")]
#[test_case("2019-W00-1 00:00:00", "%G-W%V-%u %T"; "week zero")]
#[test_case("2024-02-29 12:00:00 Fri", "%F %T %a"; "conflicting weekday")]
#[test_case("2024-02-29 12:00:00 061", "%F %T %j"; "conflicting ordinal day")]
#[test_case("1704067201 2024-01-01 00:00:00", "%s %F %T"; "conflicting epoch seconds")]
fn invalid_calendar_fields_are_not_silently_normalized(input: &str, fmt: &str) {
    let src = format!("'时刻🧭'; date:parse('{input}','{fmt}')");
    fails_on(&src, Eval, Kind::Domain, "date:parse");
}

#[test]
fn date_format_requires_a_time_value_and_from_rfc3339_requires_text() {
    check(
        "date:from_rfc3339('2024-03-01T01:00:00+08:00') | date:format('%F %T')",
        Text("2024-02-29 17:00:00".into()),
    );
    fails_on(
        "date:format('2024-03-01T01:00:00+08:00','%F')",
        Eval,
        Kind::Type,
        "date:format",
    );
    fails_on(
        "date:from_rfc3339(null)",
        Eval,
        Kind::Type,
        "date:from_rfc3339",
    );
    fails_on(
        "date:from_rfc3339(1)",
        Eval,
        Kind::Type,
        "date:from_rfc3339",
    );
}

// Keep the spelling and byte offsets of the migration example.
const SHOW: &str = "((v,f) => date:format(
    std:if(std:is_string(@f) and std:is_string(@v),
        date:from_rfc3339(@v),
        @v),
    @f
)) as @show;
";

#[test_case(Text("%F".into()); "UTC date")]
#[test_case(Text("%Q".into()); "unknown specifier")]
#[test_case(Text("%+".into()); "full instant")]
#[test_case(Null; "missing format")]
#[test_case(Int(1); "integer format")]
#[test_case(List([].into()); "list format")]
#[test_case(Bool(true); "boolean format")]
fn mixed_callback_preserves_datetime_and_text_formatting(format: Value) {
    let source = format!("{SHOW}@show(@i,@f)");
    assert_eq!(&source[10..21], "date:format");
    assert_eq!(&source[83..100], "date:from_rfc3339");
    let lambda = helixexpr::parse("x=>@x")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    // Results of std:strftime with %F and %+ on f78e613.
    let inputs = [
        (
            Text("2024-03-01T01:00:00+08:00".into()),
            Ok(("2024-02-29", "2024-02-29T17:00:00+00:00")),
        ),
        (
            DateTime("1970-01-01T00:00:00Z".parse().unwrap()),
            Ok(("1970-01-01", "1970-01-01T00:00:00+00:00")),
        ),
        (Text("bad".into()), Err(Kind::Domain)),
        (Text("2024-03-01T01:00:00+0800".into()), Err(Kind::Domain)),
        (
            Text("2016-12-31T23:59:60.250Z".into()),
            Ok(("2016-12-31", "2016-12-31T23:59:60.250+00:00")),
        ),
        (Null, Err(Kind::Type)),
        (Int(1), Err(Kind::Type)),
        (Bool(true), Err(Kind::Type)),
        (List([].into()), Err(Kind::Type)),
        (lambda, Err(Kind::Type)),
    ];
    let format_error = |kind| Err(Error { kind, span: 10..21 });
    let overrides = [("if", 3), ("is_string", 1)];
    for expr in [
        helixexpr::parse(&source).unwrap(),
        helixexpr::parse_with_functions(&source, &overrides).unwrap(),
    ] {
        let program = expr.bind(&["i", "f"]).unwrap();
        let optimized = program.optimized();
        for (input, legacy) in &inputs {
            let expected = match (&format, *legacy) {
                (Text(_), Err(Kind::Domain)) => Err(Error {
                    kind: Kind::Domain,
                    span: 83..100,
                }),
                (Text(fmt), Ok((day, full))) => match fmt.as_str() {
                    "%F" => Ok(Some(Text(day.into()))),
                    "%+" => Ok(Some(Text(full.into()))),
                    "%Q" => format_error(Kind::Domain),
                    _ => unreachable!(),
                },
                _ => format_error(Kind::Type),
            };
            let args = [input.clone(), format.clone()];
            for program in [&program, &optimized] {
                assert_eq!(program.eval(&args), expected, "{args:?}");
            }
        }
    }
}

#[test_case(r#"@show("broken",print("%Y"))"#, &["%Y\n"], Kind::Domain, "date:from_rfc3339"; "print before parsing")]
#[test_case(r#"@show(print("broken"),print("%Y"))"#, &["broken\n", "%Y\n"], Kind::Domain, "date:from_rfc3339"; "left to right once")]
#[test_case(r#"@show("broken",int("bad"))"#, &[], Kind::Type, "int"; "argument failure before parsing")]
fn mixed_callback_runs_argument_side_effects_in_order(
    call: &str,
    output: &[&str],
    kind: Kind,
    token: &str,
) {
    let source = format!("{SHOW}{call}");
    let tree = standard::source(&source)
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap();
    let program = tree.bind(&[]).unwrap();
    let start = source.find(token).unwrap();
    for program in [&program, &program.optimized()] {
        let mut actual = Vec::new();
        let mut env = standard::Environment::new("test", |channel, line| {
            assert_eq!(channel, standard::Channel::Stdout);
            actual.push(line.to_owned());
            Ok(())
        });
        let error = program
            .eval_with(&[], &mut |name, args| env.call_with_options(name, args))
            .unwrap_err();
        drop(env);
        assert_eq!(actual, output);
        assert_eq!((error.kind, error.span), (kind, start..start + token.len()));
    }
}

#[test_case("date:make(2024,2,29)", "2024-02-29T00:00:00Z"; "leap day")]
#[test_case("date:make(2000,2,29)", "2000-02-29T00:00:00Z"; "leap century")]
#[test_case("date:make(2024,12,31)", "2024-12-31T00:00:00Z"; "year end")]
#[test_case("date:make(1969,12,31)", "1969-12-31T00:00:00Z"; "before epoch")]
#[test_case("date:make(0,2,29)", "0000-02-29T00:00:00Z"; "year zero is divisible by four hundred")]
#[test_case("2024 | date:make(2,29)", "2024-02-29T00:00:00Z"; "pipe year")]
#[test_case("2.0 | date:make(2024,_,29)", "2024-02-29T00:00:00Z"; "pipe integral float as month")]
#[test_case("date:make(2024.0,2.0,29.0)", "2024-02-29T00:00:00Z"; "integral floats")]
#[test_case("date:make(2024,2/1,29)", "2024-02-29T00:00:00Z"; "computed month")]
fn date_make_constructs_utc_midnight(source: &str, utc: &str) {
    check(source, DateTime(utc.parse().unwrap()));
}

#[test_case("-262143,1,1", "-262143-01-01"; "first date")]
#[test_case("-1,12,31", "-0001-12-31"; "negative year")]
#[test_case("10000,1,1", "+10000-01-01"; "first five digit year")]
#[test_case("262142,12,31", "+262142-12-31"; "last date")]
fn extended_years_round_trip_through_percent_plus(fields: &str, ymd: &str) {
    let make = format!("date:make({fields})");
    check(
        &format!("str({make})"),
        Text(format!("{ymd}T00:00:00+00:00").into()),
    );
    check(
        &format!("{make} as @t; date:parse(str(@t),'%+') == @t"),
        Bool(true),
    );
    let source = format!("'时刻🧭'; str({make}) | date:from_rfc3339()");
    fails_on(&source, Eval, Domain, "date:from_rfc3339");
}

#[test_case("date:make(1900,2,29)", Domain; "non leap century")]
#[test_case("date:make(2024,4,31)", Domain; "april 31")]
#[test_case("date:make(2024,0,1)", Domain; "month zero")]
#[test_case("date:make(2024,13,1)", Domain; "month thirteen")]
#[test_case("date:make(2024,1,0)", Domain; "day zero")]
#[test_case("date:make(262143,1,1)", Domain; "year past calendar range")]
#[test_case("date:make(-262144,12,31)", Domain; "year before calendar range")]
#[test_case("date:make(2024,2.5,29)", Domain; "fractional month")]
#[test_case("date:make(2024,NaN,29)", Domain; "non finite month")]
#[test_case("date:make(1e20,2,29)", Overflow; "float past integer range")]
#[test_case("date:days_in_month(2024,0)", Domain; "month zero for days")]
#[test_case("date:days_in_month(2024,13)", Domain; "month thirteen for days")]
#[test_case("date:days_in_month(2024,257)", Domain; "month must not wrap to January")]
#[test_case("date:days_in_month(-262144,12)", Domain; "year before calendar range for days")]
#[test_case("date:days_in_month(262143,1)", Domain; "year past calendar range for days")]
#[test_case("date:days_in_month(262143,2)", Domain; "invalid leap year input")]
#[test_case("date:days_in_month(2024,2.5)", Domain; "fractional month for days")]
#[test_case("date:days_in_month(1e20,2)", Overflow; "float overflow for days")]
fn date_calendar_functions_reject_invalid_fields(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test_case("date:make(null,1,1)", Type; "null year")]
#[test_case("date:make(2024,\"2\",1)", Type; "text month")]
#[test_case("date:days_in_month(null,1)", Type; "null year for days")]
#[test_case("date:days_in_month(2024,[2])", Type; "list month for days")]
#[test_case("date:weekday(null)", Type; "null weekday")]
#[test_case("date:weekday(\"2024-01-01\")", Type; "text weekday")]
#[test_case("date:add_seconds(null,1)", Type; "null time")]
#[test_case("date:add_seconds(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),null)", Type; "null seconds")]
#[test_case("date:add_seconds(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),true)", Type; "boolean seconds")]
#[test_case("date:floor(null,\"day\")", Type; "null time to floor")]
#[test_case("date:floor(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),1)", Type; "non-text unit")]
#[test_case("date:add_seconds(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),1.5)", Domain; "fractional seconds")]
#[test_case("date:add_seconds(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),NaN)", Domain; "non finite seconds")]
#[test_case("date:floor(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),\"quarter\")", Domain; "unknown unit")]
#[test_case("date:floor(date:make(2024,1,1),'Day')", Domain; "units are case sensitive")]
#[test_case("date:floor(date:from_rfc3339(\"1970-01-01T00:00:00Z\"),\"\")", Domain; "empty unit")]
fn date_operations_check_types_units_and_numbers(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test_case("date:days_in_month(1900,2)", 28; "non leap century")]
#[test_case("date:days_in_month(2000,2)", 29; "leap century")]
#[test_case("date:days_in_month(2024,2)", 29; "leap year")]
#[test_case("date:days_in_month(2024,4)", 30; "april")]
#[test_case("date:days_in_month(2024,12)", 31; "december")]
#[test_case("date:days_in_month(262142,12)", 31; "last month without constructing the next year")]
#[test_case("date:days_in_month(-262143,1)", 31; "first month")]
#[test_case("date:days_in_month(0,2.0)", 29; "year zero and integral month")]
fn days_in_month_counts_calendar_days(source: &str, days: i64) {
    check(source, Int(days));
}

#[test_case("date:weekday(date:make(2018,12,31))", 1; "monday across year")]
#[test_case("date:weekday(date:make(2021,1,3))", 7; "sunday")]
#[test_case("date:weekday(date:make(2021,1,4))", 1; "monday")]
#[test_case("date:weekday(date:make(2024,2,29))", 4; "leap thursday")]
#[test_case("date:weekday(date:from_rfc3339('2024-03-01T01:00:00+08:00'))", 4; "UTC weekday before local midnight")]
fn weekday_uses_monday_as_one(source: &str, day: i64) {
    check(source, Int(day));
}

#[test]
fn calendar_helpers_build_the_last_fridays_of_2024() {
    check(
        "map([date:make(2021,1,3),date:make(2021,1,4)],date:weekday)",
        List([Int(7), Int(1)].into()),
    );
    let source = "2024 as @year;\n\
        range(1,13)\n\
          | map(m => {\n\
              date:days_in_month(@year,@m) as @end;\n\
              date:make(@year,@m,@end) | date:weekday() as @w;\n\
              @end - ((@w - 5 + 7) % 7) as @friday;\n\
              date:make(@year,@m,@friday) | date:format(\"%F\")\n\
            })\n\
          | join(\",\")";
    check(
        source,
        Text(
            "2024-01-26,2024-02-23,2024-03-29,2024-04-26,2024-05-31,2024-06-28,\
2024-07-26,2024-08-30,2024-09-27,2024-10-25,2024-11-29,2024-12-27"
                .into(),
        ),
    );
}

#[test_case(
    "date:from_rfc3339(\"1969-12-31T23:59:59.250Z\") | date:add_seconds(1) | date:format(\"%FT%T%.fZ\")",
    "1970-01-01T00:00:00.250Z";
    "subsecond across epoch"
)]
#[test_case(
    "date:from_rfc3339(\"2016-12-31T23:59:60.250Z\") | date:add_seconds(0) | date:format(\"%FT%T%.fZ\")",
    "2016-12-31T23:59:60.250Z";
    "zero keeps the leap second"
)]
#[test_case(
    "date:from_rfc3339(\"2016-12-31T23:59:60.250Z\") | date:add_seconds(-1) | date:format(\"%FT%T%.fZ\")",
    "2016-12-31T23:59:59.250Z";
    "negative from leap second"
)]
#[test_case(
    "date:from_rfc3339(\"2016-12-31T23:59:60.250Z\") | date:add_seconds(1) | date:format(\"%FT%T%.fZ\")",
    "2017-01-01T00:00:00.250Z";
    "positive across leap second and year"
)]
#[test_case(
    "date:from_rfc3339(\"2016-12-31T23:59:59.250Z\") | date:add_seconds(1) | date:format(\"%FT%T%.fZ\")",
    "2017-01-01T00:00:00.250Z";
    "ordinary second does not infer a leap second"
)]
#[test_case("date:make(2024,2,29) | date:add_seconds(86400) | date:format(\"%F\")", "2024-03-01"; "full day forward")]
#[test_case("date:make(2024,1,1) | date:add_seconds(-86400) | date:format(\"%F\")", "2023-12-31"; "full day backward")]
#[test_case(
    "date:from_rfc3339('2024-03-01T00:00:01.123456789Z') | date:add_seconds(-2.0) | date:format('%FT%T%.fZ')",
    "2024-02-29T23:59:59.123456789Z"; "integral offset preserves nanoseconds"
)]
fn add_seconds_shifts_instants(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test_case(
    "date:make(-262143,1,1) | date:add_seconds(-1)",
    "date:add_seconds"; "before minimum instant"
)]
#[test_case(
    "date:make(262142,12,31) | date:add_seconds(86400)",
    "date:add_seconds"; "after maximum instant"
)]
#[test_case(
    "date:add_seconds(date:make(1970,1,1),9223372036854775807)",
    "date:add_seconds"; "delta outside chrono range"
)]
#[test_case("date:add_seconds(date:make(1970,1,1),1e20)", "date:add_seconds"; "argument outside integer range")]
#[test_case("date:make(-262143,1,1) | date:floor(\"week\")", "date:floor"; "week floor before minimum instant")]
fn date_arithmetic_reports_overflow(source: &str, token: &str) {
    fails_on(source, Eval, Kind::Overflow, token);
}

#[test_case("hour", "2024-02-29T17:00:00Z"; "hour")]
#[test_case("day", "2024-02-29T00:00:00Z"; "day")]
#[test_case("week", "2024-02-26T00:00:00Z"; "week starts monday")]
#[test_case("month", "2024-02-01T00:00:00Z"; "month")]
#[test_case("year", "2024-01-01T00:00:00Z"; "year")]
fn floor_uses_utc_calendar_boundaries(unit: &str, expected: &str) {
    let source = format!(
        "date:from_rfc3339(\"2024-03-01T01:04:05+08:00\") | date:floor(\"{unit}\") | date:format(\"%FT%TZ\")"
    );
    check(&source, Text(expected.into()));
}

#[test_case("2021-01-03T22:12:34Z", "week", "2020-12-28T00:00:00Z"; "sunday to previous monday")]
#[test_case("2021-01-04T00:00:00Z", "week", "2021-01-04T00:00:00Z"; "monday boundary")]
#[test_case("2024-01-01T00:00:00Z", "year", "2024-01-01T00:00:00Z"; "year boundary")]
#[test_case("2024-03-01T00:00:00Z", "month", "2024-03-01T00:00:00Z"; "month boundary")]
#[test_case("2024-03-01T00:00:00Z", "day", "2024-03-01T00:00:00Z"; "day boundary")]
#[test_case("2024-03-01T12:00:00Z", "hour", "2024-03-01T12:00:00Z"; "hour boundary")]
#[test_case("2024-03-01T12:00:00.000000001Z", "hour", "2024-03-01T12:00:00Z"; "clear even one nanosecond")]
fn floor_keeps_boundary_instants(input: &str, unit: &str, expected: &str) {
    let source = format!(
        "(date:from_rfc3339(\"{input}\") | date:floor(\"{unit}\")) == date:from_rfc3339(\"{expected}\")"
    );
    check(&source, Bool(true));
    let formatted = format!(
        "date:from_rfc3339(\"{input}\") | date:floor(\"{unit}\") | date:format(\"%FT%TZ\")"
    );
    check(&formatted, Text(expected.into()));
}

#[test]
fn floor_handles_leap_second_instants_by_their_utc_date() {
    check(
        "date:from_rfc3339(\"2016-12-31T23:59:60.250Z\") | date:floor(\"day\") | date:format(\"%FT%TZ\")",
        Text("2016-12-31T00:00:00Z".into()),
    );
    check(
        "date:from_rfc3339(\"2016-12-31T23:59:60.250Z\") | date:floor(\"hour\") | date:format(\"%FT%TZ\")",
        Text("2016-12-31T23:00:00Z".into()),
    );
}

#[test_case(
    "date:from_rfc3339('2024-03-01T01:04:05.250+08:00')",
    [2024, 2, 29, 60, 17, 4, 5]; "offset back to leap day"
)]
#[test_case(
    "date:from_rfc3339('2023-12-31T23:30:00-01:00')",
    [2024, 1, 1, 1, 0, 30, 0]; "offset into the next year"
)]
#[test_case(
    "date:from_rfc3339('2018-12-31T23:59:59.999999999Z')",
    [2018, 12, 31, 365, 23, 59, 59]; "calendar year differs from ISO year"
)]
#[test_case(
    "date:from_rfc3339('2016-12-31T23:59:60.250Z')",
    [2016, 12, 31, 366, 23, 59, 60]; "leap second"
)]
#[test_case(
    "date:parse('2017-01-01T07:59:60.999999999+08:00','%+')",
    [2016, 12, 31, 366, 23, 59, 60]; "last nanosecond of a leap second with offset"
)]
#[test_case(
    "date:from_rfc3339('1969-12-31T23:59:59.750Z')",
    [1969, 12, 31, 365, 23, 59, 59]; "before the epoch"
)]
#[test_case("date:make(1900,3,1)", [1900, 3, 1, 60, 0, 0, 0]; "non leap century")]
#[test_case("date:make(2000,3,1)", [2000, 3, 1, 61, 0, 0, 0]; "leap century")]
#[test_case("date:make(0,2,29)", [0, 2, 29, 60, 0, 0, 0]; "year zero")]
#[test_case("date:make(-262143,1,1)", [-262143, 1, 1, 1, 0, 0, 0]; "first date")]
#[test_case("date:make(262142,12,31)", [262142, 12, 31, 365, 0, 0, 0]; "last date")]
fn utc_fields(binding: &str, expected: [i64; 7]) {
    let source = format!(
        "{binding} as @t; [date:year(@t),date:month(@t),date:day(@t),\
         date:day_of_year(@t),date:hour(@t),date:minute(@t),date:second(@t)]"
    );
    check(&source, List(expected.into_iter().map(Int).collect()));
}

#[test]
fn utc_field_callback_reads_each_date() {
    check(
        "map([date:make(2023,12,31),date:make(2024,1,1)],date:year)",
        List([Int(2023), Int(2024)].into()),
    );
}

#[test_case(
    "map([date:make(2024,2,29),null],date:day)", Eval, Type, "date:day";
    "bad callback input"
)]
#[test_case(
    "date:year(date:from_rfc3339('bad'))", Eval, Domain, "date:from_rfc3339";
    "inner error comes first"
)]
#[test_case(
    "date:year(date:make(2024,2,29),zone=1)", Check, UnknownName, "zone";
    "no named options"
)]
#[test_case("if(false,date:year(),42)", Check, Arity, "date:year"; "unselected arity")]
fn utc_field_errors(source: &str, stage: Stage, kind: Kind, token: &str) {
    fails_on(source, stage, kind, token);
}

#[test]
fn unselected_utc_field_does_not_check_the_input_type() {
    check("if(false,date:year(null),42)", Int(42));
}

#[test_case("null"; "missing")]
#[test_case("true"; "boolean")]
#[test_case("1"; "integer")]
#[test_case("1.0"; "integral float")]
#[test_case("'2024-01-01'"; "date text")]
#[test_case("'2024-02-29T00:00:00Z'"; "valid text still needs explicit parsing")]
#[test_case("[1]"; "list")]
#[test_case("[date:make(2024,2,29)]"; "no list broadcasting")]
#[test_case("x=>@x"; "function")]
fn utc_fields_require_a_datetime(input: &str) {
    for name in [
        "date:year",
        "date:month",
        "date:day",
        "date:day_of_year",
        "date:hour",
        "date:minute",
        "date:second",
    ] {
        let source = format!("'中'; {name}({input})");
        fails_on(&source, Eval, Type, name);
    }
}
