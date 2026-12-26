use super::{piped, run};
use std::process::Command;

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
    assert_eq!(failed.stderr, b"hxe: stdin:1: Type at bytes 0..3 (Cannot convert the text argument to an integer)\n");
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
    assert_eq!(partial.stderr, b"hxe: stdin:2: Type at bytes 0..3 (Cannot convert the text argument to an integer)\n");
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
        ("", vec!["-E", "[range(0,200000)]"]),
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

#[test_case::test_case(&["-F"]; "script superseded by expression")]
#[test_case::test_case(&["-r", "1"]; "file superseded by inline row")]
fn protected_path_conflict_precedes_syntax_error(flags: &[&str]) {
    let file = std::env::temp_dir().join(format!(
        "hxe-conflict-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, b"keep\n").unwrap();
    let path = file.to_str().unwrap();
    let out = run(&[&["-E", "("], flags, &[path, "-o", path]].concat());
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"hxe: Output conflicts with input\n");
    assert_eq!(std::fs::read(&file).unwrap(), b"keep\n");
    std::fs::remove_file(file).unwrap();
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
fn invalid_mutation_neither_creates_nor_overwrites_the_result_file() {
    let path = std::env::temp_dir()
        .join(format!("hxe-invalid-mutation-{}", std::process::id()));
    for data in ["y\n1\n", "y\n"] {
        let args = ["-HuE", "print(1) as @x", "-o", path.to_str().unwrap()];
        let out = piped(&args, data.as_bytes());
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"hxe: stdin:1: Unknown mutation target\n");
        assert!(!path.exists());
        std::fs::write(&path, "keep\n").unwrap();
        assert_eq!(piped(&args, data.as_bytes()), out);
        assert_eq!(std::fs::read(&path).unwrap(), b"keep\n");
        std::fs::remove_file(&path).unwrap();
    }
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
