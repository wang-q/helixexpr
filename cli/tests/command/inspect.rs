use super::run;
use test_case::test_case;

const REPORT: &str = r#"default(@__s,0)+@price*@qty as @__s; if(@qty>0,fmt("%(@id) %(@__s)"),print(@typo))"#;

#[test]
fn includes_templates_and_possible_calls_without_running_the_script() {
    let out = run(&["--inspect", "-E", REPORT]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"session read @__s at bytes 8..12
column @price at bytes 16..22
column @qty at bytes 23..27
session write @__s at bytes 31..35
column @qty at bytes 40..44
column @id at bytes 54..57
host print at bytes 69..74
column @typo at bytes 75..80
"
    );
}

#[test]
fn distinguishes_session_inputs_from_physical_columns() {
    let out = run(&[
        "--inspect",
        "-n",
        "__index,b",
        "-E",
        r#"[@0,@2,@__file,@__index,@"__index"]"#,
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"row @0 at bytes 1..3
column @2 at bytes 4..6
session read @__file at bytes 7..14
session read @__index at bytes 15..23
column @\"__index\" at bytes 24..34
"
    );
}

#[test_case(&["--inspect","-n","id,price,qty","-E",REPORT],"UnknownName at bytes 75..80"; "unselected branch")]
#[test_case(&["--inspect","-n","id","-E",r#"fmt("%(@first)",@last)"#],"UnknownName at bytes 16..21"; "explicit arguments before format captures")]
#[test_case(&["--inspect","-n","id","-E",r#"fmt("%(",@unknown)"#],"UnknownName at bytes 9..17"; "binding error before format warning")]
#[test_case(&["--inspect","-n","id","-E","1 as @__index"],"Duplicate at bytes 5..13"; "reserved name")]
#[test_case(&["--inspect","-n","id","-E","@2"],"Bounds at bytes 0..2"; "declared width")]
#[test_case(&["--inspect","-n","price,qty","-E","@price * @count"],"UnknownName at bytes 9..15"; "explicit header")]
#[test_case(&["-n","price,qty","-r","1,2","-E","@price * @count"],"<inline>:1: UnknownName at bytes 9..15"; "row with named columns")]
#[test_case(&["-n","price,qty","-E","@price * @count"],"UnknownName at bytes 0..6"; "no row in ordinary mode")]
#[test_case(&["--inspect","-E","print()"],"Arity at bytes 0..5"; "static call")]
#[test_case(&["-E","abs(-2,x=1)"],"UnknownName at bytes 7..8"; "undeclared option")]
#[test_case(&["-cE","window([1,2],size=2)"],"Arity at bytes 0..6"; "missing required positional argument")]
#[test_case(&["--inspect","-E","print(1,错=abs())"],"Arity at bytes 12..15"; "nested call before output option")]
#[test_case(&["-E","(std:map)(print([1]),std:pow)"],"Arity at bytes 9..10"; "postfix callback before output")]
#[test_case(&["-E","std:map as @m; @m(print([1]),std:pow)"],"Arity at bytes 15..17"; "alias callback before output")]
#[test_case(&["-E","std:pow | map(print([1]),_)"],"Arity at bytes 10..13"; "pipe callback before output")]
#[test_case(&["-cE","std:map as @筛; '中'; [] | @筛(std:pow)"],"Arity at bytes 29..33"; "callback at the UTF-8 call site")]
fn first_error_precedes_any_report(args: &[&str], message: &str) {
    let out = run(args);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("hxe: {message}\n").as_bytes());
}

#[test]
fn escapes_line_breaks_and_backslashes_inside_quoted_names() {
    let out = run(&["--inspect", "-E", "@\"a\nb\\c\""]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"column @\"a\\nb\\\\c\" at bytes 0..8\n");
}

#[test]
fn no_dependencies_or_warnings_means_an_empty_report() {
    let out = run(&["--inspect", "-E", "int('bad')"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
}

#[test]
fn warns_without_evaluating_or_rejecting_a_script() {
    let source = r#"if(true,1,str:regex_match("x","["))"#;
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"warning regex literal: Domain at bytes 30..33\n"
    );
    let checked = run(&["-c", "-E", source]);
    assert_eq!(checked.status.code(), Some(0));
    assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
    assert_eq!(run(&["-E", source]).stdout, b"1\n");
}

#[test_case(r#"fmt("%(",1)"#, "Syntax at bytes 4..8 (Missing ')' to close the fmt placeholder at template byte 0)"; "unclosed placeholder")]
#[test_case(r#"fmt("中\n%[",1)"#, "Syntax at bytes 4..13 (Missing ']' to close the fmt placeholder at template byte 4)"; "decoded UTF-8 offset")]
#[test_case(r#"fmt("%(0)",1)"#, "Bounds at bytes 4..10 (Invalid fmt argument position at template byte 0)"; "invalid position")]
#[test_case(r#"fmt("%(2)",1)"#, "Arity at bytes 4..10 (Missing fmt argument 2 at template byte 0)"; "missing argument")]
#[test_case(r#"fmt("%(:.)",1)"#, "Syntax at bytes 4..11 (Expected digits after '.' in the fmt specifier at template byte 0)"; "missing precision")]
#[test_case(r#"fmt("%(:zz)",1)"#, "Syntax at bytes 4..12 (Unexpected characters in the fmt specifier at template byte 0)"; "trailing characters")]
#[test_case(r#"fmt("%(:z)",1)"#, "Syntax at bytes 4..11 (Unknown fmt type code at template byte 0)"; "unknown type code")]
#[test_case(r#"fmt("中\t%%:%{2}%(",1)"#, "Arity at bytes 4..20 (Missing fmt argument 2 at template byte 7)"; "first static problem after an escaped percent")]
fn reports_literal_format_problems(source: &str, message: &str) {
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        format!("warning fmt literal: {message}\n").as_bytes()
    );
}

#[test]
fn warns_in_unselected_branch_without_calling_its_arguments() {
    let source = r#"if(true,1,fmt("%(",print(9)))"#;
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"host print at bytes 19..24\nwarning fmt literal: Syntax at bytes 14..18 (Missing ')' to close the fmt placeholder at template byte 0)\n"
    );
    let evaluated = run(&["-E", source]);
    assert_eq!(evaluated.status.code(), Some(0), "{evaluated:?}");
    assert!(evaluated.stderr.is_empty());
    assert_eq!(evaluated.stdout, b"1\n");
}

#[test]
fn date_warnings_follow_references_and_merge_with_other_literals() {
    let source = "[date:parse(@中,'%Z'),str:regex_match('x','['),fmt('%(',1),date:format(@中,'%Q')]";
    let out = run(&["--inspect", "-n", "中", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, concat!(
        "column @中 at bytes 12..16\n",
        "column @中 at bytes 72..76\n",
        "warning date literal: Domain at bytes 17..21 (date:parse cannot parse time zone names with %Z)\n",
        "warning regex literal: Domain at bytes 43..46\n",
        "warning fmt literal: Syntax at bytes 52..56 (Missing ')' to close the fmt placeholder at template byte 0)\n",
        "warning date literal: Domain at bytes 77..81 (Invalid date format specifier)\n",
    ).as_bytes());
}

#[test]
fn date_inspection_does_not_change_checking_or_evaluation() {
    let source = "if(false,date:parse('x','%Z'),1)";
    for (args, expected) in [
        (
            &["--inspect", "-E", source][..],
            "warning date literal: Domain at bytes 24..28 (date:parse cannot parse time zone names with %Z)\n",
        ),
        (&["--check", "-E", source], ""),
        (&["-E", source], "1\n"),
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, expected.as_bytes());
    }
    let out = run(&["-E", "date:parse('x','%Z')"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Domain at bytes 0..10\n");
}

#[test]
fn inspect_reports_function_value_literals_without_running_the_branch() {
    let source = "str:regex_extract as @r; if(false,[@r('中','[',group=1),(date:parse)('','%Z')],7)";
    for (args, expected) in [
        (
            &["--inspect", "-E", source][..],
            concat!(
                "warning regex literal: Domain at bytes 44..47\n",
                "warning date literal: Domain at bytes 73..77 (date:parse cannot parse time zone names with %Z)\n",
            ),
        ),
        (&["-c", "-E", source], ""),
        (&["-E", source], "7\n"),
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, expected.as_bytes());
    }
}

#[test]
fn lists_format_and_regex_warnings_in_source_order() {
    let source = r#"[fmt("%("),str:regex_match("","["),fmt("中%z")]"#;
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        concat!(
            "warning fmt literal: Syntax at bytes 5..9 (Missing ')' to close the fmt placeholder at template byte 0)\n",
            "warning regex literal: Domain at bytes 30..33\n",
            "warning fmt literal: Syntax at bytes 39..46 (Expected '(', '[', '{', or '%' after '%' at template byte 3)\n",
        ).as_bytes(),
    );
}

#[test]
fn same_report_for_all_script_sources_and_explicit_layouts() {
    let path =
        std::env::temp_dir().join(format!("hxe-inspect-{}.hxe", std::process::id()));
    let file = path.to_str().unwrap();
    std::fs::write(&path, "print(@id)").unwrap();
    let out = run(&["--inspect", "-E", "print(@id)"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"host print at bytes 0..5\ncolumn @id at bytes 6..9\n"
    );
    assert_eq!(run(&["--inspect", "-n", " id ,b", file]), out);
    assert_eq!(run(&["--inspect", "-F", file]), out);
    assert_eq!(
        run(&["--inspect", "-F", "missing", "-E", "print(@id)"]),
        out
    );
    let conflict = run(&["--inspect", "-E", "1", "-o", file]);
    assert_eq!(conflict.status.code(), Some(2), "{conflict:?}");
    assert!(conflict.stdout.is_empty() && !conflict.stderr.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), b"print(@id)");
    std::fs::remove_file(path).unwrap();
}

#[test_case(&["-c"])]
#[test_case(&["-r","1,2"])]
#[test_case(&["-H"])]
#[test_case(&["--header-lines","2"])]
#[test_case(&["-d",","])]
#[test_case(&["--text-column","@id"])]
#[test_case(&["-a"])]
#[test_case(&["-m","eval"])]
#[test_case(&["--line-buffered"])]
#[test_case(&["-h"])]
#[test_case(&["--help"])]
#[test_case(&["--version"])]
#[test_case(&["stdin"])]
#[test_case(&["missing.tsv"])]
fn inspection_rejects_data_and_execution_options_before_opening_the_script(
    args: &[&str],
) {
    let mut cmd = vec!["--inspect", "-F", "missing.hxe"];
    cmd.extend_from_slice(args);
    let out = run(&cmd);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8(out.stderr).unwrap().contains("--inspect"));
}

#[test]
fn only_persistent_list_targets_are_reported_in_source_order() {
    let source = "[@1,2,@2] as [@__z,@x,@__a]; [1] as [@__local] | sum(); map([[3]],[__p]=>@__p+@x)";
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout,b"column @1 at bytes 1..3\ncolumn @2 at bytes 6..8\nsession write @__z at bytes 14..18\nsession write @__a at bytes 22..26\n");
}

#[test_case("{ 1 as @__n }", ""; "block-local name")]
#[test_case("{ [1] as [@__n] }", ""; "block-local list")]
#[test_case("{ 1 } as @__n", "session write @__n at bytes 9..13\n"; "outer name")]
#[test_case("{ [1] } as [@__n]", "session write @__n at bytes 12..16\n"; "outer list")]
#[test_case("(() => @x) as @read; { 20 as @x; @read() }", "column @x at bytes 7..9\n"; "definition scope")]
fn block_references(source: &str, expected: &str) {
    let out = run(&["--inspect", "-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, expected.as_bytes());
}
