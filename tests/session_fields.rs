use helix_expr::{Kind, Session, Value, parse};

#[test]
fn conversion_is_selective_and_atomic() {
    let tree = parse("@1 as @__x").unwrap();
    let mut s = Session::new(&tree, &["x", "y"], &[]).unwrap();
    assert_eq!(s.eval_fields(&[b"3", b"\xff"], 1, "a"), Ok(Value::Int(3)));
    let err = s
        .eval_fields(&[b"9223372036854775808", b""], 2, "a")
        .unwrap_err();
    assert_eq!(err.kind, Kind::Overflow);
    assert_eq!(err.span, 0..2);
    assert_eq!(s.get("__x"), Some(&Value::Int(3)));
}
