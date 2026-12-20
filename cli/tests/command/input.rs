use super::{piped, run};
use std::process::Command;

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

#[test_case::test_case("not is_null(@name) and not is_null(@pattern) and contains(@name,@pattern)", b"literal\tnull\tul\n"; "matching text")]
#[test_case::test_case("not is_null(@name) and not is_null(@pattern) and not contains(@name,@pattern)", b"another\tother\tul\n"; "nonmatching text")]
fn filter_guards_missing_text(source: &str, kept: &[u8]) {
    let out = piped(
        &["-HfE", source],
        b"id\tname\tpattern\nmissing_text\t\tul\nliteral\tnull\tul\nmissing_pattern\tnull\t\nanother\tother\tul\n",
    );
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        [b"id\tname\tpattern\n".as_slice(), kept].concat()
    );
}

#[test_case::test_case("contains(@name,@pattern)", b"missing\t\tul\n", "0..8"; "missing text")]
#[test_case::test_case("contains(@name,@pattern)", b"missing\tnull\t\n", "0..8"; "missing pattern")]
#[test_case::test_case("not contains(@name,@pattern)", b"missing\t\tul\n", "4..12"; "negated match with missing text")]
#[test_case::test_case("not contains(@name,@pattern)", b"missing\tnull\t\n", "4..12"; "negated match with missing pattern")]
fn filter_reports_missing_text(source: &str, missing: &[u8], span: &str) {
    let header = b"id\tname\tpattern\n";
    let previous: &[u8] = if source.starts_with("not ") {
        b"another\tother\tul\n"
    } else {
        b"literal\tnull\tul\n"
    };
    let out = piped(
        &["-HfE", source],
        &[header.as_slice(), previous, missing, previous].concat(),
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, [header.as_slice(), previous].concat());
    assert_eq!(
        out.stderr,
        format!("hxe: stdin:3: Type at bytes {span}\n").as_bytes()
    );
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

#[test_case::test_case(&["-E","@0"], b"a\tb\nc\n", b"a\tb\nc\n" ; "whole rows")]
#[test_case::test_case(&["-HaE","@x"], b"x\tx\na\tb\n", b"x\tx\tx\na\tb\ta\n" ; "duplicate labels")]
#[test_case::test_case(&["-HE","[]"], b"x\na\n", b"\n[]\n" ; "empty labels")]
#[test_case::test_case(&["-ma","-E","''"], b"a\n", b"a\t\n" ; "empty extension")]
#[test_case::test_case(&["--line-buffered","-me","-E","@1"], b"\xff\n", b"\xef\xbf\xbd\n" ; "lossy field")]
#[test_case::test_case(&["-HE","@2"], b"x\na\tb\n", b"@2\nb\n" ; "extra column")]
#[test_case::test_case(&["-E","default(@__sum,0)+@1 as @__sum"], b"1\n2\tx\n3\n", b"1\n3\n6\n" ; "resize keeps state")]
fn tva_rows(args: &[&str], data: &[u8], expected: &[u8]) {
    let out = piped(args, data);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, expected);
}

#[test_case::test_case("\n",b"a\nb\n",b"1\ta\tb\t\n"; "LF fields")]
#[test_case::test_case("\r",b"a\rb\r\nc\rd",b"1\ta\tb\t\n2\tc\td\n"; "CR fields")]
#[test_case::test_case("\n",b"",b""; "empty input")]
fn line_break_delimiters(delim: &str, input: &[u8], want: &[u8]) {
    let out = piped(&["-d", delim, "-E", "[@__index,@0]"], input);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, want);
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
fn referenced_field_conversion_precedes_short_circuit() {
    let data = b"9223372036854775808\n";
    let out = piped(&["-E", "print(1);false and @1"], data);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: stdin:1: Overflow at bytes 19..21 (Integer in input column 1 is outside the signed 64-bit range)\n");
    let unused = piped(&["-E", "print(1);false and int('bad')"], data);
    assert!(unused.status.success());
    assert_eq!(unused.stdout, b"1\nfalse\n");
    assert!(unused.stderr.is_empty());
}
