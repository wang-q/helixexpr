use super::{piped, run};
use std::process::Command;
use test_case::test_case;

#[test_case(&["-HE", "missing()"], 1, "hxe: UnknownName at bytes 0..7"; "invalid script")]
#[test_case(&["--no-such-hxe-option"], 2, "--no-such-hxe-option"; "invalid option")]
fn early_diagnostic_survives_pending_input(args: &[&str], code: i32, message: &str) {
    let out = piped(args, &vec![b'x'; 2 * 1024 * 1024]);
    assert_eq!(out, run(&[args, &["stdin"]].concat()));
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(message),
        "{out:?}"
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

#[test_case::test_case("not is_null(@name) and not is_null(@pattern) and str:contains(@name,@pattern)", b"literal\tnull\tul\n"; "matching text")]
#[test_case::test_case("not is_null(@name) and not is_null(@pattern) and not str:contains(@name,@pattern)", b"another\tother\tul\n"; "nonmatching text")]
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

#[test_case::test_case("str:contains(@name,@pattern)", b"missing\t\tul\n", "0..12"; "missing text")]
#[test_case::test_case("str:contains(@name,@pattern)", b"missing\tnull\t\n", "0..12"; "missing pattern")]
#[test_case::test_case("not str:contains(@name,@pattern)", b"missing\t\tul\n", "4..16"; "negated match with missing text")]
#[test_case::test_case("not str:contains(@name,@pattern)", b"missing\tnull\t\n", "4..16"; "negated match with missing pattern")]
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
    let out = piped(&["-H", "-E", "str:split(@1,',') as @parts"], b"x\na\nb,c\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"parts\na\nb\tc\n");
    let out = piped(&["-E", "str:split(@1,',')"], b"a\nb,c\n");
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

fn gzip_member(data: &mut Vec<u8>, bytes: &[u8]) {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(data, flate2::Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap();
}

#[test]
fn compressed_members() {
    let path = std::env::temp_dir().join(format!("hxe-{}.tsv.gz", std::process::id()));
    let mut data = vec![];
    for bytes in [b"x\n12".as_slice(), b"3\n4\n"] {
        gzip_member(&mut data, bytes);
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

// Perl t/op/readline.t exercises reads across buffer boundaries and EOF.
// Split an actual input record where TsvReader refills its 64 KiB buffer.
#[test_case(1; "inside UTF8 scalar")]
#[test_case(4; "before trailing tab")]
#[test_case(6; "between CR and LF")]
fn long_record_across_a_read_boundary(cutoff: usize) {
    let prefix = "# metadata\r\nid\ttext\ttail\r\n007\t";
    let padding = 64 * 1024 - prefix.len() - cutoff;
    let data = format!("{prefix}{}🧭\t\r\n008\ta\0b\t", "a".repeat(padding));
    let path = std::env::temp_dir()
        .join(format!("hxe-record-{}-{cutoff}.tsv", std::process::id()));
    std::fs::write(&path, &data).unwrap();
    let out = run(&[
        "--header-hash1",
        "--text-column",
        "@id",
        "-E",
        "[@id as @code,str:len(@text) as @scalars,str:substr(@text,-1) as @last,\
          is_null(@tail) as @empty,@__index as @i]",
        path.to_str().unwrap(),
    ]);
    assert_eq!(std::fs::read(&path).unwrap(), data.as_bytes());
    std::fs::remove_file(path).unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty());
    let want = format!(
        "code\tscalars\tlast\tempty\ti\n007\t{}\t🧭\ttrue\t1\n008\t3\tb\ttrue\t2\n",
        padding + 1,
    );
    assert_eq!(out.stdout, want.as_bytes());
}

// Perl IO-Compress 107multi-gzip.t and 101truncate-gzip.t cover member
// boundaries and damaged trailers. Check record assembly and output lifetime.
#[test]
fn gzip_members_can_divide_a_header_scalar_and_a_record_terminator() {
    let path = std::env::temp_dir()
        .join(format!("hxe-utf8-members-{}.tsv.gz", std::process::id()));
    let mut data = vec![];
    for bytes in [
        &"名".as_bytes()[..1],
        &"名".as_bytes()[1..],
        b"\tcount\r",
        b"\n007\t",
        b"12\r",
        b"\n008\t13",
    ] {
        gzip_member(&mut data, bytes);
    }
    std::fs::write(&path, &data).unwrap();
    let out = run(&[
        "-HE",
        "[@名 as @id,@count as @n,@__index as @i]",
        "--text-column",
        "@名",
        path.to_str().unwrap(),
    ]);
    assert_eq!(std::fs::read(&path).unwrap(), data);
    std::fs::remove_file(path).unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, b"id\tn\ti\n007\t12\t1\n008\t13\t2\n");
}

#[test_case(false,false; "truncated first trailer")]
#[test_case(true,false; "bad CRC in first member")]
#[test_case(false,true; "truncated second trailer")]
#[test_case(true,true; "bad CRC in second member")]
fn gzip_read_failure_preserves_only_committed_output(bad_crc: bool, later: bool) {
    let dir = std::env::temp_dir().join(format!(
        "hxe-gzip-failure-{}-{bad_crc}-{later}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("data.tsv.gz");
    let result = dir.join("out.tsv");
    let mut data = vec![];
    if later {
        gzip_member(&mut data, b"007\r\n");
    }
    // No LF before the bad trailer. This incomplete record cannot be emitted.
    gzip_member(&mut data, b"008");
    if bad_crc {
        let crc = data.len() - 8;
        data[crc] ^= 1;
    } else {
        data.pop();
    }
    std::fs::write(&path, &data).unwrap();
    std::fs::write(&result, b"existing\n").unwrap();
    let file = path.to_str().unwrap();
    let out = run(&[
        "-aE",
        "print(@1); @1 as @index",
        file,
        "-o",
        result.to_str().unwrap(),
    ]);
    let contents = std::fs::read(&result).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), data);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let line = if later { 2 } else { 1 };
    let error = String::from_utf8(out.stderr).unwrap();
    assert!(
        error.starts_with(&format!("hxe: {file}:{line}: ")),
        "{error}"
    );
    if bad_crc {
        assert!(error.contains("matching checksum"), "{error}");
    }
    if later {
        assert_eq!(out.stdout, b"7\n");
        assert_eq!(contents, b"007\t7\n");
    } else {
        assert!(out.stdout.is_empty());
        assert_eq!(contents, b"existing\n");
    }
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

// Perl t/io/argv.t alternates files with the standard input and opens
// the same path twice. hxe also has to rebind names on every change.
#[test]
fn repeated_file_reopens_but_explicit_stdin_does_not_replay() {
    let path =
        std::env::temp_dir().join(format!("hxe-repeat-{}.tsv", std::process::id()));
    let data = b"id\tqty\r\n007\t2";
    std::fs::write(&path, data).unwrap();
    let file = path.to_str().unwrap();
    let script = "default(@__sum,0)+@qty as @__sum; \
        [@id as @code,@__index as @i,@__sum as @sum,@__file as @source]";
    // piped appends a second stdin after the final file.
    let out = piped(
        &["-HaE", script, "--text-column", "@id", file, "stdin", file],
        b"qty\tid\n3\t008\n5\t009\n",
    );
    assert_eq!(std::fs::read(&path).unwrap(), data);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    let expected = format!(
        "id\tqty\tcode\ti\tsum\tsource\n\
        007\t2\t007\t1\t2\t{file}\n\
        008\t3\t008\t2\t5\tstdin\n\
        009\t5\t009\t3\t10\tstdin\n\
        007\t2\t007\t4\t12\t{file}\n"
    );
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test_case("-E", "[@1,@0,@3]", "01\t01\t中\t\t\n�\t�\t�\t\t\n"; "project")]
#[test_case("-fE", "true", "01\t中\t\n�\t�\t\n"; "filter")]
#[test_case("-aE", "[@1,@0]", "01\t中\t\t01\t01\t中\t\n�\t�\t\t�\t�\t�\t\n"; "extend")]
fn whole_row_and_retained_fields_agree_on_lossy_decoding(
    flag: &str,
    source: &str,
    expected: &str,
) {
    for delimiter in ["\t", ","] {
        let data = b"01\t\xe4\xb8\xad\t\r\n\xe4\xb8\t\xad\t\n".map(|b| {
            if b == b'\t' {
                delimiter.as_bytes()[0]
            } else {
                b
            }
        });
        let out = piped(
            &["-d", delimiter, "--text-column", "@1", flag, source],
            &data,
        );
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(out.stdout, expected.as_bytes());
    }
}

#[test]
fn retained_tabs_separate_incomplete_utf8_sequences_in_both_copies() {
    // No leading byte may absorb a continuation byte from the next field.
    // Include valid continuations, overlong forms and surrogate encodings.
    let mut data = Vec::new();
    for lead in 0xc0..=0xff {
        for tail in [0x80, 0x90, 0x9f, 0xa0, 0xbf] {
            data.extend_from_slice(&[lead, b'\t', tail, b'\t', lead, tail, b'\t']);
            data.extend_from_slice(&[lead, tail, 0x80, b'\t', 0x80, b'\t']);
        }
    }
    let decoded = data
        .split(|&b| b == b'\t')
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join("\t");
    data.extend_from_slice(b"\r\n");
    let out = piped(&["-aE", "@0"], &data);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{decoded}\t{decoded}\n").as_bytes());
}

#[test]
fn sparse_projection_rebinds_and_commits_even_on_dropped_rows() {
    let wide = "x\t".repeat(1022);
    let data = format!("1\t{wide}01\n2\t\n3\t{wide}003\n4\t\n");
    let out = piped(
        &["-fE", "default(@__total,0)+@1 as @__total; @__total==6"],
        data.as_bytes(),
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("3\t{wide}003\n").as_bytes());
}

#[test]
fn retained_tsv_can_cross_the_write_buffer_without_losing_empty_fields() {
    let prefix = "中".repeat(23_000);
    let data = format!("{prefix}\t\t\n\n");
    let out = piped(&["-aE", "@__index"], data.as_bytes());
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{prefix}\t\t\t1\n\t2\n").as_bytes());
}
