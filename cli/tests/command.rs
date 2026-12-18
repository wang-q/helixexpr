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
