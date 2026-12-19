use super::*;

#[test]
fn test_parse_string() {
    // Double-quoted string
    let expr = parse("\"hello\"").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "hello"));

    // Single-quoted string (documented in literals.md)
    let expr = parse("'hello'").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "hello"));

    // Single-quoted string with spaces
    let expr = parse("'hello world'").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "hello world"));
}

#[test]
fn test_parse_string_with_backslash() {
    assert_eq!(
        parse(r#""hello\nworld""#).unwrap(),
        Expr::string("hello\nworld")
    );
    assert_eq!(
        parse(r#""hello\\nworld""#).unwrap(),
        Expr::string(r"hello\nworld")
    );
}

#[test]
fn test_parse_q_string() {
    // q() operator for strings without quote escaping
    let expr = parse("q(hello world)").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "hello world"));

    // Can contain quotes without escaping
    let expr = parse("q(say \"hello\")").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "say \"hello\""));

    let expr = parse("q(it's ok)").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "it's ok"));

    // Can contain both single and double quotes
    let expr = parse("q(He said \"It's ok!\")").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "He said \"It's ok!\""));

    // Nested parentheses need escaping
    let expr = parse("q(test \\(nested\\) parens)").unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "test (nested) parens"));
}

#[test]
fn test_parse_q_string_escapes() {
    // Only parentheses and backslashes are escaped in q(...).
    assert_eq!(parse(r"q(\x\n)").unwrap(), Expr::string(r"\x\n"));

    // Escaped backslash in q-string
    let expr = parse(r#"q(test\\path)"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "test\\path"));

    // Escaped parentheses
    let expr = parse(r#"q(test\(nested\))"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "test(nested)"));

    // Multiple escape sequences
    let expr = parse(r#"q(\(test\)\\)"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "(test)\\"));

    // All three escape types together
    let expr = parse(r#"q(\(hello\) and \\)"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "(hello) and \\"));

    // Edge case: just escaped parens
    let expr = parse(r#"q(\(\))"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "()"));

    // Edge case: multiple backslashes
    let expr = parse(r#"q(\\\\)"#).unwrap();
    assert!(matches!(expr, Expr::String(s) if s == "\\\\"));
}

#[test]
fn test_parse_empty_string() {
    let expr = parse("\"\"").unwrap();
    assert!(matches!(expr, Expr::String(s) if s.is_empty()));
}

#[test]
fn test_parse_list_literal() {
    let expr = parse("[1, 2, 3]").unwrap();
    match expr {
        Expr::List(elements) => {
            assert_eq!(elements.len(), 3);
            assert!(matches!(elements[0], Expr::Int(1)));
            assert!(matches!(elements[1], Expr::Int(2)));
            assert!(matches!(elements[2], Expr::Int(3)));
        }
        _ => panic!("Expected List expression"),
    }
}

#[test]
fn test_parse_empty_list() {
    let expr = parse("[]").unwrap();
    match expr {
        Expr::List(elements) => {
            assert!(elements.is_empty());
        }
        _ => panic!("Expected empty List expression"),
    }
}

#[test]
fn test_parse_nested_list() {
    let expr = parse("[[1, 2], [3, 4]]").unwrap();
    match expr {
        Expr::List(elements) => {
            assert_eq!(elements.len(), 2);
            match &elements[0] {
                Expr::List(inner) => {
                    assert_eq!(inner.len(), 2);
                    assert!(matches!(inner[0], Expr::Int(1)));
                    assert!(matches!(inner[1], Expr::Int(2)));
                }
                _ => panic!("Expected nested list"),
            }
        }
        _ => panic!("Expected List expression"),
    }
}
