use super::{piped, run};

#[test]
fn evaluate() {
    let out = run(&["-E", "2 as @x; @x * 3"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"6\n");
    assert!(out.stderr.is_empty());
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
        format!("hxe: Type at bytes {span}\n").as_bytes()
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
        format!("hxe: stdin:{row}: Type at bytes 21..24\n").as_bytes()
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
#[test_case::test_case("[['x',null]] as @r; [assoc(@r,'x'),assoc(@r,'y')]","[\"x\",null]\tnull\n"; "absent versus explicit null")]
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
