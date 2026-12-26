use super::{piped, run};
use std::process::Command;

#[test]
fn replacement_expands_top_level_arrays() {
    for (expr, expected) in [("null as @x", "\n"), ("[1,2] as @x", "1\t2\n")] {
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
#[test_case::test_case("{ 2 as @id }", "Expected final as @column binding"; "block-local name")]
#[test_case::test_case("{ [1] } as [@id]", "Expected final as @column binding"; "outer list binding")]
fn mutate_checks_calls_before_the_final_binding(source: &str, message: &str) {
    let args = ["-uE", source];
    for out in [
        run(&args),
        run(&["-uE", source, "-n", "x", "-r", "1"]),
        piped(&args, b""),
        run(&["-HuE", source, "docs/data/diamonds-example.tsv"]),
    ] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert_eq!(out.stderr, format!("hxe: {message}\n").as_bytes());
    }
}

#[test_case::test_case(&["-HuE"], b"", "Missing header for mutation target"; "empty named input")]
#[test_case::test_case(&["-uE"], b"", "Missing header for mutation target"; "empty headerless input")]
#[test_case::test_case(&["-uE"], b"a\n", "stdin:1: Unknown mutation target"; "no header")]
#[test_case::test_case(&["-HuE"], b"y\n", "stdin:1: Unknown mutation target"; "header only")]
#[test_case::test_case(&["-HuE"], b"y\n1\n", "stdin:1: Unknown mutation target"; "header with data")]
#[test_case::test_case(&["--header-hash1","-uE"], b"\n#one\ny\n1\n", "stdin:3: Unknown mutation target"; "after comments")]
#[test_case::test_case(&["--header-hash1","-uE"], b"#one\n", "Missing header for mutation target"; "comments only")]
fn invalid_target_precedes_header_and_print(flags: &[&str], data: &[u8], error: &str) {
    let path = std::env::temp_dir().join(format!(
        "hxe-mutation-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, "keep\n").unwrap();
    let args = [flags, &["print(1) as @x"]].concat();
    let stdout = piped(&args, data);
    let file = piped(&[&args[..], &["-o", path.to_str().unwrap()]].concat(), data);
    assert_eq!(stdout, file);
    assert_eq!(stdout.status.code(), Some(1));
    assert!(stdout.stdout.is_empty(), "{stdout:?}");
    assert_eq!(stdout.stderr, format!("hxe: {error}\n").as_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), b"keep\n");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn matching_header_without_rows_is_written_once() {
    let path =
        std::env::temp_dir().join(format!("hxe-matching-header-{}", std::process::id()));
    std::fs::write(&path, "keep\n").unwrap();
    let args = ["-HuE", "print(1) as @x"];
    let out = piped(&args, b"x\n");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"x\n");
    let file = piped(
        &[&args[..], &["-o", path.to_str().unwrap()]].concat(),
        b"x\n",
    );
    assert!(file.status.success() && file.stderr.is_empty(), "{file:?}");
    assert!(file.stdout.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), out.stdout);
    std::fs::remove_file(path).unwrap();
}

#[test_case::test_case(&["-r","a"], "Unknown mutation target"; "no inline names")]
#[test_case::test_case(&["-n","y","-r","a"], "Unknown mutation target"; "unknown inline name")]
#[test_case::test_case(&["-n","a,x","-r","1"], "Missing mutation field"; "short inline row")]
fn invalid_inline_target_precedes_print(input: &[&str], error: &str) {
    let out = run(&[input, &["-uE", "print(8) as @x"]].concat());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("hxe: <inline>:1: {error}\n").as_bytes());
}

#[test]
fn an_empty_target_can_be_replaced_but_a_later_missing_field_stops_before_print() {
    let script = "print(@a) as @x";
    let inline = run(&["-uE", script, "-n", "a,x", "-r", "1,", "-r", "2"]);
    assert_eq!(inline.status.code(), Some(1), "{inline:?}");
    assert_eq!(inline.stdout, b"1\n1\t1\n");
    assert_eq!(inline.stderr, b"hxe: <inline>:2: Missing mutation field\n");
    let file = piped(&["--line-buffered", "-HuE", script], b"a\tx\n1\t\n2\n");
    assert_eq!(file.status.code(), Some(1), "{file:?}");
    assert_eq!(file.stdout, b"a\tx\n1\n1\t1\n");
    assert_eq!(file.stderr, b"hxe: stdin:3: Missing mutation field\n");
}

#[test_case::test_case("z\ty\n3\t4\n","b:1: Incompatible header"; "incompatible")]
#[test_case::test_case("y\tx\n3\n","b:2: Missing mutation field"; "short reordered row")]
fn mutation_error_order(second: &str, error: &str) {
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
        assert_eq!(out.stderr, format!("hxe: {error}\n").as_bytes(), "{out:?}");
        if file {
            assert_eq!(std::fs::read_to_string(dir.join("out")).unwrap(), first);
            assert_eq!(out.stdout, b"1\n");
        } else {
            assert_eq!(out.stdout, format!("1\n{first}").as_bytes());
        }
        assert_eq!(std::fs::read_to_string(dir.join("a")).unwrap(), first);
        assert_eq!(std::fs::read_to_string(dir.join("b")).unwrap(), second);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test_case::test_case("[print(1)] as [@row]"; "one element")]
#[test_case::test_case("[print(1),2] as [@row,@qty]"; "two elements")]
fn list_bindings_do_not_select_a_column(source: &str) {
    let out = piped(&["-HuE", source], b"row\tqty\n1\t2\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Expected final as @column binding\n");
}

#[test]
fn a_single_outer_name_can_replace_a_column_with_multiple_fields() {
    let out = piped(
        &["-HuE", "(str:split(@row,',') as [@a,@b]) as @row"],
        b"row\tz\n1,2\t3\n",
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"row\tz\n1\t2\t3\n");
}

#[test]
fn a_binding_outside_the_block_can_replace_a_column() {
    let out = piped(&["-HuE", "{ 2 } as @id"], b"id\tv\n12\t3\n");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"id\tv\n2\t3\n");
}
