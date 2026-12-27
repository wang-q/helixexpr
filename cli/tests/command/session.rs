use super::{piped, run};

#[test]
fn table_channels_and_state() {
    let out = run(&[
        "--row",
        "1",
        "--row",
        "2",
        "-E",
        "print(@__file); eprint(@__index); null",
    ]);
    assert_eq!(out.stdout, b"<inline>\n<inline>\n\n\n");
    assert_eq!(out.stderr, b"1\n2\n");
    let out = run(&[
        "--row",
        "1",
        "--row",
        "2",
        "--mode",
        "filter",
        "-E",
        "default(@__sum,0)+@1 as @__sum; @__sum>2",
    ]);
    assert_eq!(out.stdout, b"2\n");
    let out = run(&["--row", "x", "-E", "print(42); @1 + 1"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.starts_with(b"42\n"));
}

#[test]
fn independent_commands_start_fresh() {
    for _ in 0..2 {
        let out = run(&[
            "--row",
            "1",
            "--row",
            "2",
            "--mode",
            "skip-null",
            "-E",
            "default(@__sum,0)+@1 as @__sum; if(@__index==1,null,@__sum)",
        ]);
        assert_eq!(out.stdout, b"3\n");
    }
}

#[test]
fn regex_capture_group_is_checked_for_each_row() {
    let out = piped(
        &[
            "-HE",
            "'前'; str:regex_extract(@text,'(中)(😀)',group=@group) as @part",
        ],
        "text\tgroup\n中😀\t1.0\n中😀\t1.7\n中😀\t2\n".as_bytes(),
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, "part\n中\n".as_bytes());
    assert_eq!(out.stderr, b"hxe: stdin:3: Domain at bytes 7..24\n");
}

#[test_case::test_case("@missing", "missing\n", "UnknownName at bytes 0..8"; "missing column")]
#[test_case::test_case("default(@__smu,0)+@1 as @__sum", "__sum\n", "UnknownName at bytes 8..14"; "misspelled accumulator")]
#[test_case::test_case("1 as @__index", "__index\n", "Duplicate at bytes 5..13"; "read only index")]
fn session_checks_start_on_the_first_record(source: &str, header: &str, message: &str) {
    for out in [run(&["-cE", source]), piped(&["-E", source], b"")] {
        assert!(out.status.success(), "{out:?}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    }
    let empty = piped(&["-HE", source], b"v\n");
    assert!(empty.status.success() && empty.stderr.is_empty());
    assert_eq!(empty.stdout, header.as_bytes());
    for (out, stdout, prefix) in [
        (run(&["-E", source]), "", ""),
        (piped(&["-E", source], b"1\n"), "", "stdin:1: "),
        (piped(&["-HE", source], b"v\n1\n"), header, "stdin:2: "),
    ] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(out.stdout, stdout.as_bytes());
        assert_eq!(out.stderr, format!("hxe: {prefix}{message}\n").as_bytes());
    }
}

#[test]
fn no_record_initializes_targets_only() {
    let out = run(&[
        "-E",
        "default(@__sum,0)+1 as @__sum; str([@__sum,@__index,@__file,@0])",
    ]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"[1,null,null,\"\"]\n");
    assert_eq!(run(&["-E", "@__typo"]).status.code(), Some(1));
}

#[test]
fn global_labels() {
    let out = piped(&["-HE", "[@__index,@__file,@__index as @n]"], b"x\n1\n");
    assert_eq!(out.stdout, b"@__index\t@__file\tn\n1\tstdin\t1\n");
}

#[test]
fn prebinding_precedes_print() {
    let out = piped(&["-E", "print(1); @2"], b"1\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Bounds at bytes 10..12"));
}

#[test]
fn outer_array_binding_supplies_headers_and_commits_each_state_name() {
    let source =
        "[default(@__sum,0)+@x, @x, default(@__n,0)+1] as [@__sum,@current,@__n]";
    let out = piped(&["-HE", source], b"x\n3\n7\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"__sum\tcurrent\t__n\n3\t3\t1\n10\t7\t2\n");
}
