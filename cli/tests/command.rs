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
    for args in [
        &[][..],
        &["-E"],
        &["-E", "1", "-F", "x"],
        &["--mode", "filter", "-E", "1"],
    ] {
        assert_eq!(run(args).status.code(), Some(2));
    }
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
    std::fs::remove_file(a).unwrap();
    std::fs::remove_file(b).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn stdin_keeps_unreferenced_bytes() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-d", ",", "--mode", "filter", "-E", "@2 > 5", "-"])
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
    assert_eq!(out.stdout, b"\xff\t007\n");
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
    assert_eq!(result.stdout, b"");
    assert_eq!(result.stderr, b"2\n");
    for args in [
        vec!["-E", "(", "-o", &o],
        vec!["-E", "@missing", &d, "-o", &o],
    ] {
        assert_eq!(run(&args).status.code(), Some(1));
        assert_eq!(std::fs::read(&output).unwrap(), b"1\n3\n");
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

macro_rules! expr_case {
 ($name:ident,$expr:literal,$expected:literal $(,$arg:literal)*)=>{
 #[test]
 fn $name(){
 let out=run(&["-E",$expr $(,$arg)*]);
 assert!(out.status.success(),"{out:?}");
 assert_eq!(out.stdout,$expected.as_bytes());
 }
 }
}
expr_case!(simple_arithmetic, "10 + 20", "30\n");
expr_case!(numeric_function, "abs(-5)", "5\n");
expr_case!(min_function, "min(10, 5, 3)", "3\n");
expr_case!(power_operator, "2 ** 10", "1024\n");
expr_case!(modulo_operator, "10 % 3", "1\n");
expr_case!(
    test_expr_with_colnames_and_row,
    "@price * @qty",
    "200\n",
    "--colnames",
    "price,qty",
    "--row",
    "100,2"
);
expr_case!(
    accumulator_sum,
    "default(@__sum, 0) + @value as @__sum",
    "10\n30\n60\n",
    "--colnames",
    "value",
    "--row",
    "10",
    "--row",
    "20",
    "--row",
    "30"
);
expr_case!(
    accumulator_product,
    "default(@__total, 1) * @value as @__total",
    "5\n15\n30\n",
    "--colnames",
    "value",
    "--row",
    "5",
    "--row",
    "3",
    "--row",
    "2"
);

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

#[cfg(target_os = "linux")]
#[test]
fn write_failure() {
    let out = run(&["-E", "1", "-o", "/dev/full"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stderr.is_empty());
}
