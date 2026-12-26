use super::{piped, run};
use test_case::test_case;

#[test_case("-1.abs()", "2..3"; "negative literal")]
#[test_case("abs(-1); -1.abs(); -1 | abs();", "11..12"; "between statements")]
#[test_case("print(1); -1.abs();", "12..13"; "no effects before syntax error")]
#[test_case("@价格.abs()", "7..8"; "unicode column")]
fn dot_calls_fail_before_execution(source: &str, range: &str) {
    for args in [
        &["-E", source][..],
        &["-cE", source],
        &["--inspect", "-E", source],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert_eq!(
            out.stderr,
            format!("hxe: Syntax at bytes {range}\n").as_bytes(),
            "{args:?}"
        );
    }
}

#[test_case(r#"fmt("%(",1)"#, "Syntax at bytes 0..3 (Missing ')' to close the fmt placeholder at template byte 0)"; "unclosed placeholder")]
#[test_case(r#"fmt("中%z",1)"#, "Syntax at bytes 0..3 (Expected '(', '[', '{', or '%' after '%' at template byte 3)"; "invalid delimiter after Unicode text")]
#[test_case(r#"fmt("\n中%[",1)"#, "Syntax at bytes 0..3 (Missing ']' to close the fmt placeholder at template byte 4)"; "offset in evaluated template")]
#[test_case(r#"fmt("中\t%%:%{2}",1)"#, "Arity at bytes 0..3 (Missing fmt argument 2 at template byte 7)"; "missing argument after escaped percent")]
#[test_case(r#"fmt("%(:.)",1)"#, "Syntax at bytes 0..3 (Expected digits after '.' in the fmt specifier at template byte 0)"; "missing precision")]
#[test_case(r#"fmt("%(:z)",1)"#, "Syntax at bytes 0..3 (Unsupported fmt specifier for int at template byte 0)"; "unsupported specifier")]
#[test_case(r#"fmt("%(0)",1)"#, "Bounds at bytes 0..3 (Invalid fmt argument position at template byte 0)"; "position zero")]
#[test_case(r#"fmt("%()",[])"#, "Type at bytes 0..3 (Cannot format a list at template byte 0)"; "non-scalar argument")]
#[test_case("fmt(1)", "Type at bytes 0..3 (Expected a text fmt template, got int)"; "template type")]
#[test_case(r#"int("private-input")"#, "Type at bytes 0..3 (Cannot convert the text argument to an integer)"; "integer conversion")]
#[test_case(r#"float("private-input")"#, "Type at bytes 0..5 (Cannot convert the text argument to a float)"; "float conversion")]
#[test_case("int([])", "Type at bytes 0..3 (Cannot convert a list to an integer)"; "conversion argument type")]
#[test_case("2(3+4)", "Type at bytes 1..2 (Cannot call a value of type int)"; "number before parentheses")]
#[test_case("[1,2](0)", "Type at bytes 5..6 (Cannot call a value of type list)"; "array before parentheses")]
#[test_case("1 as @f; @f(2)", "Type at bytes 9..11 (Cannot call a value of type int)"; "non-function binding")]
#[test_case("map([],1)", "Type at bytes 0..3 (Cannot call a value of type int)"; "non-function callback")]
#[test_case("round(0/0)", "Domain at bytes 0..5 (Cannot convert NaN to an integer)"; "conversion of NaN")]
#[test_case("int(-1/0)", "Overflow at bytes 0..3 (Cannot convert infinity to an integer)"; "conversion of infinity")]
#[test_case("ceil(1e30)", "Overflow at bytes 0..4 (Integer conversion exceeds the signed 64-bit range)"; "integer conversion range")]
#[test_case(r#"fmt("%(",int("private-input"))"#, "Type at bytes 9..12 (Cannot convert the text argument to an integer)"; "argument fails before format")]
#[test_case(r#"fmt("%(:.65536)",1.0)"#, "Limit at bytes 0..3 (Floating-point format precision exceeds the limit)"; "precision limit")]
#[test_case(r#"str:regex_match("x","a{1000000}")"#, "Limit at bytes 0..15 (Compiled regular expression exceeds the size limit)"; "regex size limit")]
#[test_case("range(0,1000001)", "Limit at bytes 0..5 (Evaluation work budget exceeded)"; "work limit")]
#[test_case("len(reduce(range(0,97),null,(a,x)=>[@a]))", "Limit at bytes 35..36 (Nesting depth exceeds 96)"; "array depth")]
#[test_case("(f=>@f(@f)) as @loop; @loop(@loop)", "Limit at bytes 4..6 (Nesting depth exceeds 96)"; "call depth")]
#[test_case(r#"str:regex_extract("ab","(a)",group=1.7)"#, "Domain at bytes 0..17"; "no identified cause stays terse")]
#[test_case("[2] as [@x,@y]", "Type at bytes 7..14 (Expected a list of length 2, got length 1)"; "binding width")]
#[test_case("map([[2]], [价,量]=>0)", "Type at bytes 11..20 (Expected a list of length 2, got length 1)"; "callback width")]
#[test_case("([价,量]=>0)(3)", "Type at bytes 1..10 (Expected a list, got int)"; "non-list argument")]
fn runtime_errors_include_known_causes(source: &str, message: &str) {
    let out = run(&["-E", source]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("hxe: {message}\n").as_bytes());
}

#[test]
fn missing_semicolon_calls_the_previous_result_before_the_next_argument() {
    let source = "print(1)\n(print(2))";
    let checked = run(&["-cE", source]);
    assert_eq!(checked.status.code(), Some(0));
    assert!(checked.stdout.is_empty() && checked.stderr.is_empty());

    let out = run(&["-E", source]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"1\n");
    assert_eq!(
        out.stderr,
        b"hxe: Type at bytes 9..10 (Cannot call a value of type int)\n"
    );
    let separate = run(&["-E", "print(1);\n(print(2));"]);
    assert_eq!(separate.status.code(), Some(0));
    assert_eq!(separate.stdout, b"1\n2\n");
    assert!(separate.stderr.is_empty());
}

#[test]
fn non_callable_column_reports_only_the_type_before_evaluating_arguments() {
    let out = piped(&["-HE", "@值(print(1))"], "值\nprivate-field\n".as_bytes());
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, "@值(print(1))\n".as_bytes());
    assert_eq!(
        out.stderr,
        b"hxe: stdin:2: Type at bytes 0..4 (Cannot call a value of type string)\n"
    );
}

#[test]
fn row_diagnostic_keeps_prior_output_and_omits_field_contents() {
    let out = piped(
        &[
            "--line-buffered",
            "-HE",
            "'中'; print(@__index); int(@price)",
        ],
        b"price\n1\nprivate-field\n2\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"int(@price)\n1\n1\n2\n");
    assert_eq!(
        out.stderr,
        b"hxe: stdin:3: Type at bytes 24..27 (Cannot convert the text argument to an integer)\n"
    );
}

#[test]
fn decimal_index_from_tsv_stops_on_the_fractional_row() {
    let out = piped(
        &["--line-buffered", "-E", "'中'; nth([10,20,30],@1)"],
        b"1.0\n1.7\n2\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"20\n");
    assert_eq!(out.stderr, b"hxe: stdin:2: Domain at bytes 7..10\n");
}

#[test]
fn dynamic_format_diagnostic_does_not_quote_the_template() {
    let out = piped(
        &["-E", "'中'; fmt(@1,42)"],
        "中%z-SENSITIVE-TEMPLATE\n".as_bytes(),
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        out.stderr,
        b"hxe: stdin:1: Syntax at bytes 7..10 (Expected '(', '[', '{', or '%' after '%' at template byte 3)\n"
    );
}

#[test]
fn field_inference_diagnostic_keeps_the_referencing_span() {
    let out = piped(
        &["-E", "'中'; print(7); @2"],
        b"ignored\t9223372036854775808\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        out.stderr,
        b"hxe: stdin:1: Overflow at bytes 17..19 (Integer in input column 2 is outside the signed 64-bit range)\n"
    );
}

#[test_case(r#"fmt("%(",1)"#; "unclosed template")]
#[test_case(r#"fmt("a%z",1)"#; "invalid delimiter")]
fn check_and_short_circuit_unchanged_by_template_inspection(source: &str) {
    let checked = run(&["-c", "-E", source]);
    assert!(checked.status.success());
    assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
    let skipped = run(&["-E", &format!("if(true,1,{source})")]);
    assert!(skipped.status.success() && skipped.stderr.is_empty());
    assert_eq!(skipped.stdout, b"1\n");
}

#[test]
fn retained_state_failure_keeps_print_and_only_the_last_complete_record() {
    let path =
        std::env::temp_dir().join(format!("hxe-retained-{}.tsv", std::process::id()));
    std::fs::write(&path, b"previous\n").unwrap();
    let source = r#"print(@__index); fmt("%(:500000)",0) as @s; if(@1,[@s,@s],[@s]) as @__v; len(@__v)"#;
    let out = piped(
        &["-HE", source, "-o", path.to_str().unwrap()],
        b"x\n0\n1\n0\n",
    );
    let rows = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"1\n2\n");
    assert_eq!(rows, b"len(@__v)\n1\n");
    assert_eq!(out.stderr, b"hxe: stdin:3: Limit at bytes 73..76 (Retained session state exceeds the size limit)\n");
}
