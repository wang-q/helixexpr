use super::{piped, run};

#[test]
fn text_comparison_keeps_the_identifier_and_one_result_column() {
    let out = piped(
        &["--text-column", "@code", "-HE", "str:lt(@code,'2')"],
        b"code\n10\n2\n003\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"str:lt(@code, \"2\")\ntrue\nfalse\ntrue\n");
}

#[test]
fn qualified_calls_and_references_keep_their_names_in_result_headers() {
    let script = "[len(@city),std:len(@city),str:len(@city),map([-2,3],std:abs)]";
    let out = piped(&["-HE", script], "city\n上海\n".as_bytes());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"len(@city)\tstd:len(@city)\tstr:len(@city)\tmap([-2, 3], std:abs)\n1\t1\t2\t[2,3]\n"
    );
}

#[test_case::test_case("-HE", "", ""; "eval")]
#[test_case::test_case("-HaE", "x\t", "3\t"; "extend")]
#[test_case::test_case("-HsE", "", ""; "skip null")]
fn grouped_result_labels(flag: &str, columns: &str, fields: &str) {
    let source =
        "[-pow(@x,2),pow(-@x,2),(1+2)*3,1+2*3,(5 | abs())+1,pow(-@x,2) as @square]";
    let out = piped(&[flag, source], b"x\n3\n");
    let header =
        "-pow(@x, 2)\tpow(-@x, 2)\t(1 + 2) * 3\t1 + 2 * 3\t(5 | abs()) + 1\tsquare";
    let expected = format!("{columns}{header}\n{fields}-9\t9\t9\t7\t6\t9\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());

    let read_back = r#"[@"pow(-@x, 2)" as @base,@"-pow(@x, 2)" as @result]"#;
    let next = piped(&["-HE", read_back], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"base\tresult\n9\t-9\n");
}

#[test]
fn literal_types_and_escapes_distinguish_result_columns() {
    let source = r#"[type(1.0),type(1),str:len("\n"),str:len("\\n"),str:len('a"b')]"#;
    let out = piped(&["-HE", source], b"x\n3\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"type(1.0)\ttype(1)\tstr:len(\"\\n\")\tstr:len(\"\\\\n\")\tstr:len('a\"b')\nfloat\tint\t1\t2\t3\n"
    );

    // The last label contains both quotes, so read it by position.
    let read_back = concat!(
        r#"[@"type(1)" as @i,@"type(1.0)" as @f,"#,
        r#"@'str:len("\\n")' as @two,@'str:len("\n")' as @one,@5 as @three]"#
    );
    let next = piped(&["-HE", read_back], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"i\tf\ttwo\tone\tthree\nint\tfloat\t2\t1\t3\n");
}

#[test]
fn quoted_key_labels_distinguish_line_feed_from_backslash_n_on_readback() {
    let source = r#"[["\n",1],["\\n",2]] as @r; [@r:"
",@r:"\n"]"#;
    let out = piped(&["-HE", source], b"x\n3\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"@r:\"\\n\"\t@r:\"\\\\n\"\n1\t2\n");

    let read_back = r#"[@'@r:"\\n"' as @slash,@'@r:"\n"' as @line]"#;
    let next = piped(&["-HE", read_back], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"slash\tline\n2\t1\n");
}

#[test]
fn direct_column_labels_preserve_backslashes_in_input_headers() {
    let data = b"a\\n\n7\n";
    for source in [r#"@"a\n""#, "@1"] {
        let out = piped(&["-HE", source], data);
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.stdout, data);
    }
}

#[test_case::test_case("-HE", "[@1,@2]"; "positions")]
#[test_case::test_case("-HE", "[@\"a\rb\",@\"a\\rb\"]"; "names")]
#[test_case::test_case("-HsE", "[@1,@2]"; "skip null")]
#[test_case::test_case("-HfE", "true"; "filter")]
fn projecting_input_columns_preserves_distinct_names(flag: &str, source: &str) {
    let data = b"a\rb\ta\\rb\n1\t2\n";
    let out = piped(&[flag, source], data);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, data);
    let next = piped(
        &["-HE", "[@\"a\\rb\" as @slash,@\"a\rb\" as @cr]"],
        &out.stdout,
    );
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"slash\tcr\n2\t1\n");
}

#[test]
fn extended_headers_preserve_input_names_and_escape_computed_labels() {
    let out = piped(
        &[
            "-HaE",
            "[@1,str:len(str(@\"a\rb\")),str:len(str(@\"a\\rb\"))]",
        ],
        b"a\rb\ta\\rb\n1\t22\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"a\rb\ta\\rb\ta\rb\tstr:len(str(@\"a\\rb\"))\tstr:len(str(@\"a\\\\rb\"))\n1\t22\t1\t1\t2\n"
    );
}

#[test]
fn projected_names_cannot_insert_an_extra_field_or_line_ending() {
    let out = piped(&["-H", "-d", ",", "-E", "[@1,@2]"], b"a\tb,c\r,d\n1,2,3\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"a\\tb\tc\\r\n1\t2\n");
    let out = piped(&["-HE", "[@1,@2]"], b"c\r\tx\n1\t2\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"c\r\tx\n1\t2\n");
}

#[test_case::test_case("-HfE", "true", "a\\tb\tc\n1\t2\n", "c\n2\n"; "filter")]
#[test_case::test_case("-HaE", "3 as @z", "a\\tb\tc\tz\n1\t2\t3\n", "c\n2\n"; "extend")]
#[test_case::test_case("-HuE", "8 as @c", "a\\tb\tc\n1\t8\n", "c\n8\n"; "mutate")]
fn retained_names_keep_columns_aligned(
    flag: &str,
    source: &str,
    expected: &str,
    column: &str,
) {
    let out = piped(&["-d", ",", flag, source], b"a\tb,c\n1,2\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
    let next = piped(&["-HE", "@c"], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, column.as_bytes());
}

#[test_case::test_case("-fE", "true", "a\tb\\r\n"; "filter")]
#[test_case::test_case("-aE", "[]", "a\tb\\r\n"; "no appended labels")]
#[test_case::test_case("-aE", "@a as @z", "a\tb\r\tz\n"; "appended label")]
fn retained_cr_depends_on_the_last_output_label(flag: &str, source: &str, header: &str) {
    // The first CR belongs to the name and the second to the line ending.
    let out = piped(&["--header-hash1", flag, source], b"# note\na\tb\r\r\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, header.as_bytes());
}

#[test]
fn retained_names_are_escaped_only_when_written() {
    let out = piped(
        &["-d", ",", "-HaE", "str:len(@\"a\tb\") as @n"],
        b"a\tb,c\nx\ty,2\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"a\\tb\tc\tn\nx\ty\t2\t3\n");
}

#[test]
fn files_reorder_by_input_names_even_when_their_output_labels_match() {
    use std::fs;
    let dir =
        std::env::temp_dir().join(format!("hxe-tab-header-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let first = dir.join("first.csv");
    let data = b"a\tb,a\\tb,c\n01,2,3\n";
    fs::write(&first, data).unwrap();
    let out = piped(
        &[
            "-d",
            ",",
            "--header-hash1",
            "--text-column",
            "@\"a\tb\"",
            "-aE",
            "[@\"a\tb\" as @raw,@\"a\\tb\" as @literal]",
            first.to_str().unwrap(),
        ],
        b"# source\na\\tb,c,a\tb\n5,6,04\n",
    );
    assert_eq!(fs::read(&first).unwrap(), data);
    fs::remove_dir_all(dir).unwrap();
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"a\\tb\ta\\tb\tc\traw\tliteral\n01\t2\t3\t01\t2\n04\t5\t6\t04\t5\n"
    );
}

#[test]
fn float_literal_labels_do_not_change_numeric_fields() {
    let out = piped(&["-HE", "[1.0,1,0.00001,-0.0,1e20]"], b"x\n3\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"1.0\t1\t1e-5\t-0.0\t1e20\n1\t1\t0.00001\t-0.0\t1e20\n"
    );
}

#[test_case::test_case(&["-H"], b"x\na\n"; "named columns")]
#[test_case::test_case(&["--header-hash1"], b"# comment\nx\na\n"; "after comments")]
fn controls_in_labels_do_not_create_rows_or_fields(flags: &[&str], data: &[u8]) {
    let source =
        r#"[str:replace(@x,"\n",""),str:len("\t"),str:len("\r"),str:len("\n") as @n]"#;
    let args = [flags, &["-E", source]].concat();
    let out = piped(&args, data);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"str:replace(@x, \"\\n\", \"\")\tstr:len(\"\\t\")\tstr:len(\"\\r\")\tn\na\t1\t1\t1\n"
    );

    let next = piped(&["-HE", "[@__index as @row,@1 as @value,@n]"], &out.stdout);
    assert!(next.status.success() && next.stderr.is_empty(), "{next:?}");
    assert_eq!(next.stdout, b"row\tvalue\tn\n1\ta\t1\n");
}

#[test]
fn escaping_is_limited_to_the_label() {
    let out = piped(&["-HE", r#""a\tb\r\nc""#], b"x\n1\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"\"a\\tb\\r\\nc\"\na\tb\r\nc\n");
}

#[test]
fn header_only_input_formats_labels_without_evaluating_the_expressions() {
    let out = piped(&["-HE", r#"[(1+2)*3,print("\t"),str:len("\n")]"#], b"x\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"(1 + 2) * 3\tprint(\"\\t\")\tstr:len(\"\\n\")\n"
    );
}

#[test_case::test_case("abs(@amount)"; "ordinary call")]
#[test_case::test_case("@amount | abs()"; "pipe")]
fn result_label_uses_the_call_unless_a_name_is_given(source: &str) {
    let input = b"amount\n-3\n";
    let out = piped(&["-HE", source], input);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{source}\n3\n").as_bytes());
    let named = format!("{source} as @magnitude");
    let out = piped(&["-HE", &named], input);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"magnitude\n3\n");
}

#[test]
fn reordered_files_share_session() {
    let dir = std::env::temp_dir().join(format!("hxe-files-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let a = dir.join("a");
    let b = dir.join("b");
    std::fs::write(&a, b"x\ty\r\n003\tA\r\n").unwrap();
    std::fs::write(&b, b"y\tx\nB\t4").unwrap();
    let args = [
        "-H",
        "--mode",
        "extend",
        "-E",
        "@__index as @n",
        a.to_str().unwrap(),
        b.to_str().unwrap(),
    ];
    let out = run(&args);
    assert_eq!(out.stdout, b"x\ty\tn\n003\tA\t1\n4\tB\t2\n", "{out:?}");
    std::fs::write(&b, b"y\tx\nB").unwrap();
    let out = run(&args);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("b:2:"));
    assert_eq!(out.stdout, b"x\ty\tn\n003\tA\t1\n");
    std::fs::write(&a, b"x\tx\ty\n1\t2\t3\n").unwrap();
    std::fs::write(&b, b"x\ty\tx\n4\t5\t6\n").unwrap();
    let out = run(&args);
    assert!(out.status.success());
    assert_eq!(out.stdout, b"x\tx\ty\tn\n1\t2\t3\t1\n4\t6\t5\t2\n");
    std::fs::remove_file(a).unwrap();
    std::fs::remove_file(b).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test_case::test_case("@__index == 1", 0, b""; "discard short row")]
#[test_case::test_case("true", 1, b"hxe: b:2: Row width differs from reordered header\n"; "keep short row")]
fn reordered_width_is_checked_after_filtering(condition: &str, code: i32, error: &[u8]) {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir()
        .join(format!("hxe-filter-width-{}-{code}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let first = b"id\tprice\n001\t2\n";
    let second = b"price\tid\n3\n";
    fs::write(dir.join("a"), first).unwrap();
    fs::write(dir.join("b"), second).unwrap();
    fs::write(dir.join("out"), b"keep\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .current_dir(&dir)
        .arg("-HfE")
        .arg(format!("print(@__index); {condition}"))
        .args(["a", "b", "-o", "out"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert_eq!(out.stdout, b"1\n2\n");
    assert_eq!(out.stderr, error);
    assert_eq!(fs::read(dir.join("out")).unwrap(), first);
    assert_eq!(fs::read(dir.join("a")).unwrap(), first);
    assert_eq!(fs::read(dir.join("b")).unwrap(), second);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn header_checks() {
    for (args, data, expected) in [
        (&["-H", "-E", "@1"][..], &b"x\tx\n"[..], &b"x\n"[..]),
        (&["-H", "-E", "[@1,@1]"], b"x\n", b"x\tx\n"),
        (&["-HaE", "@1"], b"x\n", b"x\tx\n"),
        (&["-H", "-E", "@1"], b"x\n1\t2\n", b"x\n1\n"),
        (&["-H", "-E", "@1"], b"x\ty\n1\n", b"x\n1\n"),
    ] {
        let out = piped(args, data);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, expected);
    }
    let out = piped(&["-H", "-E", "@1"], b"x\n");
    assert_eq!(out.stdout, b"x\n");
    assert!(out.status.success());
}

#[test]
fn named_headers_check_the_written_depth_of_the_result_expression() {
    let alias = format!("(x=>@x{}) as @f", "+1".repeat(95));
    let source = format!("{alias}; 0");
    let check = run(&["-cE", &source]);
    assert!(
        check.status.success() && check.stdout.is_empty() && check.stderr.is_empty()
    );
    let result = run(&["-E", &source]);
    assert!(result.status.success() && result.stderr.is_empty());
    assert_eq!(result.stdout, b"0\n");
    let out = piped(&["-HE", &alias], b"");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Limit at bytes 198..200\n");
}

#[test]
fn hash_header_and_delimiter() {
    let args = ["--header-hash1", "-d", r"\t", "-E", "[@x,@y]"];
    for (data, want) in [
        ("#a\n#b\nx\ty\n1\t2\n", "x\ty\n1\t2\n"),
        ("#only\n", ""),
        ("x\ty\n#d\t2\n", "x\ty\n#d\t2\n"),
    ] {
        let out = piped(&args, data.as_bytes());
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, want.as_bytes());
    }
    let out = piped(&["--header-hash1", "-d", ",", "-E", "@y"], b"#a\nx,y\n1\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("stdin:3:"));
    assert_eq!(
        run(&["-H", "--header-hash1", "-E", "1", "stdin"])
            .status
            .code(),
        Some(2)
    );
}

#[test_case::test_case("\n"; "LF")]
#[test_case::test_case("\r\n"; "CRLF")]
fn blank_lines_between_header_comments(ending: &str) {
    let data = "\n#one\n\n#two\nx\n7\n".replace('\n', ending);
    for (flag, source, expected) in [
        ("--header-hash", "[@0,@__index]", "#one\n#two\nx\t1\n7\t2\n"),
        ("--header-hash1", "@\"\"", "\n#two\nx\n7\n"),
    ] {
        let out = piped(&[flag, "-E", source], data.as_bytes());
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, expected.as_bytes());
        assert!(out.stderr.is_empty());
    }
    let out = piped(&["--header-hash1", "-E", "@x"], data.as_bytes());
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"x\n");
    assert_eq!(out.stderr, b"hxe: stdin:4: UnknownName at bytes 0..2\n");
    let out = piped(&["--header-hash", "-E", "@2"], data.as_bytes());
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"#one\n#two\n");
    assert_eq!(out.stderr, b"hxe: stdin:5: Bounds at bytes 0..2\n");
}

#[test]
fn metadata_headers() {
    for args in [&["--header-hash"][..], &["--header-lines", "1"]] {
        let mut flags = vec!["-E", "[@1,@__index]"];
        flags.extend_from_slice(args);
        let out = piped(&flags, b"#one\na\n#late\n");
        assert_eq!(out.stdout, b"#one\na\t1\n#late\t2\n");
        flags.push("-H");
        flags.push("stdin");
        assert_eq!(run(&flags).status.code(), Some(2));
    }
    assert_eq!(
        run(&["--header-lines", "0", "-E", "1", "stdin"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        piped(&["--header-lines", "3", "-E", "1"], b"a\nb").stdout,
        b"a\nb\n"
    );
    assert_eq!(piped(&["--header-hash", "-E", "@1"], b"x\n").stdout, b"x\n");
}

#[test]
fn header_help() {
    let out = run(&["--help-headers"]);
    assert!(out.status.success());
    let help = String::from_utf8(out.stdout).unwrap();
    for flag in ["--header-lines", "--header-hash", "--header-hash1", "-H"] {
        assert!(help.contains(flag));
    }
    assert!(help.contains("even if empty"));
    assert!(help.contains("between comments"));
}

#[test]
fn reserved_names_keep_physical_columns() {
    let result = piped(
        &[
            "-HE",
            "default(@__sum,0)+@3 as @__sum; [@1,@2,@3,@__index,@__file,@__sum]",
        ],
        b"__index\t__file\t__sum\n9\ta\t2\n8\tb\t3\n",
    );
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout,b"__index\t__file\t__sum\t@__index\t@__file\t@__sum\n9\ta\t2\t1\tstdin\t2\n8\tb\t3\t2\tstdin\t5\n");
}

#[test_case::test_case("__index", "1"; "row index")]
#[test_case::test_case("__file", "stdin"; "source name")]
fn quoted_stream_columns(name: &str, metadata: &str) {
    let expr = format!("[@{name},@\"{name}\",@'{name}',@1]");
    let data = format!("{name}\n41\n");
    let out = piped(&["-HE", &expr], data.as_bytes());
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        out.stdout,
        format!("@{name}\t{name}\t{name}\t{name}\n{metadata}\t41\t41\t41\n").as_bytes()
    );
    let missing = piped(&["-HE", &format!("@\"{name}\"")], b"x\n41\n");
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("UnknownName"));
}

#[test]
fn quoted_state_column_ignores_local_slot() {
    let out = run(&[
        "-n",
        "__sum",
        "-r",
        "41",
        "-E",
        r#"7 as @__sum; [@__sum,@"__sum",@1]"#,
    ]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"7\t41\t41\n");
}

#[test]
fn header_without_lf_never_becomes_a_data_row() {
    for data in [b"x".as_slice(), b"x\r", b"x\n", b"x\r\n"] {
        let out = piped(&["-HE", "@0"], data);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, b"@0\n");
    }
}

#[test_case::test_case(
    &["-HuE", "@__index as @x"],
    b"", b"x\n7\n", b"x\n1\n"; "empty file before names"
)]
#[test_case::test_case(
    &["--header-hash1", "-uE", "@__index as @x"],
    b"# skip me\n", b"# note\nx\n7\n", b"x\n1\n"; "comments without names"
)]
#[test_case::test_case(
    &["--header-hash", "-E", "@__index"],
    b"7\n", b"# note\n8\n", b"1\n# note\n2\n"; "first comments after data"
)]
#[test_case::test_case(
    &["--header-lines", "1", "-E", "@__index"],
    b"\n7\n", b"ignored\n8\n", b"\n1\n2\n"; "blank metadata counts"
)]
fn first_header_across_files(
    args: &[&str],
    first: &[u8],
    second: &[u8],
    expected: &[u8],
) {
    let path = std::env::temp_dir().join(format!(
        "hxe-header-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, first).unwrap();
    let out = piped(&[args, &[path.to_str().unwrap()]].concat(), second);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected);
    assert_eq!(std::fs::read(&path).unwrap(), first);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn explicit_empty_label_and_anonymous_tail() {
    let out = piped(&["-H", "-E", "[@'',@3]"], b"x\t\n1\t2\t3\n");
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.ends_with(b"\n2\t3\n"));
}

// A control character and its escape spelling must name different columns.
// Use --text-column on the computed labels so a mix-up also changes the types.
#[test_case::test_case("\t",r"\t"; "tab")]
#[test_case::test_case("\r",r"\r"; "carriage return")]
#[test_case::test_case("\n",r"\n"; "line feed")]
#[test_case::test_case("\u{1b}",r"\u{1b}"; "escape")]
fn quoted_keys_round_trip_through_text_selectors(control: &str, spelling: &str) {
    let key = format!("中.甲-{control}");
    let literal = format!("中.甲-{spelling}");
    let source = format!(
        r#"[["{key}","001"],["中.甲-\{spelling}","9223372036854775808"]] as @r; [@r:"{key}",@r:"{literal}"]"#
    );
    let first = piped(&["--header-hash1", "-E", &source], b"# note\r\nx\r\n1");
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    assert!(first.stderr.is_empty());
    let raw_label = format!(r#"@r:"{literal}""#);
    let literal_label = format!(r#"@r:"中.甲-\{spelling}""#);
    assert_eq!(
        first.stdout,
        format!("{raw_label}\t{literal_label}\n001\t9223372036854775808\n").as_bytes()
    );
    let left = format!("@'{raw_label}'");
    let right = format!("@'{literal_label}'");
    let projection = format!("[{right} as @b,{left} as @a]");
    let second = piped(
        &[
            "-H",
            "--text-column",
            &left,
            "--text-column",
            &right,
            "-E",
            &projection,
        ],
        &first.stdout,
    );
    assert_eq!(second.status.code(), Some(0), "{second:?}");
    assert!(second.stderr.is_empty());
    assert_eq!(second.stdout, b"b\ta\n9223372036854775808\t001\n");
}

#[test]
fn written_aliases_and_pipes_supply_labels_without_hidden_arguments() {
    let source =
        r#"(x=>@x+1) as @f; [@f(1),(@f)(2),3 | @f(),4 | @f(_),fmt("%(@1)") as @n]"#;
    let out = piped(&["-HE", source], b"q\n7\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"@f(1)\t(@f)(2)\t3 | @f()\t4 | @f(_)\tn\n2\t3\t4\t5\t7\n"
    );
}

#[test]
fn only_the_result_expression_needs_an_output_tree() {
    // Binding a direct lambda adds one written level but no executable term.
    let alias = format!("(x=>{}1) as @f", "1+".repeat(95));
    for (suffix, flag, stdout, error) in [
        ("; // no result", "-HE", "", ""),
        (
            ";",
            "-HuE",
            "",
            "mutate requires a result. Remove the trailing semicolon",
        ),
        ("; 1", "-HE", "1\n1\n", ""),
        ("; 1 as @q", "-HuE", "q\n1\n", ""),
        ("; missing()", "-HE", "", "UnknownName at bytes 204..211"),
    ] {
        let out = piped(&[flag, &format!("{alias}{suffix}")], b"q\n7\n");
        assert_eq!(out.stdout, stdout.as_bytes(), "{out:?}");
        assert_eq!(out.status.success(), error.is_empty(), "{out:?}");
        if error.is_empty() {
            assert!(out.stderr.is_empty(), "{out:?}");
        } else {
            assert_eq!(out.stderr, format!("hxe: {error}\n").as_bytes());
        }
    }
}

#[test_case::test_case("-HE", b"row\n", "price\tqty\n"; "header only")]
#[test_case::test_case("-HE", b"row\n20,2\n", "price\tqty\n20\t2\n"; "calculated array")]
#[test_case::test_case("-HaE", b"row\n20,2\n", "row\tprice\tqty\n20,2\t20\t2\n"; "append both fields")]
#[test_case::test_case("-HsE", b"row\n20,2\n", "price\tqty\n20\t2\n"; "skip null")]
#[test_case::test_case("-HfE", b"row\n20,2\n", "row\n20,2\n"; "filter retains input")]
fn named_array_fields(flag: &str, rows: &[u8], expected: &str) {
    let out = piped(&[flag, "str:split(@row,',') as [@price,@qty]"], rows);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test]
fn nested_destructuring_supplies_one_label_and_one_value() {
    let out = piped(&["-HE", "[[@x,2] as [@a,@b],@a+@b]"], b"x\n1\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"[@x, 2] as [@a, @b]\t@a + @b\n[1,2]\t3\n");
}

#[test_case::test_case("([1,2])", "1\t2"; "grouped list")]
#[test_case::test_case("{ [1,2] }", "{ [1, 2] }"; "compound returning a list")]
#[test_case::test_case("{ [1,2] as [@a,@b] }", "{ [1, 2] as [@a, @b] }"; "inner binding")]
#[test_case::test_case("{ [1,2] } as [@a,@b]", "a\tb"; "outer binding")]
#[test_case::test_case("0; { 1 as @n; [@n,2] }", "{ 1 as @n; [@n, 2] }"; "preserve inner statements")]
fn only_the_written_outer_expression_supplies_column_names(source: &str, names: &str) {
    let out = piped(&["-HE", source], b"id\n12\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, format!("{names}\n1\t2\n").as_bytes());
}

#[test]
fn a_header_checks_the_depth_of_the_written_compound() {
    let sum = "1+".repeat(96) + "1";
    let block = format!("{{ {sum} }}");
    for source in [&sum, &block] {
        let out = run(&["-E", source]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, b"97\n");
    }

    let out = piped(&["-HE", &sum], b"id\n12\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        format!("{}\n97\n", sum.replace('+', " + ")).as_bytes()
    );

    let out = piped(&["-HE", &format!("{block};")], b"id\n12\n");
    assert!(
        out.status.success() && out.stderr.is_empty() && out.stdout.is_empty(),
        "{out:?}"
    );
    let out = piped(&["-HE", &block], b"id\n12\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Limit at bytes 0..1\n");
}

#[test]
fn automatic_header_ignores_the_written_depth_of_a_preceding_statement() {
    let sum = "1+".repeat(96) + "1";
    let source = format!("{{ {sum} }}; 7");
    let out = piped(&["-HE", &source], b"id\n12\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"7\n7\n");
}

#[test]
fn automatic_headers_keep_the_named_window_step_spelling() {
    let out = piped(&["-HE", "window([1,2,3,4], 2, step=2)"], b"x\n1\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"window([1, 2, 3, 4], 2, step=2)\n[1,2]\t[3,4]\n"
    );
    let out = piped(&["-HE", "[1,2,3,4] | window(2, step=2)"], b"x\n1\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"[1, 2, 3, 4] | window(2, step=2)\n[1,2]\t[3,4]\n"
    );
}

#[test]
fn a_preceding_statement_over_the_written_depth_limit_still_runs() {
    let sum = "eprint(1)".to_owned() + &"+1".repeat(95);
    let source = format!("{{ {sum} }}; 7");
    let out = piped(&["-HE", &source], b"id\n12\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stderr, b"1\n");
    assert_eq!(out.stdout, b"7\n7\n");
}

#[test]
fn field_pipe_headers_keep_quoted_keys_in_one_column() {
    let expr = "[['列\\t名',x=>@x+1]] as @m; [@a | @m:'列\t名'(),@a | @m:'列\t名'(_)]";
    let out = piped(&["-HE", expr], b"a\n1\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        "@a | @m:\"列\\t名\"()\t@a | @m:\"列\\t名\"(_)\n2\t2\n".as_bytes()
    );
}

#[test]
fn lambda_defaults_and_named_overrides_keep_one_automatic_field() {
    let out = piped(
        &["-HE", "((x,倍数=2)=>@x*@倍数)(@v,倍数=@n)"],
        b"v\tn\n3\t4\n-2\t3\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        "((x, 倍数=2) => @x * @倍数)(@v, 倍数=@n)\n12\n-6\n".as_bytes()
    );
}

#[test]
fn automatic_headers_keep_date_namespace_spelling() {
    let source =
        "[date:parse(@s,\"%FT%T%:z\"),date:from_rfc3339(@s) | date:format(\"%F\")]";
    let out = piped(&["-HE", source], b"s\n2024-03-01T01:00:00+08:00\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"date:parse(@s, \"%FT%T%:z\")\tdate:from_rfc3339(@s) | date:format(\"%F\")\n2024-02-29T17:00:00+00:00\t2024-02-29\n"
    );
}
