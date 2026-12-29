//! Run the printed hxe transcripts directly, without a shell or a TVA checkout.
mod common;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use test_case::test_case;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

// Keep a separately runnable test for each chapter and check for omissions.
macro_rules! transcript_pages {
    ($($page:literal),+ $(,)?) => {
        const PAGES: &[&str] = &[$($page),+];

        $(#[test_case($page)])+
        fn transcripts(page: &str) {
            if cfg!(feature = "probability")
                || !matches!(page, "functions/probability" | "functions/statistics")
            {
                run_transcripts(page);
            }
        }
    };
}

transcript_pages!(
    "spec/syntax",
    "spec/values",
    "spec/operators",
    "spec/evaluation",
    "spec/functions",
    "spec/rows",
    "spec/troubleshooting",
    "functions/numbers",
    "functions/probability",
    "functions/statistics",
    "functions/text",
    "functions/regex",
    "functions/datetime",
    "functions/sequences",
    "functions/collections",
    "functions/higher-order",
    "functions/fmt",
    "functions/environment",
    "examples/positions",
    "examples/fields",
    "examples/totals",
    "examples/grouping",
    "examples/files",
    "examples/flights",
    "examples/text-and-groups",
    "examples/conditionals-and-output",
    "examples/stepwise-algorithms",
    "cli/README",
    "cli/options",
    "cli/input",
    "cli/output",
    "design/README",
    "design/comparison",
    "design/libraries",
    "design/list-conversion",
);

#[test]
fn every_console_chapter_has_a_test() {
    let docs = Path::new(ROOT).join("docs");
    let mut pending = vec![docs.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md")
                && std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("\n```console\n")
            {
                let page = path.strip_prefix(&docs).unwrap().with_extension("");
                assert!(
                    PAGES.iter().any(|name| Path::new(name) == page),
                    "Add {} to transcript_pages!",
                    path.display()
                );
            }
        }
    }
}

fn transcript_command(line: &str) -> Command {
    // Only the expression is quoted. Flags and file names on either
    // side are literal arguments separated by whitespace.
    let (flags, rest) = line.split_once('\'').expect("expected 'expression'");
    let (source, files) = rest.split_once('\'').expect("unclosed expression");
    assert!(flags.ends_with("E ") && !files.contains('\''), "{line}");
    let mut command = Command::new(env!("CARGO_BIN_EXE_hxe"));
    command
        .current_dir(ROOT)
        .args(flags.split_ascii_whitespace())
        .arg(source)
        .args(files.split_ascii_whitespace());
    command
}

#[test]
fn readme_filters_tsv_from_stdin() {
    use std::io::{Write, pipe};
    let readme = include_str!("../../README.md");
    let input = "sample\tdepth\na\t3\nb\t7\n";
    let expected = "sample\tdepth\nb\t7\n";
    let prefix = format!("printf '{}' |\n", input.escape_default());
    let (_, example) = readme.split_once(&prefix).expect("missing TSV pipeline");
    let (line, rest) = example.split_once('\n').unwrap();
    let (comments, _) = rest.split_once("\n```").unwrap();
    assert_eq!(
        comments,
        format!(
            "# {}",
            expected.trim_end_matches('\n').replace('\n', "\n# ")
        )
    );

    let (reader, mut writer) = pipe().unwrap();
    writer.write_all(input.as_bytes()).unwrap();
    drop(writer);
    let out = transcript_command(line.trim().strip_prefix("hxe ").unwrap())
        .stdin(reader)
        .output()
        .unwrap();
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, expected.as_bytes());
}

fn run_transcripts(page: &str) {
    let book = std::fs::read_to_string(Path::new(ROOT).join(format!("docs/{page}.md")))
        .unwrap();
    let mut count = 0;
    for block in book.split("\n```console\n").skip(1) {
        let (text, _) = block.split_once("\n```").expect("unclosed console block");
        for example in text
            .strip_prefix("$ hxe ")
            .expect("expected $ hxe")
            .split("\n$ hxe ")
        {
            let (line, expected) =
                example.split_once('\n').expect("missing example output");
            let out = transcript_command(line).output().unwrap();
            // A final hxe diagnostic goes to stderr, independently of stdout buffering.
            let expected = format!("{expected}\n");
            let (stdout, stderr) = match expected.lines().last() {
                Some(line) if line.starts_with("hxe: ") => {
                    expected.split_at(expected.len() - line.len() - 1)
                }
                _ => (expected.as_str(), ""),
            };
            let code = i32::from(!stderr.is_empty());
            assert_eq!(out.status.code(), Some(code), "{page}: {line}: {out:?}");
            assert_eq!(
                String::from_utf8(out.stdout).unwrap(),
                stdout,
                "{page}: {line}"
            );
            assert_eq!(
                String::from_utf8(out.stderr).unwrap(),
                stderr,
                "{page}: {line}"
            );
            count += 1;
        }
    }
    assert!(count > 0, "{page}: no CLI examples");
}

#[test]
fn position_script_uses_the_same_source_for_demo_rows_and_tsv() {
    let chapter = include_str!("../../docs/examples/positions.md");
    let (_, task) = chapter.split_once("/#distance-script)").unwrap();
    let (_, code) = task.split_once("```helixexpr\n").unwrap();
    let (source, _) = code.split_once("\n```").unwrap();
    let temp = std::env::temp_dir().join(format!("hxe-tutorial-{}", std::process::id()));
    std::fs::create_dir(&temp).unwrap();
    let script = temp.join("distance.hxe");
    std::fs::write(&script, source).unwrap();
    let run = |args: &[&str], data: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
            .current_dir(ROOT)
            .args(args)
            .arg(&script)
            .args(data)
            .output()
            .unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(run(&["-c"], &[]), "");
    assert_eq!(
        run(&["-n", "value", "-r", "180000003", "-r", "NA"], &[]),
        "3\n\n"
    );
    let (_, table) = task.split_once("```tsv\n").unwrap();
    let (expected, _) = table.split_once("```").unwrap();
    assert_eq!(run(&["-Hs"], &["docs/data/positions.tsv"]), expected);
    assert_eq!(
        run(&["-Ha"], &["docs/data/positions.tsv"]),
        "id\tvalue\tdistance\nA\t180000000\t\nB\t180000003\t3\nC\tNA\t\nD\t180000010\t10\n"
    );
    std::fs::remove_file(script).unwrap();
    std::fs::remove_dir(temp).unwrap();
}

#[test]
fn fizzbuzz_chapter_writes_one_value_per_line() {
    let chapter = include_str!("../../docs/examples/conditionals-and-output.md");
    let (_, task) = chapter.split_once("### [FizzBuzz]").unwrap();
    let (_, code) = task.split_once("```helixexpr\n").unwrap();
    let (source, _) = code.split_once("\n```").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(["-E", source])
        .output()
        .unwrap();
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    let mut expected = String::new();
    for n in 1..=100 {
        if n % 3 == 0 {
            expected.push_str("Fizz");
        }
        if n % 5 == 0 {
            expected.push_str("Buzz");
        }
        if n % 3 != 0 && n % 5 != 0 {
            expected.push_str(&n.to_string());
        }
        expected.push('\n');
    }
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test]
fn cli_option_index_matches_help() {
    let (help, _) = common::run(&["-h"]);
    let options = help
        .lines()
        .flat_map(|line| {
            line.split_ascii_whitespace()
                .take_while(|word| word.starts_with('-'))
        })
        .map(|word| word.trim_end_matches(','))
        .collect::<BTreeSet<_>>();
    let index = include_str!("../../docs/cli/options.md")
        .split_once("\n## 按参数查用法\n")
        .expect("missing CLI option index")
        .1
        .split("\n## ")
        .next()
        .unwrap();
    let documented = index
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| word.starts_with('-'))
        .collect::<BTreeSet<_>>();
    assert_eq!(documented, options);
}
