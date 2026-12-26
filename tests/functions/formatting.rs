//! Format classes and argument types, following CEL string_ext and Perl sprintf.t.
use crate::{
    errors::{Stage::Eval, fails_on},
    support::check,
};
use helixexpr::{
    Kind,
    Value::{Int, Text},
};
use test_case::test_case;

#[test_case("b", Some("10100"), None; "binary")]
#[test_case("o", Some("24"), None; "octal")]
#[test_case("x", Some("14"), None; "lower hexadecimal")]
#[test_case("X", Some("14"), None; "upper hexadecimal")]
#[test_case("d", Some("20"), None; "decimal d")]
#[test_case("i", Some("20"), None; "decimal i")]
#[test_case("e", Some("2e1"), Some("2.000000e1"); "lower exponent")]
#[test_case("E", Some("2E1"), Some("2.000000E1"); "upper exponent")]
#[test_case("f", None, Some("20.000000"); "fixed f")]
#[test_case("g", None, Some("20.000000"); "lower g")]
#[test_case("G", None, Some("20.000000"); "upper g")]
#[test_case("?", Some("20"), Some("20.0"); "debug")]
fn type_code_and_value(code: &str, integer: Option<&str>, float: Option<&str>) {
    for (value, expected, kind) in [
        ("20", integer, Kind::Syntax),
        ("20.0", float, Kind::Syntax),
        ("'20'", None, Kind::Type),
        ("true", None, Kind::Type),
        ("null", None, Kind::Type),
        ("[20]", None, Kind::Type),
        ("x=>20", None, Kind::Type),
        ("date:parse('2020-01-01 00:00','%F %R')", None, Kind::Type),
    ] {
        for source in [
            format!("fmt('%(:{code})',{value})"),
            format!("'%[:{code}]' | fmt({value})"),
            format!("({value}) | fmt('%{{:{code}}}',_)"),
        ] {
            if let Some(text) = expected {
                check(&source, Text(text.into()));
            } else {
                fails_on(&source, Eval, kind, "fmt");
            }
        }
    }
}

#[test_case("fmt('%(:+#010.4X)',42)", "+0X000002A"; "sign prefix digits and padding")]
#[test_case("fmt('%(:#.6o)',9)", "0o000011"; "octal precision excludes prefix")]
#[test_case("fmt('%(:#x)',-9223372036854775808)", "0x8000000000000000"; "minimum in hexadecimal")]
#[test_case("fmt('%(:.21d)',-9223372036854775808)", "-009223372036854775808"; "minimum magnitude padding")]
#[test_case("fmt('%(:.7E)',-42)", "-004.2E1"; "integer precision includes exponent")]
#[test_case("fmt('%(:+.2G)',-0.0)", "-0.00"; "negative zero retains sign")]
#[test_case("fmt('%(:.0f) %(:.0g)',-2.5,-3.5)", "-2 -4"; "negative half ties round to even")]
#[test_case("fmt('%(:0>5)',-42)", "00-42"; "explicit zero fill before sign")]
#[test_case("fmt('%(:🧬^6.1)','中文')", "🧬🧬中🧬🧬🧬"; "odd number of multibyte fills")]
#[test_case("fmt('%(:*^3)',null)", "***"; "pad missing value")]
#[test_case("fmt('%(:.1)','e\u{301}')", "e"; "clip before combining mark")]
#[test_case("fmt('%(:.1)','😀中')", "😀"; "clip after astral scalar")]
#[test_case("fmt('%(:%<3)','a')", "a%%"; "literal percent fill")]
#[test_case("fmt('%[:)>3]','a')", "))a"; "foreign closing delimiter as fill")]
#[test_case("fmt('%(:5.2)',true)", "true "; "boolean precision leaves spelling intact")]
#[test_case("42 as @数; fmt('%% %() %[@数] %{02} %(1) %[] %%','甲','乙')",
    "% 甲 42 乙 甲 乙 %"; "only sequential fields advance the counter")]
fn fields(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test_case("0001-01-01T00:00:00.000000001+00:00","0001-01-01 00:00:00.000000001"; "first year")]
#[test_case("9999-12-31T23:59:59.999999999+00:00","9999-12-31 23:59:59.999999999"; "last nanosecond")]
#[test_case("1970-01-01T00:00:00.000000001+00:01","1969-12-31 23:59:00.000000001"; "before epoch")]
#[test_case("1999-12-31T23:15:00.987654321-00:45","2000-01-01 00:00:00.987654321"; "cross century")]
#[test_case("2024-03-01T00:00:00.100000000+05:45","2024-02-29 18:15:00.100000000"; "quarter hour timezone")]
fn rfc3339_and_explicit_date_format_keep_nanoseconds(input: &str, utc: &str) {
    for value in [
        format!("date:from_rfc3339('{input}')"),
        format!("date:parse('{input}','%FT%T%.f%:z')"),
    ] {
        check(
            &format!("date:format({value},'%F %T%.9f')"),
            Text(utc.into()),
        );
    }
}

#[test]
fn literal_formats_rebind_captures_and_mixed_positions() {
    use helixexpr::{Session, parse};
    let expression = parse("fmt('中%% %[@n:03] %(2) %() %{@n} %[]!',@a,@b)").unwrap();
    for optimized in [false, true] {
        let mut rows = Session::new(&expression, &["n", "a", "b"], &[]).unwrap();
        if optimized {
            rows = rows.optimized();
        }
        assert_eq!(
            rows.eval_fields(&[b"1", b"x", b"y"], 1, ""),
            Ok(Some(Text("中% 001 y x 1 y!".into())))
        );
        rows.rebind(&["a", "n", "b"]).unwrap();
        assert_eq!(
            rows.eval_fields(&[b"a", b"42", b"b"], 2, ""),
            Ok(Some(Text("中% 042 b a 42 b!".into())))
        );
    }
}

#[test]
fn changing_a_dynamic_template_does_not_keep_an_earlier_plan_or_error() {
    let expr = helixexpr::parse("fmt(@t,@v)").unwrap();
    let plain = expr.bind(&["t", "v"]).unwrap();
    for p in [&plain, &plain.optimized()] {
        let render = |template: &str| p.eval(&[Text(template.into()), Int(7)]);
        assert_eq!(render("a%()"), Ok(Some(Text("a7".into()))));
        let error = render("中%(@v)").unwrap_err();
        assert_eq!((error.kind, error.span), (Kind::Syntax, 0..3));
        assert_eq!(render("%(1:03)%%"), Ok(Some(Text("007%".into()))));
    }
}

#[test]
fn very_long_literal_and_dynamic_templates_have_the_same_result() {
    let template = "a%(1)%%".repeat(2000);
    let expected = Text("a中%".repeat(2000).into());
    check(&format!("fmt('{template}','中')"), expected.clone());
    check(&format!("'{template}' as @t; fmt(@t,'中')"), expected);
}
