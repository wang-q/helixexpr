//! Date boundaries from CEL-Go timestamp_test.go and round trips from
//! JSONata function-tomillis. Interpret offsets with the documented UTC rules.
use crate::{
    errors::{Stage::Eval, fails_on},
    support::check,
};
use helixexpr::{Error, Kind, Value, Value::*, standard};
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
