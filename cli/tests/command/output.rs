use super::{piped, run};

#[test]
fn evaluate() {
    let out = run(&["-E", "2 as @x; @x * 3"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"6\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn output_options_concatenate_streams_and_keep_result_files_separate() {
    let source =
        r#"eprint("a", end=""); eprint("b"); print("c", sep="", end=""); print("d");"#;
    let out = run(&["-E", source]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"cd\n");
    assert_eq!(out.stderr, b"ab\n");

    let path =
        std::env::temp_dir().join(format!("hxe-output-options-{}", std::process::id()));
    let source = r#"eprint("e", end=""); print("a", "b", sep="|", end="!"); [1,2]"#;
    let out = run(&["-E", source, "-o", path.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"a|b!");
    assert_eq!(out.stderr, b"e");
    assert_eq!(std::fs::read(&path).unwrap(), b"1\t2\n");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn invalid_output_options_do_not_write_a_partial_message() {
    let out = run(&["-E", r#"print("a", sep=1)"#]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr.starts_with(b"hxe: Type at bytes 0..5"),
        "{out:?}"
    );
    let out = run(&["-E", r#"eprint("a", end=[])"#]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(out.stderr.starts_with(b"hxe: Type at bytes 0..6"));
}

#[test_case::test_case("pow(2,60)", "1152921504606846976", "@1 == 1152921504606846976", "true"; "exact large integer")]
#[test_case::test_case("pow(2.0,60)", "1.152921504606847e18", "@1 == pow(2.0,60)", "true"; "large float")]
#[test_case::test_case("-1e20", "-1e20", "type(@1)", "float"; "below i64 minimum")]
#[test_case::test_case("1e20", "1e20", "type(@1)", "float"; "above i64 maximum")]
#[test_case::test_case("-0.0", "-0.0", "1/@1", "-Inf"; "negative zero")]
#[test_case::test_case("9007199254740992.0", "9007199254740992", "@1 == 9007199254740992", "true"; "two to the power of 53")]
#[test_case::test_case("-9007199254740994.0", "-9.007199254740994e15", "@1 == -9007199254740994", "true"; "next magnitude above two to the power of 53")]
fn numeric_fields_round_trip(source: &str, field: &str, check: &str, expected: &str) {
    let first = run(&["-E", source]);
    assert!(
        first.status.success() && first.stderr.is_empty(),
        "{first:?}"
    );
    assert_eq!(first.stdout, format!("{field}\n").as_bytes());
    let next = piped(&["-E", check], &first.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, format!("{expected}\n").as_bytes());
}

#[test]
fn only_numeric_result_fields_use_the_round_trip_format() {
    let out = piped(
        &[
            "-aE",
            r#"[@1,-0.0,5.0,0.0,1.25,Inf,-Inf,NaN,9007199254740993,str(@1),fmt("%()",@1),"-0",[@1,-0.0]]"#,
        ],
        b"1.00E20\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"1.00E20\t1e20\t-0.0\t5\t0\t1.25\tInf\t-Inf\tNaN\t9007199254740993\t100000000000000000000\t100000000000000000000\t-0\t[1e20,-0.0]\n"
    );
}

#[test]
fn missing_field_stays_missing_through_a_tsv_pipeline() {
    let data = b"id\tname\nA\t\nB\tnull\n";
    let written = piped(&["-HE", "[@id,@name]"], data);
    assert!(
        written.status.success() && written.stderr.is_empty(),
        "{written:?}"
    );
    assert_eq!(written.stdout, data);

    let checked = piped(&["-HE", "is_null(@name) as @missing"], &written.stdout);
    assert!(
        checked.status.success() && checked.stderr.is_empty(),
        "{checked:?}"
    );
    assert_eq!(checked.stdout, b"missing\ntrue\nfalse\n");

    let filtered = piped(
        &["-HfE", "not is_null(@name) and str:contains(@name,'ul')"],
        &written.stdout,
    );
    assert!(
        filtered.status.success() && filtered.stderr.is_empty(),
        "{filtered:?}"
    );
    assert_eq!(filtered.stdout, b"id\tname\nB\tnull\n");
}

#[test]
fn standalone_null_writes_one_empty_record() {
    let out = run(&["-E", "null"]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"\n");

    let next = piped(&["-E", "[@__index,is_null(@1)]"], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"1\ttrue\n");
}

#[test_case::test_case("''", b"a\t\n"; "empty text")]
#[test_case::test_case("['']", b"a\t\n"; "one empty field")]
#[test_case::test_case("['','']", b"a\t\t\n"; "two empty fields")]
#[test_case::test_case("null", b"a\t\n"; "null")]
#[test_case::test_case("[null,'x',null]", b"a\t\tx\t\n"; "leading and trailing null results")]
#[test_case::test_case("[[null],'null']", b"a\t[null]\tnull\n"; "nested null and literal text")]
#[test_case::test_case("[]", b"a\t[]\n"; "empty array")]
fn extend_preserves_result_fields(source: &str, expected: &[u8]) {
    for out in [
        run(&["-aE", source, "-r", "a"]),
        piped(&["-aE", source], b"a\n"),
    ] {
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.stdout, expected);
    }
}

#[test]
fn extend_keeps_the_column_when_formatting_an_empty_input_field() {
    let out = piped(&["-HaE", r#"fmt("%()",@x) as @y"#], b"id\tx\nA\t\nB\tQ\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"id\tx\ty\nA\t\t\nB\tQ\tQ\n");
}

#[test_case::test_case(false; "stdout")]
#[test_case::test_case(true; "file")]
fn mutate_writes_an_empty_field_for_null(to_file: bool) {
    let data = b"id\tx\ty\nA\t9\t1\nB\tnull\t2\n";
    let mut args = vec!["-HuE", "if(@id == 'A',null,@x) as @x"];
    let path =
        std::env::temp_dir().join(format!("hxe-null-mutate-{}", std::process::id()));
    if to_file {
        args.extend(["-o", path.to_str().unwrap()]);
    }
    let out = piped(&args, data);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    let result = if to_file {
        assert!(out.stdout.is_empty(), "{out:?}");
        let result = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        result
    } else {
        out.stdout
    };
    assert_eq!(result, b"id\tx\ty\nA\t\t1\nB\tnull\t2\n");
}

#[test]
fn skip_null_keeps_blank_records_from_non_null_results() {
    let out = piped(
        &[
            "-sE",
            "[null,[null],'','null',false] as @values; nth(@values,@__index-1)",
        ],
        b"a\nb\nc\nd\ne\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"\n\nnull\nfalse\n");
}

#[test_case::test_case("null", "29..32"; "null input")]
#[test_case::test_case("1", "26..29"; "invalid input")]
fn failed_callback_argument_preserves_the_initial_value_output(input: &str, span: &str) {
    let source = format!(r#"reduce({input},print("中😀"),int("bad"))"#);
    let out = run(&["-E", &source]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, "中😀\n".as_bytes());
    assert_eq!(
        out.stderr,
        format!("hxe: Type at bytes {span} (Cannot convert the text argument to an integer)\n").as_bytes()
    );
}

#[test_case::test_case("print(3)", b"2\n3\n", "Type"; "input checked after arguments")]
#[test_case::test_case("x=>@x", b"", "Arity"; "static arity checked before arguments")]
fn reducer_checks_around_argument_output(callback: &str, stdout: &[u8], kind: &str) {
    let out = run(&["-E", &format!("reduce(1,print(2),{callback})")]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, stdout);
    assert_eq!(
        out.stderr,
        format!("hxe: {kind} at bytes 0..6\n").as_bytes()
    );
}

#[test]
fn output_limit_resets_for_each_record() {
    let mut row = vec![b'a'; 200000];
    row.push(b'\n');
    let out = piped(&["-E", "print(@1); 1"], &row.repeat(6));
    assert!(out.status.success(), "{:?}", out.stderr);
    assert_eq!(out.stdout.len(), 6 * (row.len() + 2));
    let out = piped(
        &[
            "-E",
            "print(@1); print(@1); print(@1); print(@1); print(@1); print(@1); 1",
        ],
        &row,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Limit"));
    assert!(out.stdout.starts_with(&row));
}

#[test]
fn result_budget_is_per_rendered_field() {
    // Two bytes per escaped newline, plus the brackets and quotes.
    let out = run(&["-E", r#"[1,[fmt("%(:\n>499998)","")]]"#]);
    assert!(out.status.success() && out.stderr.is_empty());
    let expected = format!("1\t[\"{}\"]\n", "\\n".repeat(499_998));
    assert!(out.stdout == expected.as_bytes());

    let source = r#"[1,[fmt("%(:\n>499999)","")]]"#;
    for (out, message) in [
        (run(&["-E", source]), "hxe: Limit\n"),
        (piped(&["-E", source], b"x\n"), "hxe: stdin:1: Limit\n"),
    ] {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, message.as_bytes());
    }
    let filtered = piped(&["-fE", source], b"x\n");
    assert!(filtered.status.success() && filtered.stderr.is_empty());
    assert_eq!(filtered.stdout, b"x\n");
}

#[test_case::test_case(b"bad\n",1,b"old\n"; "before first result")]
#[test_case::test_case(b"12\nbad\n",2,b"12\n"; "after one result")]
fn printing_a_function_before_a_row_error(data: &[u8], row: usize, expected: &[u8]) {
    let path =
        std::env::temp_dir().join(format!("hxe-print-{row}-{}", std::process::id()));
    std::fs::write(&path, "old\n").unwrap();
    let out = piped(
        &[
            "-E",
            r#"print(x=>int("坏"));int(@1)"#,
            "-o",
            path.to_str().unwrap(),
        ],
        data,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"<lambda>\n".repeat(row));
    assert_eq!(
        out.stderr,
        format!("hxe: stdin:{row}: Type at bytes 21..24 (Cannot convert the text argument to an integer)\n").as_bytes()
    );
    assert_eq!(std::fs::read(&path).unwrap(), expected);
    std::fs::remove_file(path).unwrap();
}

#[test_case::test_case("@0 as @copy","1\t2\n"; "bound row")]
#[test_case::test_case("if(true,@0,'')","1\t2\n"; "conditional row")]
#[test_case::test_case("[@0,@1]","1\t2\t1\n"; "row in list")]
#[test_case::test_case("@0 as @tmp; @tmp","1\t2\n"; "local row")]
#[test_case::test_case(r#""a\tb\nc""#,"a\tb\nc\n"; "multiline text")]
#[test_case::test_case("x=>int('坏')","<lambda>\n"; "function")]
#[test_case::test_case("[x=>1,2]","<lambda>\t2\n"; "one function column")]
#[test_case::test_case("[[x=>1],[['f',x=>1]]]","[<lambda>]\t[[\"f\",<lambda>]]\n"; "nested functions")]
#[test_case::test_case("[['x',@1],['x',@2]]","[\"x\",1]\t[\"x\",2]\n"; "one column per pair")]
#[test_case::test_case("str([['x',@1],['x',@2]])","[[\"x\",1],[\"x\",2]]\n"; "one column for a formatted row")]
#[test_case::test_case("[['x',@1],['x',@2]] as @r; [@r:x,lookup(@r,'x'),assoc(@r,'x')]","1\t1\t[\"x\",1]\n"; "first duplicate key")]
#[test_case::test_case("[['x',null]] as @r; [assoc(@r,'x'),assoc(@r,'y')]","[\"x\",null]\t\n"; "absent versus explicit null")]
#[test_case::test_case("print([x=>1])","[<lambda>]\n<lambda>\n"; "print then expand returned list")]
fn text_output(expr: &str, want: &str) {
    for out in [
        run(&["-E", expr, "-r", "1,2"]),
        piped(&["-E", expr], b"1\t2\n"),
    ] {
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.stdout, want.as_bytes());
    }
}

#[test_case::test_case("[]", "[]\n"; "empty array as one field")]
#[test_case::test_case("[null,null]", "\t\n"; "empty fields stay in a nonempty array")]
#[test_case::test_case("[1,-0.0,1e20,false,'中',null]", "1\t-0.0\t1e20\tfalse\t中\t\n"; "simple fields")]
#[test_case::test_case("[1,[-0.0],1e20,false,'中',null]", "1\t[-0.0]\t1e20\tfalse\t中\t\n"; "nested field")]
fn direct_result_modes_preserve_columns(source: &str, expected: &str) {
    for mode in ["-E", "-sE"] {
        let out = run(&[mode, source]);
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.stdout, expected.as_bytes());
    }
}

#[test_case::test_case(65_530; "number crosses buffer")]
#[test_case::test_case(65_535; "separator fills buffer")]
#[test_case::test_case(65_536; "full buffer")]
#[test_case::test_case(65_537; "text exceeds buffer")]
fn result_fields_cross_write_boundaries(width: usize) {
    let source = format!(
        r#"fmt("%(:x>{width})","") as @s; [@s,-123456,1e20,@s,null,true,-0.0,"中",null]"#
    );
    let text = "x".repeat(width);
    let expected = format!("{text}\t-123456\t1e20\t{text}\t\ttrue\t-0.0\t中\t\n");
    for mode in ["-E", "-sE"] {
        let out = run(&["--line-buffered", mode, &source]);
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{:?}",
            out.stderr
        );
        assert!(out.stdout == expected.as_bytes());
    }
}

#[test_case::test_case("-E", "", ""; "evaluate")]
#[test_case::test_case("-aE", "A\told\tZ\t", ""; "extend")]
#[test_case::test_case("-uE", "A\t", "\tZ"; "mutate")]
fn a_large_result_can_reuse_text_and_nested_arrays(
    mode: &str,
    before: &str,
    after: &str,
) {
    let code = r#"fmt("%(:x>260000)","") as @s; [@s,[@s],null,[@s],@s] as @b"#;
    let out = run(&[
        "-n",
        "a,b,c",
        "-r",
        "A,old,Z",
        "--line-buffered",
        mode,
        code,
    ]);
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{:?}",
        out.stderr
    );
    let text = "x".repeat(260_000);
    let expected =
        format!("{before}{text}\t[\"{text}\"]\t\t[\"{text}\"]\t{text}{after}\n");
    assert!(out.stdout == expected.as_bytes());
}

#[test_case::test_case("-E", b"0\n", b"keep\n", 1; "failure before opening destination")]
#[test_case::test_case("-E", b"1\n0\n", b"1\n", 2; "failure after a complete record")]
#[test_case::test_case("-sE", b"0\n", b"keep\n", 1; "number fills buffer before opening destination")]
#[test_case::test_case("-sE", b"1\n0\n", b"1\n", 2; "number fills buffer after a complete record")]
fn a_late_field_error_never_writes_a_partial_record(
    mode: &str,
    data: &[u8],
    want: &[u8],
    line: usize,
) {
    let path = std::env::temp_dir().join(format!(
        "hxe-late-field{mode}-{line}-{}",
        std::process::id()
    ));
    std::fs::write(&path, b"keep\n").unwrap();
    let code = if mode == "-sE" {
        r#"fmt("%(:65535)",0) as @a; fmt("%(:500000)",0) as @s; if(@1,1,[@a,-12,[@s,@s]])"#
    } else {
        r#"fmt("%(:500000)",0) as @s; if(@1,1,[@s,@s,@s,[@s,@s]])"#
    };
    let out = piped(&[mode, code, "-o", path.to_str().unwrap()], data);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("hxe: stdin:{line}: Limit\n").as_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), want);
    std::fs::remove_file(path).unwrap();
}

#[test_case::test_case(1_000_000; "exact fit")]
#[test_case::test_case(1_000_001; "one byte over")]
fn a_shared_text_field_still_obeys_the_byte_limit(bytes: usize) {
    // Read the literal from a file so OS command line limits do not interfere.
    let path = std::env::temp_dir()
        .join(format!("hxe-text-field-{bytes}-{}", std::process::id()));
    let text = "中".repeat(333_333) + &"x".repeat(bytes - 999_999);
    std::fs::write(&path, format!(r#"[1,"{text}"]"#)).unwrap();
    let out = run(&["-F", path.to_str().unwrap()]);
    std::fs::remove_file(path).unwrap();
    if bytes == 1_000_000 {
        assert!(out.status.success() && out.stderr.is_empty());
        assert!(out.stdout == format!("1\t{text}\n").as_bytes());
    } else {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"hxe: Limit\n");
    }
}

#[test]
fn partial_messages_preserve_merged_output_order() {
    let (reader, writer) = std::io::pipe().unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-E", r#"print("a", end=""); eprint("b");"#])
        .stdout(writer.try_clone().unwrap())
        .stderr(writer)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::io::read_to_string(reader).unwrap(), "ab\n");
}

#[cfg(target_os = "linux")]
#[test]
fn partial_messages_report_stdout_flush_errors() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-E", r#"print("abc", end="");"#, "-o", "/dev/null"])
        .stdout(std::fs::File::create("/dev/full").unwrap())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stderr, b"hxe: Io at bytes 0..5\n");
}
