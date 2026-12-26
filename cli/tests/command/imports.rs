use super::{piped, run};
use std::{fs, path::PathBuf};

struct Directory(PathBuf);
impl Directory {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("hxe-imports-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn root(&self) -> &str {
        self.0.to_str().unwrap()
    }
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const CODE: &str = "import('lib') as @f; @f(@x) as @result";
#[test]
fn no_evaluation_during_inspection_or_without_records() {
    let d = Directory::new("check");
    d.write("lib", "print('init'); x=>@x*2");
    for flag in ["-c", "--inspect"] {
        let out = run(&["--imports", d.root(), flag, "-E", CODE]);
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty());
        assert!(!out.stdout.starts_with(b"init"));
    }
    for input in [&b""[..], b"x\n"] {
        let out = piped(
            &["--imports", d.root(), "--line-buffered", "-HE", CODE],
            input,
        );
        assert!(out.status.success(), "{out:?}");
        assert!(!out.stdout.windows(4).any(|w| w == b"init"));
    }
    let out = piped(
        &["--imports", d.root(), "--line-buffered", "-HE", CODE],
        b"x\n3\n7\n",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"result\ninit\n6\n14\n");
    assert_eq!(out.stderr, b"");
}
#[test]
fn once_uses_empty_row_and_joint_budget() {
    let d = Directory::new("once");
    d.write("lib", "str:len(fmt('%(:600000)',0))");
    let out = run(&[
        "--imports",
        d.root(),
        "-E",
        "import('lib') as @a; [str:len(@0),@a]",
    ]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"0\t600000\n");
    let out = run(&[
        "--imports",
        d.root(),
        "-E",
        "import('lib') as @a; str:len(fmt('%(:600000)',0))",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Limit at bytes 29..32"),
        "{out:?}"
    );
}
#[test]
fn transitive_files_are_protected_even_if_unused() {
    let d = Directory::new("files");
    fs::create_dir(d.0.join("sub")).unwrap();
    let entry = d.write("main", "import('sub/a') as @a; 1");
    d.write("sub/a", "import('../lib') as @b; @b");
    let lib = d.write("lib", "print(42)");
    let alias = d.0.join("alias");
    fs::hard_link(&lib, &alias).unwrap();
    let paths = vec![lib.clone(), alias];
    #[cfg(unix)]
    let paths = {
        let mut paths = paths;
        let link = d.0.join("link");
        std::os::unix::fs::symlink(&lib, &link).unwrap();
        paths.push(link);
        paths
    };
    for path in paths {
        let out = run(&[
            "--imports",
            d.root(),
            "-F",
            entry.to_str().unwrap(),
            "-o",
            path.to_str().unwrap(),
        ]);
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("conflicts with input"),
            "{out:?}"
        );
        assert_eq!(fs::read(&lib).unwrap(), b"print(42)");
    }
    for value in [2, 3] {
        d.write("lib", &format!("print({value})"));
        let out = run(&["--imports", d.root(), "-F", entry.to_str().unwrap()]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, format!("{value}\n1\n").as_bytes());
    }
}

#[test]
fn rebind_keeps_functions_and_rechecks_unused_aliases() {
    let d = Directory::new("rows");
    d.write("lib", "print('begin'); x=>@x*3");
    let a = d.write("a", "x\ty\n2\t4\n");
    let b = d.write("b", "y\tx\n3\t5\n");
    let c = d.write("c", "f\tx\n");
    let out = run(&[
        "--imports",
        d.root(),
        "--line-buffered",
        "-HE",
        CODE,
        a.to_str().unwrap(),
        b.to_str().unwrap(),
        c.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(out.stdout, b"result\nbegin\n6\n15\n");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Duplicate at bytes 17..19"),
        "{out:?}"
    );
    let out = run(&[
        "--imports",
        d.root(),
        "--inspect",
        "-n",
        "f",
        "-E",
        "import('lib') as @f; 1",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}

#[test]
fn check_paths_before_reading_or_initializing() {
    let d = Directory::new("bounds");
    let inner = d.0.join("inner");
    fs::create_dir(&inner).unwrap();
    let root = inner.to_str().unwrap();
    let outside = d.write("outer", "print(1); 1");
    d.write("inner/lib", "print(2); 1");
    let check = |mode, code| {
        let out = run(&["--imports", root, mode, code]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty());
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(check("-F", outside.to_str().unwrap()).contains("Expected a file under"));
    assert!(
        check("-E", "import('../outer') as @x; 1").contains("Expected a file under")
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, inner.join("link")).unwrap();
        assert!(
            check("-E", "import('link') as @x; 1").contains("Expected a file under")
        );
    }
    assert!(check("-E", "import('lib') as @x; (").contains("Syntax"));
    d.write("inner/lib", "1;");
    assert!(
        check("-E", "import('lib') as @x; 1")
            .contains("imported from <expression> at bytes 7..12")
    );
    d.write("inner/lib", "x=>int(@x)");
    let error = check("-E", "import('lib') as @x; @x('bad')");
    assert!(error.contains("lib: Type at bytes"), "{error}");
    assert!(error.contains("called from <expression>"), "{error}");
}

#[test]
fn field_path_example_preserves_positions_and_collects_present_fields() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/library");
    let entry = dir.join("locations.hxe");
    let out = run(&["--imports", dir.to_str().unwrap(), entry.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stderr, b"");
    assert_eq!(
        out.stdout,
        "[[[],[],[null],[\"上海\"],[\"\"]],[null,\"上海\",\"\"],[[121,31],[]]]\n"
            .as_bytes()
    );
}
