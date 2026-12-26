use crate::common::run;
use test_case::test_case;

// Single-argument numeric functions
#[test_case("abs(-42)", "42" ; "abs")]
#[test_case("ceil(3.14)", "4" ; "ceil")]
#[test_case("floor(3.14)", "3" ; "floor")]
#[test_case("round(3.5)", "4" ; "round")]
#[test_case("sqrt(16)", "4" ; "sqrt")]
#[test_case("ln(1)", "0" ; "ln")]
#[test_case("log10(100)", "2" ; "log10")]
#[test_case("exp(0)", "1" ; "exp")]
fn test_numeric_single_arg(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Multi-argument numeric functions
#[test_case("pow(2, 10)", "1024" ; "pow")]
#[test_case("max(1, 5, 3, 9, 2)", "9" ; "max")]
#[test_case("min(1, 5, 3, -2, 2)", "-2" ; "min")]
fn test_numeric_multi_arg(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Type conversion functions
#[test_case("int(\"42\")", "42" ; "int_conversion")]
#[test_case("float(\"3.14\")", "3.14" ; "float_conversion")]
fn test_numeric_type_conversion(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Trigonometric functions
#[test_case("sin(0)", "0" ; "sin")]
#[test_case("cos(0)", "1" ; "cos")]
#[test_case("tan(0)", "0" ; "tan")]
fn test_numeric_trigonometric(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Basic string functions
#[test_case("str:trim(\"  hello  \")", "hello" ; "trim")]
#[test_case("str:upper(\"hello\")", "HELLO" ; "upper")]
#[test_case("str:lower(\"WORLD\")", "world" ; "lower")]
#[test_case("str:len(\"hello\")", "5" ; "len")]
#[test_case("str:len(\"你好\")", "2" ; "char_len")]
fn test_string_basic(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// String manipulation functions
#[test_case("str:substr(\"hello world\", 0, length=5)", "hello" ; "substr")]
#[test_case("str:contains(\"hello\", \"ll\")", "true" ; "contains")]
#[test_case("str:starts_with(\"hello\", \"he\")", "true" ; "starts_with")]
#[test_case("str:ends_with(\"hello\", \"lo\")", "true" ; "ends_with")]
#[test_case("str:replace(\"hello\", \"l\", \"x\")", "hexxo" ; "replace")]
#[test_case("str:truncate(\"hello world\", 5)", "he..." ; "truncate")]
#[test_case("str:wordcount(\"hello world\")", "2" ; "wordcount")]
fn test_string_manipulation(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// String split and join
#[test_case("str:split(\"1,2,3\", \",\") | join(_, \"-\")", "1-2-3" ; "split_join")]
fn test_string_split_join(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// String formatting (fmt)
#[test_case("fmt(\"Hello %()!\", \"World\")", "Hello World!" ; "fmt_basic")]
#[test_case("fmt(\"%(1) has %(2) points\", \"Alice\", 100)", "Alice has 100 points" ; "fmt_positional")]
#[test_case("fmt(\"Hex: %(1:#x)\", 255)", "0xff" ; "fmt_hex")]
fn test_string_fmt(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("str:is_empty(\"\")", "true" ; "is_empty_string_true")]
#[test_case("str:is_empty(\"hello\")", "false" ; "is_empty_string_false")]
#[test_case("is_empty([])", "true" ; "is_empty_list_true")]
#[test_case("is_empty([1, 2, 3])", "false" ; "is_empty_list_false")]
#[test_case("str:take(\"hello\", 3)", "hel" ; "take_string")]
#[test_case("take([1, 2, 3, 4, 5], 3) | join(_, \", \")", "1, 2, 3" ; "take_list")]
#[test_case("str:drop(\"hello\", 2)", "llo" ; "drop_string")]
#[test_case("drop([1, 2, 3, 4, 5], 2) | join(_, \", \")", "3, 4, 5" ; "drop_list")]
#[test_case("str:concat(\"hello\", \" \", \"world\")", "hello world" ; "concat_strings_multi")]
#[test_case("concat([1, 2], [3, 4], [5, 6]) | join(_, \", \")", "1, 2, 3, 4, 5, 6" ; "concat_lists_multi")]
fn test_generic(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("range(0,4) | join(_, \", \")", "0, 1, 2, 3" ; "range_single")]
#[test_case("range(2, 5) | join(_, \", \")", "2, 3, 4" ; "range_two")]
#[test_case("range(0, 10, step=3) | join(_, \", \")", "0, 3, 6, 9" ; "range_three")]
#[test_case("range(0, -5, step=-1) | join(_, \", \")", "0, -1, -2, -3, -4" ; "range_negative_step")]
fn test_range(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Basic list functions
#[test_case("first([1, 2, 3])", "1" ; "first")]
#[test_case("last([1, 2, 3])", "3" ; "last")]
#[test_case("nth([10, 20, 30], 1)", "20" ; "nth")]
#[test_case("join([\"a\", \"b\", \"c\"], \"-\")", "a-b-c" ; "join")]
fn test_list_basic(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// List transformation functions
#[test_case("reverse([1, 2, 3]) | join(_, \", \")", "3, 2, 1" ; "reverse")]
#[test_case("replace_nth([1, 2, 3], 1, 99) | join(_, \", \")", "1, 99, 3" ; "replace_nth")]
#[test_case("slice([1, 2, 3, 4, 5], 1, end=4) | join(_, \", \")", "2, 3, 4" ; "slice")]
#[test_case("sort([3, 1, 4, 1, 5]) | join(_, \", \")", "1, 1, 3, 4, 5" ; "sort")]
#[test_case("unique([1, 2, 2, 3, 3, 3]) | join(_, \", \")", "1, 2, 3" ; "unique")]
fn test_list_transformation(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

// Advanced list functions from documentation
#[test_case("flatten([[1, 2], [3, 4]]) | join(_, \", \")", "1, 2, 3, 4" ; "flatten_nested")]
#[test_case("flatten([[1, 2], 3, [4, 5]]) | join(_, \", \")", "1, 2, 3, 4, 5" ; "flatten_mixed")]
#[test_case("zip([1, 2], [\"a\", \"b\"])", "[1,\"a\"]" ; "zip_basic")]
#[test_case("grouped([1, 2, 3, 4], 2)", "[1,2]" ; "grouped_even")]
#[test_case("partition([1, 2, 3, 4], x => @x % 2 == 0) | first(_) | join(_, \", \")", "2, 4" ; "partition_even")]
#[test_case("flat_map([1, 2], x => [@x, @x * 2]) | join(_, \", \")", "1, 2, 2, 4" ; "flat_map_basic")]
fn test_list_advanced(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("if(true, \"yes\", \"no\")", "yes" ; "if_true")]
#[test_case("if(false, \"yes\", \"no\")", "no" ; "if_false")]
#[test_case("default(null, \"fallback\")", "fallback" ; "default_null")]
fn test_logic_control(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("map([1, 2, 3], x => @x * 2) | join(_, \", \")", "2, 4, 6" ; "map")]
#[test_case("filter([1, 2, 3, 4], x => @x > 2) | join(_, \", \")", "3, 4" ; "filter")]
#[test_case("reduce([1, 2, 3], 0, (acc, x) => @acc + @x)", "6" ; "reduce_sum")]
#[test_case("reduce([\"a\", \"b\", \"c\"], 0, (acc, _) => @acc + 1)", "3" ; "reduce_count")]
#[test_case("reduce([3, 1, 4, 1, 5], 0, (acc, x) => if(@x > @acc, @x, @acc))", "5" ; "reduce_max")]
#[test_case("sort_by([\"cherry\", \"apple\", \"pear\"], s => str:len(@s)) | join(_, \", \")", "pear, apple, cherry" ; "sort_by_len")]
#[test_case("sort_by([-5, 3, -1, 4], x => abs(@x)) | join(_, \", \")", "-1, 3, 4, -5" ; "sort_by_abs")]
#[test_case("sort_by([[3, \"c\"], [1, \"a\"], [2, \"b\"]], r => first(@r))", "[1,\"a\"]" ; "sort_by_first")]
#[test_case("sort_by([\"Banana\", \"apple\", \"Cherry\"], s => str:lower(@s)) | join(_, \", \")", "apple, Banana, Cherry" ; "sort_by_lower")]
#[test_case("sort_by([[2, \"b\"], [1, \"c\"], [1, \"a\"]], r => [nth(@r, 0), nth(@r, 1)]) | nth(_, 0) | nth(_, 1)", "a" ; "sort_by_composite")]
#[test_case("take_while([1, 2, 3, 4, 5], x => @x < 4) | join(_, \", \")", "1, 2, 3" ; "take_while_basic")]
#[test_case("take_while([2, 4, 6, 7, 8, 10], x => @x % 2 == 0) | join(_, \", \")", "2, 4, 6" ; "take_while_even")]
#[test_case("take_while([\"apple\", \"apricot\", \"banana\"], s => str:starts_with(@s, \"a\")) | join(_, \", \")", "apple, apricot" ; "take_while_string")]
#[test_case("filter_index([10, 15, 20, 25, 30], x => @x > 18) | join(_, \", \")", "2, 3, 4" ; "filter_index_basic")]
#[test_case("filter_index([1, 2, 3, 4, 5], x => @x % 2 == 0) | join(_, \", \")", "1, 3" ; "filter_index_even")]
#[test_case("concat([1, 2], [3, 4]) | join(_, \", \")", "1, 2, 3, 4" ; "concat_lists")]
#[test_case("str:concat(\"hello\", \" \", \"world\")", "hello world" ; "concat_strings")]
fn test_higher_order(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("str:regex_match(\"hello\", \"h.*o\")", "true" ; "regex_match")]
#[test_case("str:regex_extract(\"hello world\", \"(\\w+)\", group=1)", "hello" ; "regex_extract")]
#[test_case("str:regex_replace(\"hello 123\", \"\\d+\", \"XXX\")", "hello XXX" ; "regex_replace")]
fn test_regex(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("str:md5(\"hello\")", "5d41402abc4b2a76b9719d911017c592" ; "md5")]
#[test_case("str:sha256(\"hello\")", "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824" ; "sha256")]
#[test_case("str:base64(\"hello\")", "aGVsbG8=" ; "base64_encode")]
#[test_case("str:unbase64(\"aGVsbG8=\")", "hello" ; "base64_decode")]
fn test_encoding_hash(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test]
fn test_datetime_now() {
    let (stdout, _) = run(&["-E", "date:now()"]);
    // Should return a datetime string
    assert!(
        stdout.len() > 10,
        "Expected datetime from date:now(), got: {}",
        stdout
    );
}

#[test_case("date:format(date:parse(\"2024-03-15T00:00:00\", \"%Y-%m-%dT%H:%M:%S\"), \"%d/%m/%Y\")", "15/03/2024" ; "strptime_strftime")]
#[test_case("date:format(date:parse(\"15/03/2024 14:30:00\", \"%d/%m/%Y %H:%M:%S\"), \"%Y-%m-%d\")", "2024-03-15" ; "strptime_alt_format")]
fn test_datetime_parse_format(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("print(\"hello\")", "hello" ; "print_basic")]
#[test_case("print(42)", "42" ; "print_number")]
fn test_io_print(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test_case("type(42)", "int" ; "type_int")]
#[test_case("is_null(null)", "true" ; "is_null_true")]
#[test_case("is_null(\"hello\")", "false" ; "is_null_false")]
#[test_case("is_int(42)", "true" ; "is_int_true")]
#[test_case("is_int(3.14)", "false" ; "is_int_false")]
#[test_case("is_float(3.14)", "true" ; "is_float_true")]
#[test_case("is_numeric(42)", "true" ; "is_numeric_true")]
#[test_case("is_string(\"hello\")", "true" ; "is_string_true")]
#[test_case("is_bool(true)", "true" ; "is_bool_true")]
#[test_case("is_list([1, 2, 3])", "true" ; "is_list_true")]
fn test_meta(expr: &str, expected: &str) {
    let (stdout, _) = run(&["-E", expr]);
    assert!(
        stdout.contains(expected),
        "Expected '{}' for {}, got: {}",
        expected,
        expr,
        stdout
    );
}

#[test]
fn test_meta_version() {
    let (stdout, _) = run(&["-E", "version()"]);
    assert!(
        stdout.contains("0."),
        "Expected version string, got: {}",
        stdout
    );
}

#[test]
fn test_meta_platform() {
    let (stdout, _) = run(&["-E", "platform()"]);
    assert!(
        stdout.contains("windows")
            || stdout.contains("linux")
            || stdout.contains("macos"),
        "Expected platform name, got: {}",
        stdout
    );
}

#[test]
fn test_meta_cwd() {
    let (stdout, _) = run(&["-E", "cwd()"]);
    assert!(!stdout.is_empty(), "Expected cwd path, got: {}", stdout);
}

#[test]
fn test_meta_env() {
    // Test env function with PATH (should exist on all platforms)
    let (stdout, _) = run(&["-E", "env(\"PATH\")"]);
    assert!(!stdout.is_empty(), "Expected PATH value, got: {}", stdout);
}
