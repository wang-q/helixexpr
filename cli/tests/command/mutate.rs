use super::{piped, run};
use std::process::Command;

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
