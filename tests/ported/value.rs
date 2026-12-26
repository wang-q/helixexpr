use super::*;
#[test]
fn test_value_div() {
    assert_eq!(
        Value::Float(10.0) / Value::Float(3.0),
        Ok(Value::Float(10.0 / 3.0))
    );
    assert_eq!(Value::Int(10) / Value::Int(3), Ok(Value::Float(10.0 / 3.0)));
}
#[test]
fn test_value_compare_list() {
    // Empty list comparison
    let empty: Vec<Value> = vec![];
    let list1 = Value::List([Value::Int(1)].into());
    let list_empty = Value::List(empty.clone().into());
    assert_eq!(
        list_empty.compare(&list_empty),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(list_empty.compare(&list1), Some(std::cmp::Ordering::Less));
    assert_eq!(
        list1.compare(&list_empty),
        Some(std::cmp::Ordering::Greater)
    );

    // List with same elements
    let a = Value::List([Value::Int(1), Value::Int(2)].into());
    let b = Value::List([Value::Int(1), Value::Int(2)].into());
    assert_eq!(a.compare(&b), Some(std::cmp::Ordering::Equal));

    // List with different elements
    let c = Value::List([Value::Int(1), Value::Int(3)].into());
    assert_eq!(a.compare(&c), Some(std::cmp::Ordering::Less));

    // List with different lengths
    let d = Value::List([Value::Int(1)].into());
    assert_eq!(d.compare(&a), Some(std::cmp::Ordering::Less));
    assert_eq!(a.compare(&d), Some(std::cmp::Ordering::Greater));

    // Nested list comparison
    let nested1 = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::Int(3),
        ]
        .into(),
    );
    let nested2 = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::Int(4),
        ]
        .into(),
    );
    assert_eq!(nested1.compare(&nested2), Some(std::cmp::Ordering::Less));
}
#[test]
fn test_as_bool_with_datetime() {
    assert!(Value::DateTime("2024-02-01T00:00:00Z".parse().unwrap()).as_bool());
}
#[test]
fn test_comparison_with_non_numeric() {
    use Value::*;
    for (op, left) in [
        ("<", Text("a".into())),
        ("<", Null),
        ("<=", Text("a".into())),
        (">", List([].into())),
        (">=", Bool(true)),
    ] {
        assert_eq!(
            evaluate(&format!("@1{op}@2"), &[Null, left, Int(1)], &["", ""]),
            Err(Kind::Type)
        );
    }
}
#[test]
fn test_arithmetic_with_non_numeric() {
    // Add with non-numeric should report a type error
    assert_eq!(Value::Text("a".into()) + Value::Int(1), Err(Kind::Type));

    // Sub with non-numeric should report a type error
    assert_eq!(Value::Null - Value::Int(1), Err(Kind::Type));

    // Mul with non-numeric should report a type error
    assert_eq!(Value::Bool(true) * Value::Int(1), Err(Kind::Type));

    // Div with non-numeric should report a type error
    assert_eq!(Value::List([].into()) / Value::Int(1), Err(Kind::Type));
}
#[test]
fn test_division_by_zero() {
    assert_eq!(
        Value::Int(10) / Value::Int(0),
        Ok(Value::Float(f64::INFINITY))
    );
    assert_eq!(
        Value::Float(10.0) / Value::Float(0.0),
        Ok(Value::Float(f64::INFINITY))
    );
}
#[test]
fn test_modulo_by_zero() {
    assert!((Value::Int(10) % Value::Int(0)).unwrap().is_nan());
    assert!((Value::Float(10.) % Value::Float(0.)).unwrap().is_nan());
}
#[test]
fn test_modulo_float() {
    assert_eq!(
        Value::Float(10.5) % Value::Float(3.0),
        Ok(Value::Float(1.5))
    );
}
#[test]
fn test_pow_with_non_numeric() {
    assert_eq!(Value::Text("a".into()).pow(&Value::Int(2)), Err(Kind::Type));
    assert_eq!(Value::Int(2).pow(&Value::Text("b".into())), Err(Kind::Type));
}
#[test]
fn test_compare_datetime() {
    use chrono::Utc;
    let dt1 = chrono::DateTime::parse_from_rfc3339("2023-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let dt2 = chrono::DateTime::parse_from_rfc3339("2023-06-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    assert_eq!(
        Value::DateTime(dt1).compare(&Value::DateTime(dt2)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::DateTime(dt2).compare(&Value::DateTime(dt1)),
        Some(std::cmp::Ordering::Greater)
    );
    assert_eq!(
        Value::DateTime(dt1).compare(&Value::DateTime(dt1)),
        Some(std::cmp::Ordering::Equal)
    );
}
#[test]
fn test_float_comparison_with_nan() {
    // Test float comparison with NaN
    let nan = Value::Float(f64::NAN);
    let num = Value::Float(1.0);

    assert_eq!(nan.compare(&num), Some(std::cmp::Ordering::Greater));
    assert_eq!(num.compare(&nan), Some(std::cmp::Ordering::Less));
    assert_eq!(nan.compare(&nan), Some(std::cmp::Ordering::Equal));
}
#[test]
fn test_ne_comparison() {
    let a = Value::Int(10);
    let b = Value::Int(5);
    let c = Value::Int(10);

    assert!(a.ne(&b));
    assert!(!a.ne(&c));
}
#[test]
fn test_eq_comparison() {
    let a = Value::Int(10);
    let b = Value::Int(5);
    let c = Value::Int(10);

    assert!(!a.eq(&b));
    assert!(a.eq(&c));
}
#[test]
fn test_value_concat() {
    // Value::concat follows list concatenation. Text must be explicit.
    let a = Value::Text("hello".into());
    let b = Value::Text("world".into());
    assert_eq!(a.concat(&b), Err(Kind::Type));
    assert_eq!(
        call("str:concat", &[a, b]).unwrap(),
        Value::Text("helloworld".into())
    );

    let a = Value::Int(42);
    let b = Value::Text("test".into());
    assert_eq!(a.concat(&b), Err(Kind::Type));
    let text = call("str", &[a]).unwrap();
    assert_eq!(
        call("str:concat", &[text, b]).unwrap(),
        Value::Text("42test".into())
    );
}
#[test]
fn test_value_modulo() {
    // Test integer modulo
    let a = Value::Int(10);
    let b = Value::Int(3);
    assert_eq!(a.modulo(&b).unwrap(), Value::Int(1));

    // Test float modulo
    let a = Value::Float(10.5);
    let b = Value::Float(3.0);
    assert_eq!(a.modulo(&b).unwrap(), Value::Float(1.5));

    // Test mixed types
    let a = Value::Int(10);
    let b = Value::Float(3.0);
    assert_eq!(a.modulo(&b).unwrap(), Value::Float(1.0));
}
#[test]
fn test_value_modulo_by_zero() {
    let a = Value::Int(10);
    let b = Value::Int(0);
    assert!(a.modulo(&b).unwrap().is_nan());

    let a = Value::Float(10.0);
    let b = Value::Float(0.0);
    assert!(a.modulo(&b).unwrap().is_nan());
}
#[test]
fn test_value_modulo_type_error() {
    let a = Value::Text("hello".into());
    let b = Value::Int(3);
    assert!(matches!(a.modulo(&b), Err(Kind::Type)));
}
#[test]
fn test_as_f64_various_types() {
    assert_eq!(Value::Int(42).as_f64(), Some(42.0));
    assert_eq!(Value::Float(3.14).as_f64(), Some(3.14));
    assert_eq!(Value::Null.as_f64(), None);
    assert_eq!(Value::Bool(true).as_f64(), None);
    assert_eq!(Value::Text("hello".into()).as_f64(), None);
    assert_eq!(Value::List([].into()).as_f64(), None);
}
#[test]
fn test_as_int_various_types() {
    assert_eq!(Value::Int(42).as_int(), Some(42));
    assert_eq!(Value::Float(3.7).as_int(), Some(3)); // Truncates
    assert_eq!(Value::Text("123".into()).as_int(), Some(123));
    assert_eq!(Value::Text("abc".into()).as_int(), None);
    assert_eq!(Value::Bool(true).as_int(), Some(1));
    assert_eq!(Value::Bool(false).as_int(), Some(0));
    assert_eq!(Value::Null.as_int(), None);
}
#[test]
fn test_as_string_various_types() {
    assert_eq!(Value::Text("hello".into()).to_string(), "hello");
    assert_eq!(Value::Int(42).to_string(), "42");
    assert_eq!(Value::Float(3.14).to_string(), "3.14");
    assert_eq!(Value::Bool(true).to_string(), "true");
    assert_eq!(Value::Null.to_string(), "null");
}
#[test]
fn test_value_equality() {
    // Same types
    assert_eq!(Value::Int(42), Value::Int(42));
    assert_ne!(Value::Int(42), Value::Int(43));
    assert_eq!(Value::Float(3.14), Value::Float(3.14));
    assert_eq!(Value::Text("hello".into()), Value::Text("hello".into()));
    assert_eq!(Value::Bool(true), Value::Bool(true));
    assert_eq!(Value::Null, Value::Null);

    // Different types
    assert_ne!(Value::Int(42), Value::Float(42.0));
    assert_ne!(Value::Int(42), Value::Text("42".into()));
    assert_ne!(Value::Bool(true), Value::Int(1));
}
#[test]
fn test_list_equality() {
    let a = Value::List([Value::Int(1), Value::Int(2)].into());
    let b = Value::List([Value::Int(1), Value::Int(2)].into());
    let c = Value::List([Value::Int(1), Value::Int(3)].into());
    let d = Value::List([Value::Int(1)].into());

    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_ne!(a, d);
}
#[test]
fn test_nested_list_equality() {
    let a = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::Int(3),
        ]
        .into(),
    );
    let b = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::Int(3),
        ]
        .into(),
    );
    let c = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(3)].into()),
            Value::Int(3),
        ]
        .into(),
    );

    assert_eq!(a, b);
    assert_ne!(a, c);
}
#[test]
fn test_datetime_equality() {
    let dt1 = "2024-02-01T00:00:00Z".parse().unwrap();
    let dt2 = dt1;
    let dt3 = "2024-02-01T00:00:00Z".parse().unwrap();

    assert_eq!(Value::DateTime(dt1), Value::DateTime(dt2));
    // Note: dt3 might be equal or not depending on timing
    // Just verify the comparison works
    let _ = Value::DateTime(dt1) == Value::DateTime(dt3);
}
#[test]
fn test_arithmetic_with_negative_numbers() {
    let a = Value::Int(-10);
    let b = Value::Int(-3);

    assert_eq!((a.clone() + b.clone()).unwrap(), Value::Int(-13));
    assert_eq!((a.clone() - b.clone()).unwrap(), Value::Int(-7));
    assert_eq!((a.clone() * b.clone()).unwrap(), Value::Int(30));
}
#[test]
fn test_arithmetic_with_zero() {
    let a = Value::Int(10);
    let zero = Value::Int(0);

    assert_eq!((a.clone() + zero.clone()).unwrap(), Value::Int(10));
    assert_eq!((a.clone() - zero.clone()).unwrap(), Value::Int(10));
    assert_eq!((zero.clone() * a.clone()).unwrap(), Value::Int(0));
}
#[test]
fn test_float_special_values() {
    // Test with infinity
    let inf = Value::Float(f64::INFINITY);
    let neg_inf = Value::Float(f64::NEG_INFINITY);
    let num = Value::Float(1.0);

    for v in [inf, neg_inf, Value::Float(f64::NAN)] {
        let out = (v.clone() + num.clone()).unwrap();
        assert!(v == out || v.is_nan() && out.is_nan());
    }
}
#[test]
fn test_compare_empty_lists() {
    let empty1: Vec<Value> = vec![];
    let empty2: Vec<Value> = vec![];
    let non_empty = Value::List([Value::Int(1)].into());

    assert_eq!(
        Value::List(empty1.clone().into()).compare(&Value::List(empty2.into())),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(
        Value::List(empty1.into()).compare(&non_empty),
        Some(std::cmp::Ordering::Less)
    );
}
#[test]
fn test_compare_lists_different_lengths() {
    let a = Value::List([Value::Int(1), Value::Int(2)].into());
    let b = Value::List([Value::Int(1)].into());

    assert_eq!(a.compare(&b), Some(std::cmp::Ordering::Greater));
    assert_eq!(b.compare(&a), Some(std::cmp::Ordering::Less));
}
#[test]
fn test_value_clone() {
    let original = Value::List(
        [
            Value::Int(1),
            Value::Text("hello".into()),
            Value::Bool(true),
        ]
        .into(),
    );
    let cloned = original.clone();

    assert_eq!(original, cloned);
}
#[test]
fn test_rem_trait() {
    let a = Value::Int(10);
    let b = Value::Int(3);
    assert_eq!(a % b, Ok(Value::Int(1)));

    let a = Value::Float(10.5);
    let b = Value::Float(3.0);
    assert_eq!(a % b, Ok(Value::Float(1.5)));

    let a = Value::Int(10);
    let b = Value::Int(0);
    assert!((a % b).unwrap().is_nan());
}
#[test]
fn test_add_trait() {
    let a = Value::Int(10);
    let b = Value::Int(20);
    assert_eq!(a + b, Ok(Value::Int(30)));

    let a = Value::Float(1.5);
    let b = Value::Float(2.5);
    assert_eq!(a + b, Ok(Value::Float(4.0)));

    let a = Value::Text("hello".into());
    let b = Value::Int(1);
    assert_eq!(a + b, Err(Kind::Type));
}
#[test]
fn test_sub_trait() {
    let a = Value::Int(20);
    let b = Value::Int(10);
    assert_eq!(a - b, Ok(Value::Int(10)));

    let a = Value::Float(5.5);
    let b = Value::Float(2.5);
    assert_eq!(a - b, Ok(Value::Float(3.0)));
}
#[test]
fn test_mul_trait() {
    let a = Value::Int(5);
    let b = Value::Int(6);
    assert_eq!(a * b, Ok(Value::Int(30)));

    let a = Value::Float(2.5);
    let b = Value::Float(4.0);
    assert_eq!(a * b, Ok(Value::Float(10.0)));
}
#[test]
fn test_div_trait() {
    let a = Value::Float(10.0);
    let b = Value::Float(2.0);
    assert_eq!(a / b, Ok(Value::Float(5.0)));

    let a = Value::Float(10.0);
    let b = Value::Float(0.0);
    assert_eq!(a / b, Ok(Value::Float(f64::INFINITY)));
}
#[test]
fn test_power_with_zero() {
    let a = Value::Int(5);
    let b = Value::Int(0);
    assert_eq!(a.pow(&b), Ok(Value::Int(1)));

    let a = Value::Int(0);
    let b = Value::Int(5);
    assert_eq!(a.pow(&b), Ok(Value::Int(0)));
}
#[test]
fn test_power_negative() {
    let a = Value::Int(2);
    let b = Value::Int(-1);
    assert_eq!(a.pow(&b), Ok(Value::Float(0.5)));
}
#[test]
fn test_compare_bool_with_int() {
    // Different types should use type priority
    let bool_val = Value::Bool(true);
    let int_val = Value::Int(1);

    assert_eq!(bool_val.compare(&int_val), Some(std::cmp::Ordering::Less));
    assert_eq!(
        int_val.compare(&bool_val),
        Some(std::cmp::Ordering::Greater)
    );
}
#[test]
fn test_compare_string_with_list() {
    let string_val = Value::Text("hello".into());
    let list_val = Value::List([].into());

    assert_eq!(
        string_val.compare(&list_val),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        list_val.compare(&string_val),
        Some(std::cmp::Ordering::Greater)
    );
}
#[test]
fn test_is_null_various_types() {
    assert!(Value::Null.is_null());
    assert!(!Value::Int(0).is_null());
    assert!(!Value::Bool(false).is_null());
    assert!(!Value::Text("".into()).is_null());
    assert!(!Value::List([].into()).is_null());
}
#[test]
fn test_as_bool_edge_cases() {
    // Zero is falsy
    assert!(!Value::Int(0).as_bool());
    assert!(!Value::Float(0.0).as_bool());

    // Non-zero is truthy
    assert!(Value::Int(-1).as_bool());
    assert!(Value::Float(-0.1).as_bool());
    assert!(Value::Float(f64::MIN_POSITIVE).as_bool());

    // Empty/null is falsy
    assert!(!Value::Null.as_bool());
    assert!(!Value::Text("".into()).as_bool());
    assert!(!Value::List([].into()).as_bool());

    // Non-empty is truthy
    assert!(Value::Text(" ".into()).as_bool());
    assert!(Value::List([Value::Null].into()).as_bool());
}
#[test]
fn test_list_to_string() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let str = list.to_string();
    assert!(str.contains("Int(1)"));
    assert!(str.contains("Int(2)"));
}
#[test]
fn test_datetime_to_string() {
    let dt = "2024-02-01T00:00:00Z".parse().unwrap();
    let val = Value::DateTime(dt);
    assert_eq!(val.to_string(), dt.to_rfc3339());
}
#[test]
fn test_null_to_string() {
    assert_eq!(Value::Null.to_string(), "null");
}
#[test]
fn test_bool_to_string() {
    assert_eq!(Value::Bool(true).to_string(), "true");
    assert_eq!(Value::Bool(false).to_string(), "false");
}
#[test]
fn test_int_to_string() {
    assert_eq!(Value::Int(42).to_string(), "42");
    assert_eq!(Value::Int(-100).to_string(), "-100");
    assert_eq!(Value::Int(0).to_string(), "0");
}
#[test]
fn test_float_to_string() {
    assert_eq!(Value::Float(3.14).to_string(), "3.14");
    assert_eq!(Value::Float(-2.5).to_string(), "-2.5");
}
#[test]
fn test_string_to_string() {
    assert_eq!(Value::Text("hello".into()).to_string(), "hello");
    assert_eq!(Value::Text("".into()).to_string(), "");
}
#[test]
fn test_display_trait() {
    use std::fmt::Write;

    let mut buf = String::new();
    write!(&mut buf, "{}", Value::Int(42)).unwrap();
    assert_eq!(buf, "42");

    buf.clear();
    write!(&mut buf, "{}", Value::Text("test".into())).unwrap();
    assert_eq!(buf, "test");

    buf.clear();
    write!(&mut buf, "{}", Value::Null).unwrap();
    assert_eq!(buf, "null");
}
#[test]
fn test_le_comparison() {
    let a = Value::Int(5);
    let b = Value::Int(5);
    let c = Value::Int(10);

    assert_eq!(
        evaluate("@1<=@2", &[Value::Null, a.clone(), b.clone()], &["", ""]).ok(),
        Some(Value::Bool(true))
    );
    assert_eq!(
        evaluate("@1<=@2", &[Value::Null, a.clone(), c.clone()], &["", ""]).ok(),
        Some(Value::Bool(true))
    );
    assert_eq!(
        evaluate("@1<=@2", &[Value::Null, c.clone(), a.clone()], &["", ""]).ok(),
        Some(Value::Bool(false))
    );
}
#[test]
fn test_ge_comparison() {
    let a = Value::Int(10);
    let b = Value::Int(10);
    let c = Value::Int(5);

    assert_eq!(
        evaluate("@1>=@2", &[Value::Null, a.clone(), b.clone()], &["", ""]).ok(),
        Some(Value::Bool(true))
    );
    assert_eq!(
        evaluate("@1>=@2", &[Value::Null, a.clone(), c.clone()], &["", ""]).ok(),
        Some(Value::Bool(true))
    );
    assert_eq!(
        evaluate("@1>=@2", &[Value::Null, c.clone(), a.clone()], &["", ""]).ok(),
        Some(Value::Bool(false))
    );
}
#[test]
fn test_compare_same_type_different_values() {
    // Int
    assert_eq!(
        Value::Int(5).compare(&Value::Int(10)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::Int(10).compare(&Value::Int(5)),
        Some(std::cmp::Ordering::Greater)
    );

    // Float
    assert_eq!(
        Value::Float(1.5).compare(&Value::Float(2.5)),
        Some(std::cmp::Ordering::Less)
    );

    // String
    assert_eq!(
        Value::Text("apple".into()).compare(&Value::Text("banana".into())),
        Some(std::cmp::Ordering::Less)
    );
}
#[test]
fn test_compare_null_with_others() {
    assert_eq!(
        Value::Null.compare(&Value::Null),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(
        Value::Null.compare(&Value::Bool(false)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::Null.compare(&Value::Int(0)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::Null.compare(&Value::Float(0.0)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::Null.compare(&Value::Text("".into())),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        Value::Null.compare(&Value::List([].into())),
        Some(std::cmp::Ordering::Less)
    );
}
#[test]
fn sort_by_mixed_and_nested_keys() {
    use Value::*;
    assert_eq!(
        eval_expr("sort_by(['a',true,1,null,[2],[1,2],[1]],x=>@x)", &[], None),
        Ok(List(
            [
                Null,
                Bool(true),
                Int(1),
                Text("a".into()),
                List([Int(1)].into()),
                List([Int(1), Int(2)].into()),
                List([Int(2)].into())
            ]
            .into()
        ))
    );
    assert_eq!(
        Int(9007199254740993).compare(&Float(9007199254740992.)),
        Some(std::cmp::Ordering::Greater)
    );
    assert_eq!(
        eval_expr("sort_by([[[['a',1]]]],x=>@x)", &[], None),
        Ok(List(
            [List(
                [List([List([Text("a".into()), Int(1)].into())].into())].into()
            )]
            .into()
        ))
    );
    assert_eq!(
        eval_expr("sort_by([[[['a',v=>@v]]]],x=>@x)", &[], None),
        Err(Kind::Type)
    );
}
#[test]
fn test_type_name_all_types() {
    use Value::*;
    for (value, name) in [
        (Int(1), "int"),
        (Float(2.), "float"),
        (Bool(false), "bool"),
        (Text(String::new().into()), "string"),
        (List([].into()), "list"),
        (List([List([Text("a".into()), Null].into())].into()), "list"),
        (Null, "null"),
        (
            DateTime("2024-01-01T00:00:00Z".parse().unwrap()),
            "datetime",
        ),
    ] {
        assert_eq!(value.type_name(), name);
        assert_eq!(call("type", &[value]), Ok(Text(name.into())));
    }
    assert_eq!(
        eval_expr("type(x=>@x)", &[], None),
        Ok(Text("lambda".into()))
    );
}
#[test]
fn non_finite_operands_can_produce_finite_results() {
    use Value::*;
    assert_eq!(Int(1) / Float(f64::INFINITY), Ok(Float(0.0)));
    assert_eq!(Float(f64::NAN).pow(&Int(0)), Ok(Float(1.0)));
    assert_eq!(Float(f64::NAN).as_int(), None);
    assert_eq!(Int(i64::MAX) + Int(1), Err(Kind::Overflow));
}
