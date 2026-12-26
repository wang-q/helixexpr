use crate::common::{self, run};
use test_case::test_case;

#[test_case(
    &["10", "20", "30"],
    "default(@__sum, 0) + @value as @__sum",
    &["10", "30", "60"]
    ; "accumulator_sum"
)]
#[test_case(
    &["5", "3", "2"],
    "default(@__total, 1) * @value as @__total",
    &["5", "15", "30"]
    ; "accumulator_product"
)]
fn expr_global_var_accumulation(rows: &[&str], expr: &str, expected: &[&str]) {
    let mut args = vec!["--colnames", "value"];
    for row in rows {
        args.push("--row");
        args.push(row);
    }
    args.push("-E");
    args.push(expr);

    let (stdout, _) = run(&args);
    let lines: Vec<&str> = stdout.lines().collect();

    assert_eq!(
        lines.len(),
        rows.len(),
        "Expected {} output lines, got: {}",
        rows.len(),
        stdout
    );
    for (i, (line, exp)) in lines.iter().zip(expected.iter()).enumerate() {
        assert!(
            line.contains(exp),
            "Expected '{}' in line {}, got: {}",
            exp,
            i + 1,
            line
        );
    }
}

#[test_case(
    &["a", "b", "c"],
    "default(@__counter, 0) + 1 as @__counter",
    &["1", "2", "3"]
    ; "counter_increment"
)]
#[test_case(
    &["alice", "bob", "charlie"],
    "str:concat(default(@__names, ''),@name,',') as @__names",
    &["alice,", "alice,bob,", "alice,bob,charlie,"]
    ; "string_concat"
)]
fn expr_global_var_counter(rows: &[&str], expr: &str, expected: &[&str]) {
    let mut args = vec!["--colnames", "name"];
    for row in rows {
        args.push("--row");
        args.push(row);
    }
    args.push("-E");
    args.push(expr);

    let (stdout, _) = run(&args);
    let lines: Vec<&str> = stdout.lines().collect();

    assert_eq!(
        lines.len(),
        rows.len(),
        "Expected {} output lines, got: {}",
        rows.len(),
        stdout
    );
    for (i, (line, exp)) in lines.iter().zip(expected.iter()).enumerate() {
        assert!(
            line.contains(exp),
            "Expected '{}' in line {}, got: {}",
            exp,
            i + 1,
            line
        );
    }
}

#[test_case(
    &["alice", "bob", "charlie"],
    &["1", "2", "3"]
    ; "index_with_rows"
)]
fn expr_global_var_index(rows: &[&str], expected: &[&str]) {
    let mut args = vec!["--colnames", "name"];
    for row in rows {
        args.push("--row");
        args.push(row);
    }
    args.extend_from_slice(&["-E", "@__index"]);

    let (stdout, _) = run(&args);
    let lines: Vec<&str> = stdout.lines().collect();

    assert_eq!(
        lines.len(),
        rows.len(),
        "Expected {} output lines, got: {}",
        rows.len(),
        stdout
    );
    for (i, (line, exp)) in lines.iter().zip(expected.iter()).enumerate() {
        assert!(
            line.contains(exp),
            "Expected '{}' in line {}, got: {}",
            exp,
            i + 1,
            line
        );
    }
}

#[test]
fn expr_global_var_index_with_file() {
    let (stdout, _) =
        run(&["-H", "-E", "@__index", "tests/data/expr/us_rent_income.tsv"]);

    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[1].contains("1"),
        "Expected '1' in first data line, got: {}",
        lines[1]
    );
    assert!(
        lines[2].contains("2"),
        "Expected '2' in second data line, got: {}",
        lines[2]
    );
    assert!(
        lines[3].contains("3"),
        "Expected '3' in third data line, got: {}",
        lines[3]
    );
}

#[test]
fn expr_global_var_file() {
    let (stdout, _) =
        run(&["-H", "-E", "@__file", "tests/data/expr/us_rent_income.tsv"]);

    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[1].contains("us_rent_income.tsv"),
        "Expected filename in output, got: {}",
        lines[1]
    );
}

#[test]
fn expr_global_var_null_default() {
    assert!(
        common::fail(&["--row", "1", "-E", "@__unset"])
            .1
            .contains("UnknownName")
    );
}
