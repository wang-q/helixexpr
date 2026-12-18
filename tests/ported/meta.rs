use super::*;

#[test]
fn test_type_int() {
    let result = call("type", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Text("int".to_string()));
}

#[test]
fn test_type_float() {
    let result = call("type", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Text("float".to_string()));
}

#[test]
fn test_type_string() {
    let result = call("type", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("string".to_string()));
}

#[test]
fn test_type_bool() {
    let result = call("type", &[Value::Bool(true)]);
    assert_eq!(result.unwrap(), Value::Text("bool".to_string()));
}

#[test]
fn test_type_bool_false() {
    let result = call("type", &[Value::Bool(false)]);
    assert_eq!(result.unwrap(), Value::Text("bool".to_string()));
}

#[test]
fn test_type_null() {
    let result = call("type", &[Value::Null]);
    assert_eq!(result.unwrap(), Value::Text("null".to_string()));
}

#[test]
fn test_type_list() {
    let result = call("type", &[Value::List(vec![])]);
    assert_eq!(result.unwrap(), Value::Text("list".to_string()));
}

#[test]
fn test_type_list_with_elements() {
    let result = call("type", &[Value::List(vec![Value::Int(1), Value::Int(2)])]);
    assert_eq!(result.unwrap(), Value::Text("list".to_string()));
}

#[test]
fn test_type_wrong_arity_zero_args() {
    let result = call("type", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_type_wrong_arity_multiple_args() {
    let result = call("type", &[Value::Int(1), Value::Int(2)]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_type_with_datetime() {
    let result = call(
        "type",
        &[Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap())],
    );
    assert_eq!(result.unwrap(), Value::Text("datetime".to_string()));
}

#[test]
fn test_type_with_int_arg() {
    // Test type() with int argument (valid)
    let result = call("type", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Text("int".to_string()));
}

#[test]
fn test_type_with_float_arg() {
    // Test type() with float argument (valid)
    let result = call("type", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Text("float".to_string()));
}

#[test]
fn test_is_null_with_null() {
    let result = call("is_null", &[Value::Null]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_null_with_string() {
    let result = call("is_null", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_int_with_int() {
    let result = call("is_int", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_int_with_float() {
    let result = call("is_int", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_float_with_float() {
    let result = call("is_float", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_float_with_int() {
    let result = call("is_float", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_numeric_with_int() {
    let result = call("is_numeric", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_numeric_with_float() {
    let result = call("is_numeric", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_numeric_with_string() {
    let result = call("is_numeric", &[Value::Text("42".to_string())]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_string_with_string() {
    let result = call("is_string", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_string_with_int() {
    let result = call("is_string", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_bool_with_bool() {
    let result = call("is_bool", &[Value::Bool(true)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_bool_with_false() {
    let result = call("is_bool", &[Value::Bool(false)]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_bool_with_string() {
    let result = call("is_bool", &[Value::Text("true".to_string())]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_list_with_list() {
    let result = call("is_list", &[Value::List(vec![])]);
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_list_with_list_elements() {
    let result = call(
        "is_list",
        &[Value::List(vec![Value::Int(1), Value::Int(2)])],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_is_list_with_string() {
    let result = call("is_list", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_is_null_wrong_arity() {
    let result = call("is_null", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_int_wrong_arity() {
    let result = call("is_int", &[Value::Int(1), Value::Int(2)]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_float_wrong_arity_zero_args() {
    let result = call("is_float", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_float_wrong_arity_multiple_args() {
    let result = call("is_float", &[Value::Float(1.0), Value::Float(2.0)]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_numeric_wrong_arity_zero_args() {
    let result = call("is_numeric", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_numeric_wrong_arity_multiple_args() {
    let result = call("is_numeric", &[Value::Int(1), Value::Int(2)]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_string_wrong_arity_zero_args() {
    let result = call("is_string", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_string_wrong_arity_multiple_args() {
    let result = call(
        "is_string",
        &[Value::Text("a".to_string()), Value::Text("b".to_string())],
    );
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_bool_wrong_arity_zero_args() {
    let result = call("is_bool", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_bool_wrong_arity_multiple_args() {
    let result = call("is_bool", &[Value::Bool(true), Value::Bool(false)]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_list_wrong_arity_zero_args() {
    let result = call("is_list", &[]);
    assert_eq!(result, Err(Kind::Arity));
}

#[test]
fn test_is_list_wrong_arity_multiple_args() {
    let result = call("is_list", &[Value::List(vec![]), Value::List(vec![])]);
    assert_eq!(result, Err(Kind::Arity));
}
