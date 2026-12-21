use super::*;

#[test]
fn test_if_fn() {
    assert_eq!(
        call("if", &[Value::Bool(true), Value::Int(1), Value::Int(0)]).unwrap(),
        Value::Int(1)
    );
    assert_eq!(
        call("if", &[Value::Bool(false), Value::Int(1), Value::Int(0)]).unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_if_fn_different_types() {
    // if can return different types in branches
    assert_eq!(
        call(
            "if",
            &[Value::Bool(true), Value::Text("yes".into()), Value::Null]
        )
        .unwrap(),
        Value::Text("yes".into())
    );
    assert_eq!(
        call(
            "if",
            &[Value::Bool(false), Value::Int(1), Value::Float(2.5)]
        )
        .unwrap(),
        Value::Float(2.5)
    );
}

#[test]
fn test_if_fn_truthy_values() {
    // Non-boolean values should be converted to bool via as_bool()
    // Int non-zero is true
    assert_eq!(
        call(
            "if",
            &[
                Value::Int(1),
                Value::Text("true".into()),
                Value::Text("false".into())
            ]
        )
        .unwrap(),
        Value::Text("true".into())
    );
    // Int zero is false
    assert_eq!(
        call(
            "if",
            &[
                Value::Int(0),
                Value::Text("true".into()),
                Value::Text("false".into())
            ]
        )
        .unwrap(),
        Value::Text("false".into())
    );
    // Non-empty string is true
    assert_eq!(
        call(
            "if",
            &[Value::Text("hello".into()), Value::Int(1), Value::Int(0)]
        )
        .unwrap(),
        Value::Int(1)
    );
    // Empty string is false
    assert_eq!(
        call(
            "if",
            &[Value::Text("".into()), Value::Int(1), Value::Int(0)]
        )
        .unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_if_fn_with_floats() {
    // Non-zero float is true
    assert_eq!(
        call("if", &[Value::Float(0.1), Value::Int(1), Value::Int(0)]).unwrap(),
        Value::Int(1)
    );
    // Zero float is false
    assert_eq!(
        call("if", &[Value::Float(0.0), Value::Int(1), Value::Int(0)]).unwrap(),
        Value::Int(0)
    );
    // Negative float is true
    assert_eq!(
        call("if", &[Value::Float(-1.5), Value::Int(1), Value::Int(0)]).unwrap(),
        Value::Int(1)
    );
}

#[test]
fn test_if_fn_with_lists() {
    // Non-empty list is true
    assert_eq!(
        call(
            "if",
            &[
                Value::List([Value::Int(1), Value::Int(2)].into()),
                Value::Text("true".into()),
                Value::Text("false".into())
            ]
        )
        .unwrap(),
        Value::Text("true".into())
    );
    // Empty list is false
    assert_eq!(
        call(
            "if",
            &[
                Value::List([].into()),
                Value::Text("true".into()),
                Value::Text("false".into())
            ]
        )
        .unwrap(),
        Value::Text("false".into())
    );
}

#[test]
fn test_if_fn_nested() {
    // Nested if expressions
    let result = call(
        "if",
        &[
            Value::Bool(true),
            call("if", &[Value::Bool(false), Value::Int(1), Value::Int(2)]).unwrap(),
            Value::Int(3),
        ],
    );
    assert_eq!(result.unwrap(), Value::Int(2));
}

#[test]
fn test_default_fn() {
    // null returns fallback
    assert_eq!(
        call("default", &[Value::Null, Value::Text("fallback".into())]).unwrap(),
        Value::Text("fallback".into())
    );
    // false returns fallback
    assert_eq!(
        call("default", &[Value::Bool(false), Value::Int(0)]).unwrap(),
        Value::Int(0)
    );
    // non-null returns original
    assert_eq!(
        call(
            "default",
            &[Value::Text("value".into()), Value::Text("fallback".into()),]
        )
        .unwrap(),
        Value::Text("value".into())
    );
}

#[test]
fn test_default_fn_with_truthy_values() {
    // true returns original
    assert_eq!(
        call(
            "default",
            &[Value::Bool(true), Value::Text("fallback".into())]
        )
        .unwrap(),
        Value::Bool(true)
    );
    // Non-zero int returns original
    assert_eq!(
        call("default", &[Value::Int(42), Value::Int(0)]).unwrap(),
        Value::Int(42)
    );
    // Zero int returns fallback (treated as falsy)
    assert_eq!(
        call("default", &[Value::Int(0), Value::Int(999)]).unwrap(),
        Value::Int(999)
    );
}

#[test]
fn test_default_fn_with_floats() {
    // Non-zero float returns original
    assert_eq!(
        call("default", &[Value::Float(3.14), Value::Float(0.0)]).unwrap(),
        Value::Float(3.14)
    );
    // Zero float returns fallback
    assert_eq!(
        call("default", &[Value::Float(0.0), Value::Float(999.0)]).unwrap(),
        Value::Float(999.0)
    );
}

#[test]
fn test_default_fn_with_strings() {
    // Non-empty string returns original
    assert_eq!(
        call(
            "default",
            &[Value::Text("hello".into()), Value::Text("fallback".into())]
        )
        .unwrap(),
        Value::Text("hello".into())
    );
    // Empty string returns fallback (treated as falsy)
    assert_eq!(
        call(
            "default",
            &[Value::Text("".into()), Value::Text("fallback".into())]
        )
        .unwrap(),
        Value::Text("fallback".into())
    );
}

#[test]
fn test_default_fn_with_lists() {
    // Non-empty list returns original
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    assert_eq!(call("default", &[list.clone(), Value::Null]).unwrap(), list);
    // Empty list returns fallback
    assert_eq!(
        call(
            "default",
            &[Value::List([].into()), Value::Text("empty".into())]
        )
        .unwrap(),
        Value::Text("empty".into())
    );
}

#[test]
fn test_default_fn_chaining() {
    // Chain multiple defaults
    let result = call(
        "default",
        &[
            Value::Null,
            call("default", &[Value::Null, Value::Text("final".into())]).unwrap(),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("final".into()));

    // First non-null wins
    let result = call(
        "default",
        &[
            Value::Null,
            call("default", &[Value::Int(42), Value::Text("final".into())]).unwrap(),
        ],
    );
    assert_eq!(result.unwrap(), Value::Int(42));
}

#[test]
fn test_default_fn_same_type() {
    // Both value and fallback are same type
    assert_eq!(
        call("default", &[Value::Int(10), Value::Int(20)]).unwrap(),
        Value::Int(10)
    );
    assert_eq!(
        call("default", &[Value::Int(0), Value::Int(20)]).unwrap(),
        Value::Int(20)
    );
}

#[test]
fn test_if_integration() {
    let row: Vec<String> = vec![];
    assert_eq!(
        eval_expr("if(true, 1, 0)", &row, None).unwrap().to_string(),
        "1"
    );
    assert_eq!(
        eval_expr("if(false, 1, 0)", &row, None)
            .unwrap()
            .to_string(),
        "0"
    );

    // Using expression as condition
    let row: Vec<String> = vec!["10".to_string(), "5".to_string()];
    assert_eq!(
        eval_expr("if(@1 > @2, \"greater\", \"less or equal\")", &row, None)
            .unwrap()
            .to_string(),
        "greater"
    );
}

#[test]
fn test_default_integration() {
    let row: Vec<String> = vec![];
    assert_eq!(
        eval_expr("default(null, \"fallback\")", &row, None)
            .unwrap()
            .to_string(),
        "fallback"
    );
    assert_eq!(
        eval_expr("default(\"value\", \"fallback\")", &row, None)
            .unwrap()
            .to_string(),
        "value"
    );
}
