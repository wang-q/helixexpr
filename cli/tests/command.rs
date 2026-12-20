use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn evaluate() {
    let out = run(&["-E", "2 as @x; @x * 3"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"6\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn script_preserves_ranges() {
    let path = std::env::temp_dir().join(format!("hxe-test-{}.hxe", std::process::id()));
    let file = path.to_str().unwrap();
    for source in ["  2 + 3\n", "  '中' + (\n", ""] {
        std::fs::write(&path, source).unwrap();
        let a = run(&["--expr", source]);
        let b = run(&["--expr-file", file]);
        assert_eq!(
            a.status.code(),
            Some(if source.contains("2 +") { 0 } else { 1 })
        );
        assert_eq!(a, b);
    }
    std::fs::remove_file(path.as_path()).unwrap();
    assert_eq!(run(&["-F", file]).status.code(), Some(1));
}

#[test]
fn usage_errors() {
    for args in [&[][..], &["-E"]] {
        assert_eq!(run(args).status.code(), Some(2));
    }
}

#[test_case::test_case(&["--help","--bad"],"--bad"; "unknown flag")]
#[test_case::test_case(&["-V","-m","bad"],"bad"; "unknown mode")]
#[test_case::test_case(&["--help-expr","--help"],"--help-expr"; "expression help alone")]
#[test_case::test_case(&["--help-headers","--help"],"--help-headers"; "header help alone")]
fn help_and_version_still_validate_options(args: &[&str], invalid: &str) {
    let out = run(args);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8(out.stderr).unwrap().contains(invalid));
}

#[test]
fn help_skips_runtime_checks() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert_eq!(run(&["--help", "--header-lines", "0"]), help);
}

// This test creates files whose names contain invalid UTF-8 bytes.
#[cfg(target_os = "linux")]
#[test]
fn native_paths_are_accepted_only_for_file_options() {
    use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt};
    let dir = std::env::temp_dir().join(format!("hxe-path-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let script = dir.join(OsStr::from_bytes(b"script-\xff"));
    let result = dir.join(OsStr::from_bytes(b"result-\xff"));
    fs::write(&script, "42").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .arg("-F")
        .arg(&script)
        .arg("-o")
        .arg(&result)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
    for args in [&[][..], &["-E", "1"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
            .args(args)
            .arg(&script)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("UTF-8"));
    }
    assert_eq!(fs::read(&script).unwrap(), b"42");
    assert_eq!(fs::read(&result).unwrap(), b"42\n");
    fs::remove_file(script).unwrap();
    fs::remove_file(result).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn version_matches_host() {
    let version = run(&["--version"]);
    assert_eq!(
        version.stdout,
        format!("hxe {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert_eq!(run(&["-E", "version()"]).stdout, version.stdout[4..]);
}

#[test]
fn output_modes() {
    assert_eq!(run(&["-E", "[true,[1,2]]"]).stdout, b"true\t[1,2]\n");
    assert_eq!(run(&["-E", "null", "--mode", "skip-null"]).stdout, b"");
    assert_eq!(
        run(&["-E", "false", "--mode", "skip-null"]).stdout,
        b"false\n"
    );
    let out = run(&["-E", "print(1); eprint(2); 3"]);
    assert_eq!(out.stdout, b"1\n3\n");
    assert_eq!(out.stderr, b"2\n");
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
fn inline_table() {
    let out = run(&[
        "-E",
        "[@__index,@x*2]",
        "--colnames",
        "x,y",
        "--row",
        " 3, 5",
        "--row",
        "4,7",
    ]);
    assert_eq!(out.stdout, b"1\t6\n2\t8\n");
}

#[test]
fn modes() {
    for (mode, expr, expected) in [
        ("filter", "@x > 0", "003\tA\n"),
        ("extend", "@x+1", "003\tA\t4\n"),
        ("mutate", "@x+1 as @x", "4\tA\n"),
    ] {
        let out = run(&[
            "--mode",
            mode,
            "-E",
            expr,
            "--row",
            "003,A",
            "--colnames",
            "x,y",
        ]);
        assert_eq!(out.stdout, expected.as_bytes(), "{out:?}");
    }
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

#[test]
fn stdin_decodes_retained_fields() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-d", ",", "--mode", "filter", "-E", "@2 > 5", "stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"a,3\n\xff,007\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"\xef\xbf\xbd\t007\n");
}

#[test]
fn outfile_protects_sources_and_preserves_output_order() {
    let dir = std::env::temp_dir().join(format!("hxe-output-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let script = dir.join("script");
    let data = dir.join("data");
    let alias = dir.join("alias");
    let output = dir.join("out");
    std::fs::write(&script, "print(1); eprint(2); 3").unwrap();
    std::fs::write(&data, "007\n").unwrap();
    std::fs::hard_link(&data, &alias).unwrap();
    let path = |p: &std::path::PathBuf| p.to_str().unwrap().to_owned();
    let (s, d, a, o) = (path(&script), path(&data), path(&alias), path(&output));
    for args in [vec!["-F", &s, "-o", &s], vec!["-E", "1", &s, &d, "-o", &a]] {
        assert_eq!(run(&args).status.code(), Some(2));
    }
    assert_eq!(std::fs::read(&data).unwrap(), b"007\n");
    let result = run(&["-F", &s, "--outfile", &o]);
    assert!(result.status.success());
    assert_eq!(result.stdout, b"1\n");
    assert_eq!(result.stderr, b"2\n");
    for args in [
        vec!["-E", "(", "-o", &o],
        vec!["-E", "@missing", &d, "-o", &o],
    ] {
        assert_eq!(run(&args).status.code(), Some(1));
        assert_eq!(std::fs::read(&output).unwrap(), b"3\n");
    }
    assert!(run(&["-E", "@1", &d, "-o", &o]).status.success());
    assert_eq!(std::fs::read(&output).unwrap(), b"7\n");
    std::fs::write(&data, "").unwrap();
    assert!(run(&["-E", "1", &d, "-o", &o]).status.success());
    assert_eq!(std::fs::read(&output).unwrap(), b"");
    for p in [script, data, alias, output] {
        std::fs::remove_file(p).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn symlink_conflict() {
    let dir = std::env::temp_dir().join(format!("hxe-link-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let data = dir.join("input");
    let link = dir.join("output");
    std::fs::write(&data, b"42\n").unwrap();
    std::os::unix::fs::symlink(&data, &link).unwrap();
    assert_eq!(
        run(&[
            "-E",
            "@1",
            data.to_str().unwrap(),
            "-o",
            link.to_str().unwrap()
        ])
        .status
        .code(),
        Some(2)
    );
    assert_eq!(std::fs::read(&data).unwrap(), b"42\n");
    std::fs::remove_file(link).unwrap();
    std::fs::remove_file(data).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn symlink_output_lifecycle() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("hxe-target-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let target = dir.join("result");
    let link = dir.join("link");
    std::os::unix::fs::symlink("result", &link).unwrap();
    let write =
        |input: &[u8]| piped(&["-E", "int(@1)", "-o", link.to_str().unwrap()], input);

    let failed = write(b"bad\n");
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
    assert_eq!(failed.stderr, b"hxe: stdin:1: Type at bytes 0..3\n");
    assert!(!target.exists());

    let created = write(b"12345\n");
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    assert!(created.stdout.is_empty() && created.stderr.is_empty());
    assert_eq!(fs::read(&target).unwrap(), b"12345\n");
    assert_eq!(write(b"bad\n"), failed);
    assert_eq!(fs::read(&target).unwrap(), b"12345\n");

    let partial = write(b"6\nbad\n");
    assert_eq!(partial.status.code(), Some(1));
    assert!(partial.stdout.is_empty());
    assert_eq!(partial.stderr, b"hxe: stdin:2: Type at bytes 0..3\n");
    assert_eq!(fs::read(&target).unwrap(), b"6\n");

    fs::remove_file(&target).unwrap();
    assert_eq!(write(b""), created);
    assert_eq!(fs::read(&target).unwrap(), b"");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        std::path::Path::new("result")
    );
    fs::remove_file(link).unwrap();
    fs::remove_file(target).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn write_failure() {
    let out = run(&["-E", "1", "-o", "/dev/full"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stderr.is_empty());
}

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
    assert_eq!(out.stdout, b"<inline>\n<inline>\nnull\nnull\n");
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
fn replacement_expands_top_level_arrays() {
    for (expr, expected) in [("null as @x", "null\n"), ("[1,2] as @x", "1\t2\n")] {
        assert_eq!(
            run(&[
                "--colnames",
                "x",
                "--row",
                "1",
                "--mode",
                "mutate",
                "-E",
                expr
            ])
            .stdout,
            expected.as_bytes()
        );
    }
}
#[test]
fn delimiter_only_validated_for_files() {
    for d in ["", "::", "中"] {
        for out in [
            run(&["-E", "1", "-d", d]),
            run(&["-r", "1,2", "-E", "@1", "-d", d]),
        ] {
            assert!(out.status.success(), "{out:?}");
            assert_eq!(out.stdout, b"1\n");
        }
        let out = run(&["-E", "1", "-d", d, "stdin"]);
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("delimiter"));
    }
}

fn piped(args: &[&str], data: &[u8]) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(args)
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut writer = child.stdin.take().unwrap();
    let bytes = data.to_vec();
    let sender = std::thread::spawn(move || writer.write_all(&bytes));
    let result = child.wait_with_output().unwrap();
    sender.join().unwrap().unwrap();
    result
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

#[test]
fn empty_and_variable_width_inputs() {
    assert_eq!(
        piped(&["--mode", "mutate", "-E", "1"], b"").status.code(),
        Some(1)
    );
    let out = piped(&["-H", "-E", "split(@1,',') as @parts"], b"x\na\nb,c\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"parts\na\nb\tc\n");
    let out = piped(&["-E", "split(@1,',')"], b"a\nb,c\n");
    assert_eq!(out.stdout, b"a\nb\tc\n");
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

#[test]
fn missing_output_directory_is_reported_after_print() {
    let parent = std::env::temp_dir().join(format!("hxe-absent-{}", std::process::id()));
    let output = parent.join("out");
    let path = output.to_str().unwrap();
    assert!(!parent.exists());
    let out = run(&["-E", "print(1)", "-o", path]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"1\n");
    assert!(String::from_utf8(out.stderr).unwrap().contains(path));
    assert!(!parent.exists());
}

#[test]
fn first_output_validation() {
    let dir = std::env::temp_dir().join(format!("hxe-first-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let input = dir.join("in");
    let output = dir.join("out");
    let i = input.to_str().unwrap();
    let o = output.to_str().unwrap();
    std::fs::write(&output, "keep\n").unwrap();
    for (data, args) in [
        (
            "x\ty,z\n1,2\n",
            vec!["-H", "-d", ",", "-uE", "1 as @missing", i],
        ),
        ("", vec!["-H", "--mode", "mutate", "-E", "1 as @missing", i]),
        ("", vec!["-E", "1 + 'text'"]),
        ("", vec!["-E", "[range(200000)]"]),
        ("a,b\tc\n", vec!["-d", ",", "-E", "@3", i]),
    ] {
        std::fs::write(&input, data).unwrap();
        let mut cmd = args;
        cmd.extend(["-o", o]);
        let result = run(&cmd);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(std::fs::read(&output).unwrap(), b"keep\n");
    }
    assert_eq!(
        run(&["-o", o, "-E", "print(1); 1 + 'text'"]).status.code(),
        Some(1)
    );
    assert_eq!(std::fs::read(&output).unwrap(), b"keep\n");
    assert!(
        run(&["-o", o, "--mode", "skip-null", "-E", "null"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&output).unwrap(), b"");
    std::fs::remove_file(input).unwrap();
    std::fs::remove_file(output).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn read_only_aliases() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = std::env::temp_dir().join(format!("hxe-readonly-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let src = dir.join("in");
    std::fs::write(&src, "1\n").unwrap();
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o444)).unwrap();
    for hard in [true, false] {
        let alias = dir.join("out");
        if hard {
            std::fs::hard_link(&src, &alias).unwrap()
        } else {
            symlink(&src, &alias).unwrap()
        }
        let result = run(&[
            "-E",
            "@1",
            src.to_str().unwrap(),
            "-o",
            alias.to_str().unwrap(),
        ]);
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("conflicts"));
        assert_eq!(std::fs::read(&src).unwrap(), b"1\n");
        std::fs::remove_file(alias).unwrap();
    }
    std::fs::remove_file(src).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn help_and_inline_delimiter() {
    assert_eq!(
        run(&["--row", "1;2", "-d", ";", "-E", "@1"]).stdout,
        b"1;2\n"
    );
    let result = run(&["--help-expr"]);
    assert!(result.status.success());
    let help = String::from_utf8(result.stdout).unwrap();
    assert!(!help.contains("{x:1}"));
    for token in [
        "assoc(", "lookup(", "@r:x", "null", "@1", "@__index", "as @", "|", "map(",
        "print(", "env(", "not",
    ] {
        assert!(help.contains(token), "{token}")
    }
}

#[test]
fn mode_switches() {
    for (flag, expr, expected) in [
        ("-fE", "@1>0", "003\n"),
        ("-aE", "@1+1", "003\t4\n"),
        ("-uE", "@1+1 as @x", "4\n"),
        ("-sE", "null", ""),
    ] {
        let out = run(&[flag, expr, "-n", "x", "-r", "003"]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, expected.as_bytes());
    }
    assert_eq!(
        piped(&["-HaE", "@x+1 as @y"], b"x\n1\n").stdout,
        b"x\ty\n1\t2\n"
    );
    assert_eq!(
        run(&["-m", "extend", "-r", "1", "-E", "-2"]).stdout,
        b"1\t-2\n"
    );
}

#[test]
fn exclusive_modes() {
    for a in ["-f", "-a", "-u", "-s"] {
        for b in ["-f", "-a", "-u", "-s", "--mode=filter", "-meval"] {
            let out = run(&[a, b, "-F", "missing.hxe", "stdin"]);
            assert_eq!(out.status.code(), Some(2), "{a} {b}");
            assert!(out.stdout.is_empty());
        }
    }
    let out = run(&["-faE", "true", "stdin"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used"));
}

#[test]
fn stream_names() {
    assert_eq!(
        piped(&["-E", "@__file", "-o", "stdout"], b"1\n").stdout,
        b"stdin\n"
    );
    assert_eq!(piped(&["-E", "@1", "stdin"], b"x\n").stdout, b"x\n");
    let d = std::env::temp_dir().join(format!("streams-{}", std::process::id()));
    std::fs::create_dir(&d).unwrap();
    std::fs::write(d.join("stdin"), "7\n").unwrap();
    std::fs::write(d.join("p.hxe"), "@1*2").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .current_dir(&d)
        .args(["p.hxe", "./stdin", "-o", "./stdout"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(std::fs::read(d.join("stdout")).unwrap(), b"14\n");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn check_only() {
    for (args, code) in [
        (vec!["-c", "-E", "print(@missing)"], 0),
        (vec!["-c", "-E", "version(1)"], 1),
        (vec!["-c", "-E", "1", "stdin"], 2),
        (vec!["-c", "-E", "1", "-s"], 2),
        (vec!["-c"], 2),
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(code));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn check_only_validates_static_calls() {
    let out = run(&["-cE", "(x=>@x) as @f; if(true,1,@f())"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Arity at bytes 25..27\n");
    for source in ["(x=>@x) as @__f; @__f()", "regex_match('x','[')"] {
        let out = run(&["-cE", source]);
        assert!(out.status.success(), "{out:?}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty());
    }
}

#[test_case::test_case("print(1);missing()", "UnknownName at bytes 9..16"; "unknown function")]
#[test_case::test_case(r#""中"; abs()"#, "Arity at bytes 7..10"; "bad arity after unicode")]
#[test_case::test_case("print(1)", "Expected final as @column binding"; "missing binding")]
fn mutate_checks_calls_before_the_final_binding(source: &str, message: &str) {
    let args = ["-uE", source];
    for out in [
        run(&args),
        run(&["-uE", source, "-n", "x", "-r", "1"]),
        piped(&args, b""),
        run(&["-HuE", source, "../docs/data/diamonds.tsv"]),
    ] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert_eq!(out.stderr, format!("hxe: {message}\n").as_bytes());
    }
}

#[test_case::test_case("@missing", "missing\n", "UnknownName at bytes 0..8"; "missing column")]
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
fn named_headers_also_need_the_written_syntax_tree() {
    let source = format!("(x=>@x{}) as @f; 0", "+1".repeat(95));
    let check = run(&["-cE", &source]);
    assert!(
        check.status.success() && check.stdout.is_empty() && check.stderr.is_empty()
    );
    let result = run(&["-E", &source]);
    assert!(result.status.success() && result.stderr.is_empty());
    assert_eq!(result.stdout, b"0\n");
    let out = piped(&["-HE", &source], b"");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Limit at bytes 198..200\n");
}

#[test]
fn explicit_stream_and_script() {
    let d = std::env::temp_dir().join(format!("hxe-source-{}", std::process::id()));
    std::fs::create_dir(&d).unwrap();
    let p = d.join("price.hxe");
    std::fs::write(&p, "@price * @qty").unwrap();
    let file = p.to_str().unwrap();
    assert_eq!(
        run(&["-n", "price,qty", "-r", "12,3", "--", file]).stdout,
        b"36\n"
    );
    assert_eq!(run(&["-c", file]).status.code(), Some(0));
    assert_eq!(run(&["-o", file, file]).status.code(), Some(2));
    assert_eq!(std::fs::read(&p).unwrap(), b"@price * @qty");
    std::fs::remove_file(p).unwrap();
    std::fs::remove_dir(d).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-E", "@__file", "stdin", "-o", "stdout"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = result;
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), b"1\n").unwrap();
    assert_eq!(child.wait_with_output().unwrap().stdout, b"stdin\n");
}

#[test]
fn compressed_members() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("hxe-{}.tsv.gz", std::process::id()));
    let mut data = vec![];
    for bytes in [b"x\n12".as_slice(), b"3\n4\n"] {
        let mut encoder =
            flate2::write::GzEncoder::new(&mut data, flate2::Compression::fast());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap();
    }
    std::fs::write(&path, &data).unwrap();
    let args = ["-HE", "@x", path.to_str().unwrap()];
    let out = run(&args);
    assert_eq!(out.stdout, b"x\n123\n4\n");
    assert!(out.status.success());
    data.pop();
    std::fs::write(&path, &data).unwrap();
    assert_eq!(run(&args).status.code(), Some(1));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn reject_dash_streams() {
    for (args, hint) in [
        (vec!["-E", "1", "-"], "stdin"),
        (vec!["-E", "1", "-o", "-"], "stdout"),
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains(hint));
    }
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

#[test_case::test_case(&["-E","@0"], b"a\tb\nc\n", b"a\tb\nc\n" ; "whole rows")]
#[test_case::test_case(&["-HaE","@x"], b"x\tx\na\tb\n", b"x\tx\tx\na\tb\ta\n" ; "duplicate labels")]
#[test_case::test_case(&["-HE","[]"], b"x\na\n", b"\n[]\n" ; "empty labels")]
#[test_case::test_case(&["-ma","-E","''"], b"a\n", b"a\n" ; "empty extension")]
#[test_case::test_case(&["--line-buffered","-me","-E","@1"], b"\xff\n", b"\xef\xbf\xbd\n" ; "lossy field")]
#[test_case::test_case(&["-HE","@2"], b"x\na\tb\n", b"@2\nb\n" ; "extra column")]
#[test_case::test_case(&["-E","default(@__sum,0)+@1 as @__sum"], b"1\n2\tx\n3\n", b"1\n3\n6\n" ; "resize keeps state")]
fn tva_rows(args: &[&str], data: &[u8], expected: &[u8]) {
    let out = piped(args, data);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, expected);
}

#[test_case::test_case(&["-E","[@__index,@__file]"],"null\tnull\n"; "empty globals")]
#[test_case::test_case(&["-E","@1","-F","missing","-r","a","-n","x,y","missing.tsv"],"a\n"; "precedence")]
#[test_case::test_case(&["-mf","-E","true"],"\n"; "empty filter")]
#[test_case::test_case(&["-mu","-E","1 as @x"],"1\n"; "empty mutate")]
#[test_case::test_case(&["-ms","-E","null"],""; "skip null")]
fn tva_options(args: &[&str], expected: &str) {
    let out = run(args);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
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
#[test]
fn no_record_initializes_targets_only() {
    let out = run(&[
        "-E",
        "default(@__sum,0)+1 as @__sum; [@__sum,@__index,@__file,@0]",
    ]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"1\tnull\tnull\t\n");
    assert_eq!(run(&["-E", "@__typo"]).status.code(), Some(1));
}
#[test]
fn global_labels() {
    let out = piped(&["-HE", "[@__index,@__file,@__index as @n]"], b"x\n1\n");
    assert_eq!(out.stdout, b"@__index\t@__file\tn\n1\tstdin\t1\n");
}
#[test]
fn buffered_result_and_print() {
    for (flags, want) in [
        (&["-HE", "print(@1); @1"][..], &b"1\n2\nx\n1\n2\n"[..]),
        (
            &["--line-buffered", "-HE", "print(@1); @1"],
            b"x\n1\n1\n2\n2\n",
        ),
    ] {
        let out = piped(flags, b"x\n1\n2\n");
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, want);
    }
}
#[test]
fn ignored_paths_do_not_block_existing_output() {
    let dest =
        std::env::temp_dir().join(format!("hxe-precedence-{}", std::process::id()));
    std::fs::write(&dest, "prior").unwrap();
    let path = dest.to_str().unwrap();
    let out = run(&[
        "-E",
        "@1",
        "-F",
        "missing.hxe",
        "-r",
        "1",
        "missing.tsv",
        "-o",
        path,
    ]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), b"1\n");
    assert_eq!(
        run(&["-E", "1", "-F", path, "-o", path]).status.code(),
        Some(2)
    );
    assert_eq!(std::fs::read(&dest).unwrap(), b"1\n");
    std::fs::remove_file(dest).unwrap();
}

#[test]
fn missing_later_input_prevents_earlier_effects() {
    let dir = std::env::temp_dir().join(format!("hxe-late-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let first = dir.join("first");
    let last = dir.join("missing");
    let dest = dir.join("out");
    std::fs::write(&first, b"x\n1\n").unwrap();
    for output in [None, Some(dest.as_path())] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hxe"));
        cmd.args(["-HE", "print(@1); @1"]).arg(&first).arg(&last);
        if let Some(path) = output {
            cmd.arg("-o").arg(path);
        }
        let result = cmd.output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&result.stderr).contains("missing"));
        assert!(result.stdout.is_empty());
        assert!(!dest.exists());
        assert_eq!(std::fs::read(&first).unwrap(), b"x\n1\n");
    }
    std::fs::remove_dir_all(dir).unwrap();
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

#[test]
fn mutate_checks_stdout_target_on_data_rows() {
    let args = ["-HuE", "2 as @missing"];
    for (input, expected, code) in [("", "", 0), ("x\n", "x\n", 0), ("x\n1\n", "x\n", 1)]
    {
        let out = piped(&args, input.as_bytes());
        assert_eq!(out.status.code(), Some(code));
        assert_eq!(out.stdout, expected.as_bytes());
        if code != 0 {
            assert!(
                String::from_utf8_lossy(&out.stderr).contains("Unknown mutation target")
            );
        }
    }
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

#[test_case::test_case("\n",b"a\nb\n",b"1\ta\tb\t\n"; "LF fields")]
#[test_case::test_case("\r",b"a\rb\r\nc\rd",b"1\ta\tb\t\n2\tc\td\n"; "CR fields")]
#[test_case::test_case("\n",b"",b""; "empty input")]
fn line_break_delimiters(delim: &str, input: &[u8], want: &[u8]) {
    let out = piped(&["-d", delim, "-E", "[@__index,@0]"], input);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, want);
}

#[test]
fn empty_headerless_mutation_has_no_target_to_validate() {
    let out = piped(&["-uE", "1 as @x"], b"");
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty());
}

#[test]
fn mutation_runs_before_target_lookup() {
    for out in [
        piped(&["-uE", "print(1) as @x"], b"a\n"),
        run(&["-uE", "print(1) as @x", "-r", "a", "-n", "y"]),
        run(&["-uE", "print(1) as @x", "-r", "a"]),
    ] {
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(out.stdout, b"1\n");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("Unknown mutation target")
        );
    }
}

#[test]
fn header_without_lf_never_becomes_a_data_row() {
    for data in [b"x".as_slice(), b"x\r", b"x\n", b"x\r\n"] {
        let out = piped(&["-HE", "@0"], data);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, b"@0\n");
    }
}

#[test]
fn invalid_mutation_keeps_file_and_runs_print() {
    let path = std::env::temp_dir()
        .join(format!("hxe-invalid-mutation-{}", std::process::id()));
    std::fs::write(&path, "keep\n").unwrap();
    for (data, want) in [("y\n1\n", "1\n"), ("y\n", "")] {
        let out = piped(
            &["-HuE", "print(1) as @x", "-o", path.to_str().unwrap()],
            data.as_bytes(),
        );
        assert_eq!(out.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("Unknown mutation target")
        );
        assert_eq!(out.stdout, want.as_bytes());
        assert_eq!(std::fs::read(&path).unwrap(), b"keep\n");
    }
    std::fs::remove_file(path).unwrap();
}

#[test_case::test_case("-uE", b"", 1, b"hxe: Missing header for mutation target\n", b"keep\n"; "empty input")]
#[test_case::test_case("-HuE", b"x\n", 0, b"", b"x\n"; "matching header only")]
fn mutation_without_data_rows(
    mode: &str,
    data: &[u8],
    status: i32,
    stderr: &[u8],
    expected: &[u8],
) {
    let path =
        std::env::temp_dir().join(format!("hxe-mutation-{mode}-{}", std::process::id()));
    std::fs::write(&path, "keep\n").unwrap();
    let out = piped(&[mode, "1 as @x", "-o", path.to_str().unwrap()], data);
    assert_eq!(out.status.code(), Some(status));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, stderr);
    assert_eq!(std::fs::read(&path).unwrap(), expected);
    std::fs::remove_file(path).unwrap();
}

#[test_case::test_case("direct")]
#[test_case::test_case("hard")]
#[cfg_attr(unix, test_case::test_case("symbolic"))]
fn redirected_stdin_is_protected(alias: &str) {
    use std::fs;
    let input =
        std::env::temp_dir().join(format!("hxe-stdin-{alias}-{}", std::process::id()));
    let dest = input.with_extension("alias");
    let bytes = b"1\n".repeat(600001);
    fs::write(&input, &bytes).unwrap();
    let path = match alias {
        "hard" => {
            fs::hard_link(&input, &dest).unwrap();
            &dest
        }
        #[cfg(unix)]
        "symbolic" => {
            std::os::unix::fs::symlink(&input, &dest).unwrap();
            &dest
        }
        _ => &input,
    };
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-E", "if(@__index == 1,print(1),0); @1", "stdin", "-o"])
        .arg(path)
        .stdin(fs::File::open(&input).unwrap())
        .output()
        .unwrap();
    let after = fs::read(&input).unwrap();
    if path != &input {
        fs::remove_file(path).unwrap();
    }
    fs::remove_file(input).unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Output conflicts"));
    assert!(after == bytes);
}

#[test_case::test_case(&["-E","@\"\""],"1\n",""; "no header")]
#[test_case::test_case(&["-H","-E","@''"],"x\n1\t2\n","\n"; "wide record")]
#[test_case::test_case(&["-n","x","-r","1,2","-E","@''"],"",""; "inline wider than names")]
fn unnamed_fields_have_no_empty_label(args: &[&str], data: &str, head: &str) {
    let out = piped(args, data.as_bytes());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, head.as_bytes());
    assert!(String::from_utf8_lossy(&out.stderr).contains("UnknownName at bytes 0..3"));
}

#[test]
fn explicit_empty_label_and_anonymous_tail() {
    let out = piped(&["-H", "-E", "[@'',@3]"], b"x\t\n1\t2\t3\n");
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.ends_with(b"\n2\t3\n"));
}

#[test_case::test_case("z\ty\n3\t4\n","Incompatible header","1\n"; "incompatible")]
#[test_case::test_case("y\tx\n3\n","Missing mutation field","1\n3\n"; "short reordered row")]
fn mutation_error_order(second: &str, error: &str, prints: &str) {
    let dir = std::env::temp_dir().join(format!(
        "hxe-order-{}-{}",
        second.len(),
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let first = "x\ty\n1\t2\n";
    std::fs::write(dir.join("a"), first).unwrap();
    std::fs::write(dir.join("b"), second).unwrap();
    for file in [true, false] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hxe"));
        cmd.current_dir(&dir)
            .args(["-HuE", "print(@1); @1 as @x", "a", "b"]);
        if file {
            cmd.args(["-o", "out"]);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(error),
            "{out:?}"
        );
        if file {
            assert_eq!(std::fs::read_to_string(dir.join("out")).unwrap(), first);
            assert_eq!(out.stdout, prints.as_bytes());
        } else {
            assert_eq!(out.stdout, format!("{prints}{first}").as_bytes());
        }
        assert_eq!(std::fs::read_to_string(dir.join("a")).unwrap(), first);
        assert_eq!(std::fs::read_to_string(dir.join("b")).unwrap(), second);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test_case::test_case(&["-c","--help"])]
#[test_case::test_case(&["--version","-c","-E","("])]
#[test_case::test_case(&["-ch"])]
#[test_case::test_case(&["-Vc"])]
fn check_conflicts_with_information(args: &[&str]) {
    let out = run(args);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--check"));
}

#[test]
fn prebinding_precedes_print() {
    let out = piped(&["-E", "print(1); @2"], b"1\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Bounds at bytes 10..12"));
}

#[test]
fn referenced_field_conversion_precedes_short_circuit() {
    let data = b"9223372036854775808\n";
    let out = piped(&["-E", "print(1);false and @1"], data);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: stdin:1: Overflow at bytes 19..21\n");
    let unused = piped(&["-E", "print(1);false and int('bad')"], data);
    assert!(unused.status.success());
    assert_eq!(unused.stdout, b"1\nfalse\n");
    assert!(unused.stderr.is_empty());
}

#[test]
fn short_help_stays_brief_and_long_help_has_examples() {
    for flag in ["-h", "--help"] {
        let out = run(&[flag]);
        assert!(out.status.success());
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(help.contains("--check"));
        assert_eq!(help.contains("Examples:"), flag == "--help");
    }
}
