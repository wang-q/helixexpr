//! Run the printed hxe transcripts directly, without a shell or a TVA checkout.
use std::path::Path;
use std::process::Command;
use test_case::test_case;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

#[test_case("LANGUAGE")]
#[test_case("COMPARISON")]
#[test_case("CLI")]
#[test_case("cli/input")]
#[test_case("cli/output")]
#[test_case("expr/literals")]
#[test_case("expr/variables")]
#[test_case("expr/operators")]
#[test_case("expr/functions")]
#[test_case("expr/text")]
#[test_case("expr/collections")]
#[test_case("expr/fmt")]
#[test_case("expr/syntax")]
#[test_case("expr/rosetta")]
fn transcripts(page: &str) {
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
            // Only the expression is quoted. Flags and file names on either
            // side are literal arguments separated by whitespace.
            let (flags, rest) = line.split_once('\'').expect("expected 'expression'");
            let (source, files) = rest.split_once('\'').expect("unclosed expression");
            assert!(flags.ends_with("E ") && !files.contains('\''), "{line}");
            let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
                .current_dir(ROOT)
                .args(flags.split_ascii_whitespace())
                .arg(source)
                .args(files.split_ascii_whitespace())
                .output()
                .unwrap();
            assert!(
                out.status.success() && out.stderr.is_empty(),
                "{page}: {line}: {out:?}"
            );
            assert_eq!(
                String::from_utf8(out.stdout).unwrap(),
                format!("{expected}\n"),
                "{page}: {line}"
            );
            count += 1;
        }
    }
    assert!(count > 0, "{page}: no CLI examples");
}

#[test]
fn fizzbuzz_chapter_writes_one_value_per_line() {
    let chapter = include_str!("../../docs/expr/rosetta.md");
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
fn function_signatures_match_the_registry() {
    let pages = [
        include_str!("../../docs/expr/functions.md"),
        include_str!("../../docs/expr/text.md"),
        include_str!("../../docs/expr/collections.md"),
    ];
    let mut names = std::collections::BTreeSet::new();
    let mut environment = 0;
    for section in pages
        .into_iter()
        .flat_map(|page| page.split("\n## ").skip(1))
    {
        let Some((_, table)) = section.split_once("| 调用 | 返回 | 说明 |\n")
        else {
            continue;
        };
        for row in table.lines().skip(1).take_while(|s| s.starts_with('|')) {
            let signature = row
                .strip_prefix("| `")
                .unwrap()
                .split_once("` |")
                .unwrap()
                .0;
            let (name, args) = signature
                .strip_suffix(')')
                .unwrap()
                .split_once('(')
                .unwrap();
            let range = if section.starts_with("标准环境\n") {
                environment += 1;
                helix_expr::standard::arity(name)
            } else {
                helix_expr::builtin_arity(name)
            }
            .unwrap_or_else(|| panic!("Unknown function in this section: {signature}"));
            assert!(names.insert(name), "{signature}");
            let params: Vec<_> = args.split(", ").filter(|p| !p.is_empty()).collect();
            let min = params
                .iter()
                .filter(|p| !p.ends_with('?') && **p != "...")
                .count();
            let max = if args.ends_with("...") {
                usize::MAX
            } else {
                params.len()
            };
            assert_eq!(min..=max, range, "{signature}");
        }
    }
    assert_eq!(environment, 7);
    assert_eq!(names.len() - environment, 86);
}
