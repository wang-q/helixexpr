use super::{piped, run};
use std::process::Command;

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
fn help_and_inline_delimiter() {
    assert_eq!(
        run(&["--row", "1;2", "-d", ";", "-E", "@1"]).stdout,
        b"1;2\n"
    );
    let result = run(&["--help-expr"]);
    assert!(result.status.success());
    let help = String::from_utf8(result.stdout).unwrap();
    assert!(!help.contains("{x:1}"));
    assert!(!help.contains("eq ne lt le gt ge"));
    for name in ["str:eq", "str:ne", "str:lt", "str:le", "str:gt", "str:ge"] {
        assert!(help.contains(name), "{name}");
    }
    assert!(help.contains(r#"str:lt("10","2")"#));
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
    for source in ["(x=>@x) as @__f; @__f()", "str:regex_match('x','[')"] {
        let out = run(&["-cE", source]);
        assert!(out.status.success(), "{out:?}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty());
    }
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

#[test_case::test_case(&["-E","str([@__index,@__file])"],"[null,null]\n"; "empty globals")]
#[test_case::test_case(&["-E","@1","-F","missing","-r","a","-n","x,y","missing.tsv"],"a\n"; "precedence")]
#[test_case::test_case(&["-mf","-E","true"],"\n"; "empty filter")]
#[test_case::test_case(&["-mu","-E","1 as @x"],"1\n"; "empty mutate")]
#[test_case::test_case(&["-ms","-E","null"],""; "skip null")]
fn tva_options(args: &[&str], expected: &str) {
    let out = run(args);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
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
fn short_help_stays_brief_and_long_help_has_examples() {
    for flag in ["-h", "--help"] {
        let out = run(&[flag]);
        assert!(out.status.success());
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(help.contains("--check"));
        assert_eq!(help.contains("Examples:"), flag == "--help");
    }
}

#[test_case::test_case(&["stdin"]; "positional stdin")]
#[test_case::test_case(&["-"]; "positional dash")]
#[test_case::test_case(&["-F","stdin"]; "file stdin")]
#[test_case::test_case(&["-F","-"]; "file dash")]
#[test_case::test_case(&["-E","print(1)","-F","stdin"]; "unused script still reserves stdin")]
#[test_case::test_case(&["-F","-","-E","print(1)"]; "unused script still reserves dash")]
fn stream_names_cannot_be_script_paths(args: &[&str]) {
    let out = run(args);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Expected a script file, not stdin\n");
}
