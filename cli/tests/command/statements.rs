use super::{piped, run};
use test_case::test_case;

#[test_case("{ 1; 2 }", "2\n"; "value of a block")]
#[test_case("{ print(42); }", "42\n\n"; "block returns null")]
#[test_case("{ print(42); };", "42\n"; "discard block result")]
#[test_case("1 + 2", "3\n"; "value")]
#[test_case("1 + 2;", ""; "no value")]
#[test_case("null", "\n"; "null field")]
#[test_case("null; // 🧭\r\n", ""; "discarded null")]
#[test_case("print(42)", "42\n42\n"; "print and return")]
#[test_case("print(42);", "42\n"; "print only")]
#[test_case("print(42); null", "42\n\n"; "print and return a missing field")]
#[test_case("null | map(_,print(8) as @x); @x", "8\n8\n"; "callback argument runs even for missing input")]
#[test_case("[1,2,99] | map(x=>print(@x)) | take_until(x=>@x==2) | str()", "1\n2\n[1,2]\n"; "stop printing at the matching item")]
#[test_case("[1,2,99] | map(x=>print(@x)) as @values; @values | take_until(x=>@x==2) | str()", "1\n2\n99\n[1,2]\n"; "finish printing before binding the list")]
#[test_case("1 as @x; @x + 2;", ""; "terminated sequence")]
#[test_case("print('a;b'); 'c' // ;", "a;b\nc\n"; "literal and comment")]
fn once(source: &str, stdout: &str) {
    let out = run(&["-E", source]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, stdout.as_bytes());
    assert!(out.stderr.is_empty());
}

#[test_case("", "2\n"; "only statements")]
#[test_case("null", "2\n\n"; "explicit null")]
#[test_case("@x", "2\n1\n"; "read the binding")]
fn inline_and_file_scripts_share_statement_rules(tail: &str, stdout: &str) {
    let source = format!("1 as @x;\r\nprint(@x+1); // 🧭\r\n{tail} // ;");
    let file =
        std::env::temp_dir().join(format!("hxe-tail-{}-{tail}.hxe", std::process::id()));
    std::fs::write(&file, &source).unwrap();
    let path = file.to_str().unwrap();
    for args in [&["-E", source.as_str()][..], &["-F", path], &[path]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert_eq!(out.stdout, stdout.as_bytes(), "{args:?}");
        assert!(out.stderr.is_empty(), "{args:?}");
    }
    std::fs::remove_file(file).unwrap();
}

#[test_case(&["-H"], "v\n"; "named header")]
#[test_case(&["--header-hash1"], "# meta\nv\n"; "named header after comments")]
#[test_case(&["--header-hash"], "# meta\n"; "comment metadata")]
#[test_case(&["--header-lines", "1"], "meta\n"; "fixed metadata")]
fn no_result_suppresses_headers_even_with_no_data(args: &[&str], header: &str) {
    let mut args = args.to_vec();
    args.extend(["-E", "print(@1);"]);
    for (data, expected) in [("", ""), ("1\n2\n", "1\n2\n")] {
        let out = piped(&args, format!("{header}{data}").as_bytes());
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert_eq!(out.stdout, expected.as_bytes());
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn skip_null_still_runs_every_statement_and_commits_state() {
    let out = piped(
        &[
            "-HsE",
            "default(@__sum,0)+@v as @__sum; print(@__sum); eprint(@__index);",
        ],
        b"v\n2\n3\n",
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"2\n5\n");
    assert_eq!(out.stderr, b"1\n2\n");
}

#[test_case("-f", "filter")]
#[test_case("-a", "extend")]
#[test_case("-u", "mutate")]
fn mode_requires_a_result_before_any_side_effects(flag: &str, name: &str) {
    let script = "print(1) as @v;";
    for out in [
        run(&[flag, "-E", script]),
        run(&[flag, "-n", "v", "-r", "2", "-E", script]),
        run(&[flag, "-H", "-E", script, "stdin"]),
    ] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty());
        assert_eq!(
            out.stderr,
            format!("hxe: {name} requires a result. Remove the trailing semicolon\n")
                .as_bytes()
        );
    }
}

#[test]
fn static_checks_see_the_final_statement_without_running_it() {
    let out = run(&["-cE", "print(1);"]);
    assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty());
    let out = run(&["--inspect", "-E", "1 as @__x;"]);
    assert!(out.status.success() && out.stderr.is_empty());
    assert_eq!(out.stdout, b"session write @__x at bytes 5..9\n");
    let out = run(&["-fE", "print(1); abs();"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(out.stderr.starts_with(b"hxe: Arity at bytes 10..13"));
}

#[test]
fn script_file_keeps_print_separate_from_the_empty_result_file() {
    let dir =
        std::env::temp_dir().join(format!("hxe-statements-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let script = dir.join("script");
    let dest = dir.join("out");
    std::fs::write(&dest, b"old").unwrap();
    std::fs::write(&script, "print(1); int('bad');").unwrap();
    let args = ["-o", dest.to_str().unwrap(), script.to_str().unwrap()];
    let out = run(&args);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"1\n");
    assert!(out.stderr.starts_with(b"hxe: Type at bytes 10..13"));
    assert_eq!(std::fs::read(&dest).unwrap(), b"old");

    std::fs::write(&script, "print(1);\n").unwrap();
    let out = run(&["-F", args[2], "-o", args[1]]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"1\n");
    assert!(out.stderr.is_empty());
    assert_eq!(std::fs::read(&dest).unwrap(), b"");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn probability_in_inline_and_file_scripts() {
    let source = "[dist:normal_quantile(0.5,sd=2,mean=3),stat:median([1,null,3]),dist:uniform_sample(1,42)]";
    let file =
        std::env::temp_dir().join(format!("hxe-probability-{}.hxe", std::process::id()));
    std::fs::write(&file, source).unwrap();
    let path = file.to_str().unwrap();
    for args in [&["-E", source][..], &["-F", path], &[path]] {
        let out = piped(args, b"a\nb\n");
        if cfg!(feature = "probability") {
            assert!(out.status.success(), "{out:?}");
            assert_eq!(out.stdout, b"3\t2\t[0.08386297105988227]\n".repeat(2));
            assert!(out.stderr.is_empty());
        } else {
            assert_eq!(out.status.code(), Some(1));
            assert!(out.stdout.is_empty());
            assert!(
                String::from_utf8_lossy(&out.stderr)
                    .contains("UnknownName at bytes 1..21"),
                "{out:?}"
            );
        }
    }
    std::fs::remove_file(file).unwrap();
}
