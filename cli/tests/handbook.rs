//! Run the printed hxe transcripts directly, without a shell or a TVA checkout.
mod common;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use test_case::test_case;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

#[test_case("MIGRATION")]
#[test_case("TROUBLESHOOTING")]
#[test_case("language/README")]
#[test_case("language/evaluation")]
#[test_case("language/values")]
#[test_case("language/variables")]
#[test_case("language/operators")]
#[test_case("language/calls")]
#[test_case("language/lambda")]
#[test_case("language/associations")]
#[test_case("functions/numbers")]
#[test_case("functions/text")]
#[test_case("functions/regex")]
#[test_case("functions/datetime")]
#[test_case("functions/collections")]
#[test_case("functions/higher-order")]
#[test_case("functions/fmt")]
#[test_case("functions/environment")]
#[test_case("examples/playground")]
#[test_case("examples/grouping")]
#[test_case("examples/rosetta")]
#[test_case("cli/README")]
#[test_case("cli/recipes")]
#[test_case("cli/input")]
#[test_case("cli/output")]
#[test_case("design/comparison")]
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
    let chapter = include_str!("../../docs/examples/rosetta.md");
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

#[test]
fn function_signatures_match_the_registry() {
    let index = include_str!("../../docs/functions/README.md");
    let mut names = BTreeSet::new();
    let mut environment = 0;
    for section in index.split("\n## ").skip(1) {
        let Some((_, table)) = section.split_once("| 调用 | 返回 | 说明 |\n")
        else {
            continue;
        };
        let mut previous = "";
        for row in table.lines().skip(1).take_while(|s| s.starts_with('|')) {
            let signature = row
                .strip_prefix("| [`")
                .unwrap()
                .split_once("`](")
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
            assert!(name > previous, "Out of order: {previous}, {name}");
            previous = name;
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
