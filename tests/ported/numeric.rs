use super::*;

#[test]
fn test_min_no_args() {
    assert!(call("min", &[]).is_err());
}

#[test]
fn test_min_with_null_and_list() {
    // Null should be skipped, List should be skipped
    assert_eq!(
        call(
            "min",
            &[
                Value::Null,
                Value::Int(5),
                Value::List(vec![]),
                Value::Int(3)
            ]
        )
        .unwrap(),
        Value::Int(3)
    );
}

#[test]
fn test_max_no_args() {
    assert!(call("max", &[]).is_err());
}

#[test]
fn test_pow_string() {
    assert_eq!(
        call(
            "pow",
            &[Value::Text("2".to_string()), Value::Text("3".to_string())]
        )
        .unwrap(),
        Value::Float(8.0)
    );
}

#[test]
fn test_trigonometric_edge_cases() {
    // sin(π) ≈ 0
    assert!(
        (call("sin", &[Value::Float(std::f64::consts::PI)])
            .unwrap()
            .as_float()
            .unwrap()
            - 0.0)
            .abs()
            < 1e-10
    );
    // cos(π/2) ≈ 0
    assert!(
        (call("cos", &[Value::Float(std::f64::consts::PI / 2.0)])
            .unwrap()
            .as_float()
            .unwrap()
            - 0.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_ln_zero() {
    assert_eq!(
        call("ln", &[Value::Float(0.)]),
        Ok(Value::Float(f64::NEG_INFINITY))
    );
}

#[test]
fn test_log10_negative() {
    assert!(call("log10", &[Value::Float(-1.)]).unwrap().is_nan());
}

#[test]
fn test_exp_zero() {
    assert_eq!(
        call("exp", &[Value::Float(0.0)]).unwrap(),
        Value::Float(1.0)
    );
}

#[test]
fn test_max_string_values() {
    assert_eq!(
        call(
            "max",
            &[Value::Text("10".to_string()), Value::Text("5".to_string())]
        )
        .unwrap(),
        Value::Int(10)
    );
}

#[test]
fn test_int_large_number() {
    assert_eq!(
        call("int", &[Value::Int(9007199254740992i64)]).unwrap(),
        Value::Int(9007199254740992i64)
    );
}

#[test]
fn test_float_negative_string() {
    assert_eq!(
        call("float", &[Value::Text("-3.14".to_string())]).unwrap(),
        Value::Float(-3.14)
    );
}

#[test]
fn test_float_scientific_notation() {
    assert_eq!(
        call("float", &[Value::Text("1e10".to_string())]).unwrap(),
        Value::Float(1e10)
    );
}

#[test]
fn test_pow_fractional() {
    assert!(
        (call("pow", &[Value::Float(4.0), Value::Float(0.5)])
            .unwrap()
            .as_float()
            .unwrap()
            - 2.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_pow_bool() {
    assert_eq!(
        call("pow", &[Value::Bool(true), Value::Bool(true)]).unwrap(),
        Value::Float(1.0)
    );
}

#[test]
fn test_exp_negative() {
    assert!(
        (call("exp", &[Value::Float(-1.0)])
            .unwrap()
            .as_float()
            .unwrap()
            - 1.0 / std::f64::consts::E)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_datetime_type_errors() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    assert!(call("abs", std::slice::from_ref(&dt)).is_err());
    assert!(call("round", std::slice::from_ref(&dt)).is_err());
    assert!(call("int", std::slice::from_ref(&dt)).is_err());
    assert!(call("float", std::slice::from_ref(&dt)).is_err());
    assert!(call("ceil", std::slice::from_ref(&dt)).is_err());
    assert!(call("floor", std::slice::from_ref(&dt)).is_err());
    assert!(call("sqrt", std::slice::from_ref(&dt)).is_err());
    assert!(call("pow", &[dt.clone(), Value::Int(2)]).is_err());
    assert!(call("sin", std::slice::from_ref(&dt)).is_err());
    assert!(call("cos", std::slice::from_ref(&dt)).is_err());
    assert!(call("tan", std::slice::from_ref(&dt)).is_err());
    assert!(call("ln", std::slice::from_ref(&dt)).is_err());
    assert!(call("log10", std::slice::from_ref(&dt)).is_err());
    assert!(call("exp", std::slice::from_ref(&dt)).is_err());
}

#[test]
fn test_special_float_values() {
    for arg in [f64::INFINITY, f64::NAN] {
        let v = call("sqrt", &[Value::Float(arg)]).unwrap();
        assert!(v == Value::Float(arg) || arg.is_nan() && v.is_nan());
    }
    assert_eq!(
        call("exp", &[Value::Float(f64::INFINITY)]),
        Ok(Value::Float(f64::INFINITY))
    );
    // exp of large negative
    assert_eq!(
        call("exp", &[Value::Float(-1000.0)])
            .unwrap()
            .as_float()
            .unwrap(),
        0.0
    );
}

#[test]
fn test_min_with_list() {
    // List should be skipped in min
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert_eq!(call("min", &[list, Value::Int(5)]).unwrap(), Value::Int(5));
}

#[test]
fn test_max_with_list() {
    // List should be skipped in max
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert_eq!(call("max", &[list, Value::Int(5)]).unwrap(), Value::Int(5));
}

#[test]
fn test_int_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("int", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_float_invalid_string_error() {
    let result = call("float", &[Value::Text("not-a-number".to_string())]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_pow_with_list_base_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("pow", &[list, Value::Int(2)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_pow_with_datetime_base_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("pow", &[dt, Value::Int(2)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_pow_with_list_exp_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("pow", &[Value::Int(2), list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_pow_with_datetime_exp_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("pow", &[Value::Int(2), dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_sin_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("sin", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_sin_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("sin", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_cos_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("cos", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_cos_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("cos", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_tan_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("tan", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_tan_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("tan", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_ln_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("ln", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_ln_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("ln", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_log10_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("log10", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_log10_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("log10", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_exp_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("exp", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_exp_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("exp", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_sqrt_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("sqrt", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_sqrt_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("sqrt", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_int_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("int", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_float_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("float", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_float_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("float", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_ceil_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("ceil", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_ceil_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("ceil", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_floor_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("floor", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_floor_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("floor", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_abs_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("abs", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_abs_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("abs", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_round_with_list_error() {
    let list = Value::List(vec![Value::Int(1)]);
    let result = call("round", &[list]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_round_with_datetime_error() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let result = call("round", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_abs_integration() {
    let row: Vec<String> = vec!["-5".to_string()];
    assert_eq!(eval_expr("abs(@1)", &row, None).unwrap().to_string(), "5");

    let row: Vec<String> = vec!["-3.14".to_string()];
    assert_eq!(
        eval_expr("abs(@1)", &row, None).unwrap().to_string(),
        "3.14"
    );
}

#[test]
fn test_round_integration() {
    let row: Vec<String> = vec!["3.7".to_string()];
    assert_eq!(eval_expr("round(@1)", &row, None).unwrap().to_string(), "4");

    let row: Vec<String> = vec!["3.2".to_string()];
    assert_eq!(eval_expr("round(@1)", &row, None).unwrap().to_string(), "3");
}

#[test]
fn test_min_integration() {
    let row: Vec<String> = vec![];
    assert_eq!(
        eval_expr("min(3, 1, 2)", &row, None).unwrap().to_string(),
        "1"
    );
    assert_eq!(
        eval_expr("min(10, 5)", &row, None).unwrap().to_string(),
        "5"
    );
}

#[test]
fn test_max_integration() {
    let row: Vec<String> = vec![];
    assert_eq!(
        eval_expr("max(3, 1, 2)", &row, None).unwrap().to_string(),
        "3"
    );
    assert_eq!(
        eval_expr("max(10, 5)", &row, None).unwrap().to_string(),
        "10"
    );
}

#[test]
fn test_abs_float_string_integer() {
    // Float string that parses as integer (no decimal)
    assert_eq!(
        call("abs", &[Value::Text("42.0".to_string())]).unwrap(),
        Value::Float(42.0)
    );
}

#[test]
fn test_abs_zero_string() {
    assert_eq!(
        call("abs", &[Value::Text("0".to_string())]).unwrap(),
        Value::Int(0)
    );
    assert_eq!(
        call("abs", &[Value::Text("-0".to_string())]).unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_abs_large_float_string() {
    assert_eq!(
        call("abs", &[Value::Text("-1.5e10".to_string())]).unwrap(),
        Value::Float(1.5e10)
    );
}

#[test]
fn test_round_exact_half() {
    assert_eq!(call("round", &[Value::Float(2.5)]).unwrap(), Value::Int(3));
    assert_eq!(call("round", &[Value::Float(3.5)]).unwrap(), Value::Int(4));
    // Rust's round() rounds half away from zero
    assert_eq!(
        call("round", &[Value::Float(-2.5)]).unwrap(),
        Value::Int(-3)
    );
}

#[test]
fn test_round_negative_edge_cases() {
    assert_eq!(
        call("round", &[Value::Float(-2.7)]).unwrap(),
        Value::Int(-3)
    );
    assert_eq!(
        call("round", &[Value::Float(-2.3)]).unwrap(),
        Value::Int(-2)
    );
}

#[test]
fn test_round_zero() {
    assert_eq!(call("round", &[Value::Float(0.0)]).unwrap(), Value::Int(0));
    assert_eq!(call("round", &[Value::Float(-0.0)]).unwrap(), Value::Int(0));
}

#[test]
fn test_round_string_scientific() {
    assert_eq!(
        call("round", &[Value::Text("1.5e2".to_string())]).unwrap(),
        Value::Int(150)
    );
}

#[test]
fn test_min_max_with_only_null() {
    assert_eq!(
        call("min", &[Value::Null, Value::Null]).unwrap(),
        Value::Null
    );
    assert_eq!(
        call("max", &[Value::Null, Value::Null]).unwrap(),
        Value::Null
    );
}

#[test]
fn test_min_max_with_only_lists() {
    let list = Value::List(vec![Value::Int(1)]);
    assert_eq!(
        call("min", &[list.clone(), Value::List(vec![])]).unwrap(),
        Value::Null
    );
    assert_eq!(
        call("max", &[list.clone(), Value::List(vec![])]).unwrap(),
        Value::Null
    );
}

#[test]
fn test_min_max_with_only_datetimes() {
    let dt1 = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    let dt2 = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());
    assert_eq!(
        call("min", &[dt1.clone(), dt2.clone()]).unwrap(),
        Value::Null
    );
    assert_eq!(
        call("max", &[dt1.clone(), dt2.clone()]).unwrap(),
        Value::Null
    );
}

#[test]
fn test_min_max_mixed_with_invalid_strings() {
    assert!(call("min", &[Value::Text("abc".to_string()), Value::Int(1)]).is_err());
    assert!(call("max", &[Value::Text("abc".to_string()), Value::Int(1)]).is_err());
}

#[test]
fn test_min_max_empty_string() {
    assert!(call("min", &[Value::Text("".to_string()), Value::Int(1)]).is_err());
    assert!(call("max", &[Value::Text("".to_string()), Value::Int(1)]).is_err());
}

#[test]
fn test_int_scientific_notation() {
    assert_eq!(
        call("int", &[Value::Text("1e5".to_string())]).unwrap(),
        Value::Int(100000)
    );
    assert_eq!(
        call("int", &[Value::Text("1.5e2".to_string())]).unwrap(),
        Value::Int(150)
    );
}

#[test]
fn test_int_negative_string_edge_case() {
    assert_eq!(
        call("int", &[Value::Text("-42".to_string())]).unwrap(),
        Value::Int(-42)
    );
}

#[test]
fn test_int_zero_string() {
    assert_eq!(
        call("int", &[Value::Text("0".to_string())]).unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_int_empty_string() {
    assert!(call("int", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_int_whitespace_string() {
    assert!(call("int", &[Value::Text("  ".to_string())]).is_err());
    assert!(call("int", &[Value::Text(" 42 ".to_string())]).is_err());
}

#[test]
fn test_float_scientific_notation_edge_cases() {
    assert_eq!(
        call("float", &[Value::Text("1e-5".to_string())]).unwrap(),
        Value::Float(1e-5)
    );
    assert_eq!(
        call("float", &[Value::Text("-1.5e10".to_string())]).unwrap(),
        Value::Float(-1.5e10)
    );
}

#[test]
fn test_float_zero() {
    assert_eq!(
        call("float", &[Value::Text("0.0".to_string())]).unwrap(),
        Value::Float(0.0)
    );
    assert_eq!(
        call("float", &[Value::Text("-0.0".to_string())]).unwrap(),
        Value::Float(-0.0)
    );
}

#[test]
fn test_float_empty_string() {
    assert!(call("float", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_float_whitespace_string() {
    assert!(call("float", &[Value::Text("  ".to_string())]).is_err());
}

#[test]
fn test_float_infinity() {
    for arg in ["inf", "-inf"] {
        assert_eq!(
            call("float", &[Value::Text(arg.into())]),
            Ok(Value::Float(arg.parse().unwrap()))
        );
    }
}

#[test]
fn test_ceil_scientific_notation() {
    assert_eq!(
        call("ceil", &[Value::Text("1.1e2".to_string())]).unwrap(),
        Value::Int(110)
    );
}

#[test]
fn test_ceil_zero() {
    assert_eq!(call("ceil", &[Value::Float(0.0)]).unwrap(), Value::Int(0));
    assert_eq!(call("ceil", &[Value::Float(-0.0)]).unwrap(), Value::Int(0));
}

#[test]
fn test_ceil_empty_string() {
    assert!(call("ceil", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_floor_scientific_notation() {
    assert_eq!(
        call("floor", &[Value::Text("1.9e2".to_string())]).unwrap(),
        Value::Int(190)
    );
}

#[test]
fn test_floor_zero() {
    assert_eq!(call("floor", &[Value::Float(0.0)]).unwrap(), Value::Int(0));
    assert_eq!(call("floor", &[Value::Float(-0.0)]).unwrap(), Value::Int(0));
}

#[test]
fn test_floor_empty_string() {
    assert!(call("floor", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_sqrt_scientific_notation() {
    assert!(
        (call("sqrt", &[Value::Text("1e4".to_string())])
            .unwrap()
            .as_float()
            .unwrap()
            - 100.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_sqrt_very_small() {
    assert!(
        (call("sqrt", &[Value::Float(1e-10)])
            .unwrap()
            .as_float()
            .unwrap()
            - 1e-5)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_sqrt_empty_string() {
    assert!(call("sqrt", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_pow_one() {
    assert_eq!(
        call("pow", &[Value::Int(5), Value::Int(1)]).unwrap(),
        Value::Float(5.0)
    );
}

#[test]
fn test_pow_negative_base_even_exponent() {
    assert_eq!(
        call("pow", &[Value::Int(-2), Value::Int(4)]).unwrap(),
        Value::Float(16.0)
    );
}

#[test]
fn test_pow_negative_base_odd_exponent() {
    assert_eq!(
        call("pow", &[Value::Int(-2), Value::Int(3)]).unwrap(),
        Value::Float(-8.0)
    );
}

#[test]
fn test_pow_scientific_notation() {
    assert!(
        (call("pow", &[Value::Text("1e2".to_string()), Value::Int(2)])
            .unwrap()
            .as_float()
            .unwrap()
            - 10000.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_pow_empty_string() {
    assert!(call("pow", &[Value::Text("".to_string()), Value::Int(2)]).is_err());
    assert!(call("pow", &[Value::Int(2), Value::Text("".to_string())]).is_err());
}

#[test]
fn test_sin_negative() {
    assert!(
        (call("sin", &[Value::Float(-std::f64::consts::PI / 2.0)])
            .unwrap()
            .as_float()
            .unwrap()
            + 1.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_sin_empty_string() {
    assert!(call("sin", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_cos_negative() {
    assert!(
        (call("cos", &[Value::Float(-std::f64::consts::PI)])
            .unwrap()
            .as_float()
            .unwrap()
            + 1.0)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_cos_empty_string() {
    assert!(call("cos", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_tan_empty_string() {
    assert!(call("tan", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_ln_fraction() {
    assert!(
        (call("ln", &[Value::Float(0.5)])
            .unwrap()
            .as_float()
            .unwrap()
            - (-0.6931471805599453))
            .abs()
            < 1e-10
    );
}

#[test]
fn test_ln_empty_string() {
    assert!(call("ln", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_log10_fraction() {
    assert!(
        (call("log10", &[Value::Float(0.1)])
            .unwrap()
            .as_float()
            .unwrap()
            - (-1.0))
            .abs()
            < 1e-10
    );
}

#[test]
fn test_log10_empty_string() {
    assert!(call("log10", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_exp_negative_edge_case() {
    assert!(
        (call("exp", &[Value::Float(-1.0)])
            .unwrap()
            .as_float()
            .unwrap()
            - 0.36787944117144233)
            .abs()
            < 1e-10
    );
}

#[test]
fn test_exp_large() {
    assert_eq!(
        call("exp", &[Value::Float(1000.0)]),
        Ok(Value::Float(f64::INFINITY))
    );
}

#[test]
fn test_exp_empty_string() {
    assert!(call("exp", &[Value::Text("".to_string())]).is_err());
}

#[test]
fn test_int_integration() {
    let row: Vec<String> = vec!["3.14".to_string()];
    assert_eq!(eval_expr("int(@1)", &row, None).unwrap().to_string(), "3");

    let row: Vec<String> = vec!["42".to_string()];
    assert_eq!(eval_expr("int(@1)", &row, None).unwrap().to_string(), "42");
}

#[test]
fn test_float_integration() {
    let row: Vec<String> = vec!["42".to_string()];
    assert_eq!(
        eval_expr("float(@1)", &row, None).unwrap().to_string(),
        "42"
    );
}

#[test]
fn test_ceil_integration() {
    let row: Vec<String> = vec!["3.2".to_string()];
    assert_eq!(eval_expr("ceil(@1)", &row, None).unwrap().to_string(), "4");
}

#[test]
fn test_floor_integration() {
    let row: Vec<String> = vec!["3.9".to_string()];
    assert_eq!(eval_expr("floor(@1)", &row, None).unwrap().to_string(), "3");
}

#[test]
fn test_sqrt_integration() {
    let row: Vec<String> = vec!["16".to_string()];
    assert_eq!(eval_expr("sqrt(@1)", &row, None).unwrap().to_string(), "4");
}

#[test]
fn test_pow_integration() {
    let row: Vec<String> = vec![];
    assert_eq!(eval_expr("pow(2, 3)", &row, None).unwrap().to_string(), "8");
}
