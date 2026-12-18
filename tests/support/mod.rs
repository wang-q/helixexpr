use helix_expr::Value;

pub fn same<E: std::fmt::Debug + PartialEq>(
    actual: &Result<Value, E>,
    expected: &Result<Value, E>,
    source: &str,
) {
    if matches!((actual,expected),(Ok(a),Ok(b)) if a.is_nan() && b.is_nan()) {
        return;
    }
    assert_eq!(actual, expected, "{source}");
}
