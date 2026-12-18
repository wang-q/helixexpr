mod common;
use common::run;
use test_case::test_case;

#[test_case("10 + 20", "30" ; "simple_arithmetic")]
#[test_case("abs(-5)", "5" ; "numeric_function")]
#[test_case("min(10, 5, 3)", "3" ; "min_function")]
#[test_case("2 ** 10", "1024" ; "power_operator")]
#[test_case("10 % 3", "1" ; "modulo_operator")]
fn test_expr_basic(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' in stdout, got: {}",
        expected,
        stdout
    );
}

#[test]
fn test_expr_with_colnames_and_row() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,qty",
        "--row",
        "100,2",
        "-E",
        "@price * @qty",
    ]);
    assert!(
        stdout.contains("200"),
        "Expected '200' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_multiple_rows() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,qty",
        "--row",
        "100,2",
        "--row",
        "200,3",
        "-E",
        "@price * @qty",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "Expected 2 output lines, got: {}", stdout);
    assert!(
        lines[0].contains("200"),
        "Expected '200' in first line, got: {}",
        lines[0]
    );
    assert!(
        lines[1].contains("600"),
        "Expected '600' in second line, got: {}",
        lines[1]
    );
}

#[test]
fn test_expr_string_function() {
    let (stdout, _) = run(&[
        "--colnames",
        "name",
        "--row",
        "  alice  ",
        "-E",
        "upper(trim(@name))",
    ]);
    assert!(
        stdout.contains("ALICE"),
        "Expected 'ALICE' in stdout, got: {}",
        stdout
    );
}

#[test_case("85", "pass" ; "conditional_true")]
#[test_case("65", "fail" ; "conditional_false")]
fn test_expr_conditional(score: &str, expected: &str) {
    let (stdout, _) = run(&[
        "--colnames",
        "score",
        "--row",
        score,
        "-E",
        "if(@score >= 70, \"pass\", \"fail\")",
    ]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' in stdout, got: {}",
        expected,
        stdout
    );
}

#[test]
fn test_expr_with_real_file() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@estimate",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[1].contains("24476"),
        "Expected '24476' in second line, got: {}",
        lines[1]
    );
    assert!(
        lines[2].contains("747"),
        "Expected '747' in third line, got: {}",
        lines[2]
    );
}

#[test]
fn test_expr_with_real_file_column_index() {
    let (stdout, _) = run(&["-H", "-E", "@2", "tests/data/expr/us_rent_income.tsv"]);
    assert!(
        stdout.contains("Alabama"),
        "Expected 'Alabama' in output, got: {}",
        stdout
    );
    assert!(
        stdout.contains("Alaska"),
        "Expected 'Alaska' in output, got: {}",
        stdout
    );
}

#[test]
fn test_expr_with_real_file_arithmetic() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@estimate * 2",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[1].contains("48952"),
        "Expected '48952' in second line, got: {}",
        lines[1]
    );
}

#[test]
fn test_expr_with_real_file_string_concat() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "concat(@NAME,\": \",@variable)",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    assert!(
        stdout.contains("Alabama: income"),
        "Expected 'Alabama: income' in output, got: {}",
        stdout
    );
}

#[test]
fn test_expr_with_real_file_conditional() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "if(@estimate > 1000, \"high\", \"low\")",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[0].contains("high"),
        "Expected 'high' for income 24476, got: {}",
        lines[0]
    );
}

#[test]
fn test_expr_with_real_file_function_call() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "upper(@NAME)",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    assert!(
        stdout.contains("ALABAMA"),
        "Expected 'ALABAMA' in output, got: {}",
        stdout
    );
}

#[test]
fn test_expr_with_real_file_pipe_operator() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@NAME | lower()",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    assert!(
        stdout.contains("alabama"),
        "Expected 'alabama' in output, got: {}",
        stdout
    );
}

#[test]
fn test_expr_with_real_file_variable_binding() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@estimate as @e; @e + 100",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[1].contains("24576"),
        "Expected '24576' in second line, got: {}",
        lines[1]
    );
}

#[test]
fn test_expr_list_expansion_basic() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,carat",
        "--row",
        "326,0.23",
        "-E",
        "[@price, @carat]",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 1, "Expected 1 output line, got: {}", stdout);
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 2, "Expected 2 columns, got: {}", lines[0]);
    assert_eq!(parts[0], "326");
    assert_eq!(parts[1], "0.23");
}

#[test]
fn test_expr_list_expansion_with_header() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "[@estimate, @variable]",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let header_parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(header_parts.len(), 2);
    assert_eq!(header_parts[0], "estimate");
    assert_eq!(header_parts[1], "variable");
    let data_parts: Vec<&str> = lines[1].split('\t').collect();
    assert_eq!(data_parts.len(), 2);
}

#[test]
fn test_expr_list_expansion_with_as_binding() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,carat",
        "--row",
        "326,0.23",
        "-E",
        "[@price as @p, @carat as @c]",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], "326");
    assert_eq!(parts[1], "0.23");
}

#[test]
fn test_expr_list_expansion_with_expressions() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,carat",
        "--row",
        "100,2",
        "-E",
        "[@price * 2, @carat + 1]",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], "200");
    assert_eq!(parts[1], "3");
}

#[test]
fn test_expr_list_expansion_header_with_as() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "[@estimate as @e, @variable as @v]",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let header_parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(header_parts[0], "e");
    assert_eq!(header_parts[1], "v");
}

#[test_case("'hello' | upper()", "HELLO" ; "single_arg_without_underscore")]
#[test_case("'hello' | upper(_)", "HELLO" ; "single_arg_with_underscore")]
#[test_case("'hello' | replace(replace(_, 'l', 'L'), 'o', 'O')", "heLLO" ; "multiple_underscores")]
#[test_case("'hello' | substr(_, 1, 2)", "el" ; "multi_arg_with_underscore")]
#[test_case("'hello' | print(substr(_, 1, 2))", "el" ; "nested_with_underscore")]
#[test_case("'hello' | upper() | substr(_, 1, 3)", "ELL" ; "chained_with_underscore")]
#[test_case("'hello' | replace(_, 'l', 'L')", "heLLo" ; "underscore_in_position")]
#[test_case("'hello world' | substr(_, 0, 5)", "hello" ; "underscore_multiple_args")]
fn test_expr_underscore_placeholder(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' in stdout, got: {}",
        expected,
        stdout
    );
}

#[test]
fn test_expr_underscore_placeholder_with_data() {
    let (stdout, _) = run(&[
        "--colnames",
        "name",
        "--row",
        "alice",
        "-E",
        "@name | upper(_)",
    ]);
    assert!(
        stdout.contains("ALICE"),
        "Expected 'ALICE' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_underscore_placeholder_with_file() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@NAME | lower(_)",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    assert!(
        stdout.contains("alabama"),
        "Expected 'alabama' in output, got: {}",
        stdout
    );
}

#[test]
fn test_expr_split_join_require_underscore() {
    let (stdout, _) = run(&["-E", "'a,b,c' | split(_, ',') | join(_, '-')"]);
    assert!(
        stdout.contains("a-b-c"),
        "Expected 'a-b-c' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_multi_arg_function_without_underscore_inserts_input() {
    assert_eq!(run(&["-E", "'hello' | substr(1, 2)"]).0, "el\n");
}

#[test]
fn test_expr_split_without_underscore_inserts_input() {
    assert_eq!(run(&["-E", "'a,b,c' | split(',')"]).0, "a\tb\tc\n");
}

#[test]
fn test_expr_skip_null_with_rows() {
    let (stdout, _) = run(&[
        "--colnames",
        "score,name",
        "--row",
        "85,Alice",
        "--row",
        "65,Bob",
        "--row",
        "90,Charlie",
        "-E",
        "if(@score >= 70, @name, null)",
        "--mode",
        "skip-null",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("Alice"));
    assert!(lines[1].contains("Charlie"));
}

#[test]
fn test_expr_skip_null_long_mode() {
    let (stdout, _) = run(&[
        "--colnames",
        "score,name",
        "--row",
        "85,Alice",
        "--row",
        "65,Bob",
        "--row",
        "90,Charlie",
        "--mode",
        "skip-null",
        "-E",
        "if(@score >= 70, @name, null)",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("Alice"));
    assert!(lines[1].contains("Charlie"));
}

#[test]
fn test_expr_without_skip_null_includes_null() {
    let (stdout, _) = run(&[
        "--colnames",
        "score,name",
        "--row",
        "85,Alice",
        "--row",
        "65,Bob",
        "--row",
        "90,Charlie",
        "-E",
        "if(@score >= 70, @name, null)",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("Alice"));
    assert!(lines[1].contains("null"));
    assert!(lines[2].contains("Charlie"));
}

#[test]
fn test_expr_bind_with_pipe() {
    let (stdout, _) = run(&["-E", "[1, 2, 3] as @list | len()"]);
    assert!(
        stdout.contains("3"),
        "Expected '3' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_bind_with_pipe_chained() {
    let (stdout, _) = run(&["-E", "'hello' as @s | upper() | len()"]);
    assert!(
        stdout.contains("5"),
        "Expected '5' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_bind_with_pipe_using_bound_var() {
    let (stdout, _) = run(&["-E", "[1, 2, 3, 4] as @list; @list | len()"]);
    assert!(
        stdout.contains("4"),
        "Expected '4' in stdout, got: {}",
        stdout
    );
}

#[test]
fn test_expr_header_format_single_expression() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@estimate * 2",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "@estimate * 2");
}

#[test]
fn test_expr_header_format_last_expression() {
    let (stdout, _) = run(&[
        "-H",
        "-E",
        "@estimate as @e; @e + 100",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "@e + 100");
}

#[test]
fn test_expr_from_file() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!(
        "script-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut expr_file = std::fs::File::create_new(&path).unwrap();
    writeln!(expr_file, "@price * @qty").unwrap();
    drop(expr_file);
    let expr_path = path.to_str().unwrap();

    let (stdout, _) =
        run(&["--colnames", "price,qty", "--row", "100,2", "-F", expr_path]);
    assert!(
        stdout.contains("200"),
        "Expected '200' in stdout when using -F, got: {}",
        stdout
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn test_expr_from_file_long_flag() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!(
        "script-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut expr_file = std::fs::File::create_new(&path).unwrap();
    writeln!(expr_file, "@name | upper()").unwrap();
    drop(expr_file);
    let expr_path = path.to_str().unwrap();

    let (stdout, _) = run(&[
        "--colnames",
        "name",
        "--row",
        "alice",
        "--expr-file",
        expr_path,
    ]);
    assert!(
        stdout.contains("ALICE"),
        "Expected 'ALICE' in stdout when using --expr-file, got: {}",
        stdout
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn test_expr_file_not_found() {
    let (_, stderr) = common::fail(&["-F", "/nonexistent/file.expr"]);
    assert!(
        stderr.contains("/nonexistent/file.expr") || stderr.contains("error"),
        "Expected error message for missing file, got: {}",
        stderr
    );
}

#[test]
fn test_expr_extend_mode_basic() {
    let (stdout, _) = run(&[
        "--colnames",
        "name,age",
        "--row",
        "Alice,30",
        "--row",
        "Bob,25",
        "--mode",
        "extend",
        "-E",
        "@age * 2",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], "Alice");
    assert_eq!(parts[1], "30");
    assert_eq!(parts[2], "60");
    let parts: Vec<&str> = lines[1].split('\t').collect();
    assert_eq!(parts[2], "50");
}

#[test]
fn test_expr_extend_mode_with_header() {
    let (stdout, _) = run(&[
        "-H",
        "--mode",
        "extend",
        "-E",
        "@estimate * 2",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let header_parts: Vec<&str> = lines[0].split('\t').collect();
    assert!(header_parts.len() >= 5);
    assert_eq!(header_parts[header_parts.len() - 1], "@estimate * 2");
}

#[test]
fn test_expr_extend_mode_list_expansion() {
    let (stdout, _) = run(&[
        "--colnames",
        "name,age",
        "--row",
        "Alice,30",
        "--mode",
        "extend",
        "-E",
        "[@age, @age * 2, @age + 10]",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0], "Alice");
    assert_eq!(parts[1], "30");
    assert_eq!(parts[2], "30");
    assert_eq!(parts[3], "60");
    assert_eq!(parts[4], "40");
}

#[test]
fn test_expr_extend_mode_long_mode() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,qty",
        "--row",
        "100,2",
        "--mode",
        "extend",
        "-E",
        "@price * @qty",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[2], "200");
}

#[test]
fn test_expr_extend_mode_with_as_binding() {
    let (stdout, _) = run(&[
        "-H",
        "--mode",
        "extend",
        "-E",
        "@estimate / @moe as @ratio",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let header_parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(header_parts[header_parts.len() - 1], "ratio");
}

#[test]
fn test_expr_mutate_mode_basic() {
    let (stdout, _) = run(&[
        "--colnames",
        "name,age",
        "--row",
        "Alice,30",
        "--row",
        "Bob,25",
        "--mode",
        "mutate",
        "-E",
        "@age + 1 as @age",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], "Alice");
    assert_eq!(parts[1], "31");
    let parts: Vec<&str> = lines[1].split('\t').collect();
    assert_eq!(parts[1], "26");
}

#[test]
fn test_expr_mutate_mode_with_header() {
    let (stdout, _) = run(&[
        "-H",
        "--mode",
        "mutate",
        "-E",
        "@estimate * 2 as @estimate",
        "tests/data/expr/us_rent_income.tsv",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let header_parts: Vec<&str> = lines[0].split('\t').collect();
    assert!(header_parts.contains(&"estimate"));
    assert!(!header_parts.iter().any(|h| h.contains('*')));
}

#[test]
fn test_expr_mutate_mode_long_mode() {
    let (stdout, _) = run(&[
        "--colnames",
        "price,qty",
        "--row",
        "100,2",
        "--mode",
        "mutate",
        "-E",
        "@price * @qty as @price",
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    let parts: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], "200");
    assert_eq!(parts[1], "2");
}

#[test]
fn test_expr_mutate_mode_requires_as_binding() {
    let (_, stderr) = common::fail(&[
        "--colnames",
        "name,age",
        "--row",
        "Alice,30",
        "--mode",
        "mutate",
        "-E",
        "@age + 1",
    ]);
    assert!(
        stderr.contains("Expected final as @column binding"),
        "Expected error about missing 'as @column' binding, got: {}",
        stderr
    );
}

#[test]
fn test_expr_mutate_mode_column_not_found() {
    let (_, stderr) = common::fail(&[
        "--colnames",
        "name,age",
        "--row",
        "Alice,30",
        "--mode",
        "mutate",
        "-E",
        "@age + 1 as @nonexistent",
    ]);
    assert!(
        stderr.contains("Unknown mutation target"),
        "Expected error about column not found, got: {}",
        stderr
    );
}

#[test]
fn test_expr_invalid_expression_error() {
    let (_, stderr) = common::fail(&["-E", "invalid("]);
    assert!(
        stderr.contains("Syntax"),
        "Expected parse error in stderr, got: {}",
        stderr
    );
}

#[test]
fn test_expr_unknown_function_error() {
    let (_, stderr) = common::fail(&["-E", "unknown(1)"]);
    assert!(
        stderr.contains("UnknownName") || stderr.contains("error"),
        "Expected function error in stderr, got: {}",
        stderr
    );
}
