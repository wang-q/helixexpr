use super::*;

#[test]
fn test_parse_column_ref_index() {
    let expr = parse("@1").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Index(1))));
}

#[test]
fn test_parse_column_ref_whole_row() {
    // @0 refers to the whole row (all columns joined with tabs)
    let expr = parse("@0").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::WholeRow)));
}

#[test]
fn test_parse_column_ref_name() {
    let expr = parse("@price").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Name(s)) if s == "price"));
}

#[test]
fn test_parse_variable_ref() {
    // @name is parsed as ColumnRef::Name, not Variable
    // Variable resolution happens at runtime based on context
    let expr = parse("@total").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Name(s)) if s == "total"));
}

#[test]
fn test_parse_column_ref_edge_cases() {
    // Column names with underscores
    let expr = parse("@user_name").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Name(s)) if s == "user_name"));

    // Column names with numbers
    let expr = parse("@col123").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Name(s)) if s == "col123"));

    // Large column index
    let expr = parse("@999").unwrap();
    assert!(matches!(expr, Expr::ColumnRef(ColumnRef::Index(999))));
}

#[test]
fn test_parse_column_index_negative() {
    // Negative column indices should fail
    assert!(parse("@-1").is_err());
}

#[test]
fn test_parse_invalid_column_name() {
    // Column names must start with a letter or underscore
    assert!(parse("@123abc").is_err());
}
