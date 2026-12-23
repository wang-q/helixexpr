use super::{piped, run};
use std::fs;
use test_case::test_case;

#[test]
fn amount_checks_keep_each_field_and_continue_after_bad_rows() {
    let data = concat!(
        "002\t12\t3\t1\t4\t5\n",
        "001\t0\t\tbad\t9223372036854775808\t42\n",
        "003\t+0012\t-9223372036854775808\t-9223372036854775809\tNA\t1.5\n",
    );
    let columns = "[@1,@2,@3,@4,@5,@6]";
    let raw = format!("str({columns})");
    let inferred = piped(&["-E", &raw], data.as_bytes());
    assert_eq!(inferred.status.code(), Some(1), "{inferred:?}");
    assert_eq!(inferred.stdout, b"[2,12,3,1,4,5]\n");
    assert_eq!(
        inferred.stderr,
        b"hxe: stdin:2: Overflow at bytes 17..19 (Integer in input column 5 is outside the signed 64-bit range)\n"
    );

    let chapter = include_str!("../../../docs/examples/fields.md");
    let (_, task) = chapter.split_once("/#check-amounts)").unwrap();
    let (_, code) = task.split_once("```helixexpr\n").unwrap();
    let (parse, _) = code.split_once(" as @cents;\n").unwrap();
    let source = format!("{parse} as @cents; str([@1,map([@2,@3,@4,@5,@6],@cents)])");
    let mut args = Vec::new();
    for column in ["@1", "@2", "@3", "@4", "@5", "@6"] {
        args.extend(["--text-column", column]);
    }
    args.extend(["-E", &source]);
    let checked = piped(&args, data.as_bytes());
    assert!(
        checked.status.success() && checked.stderr.is_empty(),
        "{checked:?}"
    );
    assert_eq!(
        checked.stdout,
        concat!(
            "[\"002\",[[\"ok\",12],[\"ok\",3],[\"ok\",1],[\"ok\",4],[\"ok\",5]]]\n",
            "[\"001\",[[\"ok\",0],[\"missing\",null],[\"format\",null],[\"range\",null],[\"ok\",42]]]\n",
            "[\"003\",[[\"ok\",12],[\"ok\",-9223372036854775808],[\"range\",null],[\"missing\",null],[\"format\",null]]]\n",
        )
        .as_bytes()
    );
}

#[test_case("@id"; "column name")]
#[test_case("@1"; "physical position")]
fn text_and_inferred_values(selector: &str) {
    let out = run(&[
        "--text-column",
        selector,
        "-n",
        "id,n",
        "-r",
        " 001 ,30",
        "-r",
        "9223372036854775808,11",
        "-r",
        "1e3,2",
        "-r",
        "1.00,",
        "-r",
        ",0",
        "-E",
        "str([@id,@1,@n])",
    ]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        concat!(
            "[\"001\",\"001\",30]\n",
            "[\"9223372036854775808\",\"9223372036854775808\",11]\n",
            "[\"1e3\",\"1e3\",2]\n",
            "[\"1.00\",\"1.00\",null]\n",
            "[null,null,0]\n",
        )
        .as_bytes()
    );
}

#[test_case("@id", r#"["01","01",2]"#; "first matching name")]
#[test_case("@2", r#"[1,1,"02"]"#; "second duplicate by position")]
fn duplicate_headers(selector: &str, expected: &str) {
    let out = run(&[
        "--text-column",
        selector,
        "-n",
        "id,id",
        "-r",
        "01,02",
        "-E",
        "str([@id,@1,@2])",
    ]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{expected}\n").as_bytes());
}

#[test]
fn repeated_quoted_names_and_shadowing() {
    let out = run(&[
        "-n",
        "__index,01,unit cost,,编号",
        "-r",
        "01,02,03,04,05",
        "--text-column",
        r#"@"__index""#,
        "--text-column",
        "@'01'",
        "--text-column",
        r#"@"unit cost""#,
        "--text-column",
        r#"@"""#,
        "--text-column",
        "@编号",
        "--text-column",
        "@5",
        "-E",
        r#"7 as @编号; str([@__index,@"__index",@2,@3,@4,@5,@编号])"#,
    ]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, b"[1,\"01\",\"02\",\"03\",\"04\",\"05\",7]\n");
}

#[test_case("-sE", "@id", "0\n001\n"; "null is skipped")]
#[test_case("-aE", "@id", "\t2\t\n0\t3\t0\n001\t4\t001\n"; "null appends an empty field")]
#[test_case("-fE", "@id", "0\t3\n001\t4\n"; "string zero is truthy")]
#[test_case("-uE", r#"default(@id,"NA") as @id"#, "NA\t2\n0\t3\n001\t4\n"; "mutation")]
fn output_modes(mode: &str, source: &str, expected: &str) {
    let out = run(&[
        "--text-column",
        "@id",
        "-n",
        "id,n",
        "-r",
        ",2",
        "-r",
        "0,3",
        "-r",
        "001,4",
        mode,
        source,
    ]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test]
fn first_split_retains_tabs_lossy_utf8_and_the_whole_row() {
    let out = piped(
        &["--text-column", "@2", "-d", ",", "-E", "str([@0,@2])"],
        b"AA\tBB,001,30\nAA,BB\t001,30\n12,\xff03\n",
    );
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        concat!(
            "[\"AA\\tBB\\t001\\t30\",\"001\"]\n",
            "[\"AA\\tBB\\t001\\t30\",\"BB\\t001\"]\n",
            "[\"12\\t�03\",\"�03\"]\n"
        )
        .as_bytes()
    );
}

#[test_case(&["--header-hash1"], "#comment\nid\n001\t02\n", "out\n02\n"; "position beyond header")]
#[test_case(&["--header-hash"], "#comment\n001\t02\n", "#comment\n02\n"; "hash metadata")]
#[test_case(&["--header-lines","1"], "text\n001\t02\n", "text\n02\n"; "fixed metadata")]
#[test_case(&["-H"], "id\n", "out\n"; "no row for position check")]
#[test_case(&["-H"], "", ""; "empty file")]
fn positions_use_actual_width(flags: &[&str], data: &str, expected: &str) {
    let args = [flags, &["--text-column", "@2", "-E", "@2 as @out"]].concat();
    let out = piped(&args, data.as_bytes());
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test_case("@id"; "named field")]
#[test_case("@2"; "numbered field")]
fn short_row_fails_before_print_even_if_selector_is_unused(selector: &str) {
    let out = run(&[
        "--text-column",
        selector,
        "-n",
        "n,id",
        "-r",
        "1,01",
        "-r",
        "2",
        "-E",
        "print(@1)",
    ]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, b"1\n1\n");
    assert_eq!(out.stderr, b"hxe: <inline>:2: Missing text column @2\n");
}

#[test_case("-uE", "print(7); @2 as @x", "Missing mutation field"; "target before binding")]
#[test_case("-E", "print(7); @2", "Bounds at bytes 10..12"; "binding before position")]
#[test_case("-E", "print(7)", "Missing text column @3"; "position before print")]
fn short_row_validation_order(flag: &str, source: &str, error: &str) {
    let output = std::env::temp_dir().join(format!(
        "hxe-short-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&output, b"keep\n").unwrap();
    let out = run(&[
        "-n",
        "a,x",
        "-r",
        "1",
        "--text-column",
        "@3",
        flag,
        source,
        "-o",
        output.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("hxe: <inline>:1: {error}\n").as_bytes());
    assert_eq!(fs::read(&output).unwrap(), b"keep\n");
    fs::remove_file(output).unwrap();
}

#[test]
fn only_referenced_numeric_fields_can_overflow() {
    let args = ["-r", "01,9223372036854775808", "--text-column", "@1", "-E"];
    let out = run(&[&args[..], &["print(@1); if(true,1,@2)"]].concat());
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: <inline>:1: Overflow at bytes 21..23 (Integer in input column 2 is outside the signed 64-bit range)\n");
    let unused = run(&[&args[..], &["@1"]].concat());
    assert!(unused.status.success() && unused.stderr.is_empty());
    assert_eq!(unused.stdout, b"01\n");
}

#[test]
fn reorders_per_file_and_captures_the_previous_text_value() {
    let dir =
        std::env::temp_dir().join(format!("hxe-text-order-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let (a, b) = (dir.join("a"), dir.join("b"));
    fs::write(&a, "id\tprice\n001\t2\n").unwrap();
    fs::write(&b, "price\tid\n3\t002\n").unwrap();
    let script = dir.join("label.hxe");
    fs::write(&script, "if(@__index==1,()=>@id,@__f) as @__f; [@__f() as @old,@id as @new,@price+1 as @next]").unwrap();
    let paths = [
        script.to_str().unwrap(),
        a.to_str().unwrap(),
        b.to_str().unwrap(),
    ];
    let out = run(&["-Ha", "--text-column", "@id", paths[0], paths[1], paths[2]]);
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        b"id\tprice\told\tnew\tnext\n001\t2\t001\t001\t3\n002\t3\t001\t002\t4\n"
    );
    let out = run(&[
        "-Ha",
        "--text-column",
        "@1",
        "-F",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        out.stdout,
        b"id\tprice\told\tnew\tnext\n001\t2\t001\t001\t3\n"
    );
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("Type at bytes")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test_case("id\tprice\n"; "header only")]
#[test_case("id\tprice\n001\t30\n"; "header and data")]
fn reject_unknown_name_before_header_or_effects(data: &str) {
    let path = std::env::temp_dir().join(format!(
        "hxe-text-{}-{}",
        std::process::id(),
        data.len()
    ));
    fs::write(&path, b"original\n").unwrap();
    let args = ["-H", "--text-column", "@typo", "-E", "print(@id) as @out"];
    for out in [
        piped(&args, data.as_bytes()),
        piped(
            &[&args[..], &["-o", path.to_str().unwrap()]].concat(),
            data.as_bytes(),
        ),
    ] {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"hxe: stdin:1: Unknown text column \"typo\"\n");
        assert_eq!(fs::read(&path).unwrap(), b"original\n");
    }
    fs::remove_file(path).unwrap();
}

#[test_case("@0"; "row")]
#[test_case("@01"; "leading zero")]
#[test_case("@__file"; "session input")]
#[test_case("@1+1"; "calculation")]
#[test_case("(@id)"; "grouping")]
#[test_case("@id // comment"; "trailing comment")]
#[test_case("id"; "missing prefix")]
#[test_case("@18446744073709551616"; "index overflow")]
fn invalid_selector(selector: &str) {
    let out = run(&[
        "--text-column",
        selector,
        "-n",
        "id",
        "-r",
        "001",
        "-E",
        "print(1)",
    ]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("--text-column")
    );
}

#[test_case(&["-c"]; "static check")]
#[test_case(&[]; "no table")]
#[test_case(&["-r","1"]; "no inline names")]
#[test_case(&["--header-hash","stdin"]; "metadata only")]
fn invalid_input_mode(args: &[&str]) {
    let out = run(&[args, &["--text-column", "@id", "-E", "print(1)"]].concat());
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("--text-column")
    );
}

#[test]
fn a_later_header_error_keeps_the_written_rows() {
    let dir =
        std::env::temp_dir().join(format!("hxe-text-later-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let (input, output) = (dir.join("a"), dir.join("out"));
    fs::write(&input, b"id\n001\n").unwrap();
    let out = piped(
        &[
            "-H",
            "--text-column",
            "@id",
            "-E",
            "print(@id) as @label",
            input.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
        ],
        b"other\n002\n",
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, b"001\n");
    assert_eq!(out.stderr, b"hxe: stdin:1: Unknown text column \"id\"\n");
    assert_eq!(fs::read(&output).unwrap(), b"label\n001\n");
    assert_eq!(fs::read(&input).unwrap(), b"id\n001\n");
    fs::remove_dir_all(dir).unwrap();
}
