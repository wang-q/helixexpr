use super::*;
#[test]
fn test_integration_simple_column_reference() {
    let r: Vec<String> = vec!["10".to_string(), "20".to_string(), "30".to_string()];
    assert_eq!(eval_expr("@1", &r, None).unwrap().to_string(), "10");
    assert_eq!(eval_expr("@2", &r, None).unwrap().to_string(), "20");
    assert_eq!(eval_expr("@3", &r, None).unwrap().to_string(), "30");
}
#[test]
fn test_integration_basic_arithmetic() {
    let r: Vec<String> = vec!["10".to_string(), "5".to_string()];
    assert_eq!(eval_expr("@1 + @2", &r, None).unwrap().to_string(), "15");
    assert_eq!(eval_expr("@1 - @2", &r, None).unwrap().to_string(), "5");
    assert_eq!(eval_expr("@1 * @2", &r, None).unwrap().to_string(), "50");
    assert_eq!(eval_expr("@1 / @2", &r, None).unwrap().to_string(), "2");
}
#[test]
fn test_integration_operator_precedence() {
    let r: Vec<String> = vec!["10".to_string(), "3".to_string(), "2".to_string()];
    assert_eq!(
        eval_expr("@1 + @2 * @3", &r, None).unwrap().to_string(),
        "16"
    );
    assert_eq!(
        eval_expr("(@1 + @2) * @3", &r, None).unwrap().to_string(),
        "26"
    );
}
#[test]
fn test_integration_column_reference_by_name() {
    let h: Vec<String> = vec!["price".to_string(), "quantity".to_string()];
    let r: Vec<String> = vec!["100".to_string(), "5".to_string()];
    assert_eq!(
        eval_expr("@price", &r, Some(&h)).unwrap().to_string(),
        "100"
    );
    assert_eq!(
        eval_expr("@quantity", &r, Some(&h)).unwrap().to_string(),
        "5"
    );
    assert_eq!(
        eval_expr("@price * @quantity", &r, Some(&h))
            .unwrap()
            .to_string(),
        "500"
    );
}
#[test]
fn test_integration_number_literals() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("42", &r, None).unwrap().to_string(), "42");
    assert_eq!(eval_expr("3.14", &r, None).unwrap().to_string(), "3.14");
}
#[test]
fn test_integration_string_literals() {
    let r: Vec<String> = vec![];
    assert_eq!(
        eval_expr("\"hello\"", &r, None).unwrap().to_string(),
        "hello"
    );
    assert_eq!(eval_expr("'world'", &r, None).unwrap().to_string(), "world");
}
#[test]
fn test_integration_boolean_literals() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("true", &r, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("false", &r, None).unwrap().to_string(), "false");
}
#[test]
fn test_integration_null_literal() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("null", &r, None).unwrap().to_string(), "null");
}
#[test]
fn test_integration_comparison_operators() {
    let r: Vec<String> = vec!["10".to_string(), "5".to_string()];
    assert_eq!(eval_expr("@1 > @2", &r, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("@1 < @2", &r, None).unwrap().to_string(), "false");
    assert_eq!(
        eval_expr("@1 == @2", &r, None).unwrap().to_string(),
        "false"
    );
    assert_eq!(eval_expr("@1 != @2", &r, None).unwrap().to_string(), "true");
}
#[test]
fn test_integration_logical_operators() {
    let r: Vec<String> = vec![];
    assert_eq!(
        eval_expr("true and true", &r, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("true and false", &r, None).unwrap().to_string(),
        "false"
    );
    assert_eq!(
        eval_expr("true or false", &r, None).unwrap().to_string(),
        "true"
    );
}
#[test]
fn test_integration_unary_operators() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("-5", &r, None).unwrap().to_string(), "-5");
    assert_eq!(
        eval_expr("not true", &r, None).unwrap().to_string(),
        "false"
    );
}
#[test]
fn test_integration_power_operator() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("pow(2, 3)", &r, None).unwrap().to_string(), "8");
}
#[test]
fn test_integration_modulo_operator() {
    let r: Vec<String> = vec![];
    assert_eq!(eval_expr("10 % 3", &r, None).unwrap().to_string(), "1");
}
#[test]
fn test_integration_string_comparison_operators() {
    let r: Vec<String> = vec!["alice".to_string(), "bob".to_string()];
    assert_eq!(
        eval_expr("str:eq(@1,@1)", &r, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:lt(@1,@2)", &r, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:gt(@1,@2)", &r, None).unwrap().to_string(),
        "false"
    );
}
#[test]
fn test_integration_eval_column_out_of_bounds() {
    let r: Vec<String> = vec!["10".to_string()];
    assert!(eval_expr("@2", &r, None).is_err());
}
#[test]
fn test_integration_eval_unknown_column_name() {
    let r: Vec<String> = vec!["10".to_string()];
    let h: Vec<String> = vec!["a".to_string()];
    assert!(eval_expr("@unknown", &r, Some(&h)).is_err());
}
#[test]
fn test_integration_eval_division_by_zero() {
    let r: Vec<String> = vec!["10".to_string(), "0".to_string()];
    let result = eval_expr("@1 / @2", &r, None);
    assert_eq!(result, Ok(Value::Float(f64::INFINITY)));
}
#[test]
fn test_integration_nested_function_calls() {
    let r: Vec<String> = vec!["  hello  ".to_string()];
    assert_eq!(
        eval_expr("str:upper(str:trim(@1))", &r, None)
            .unwrap()
            .to_string(),
        "HELLO"
    );
}
#[test]
fn test_integration_function_with_column_ref() {
    let r: Vec<String> = vec!["  alice  ".to_string()];
    let h: Vec<String> = vec!["name".to_string()];
    assert_eq!(
        eval_expr("str:upper(str:trim(@name))", &r, Some(&h))
            .unwrap()
            .to_string(),
        "ALICE"
    );
}
#[test]
fn test_integration_unknown_function_error() {
    let r: Vec<String> = vec![];
    let result = eval_expr("unknown(1)", &r, None);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::UnknownName);
}
#[test]
fn test_integration_wrong_arity_error() {
    let r: Vec<String> = vec![];
    let result = eval_expr("str:trim()", &r, None);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Arity);
}
#[test]
fn test_and_short_circuit() {
    let r: Vec<String> = vec![];

    // false && anything should be false without evaluating right side
    // Using 1/0 which would cause division by zero if evaluated
    let result = eval_expr("false and (1 / 0)", &r, None);
    assert!(
        result.is_ok(),
        "Short-circuit should prevent division by zero"
    );
    assert_eq!(result.unwrap().to_string(), "false");

    // true && true should evaluate both sides
    let result = eval_expr("true and true", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "true");

    // true && false should evaluate both sides and return false
    let result = eval_expr("true and false", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "false");
}
#[test]
fn test_or_short_circuit() {
    let r: Vec<String> = vec![];

    // true || anything should be true without evaluating right side
    // Using 1/0 which would cause division by zero if evaluated
    let result = eval_expr("true or (1 / 0)", &r, None);
    assert!(
        result.is_ok(),
        "Short-circuit should prevent division by zero"
    );
    assert_eq!(result.unwrap().to_string(), "true");

    // false || false should evaluate both sides
    let result = eval_expr("false or false", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "false");

    // false || true should evaluate both sides and return true
    let result = eval_expr("false or true", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "true");
}
#[test]
fn test_short_circuit_with_null() {
    let r: Vec<String> = vec![];

    // false && null should be false (null not evaluated)
    let result = eval_expr("false and null", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "false");

    // true || null should be true (null not evaluated)
    let result = eval_expr("true or null", &r, None);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "true");
}
#[test]
fn test_short_circuit_chained() {
    let r: Vec<String> = vec![];

    // Chained and: false && (1/0) && (2/0) should short-circuit at first
    let result = eval_expr("false and (1 / 0) and (2 / 0)", &r, None);
    assert!(
        result.is_ok(),
        "Short-circuit should prevent division by zero"
    );
    assert_eq!(result.unwrap().to_string(), "false");

    // Chained or: true || (1/0) || (2/0) should short-circuit at first
    let result = eval_expr("true or (1 / 0) or (2 / 0)", &r, None);
    assert!(
        result.is_ok(),
        "Short-circuit should prevent division by zero"
    );
    assert_eq!(result.unwrap().to_string(), "true");
}
#[test]
fn test_eval_expr_helper() {
    let row = vec!["10".to_string(), "20".to_string()];
    let headers = vec!["a".to_string(), "b".to_string()];

    assert_eq!(eval_expr("@1 + @2", &row, None).unwrap().to_string(), "30");
    assert_eq!(
        eval_expr("@a + @b", &row, Some(&headers))
            .unwrap()
            .to_string(),
        "30"
    );
}
#[test]
fn test_eval_expr_with_error() {
    let row = vec!["10".to_string()];

    assert!(eval_expr("@2", &row, None).is_err());
    assert!(eval_expr("unknown()", &row, None).is_err());
}
#[test]
fn test_eval_pipe_with_method_call() {
    let row = vec!["  hello  ".to_string()];
    let headers = vec!["name".to_string()];

    let result = eval_expr("@name | str:trim() | str:upper()", &row, Some(&headers));
    assert_eq!(result.unwrap().to_string(), "HELLO");
}
#[test]
fn test_eval_complex_arithmetic() {
    let row: Vec<String> = vec![];

    // Test operator precedence
    assert_eq!(
        eval_expr("2 + 3 * 4", &row, None).unwrap().to_string(),
        "14"
    );
    assert_eq!(
        eval_expr("(2 + 3) * 4", &row, None).unwrap().to_string(),
        "20"
    );
    assert_eq!(
        eval_expr("10 - 3 - 2", &row, None).unwrap().to_string(),
        "5"
    );
}
#[test]
fn test_eval_float_arithmetic() {
    let row: Vec<String> = vec![];

    let result = eval_expr("3.14 + 2.86", &row, None).unwrap();
    match result {
        Value::Float(f) => assert!((f - 6.0).abs() < 0.001),
        _ => panic!("Expected Float"),
    }
}
#[test]
fn test_eval_mixed_type_arithmetic() {
    let row: Vec<String> = vec![];

    // Int + Float = Float
    let result = eval_expr("10 + 2.5", &row, None).unwrap();
    match result {
        Value::Float(f) => assert!((f - 12.5).abs() < 0.001),
        _ => panic!("Expected Float"),
    }
}
#[test]
fn test_eval_null_handling() {
    let row = vec!["".to_string()];

    // Empty field is null
    assert_eq!(
        eval_expr("@1 == null", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(eval_expr("not @1", &row, None).unwrap().to_string(), "true");
}
#[test]
fn test_eval_boolean_operations() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("true and true", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("true and false", &row, None).unwrap().to_string(),
        "false"
    );
    assert_eq!(
        eval_expr("true or false", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("false or false", &row, None).unwrap().to_string(),
        "false"
    );
    assert_eq!(
        eval_expr("not true", &row, None).unwrap().to_string(),
        "false"
    );
    assert_eq!(
        eval_expr("not false", &row, None).unwrap().to_string(),
        "true"
    );
}
#[test]
fn test_eval_comparison_operators() {
    let row: Vec<String> = vec![];

    assert_eq!(eval_expr("5 == 5", &row, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("5 != 3", &row, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("3 < 5", &row, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("5 <= 5", &row, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("5 > 3", &row, None).unwrap().to_string(), "true");
    assert_eq!(eval_expr("5 >= 5", &row, None).unwrap().to_string(), "true");
}
#[test]
fn test_eval_string_operations() {
    let row: Vec<String> = vec![];

    // String concatenation
    assert_eq!(
        eval_expr("str:concat(\"hello\",\" world\")", &row, None)
            .unwrap()
            .to_string(),
        "hello world"
    );

    // String comparison
    assert_eq!(
        eval_expr("str:lt(\"a\",\"b\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:eq(\"hello\",\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
}
#[test]
fn test_eval_list_operations() {
    let row: Vec<String> = vec![];

    // List literal
    let result = eval_expr("[1, 2, 3]", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(1));
        }
        _ => panic!("Expected List"),
    }

    // List functions
    assert_eq!(
        eval_expr("len([1, 2, 3])", &row, None).unwrap().to_string(),
        "3"
    );
    assert_eq!(
        eval_expr("first([1, 2, 3])", &row, None)
            .unwrap()
            .to_string(),
        "1"
    );
    assert_eq!(
        eval_expr("last([1, 2, 3])", &row, None)
            .unwrap()
            .to_string(),
        "3"
    );
}
#[test]
fn test_eval_lambda_operations() {
    let row: Vec<String> = vec![];

    // map with lambda
    let result = eval_expr("map([1, 2, 3], x => @x * 2)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(2));
            assert_eq!(items[1], Value::Int(4));
            assert_eq!(items[2], Value::Int(6));
        }
        _ => panic!("Expected List"),
    }

    // filter with lambda
    let result = eval_expr("filter([1, 2, 3, 4], x => @x > 2)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0], Value::Int(3));
            assert_eq!(items[1], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_variable_binding() {
    let row: Vec<String> = vec![];

    let result = eval_expr("10 as @x; @x * 2", &row, None).unwrap();
    assert_eq!(result.to_string(), "20");

    let result = eval_expr("5 as @a; 3 as @b; @a + @b", &row, None).unwrap();
    assert_eq!(result.to_string(), "8");
}
#[test]
fn test_eval_nested_function_calls() {
    let row = vec!["  hello  ".to_string()];

    assert_eq!(
        eval_expr("str:upper(str:trim(@1))", &row, None)
            .unwrap()
            .to_string(),
        "HELLO"
    );
}
#[test]
fn test_eval_if_expression() {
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
    assert_eq!(
        eval_expr("if(5 > 3, \"yes\", \"no\")", &row, None)
            .unwrap()
            .to_string(),
        "yes"
    );
}
#[test]
fn test_eval_type_checking_functions() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("is_int(42)", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_float(3.14)", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_string(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_bool(true)", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_null(null)", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_list([1, 2, 3])", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
}
#[test]
fn test_eval_numeric_functions() {
    let row: Vec<String> = vec![];

    assert_eq!(eval_expr("abs(-5)", &row, None).unwrap().to_string(), "5");
    assert_eq!(
        eval_expr("round(3.7)", &row, None).unwrap().to_string(),
        "4"
    );
    assert_eq!(
        eval_expr("floor(3.7)", &row, None).unwrap().to_string(),
        "3"
    );
    assert_eq!(eval_expr("ceil(3.2)", &row, None).unwrap().to_string(), "4");
    assert_eq!(eval_expr("sqrt(16)", &row, None).unwrap().to_string(), "4");
    assert_eq!(
        eval_expr("max(1, 5, 3)", &row, None).unwrap().to_string(),
        "5"
    );
    assert_eq!(
        eval_expr("min(1, 5, 3)", &row, None).unwrap().to_string(),
        "1"
    );
}
#[test]
fn test_eval_string_functions() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:upper(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "HELLO"
    );
    assert_eq!(
        eval_expr("str:lower(\"WORLD\")", &row, None)
            .unwrap()
            .to_string(),
        "world"
    );
    assert_eq!(
        eval_expr("str:trim(\"  hello  \")", &row, None)
            .unwrap()
            .to_string(),
        "hello"
    );
    assert_eq!(
        eval_expr("str:len(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "5"
    );
    assert_eq!(
        eval_expr("str:substr(\"hello\", 0, length=3)", &row, None)
            .unwrap()
            .to_string(),
        "hel"
    );
}
#[test]
fn test_eval_default_function() {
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
#[test]
fn test_eval_pipe_with_join() {
    let row: Vec<String> = vec![];

    // join requires 2 args, must use _ explicitly
    assert_eq!(
        eval_expr("[1, 2, 3] | join(_, \",\")", &row, None)
            .unwrap()
            .to_string(),
        "1,2,3"
    );
}
#[test]
fn test_eval_split_and_reverse() {
    let row: Vec<String> = vec![];

    // split requires 2 args, must use _ explicitly
    let result =
        eval_expr("\"a,b,c\" | str:split(_, \",\") | reverse()", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Text("c".into()));
            assert_eq!(items[1], Value::Text("b".into()));
            assert_eq!(items[2], Value::Text("a".into()));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_reduce() {
    let row: Vec<String> = vec![];

    // Sum of [1, 2, 3, 4, 5] = 15
    let result = eval_expr(
        "reduce([1, 2, 3, 4, 5], 0, (acc, x) => @acc + @x)",
        &row,
        None,
    )
    .unwrap();
    assert_eq!(result.to_string(), "15");
}
#[test]
fn test_eval_sort_by() {
    let row: Vec<String> = vec![];

    let result = eval_expr(
        "sort_by([\"cherry\", \"apple\", \"pear\"], s => str:len(@s))",
        &row,
        None,
    )
    .unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Text("pear".into()));
            assert_eq!(items[1], Value::Text("apple".into()));
            assert_eq!(items[2], Value::Text("cherry".into()));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_take_while() {
    let row: Vec<String> = vec![];

    let result =
        eval_expr("take_while([1, 2, 3, 4, 5], x => @x < 4)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(1));
            assert_eq!(items[1], Value::Int(2));
            assert_eq!(items[2], Value::Int(3));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_range() {
    let row: Vec<String> = vec![];

    // range(0,upto)
    let result = eval_expr("range(0,5)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 5);
            assert_eq!(items[0], Value::Int(0));
            assert_eq!(items[4], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }

    // range(from, upto)
    let result = eval_expr("range(2, 5)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(2));
            assert_eq!(items[2], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }

    // range(from, upto, step=by)
    let result = eval_expr("range(0, 10, step=3)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 4);
            assert_eq!(items[0], Value::Int(0));
            assert_eq!(items[1], Value::Int(3));
            assert_eq!(items[2], Value::Int(6));
            assert_eq!(items[3], Value::Int(9));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_unique() {
    let row: Vec<String> = vec![];

    let result = eval_expr("unique([1, 2, 2, 3, 3, 3])", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(1));
            assert_eq!(items[1], Value::Int(2));
            assert_eq!(items[2], Value::Int(3));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_sort() {
    let row: Vec<String> = vec![];

    let result = eval_expr("sort([3, 1, 4, 1, 5])", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 5);
            assert_eq!(items[0], Value::Int(1));
            assert_eq!(items[1], Value::Int(1));
            assert_eq!(items[2], Value::Int(3));
            assert_eq!(items[3], Value::Int(4));
            assert_eq!(items[4], Value::Int(5));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_replace_nth() {
    let row: Vec<String> = vec![];

    let result = eval_expr("replace_nth([1, 2, 3], 1, 99)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(1));
            assert_eq!(items[1], Value::Int(99));
            assert_eq!(items[2], Value::Int(3));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_slice() {
    let row: Vec<String> = vec![];

    let result = eval_expr("slice([1, 2, 3, 4, 5], 1, end=4)", &row, None).unwrap();
    match result {
        Value::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0], Value::Int(2));
            assert_eq!(items[1], Value::Int(3));
            assert_eq!(items[2], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_eval_contains() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:contains(\"hello world\", \"world\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:contains(\"hello world\", \"foo\")", &row, None)
            .unwrap()
            .to_string(),
        "false"
    );
}
#[test]
fn test_eval_starts_with() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:starts_with(\"hello world\", \"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:starts_with(\"hello world\", \"world\")", &row, None)
            .unwrap()
            .to_string(),
        "false"
    );
}
#[test]
fn test_eval_ends_with() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:ends_with(\"hello world\", \"world\")", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("str:ends_with(\"hello world\", \"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "false"
    );
}
#[test]
fn test_eval_replace() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr(
            "str:replace(\"hello world\", \"world\", \"Rust\")",
            &row,
            None
        )
        .unwrap()
        .to_string(),
        "hello Rust"
    );
}
#[test]
fn test_eval_truncate() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:truncate(\"hello world\", 8)", &row, None)
            .unwrap()
            .to_string(),
        "hello..."
    );
}
#[test]
fn test_eval_wordcount() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:wordcount(\"hello world\")", &row, None)
            .unwrap()
            .to_string(),
        "2"
    );
    assert_eq!(
        eval_expr("str:wordcount(\"one two three four\")", &row, None)
            .unwrap()
            .to_string(),
        "4"
    );
}
#[test]
fn test_eval_nth() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("nth([1, 2, 3], 0)", &row, None)
            .unwrap()
            .to_string(),
        "1"
    );
    assert_eq!(
        eval_expr("nth([1, 2, 3], 1)", &row, None)
            .unwrap()
            .to_string(),
        "2"
    );
    assert_eq!(
        eval_expr("nth([1, 2, 3], 2)", &row, None)
            .unwrap()
            .to_string(),
        "3"
    );
}
#[test]
fn test_eval_type_function() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("type(42)", &row, None).unwrap().to_string(),
        "int"
    );
    assert_eq!(
        eval_expr("type(3.14)", &row, None).unwrap().to_string(),
        "float"
    );
    assert_eq!(
        eval_expr("type(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "string"
    );
    assert_eq!(
        eval_expr("type(true)", &row, None).unwrap().to_string(),
        "bool"
    );
    assert_eq!(
        eval_expr("type(null)", &row, None).unwrap().to_string(),
        "null"
    );
    assert_eq!(
        eval_expr("type([1, 2, 3])", &row, None)
            .unwrap()
            .to_string(),
        "list"
    );
}
#[test]
fn test_eval_is_numeric() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("is_numeric(42)", &row, None).unwrap().to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_numeric(3.14)", &row, None)
            .unwrap()
            .to_string(),
        "true"
    );
    assert_eq!(
        eval_expr("is_numeric(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "false"
    );
}
#[test]
fn test_eval_char_len() {
    let row: Vec<String> = vec![];

    assert_eq!(
        eval_expr("str:len(\"hello\")", &row, None)
            .unwrap()
            .to_string(),
        "5"
    );
    // UTF-8 characters
    assert_eq!(
        eval_expr("str:len(\"你好\")", &row, None)
            .unwrap()
            .to_string(),
        "2"
    );
}
#[test]
fn test_eval_reverse_string() {
    let row: Vec<String> = vec![];

    // split and join require 2 args, must use _ explicitly
    let result = eval_expr(
        "\"hello\" | str:split(_, \"\") | reverse() | join(_, \"\")",
        &row,
        None,
    )
    .unwrap();
    assert_eq!(result.to_string(), "olleh");
}
#[test]
fn test_eval_complex_chain() {
    let row = vec!["1,2,3,4,5".to_string()];

    // Split, convert to int, double, filter > 4, join
    let result = eval_expr(
        "@1 | str:split(_,\",\") | map(_, x => int(@x) * 2) | filter(_, x => @x > 4) | join(_,\"-\")",
        &row,
        None,
    )
    .unwrap();
    assert_eq!(result.to_string(), "6-8-10");
}
#[test]
fn test_eval_error_messages() {
    let row = vec!["10".to_string()];

    // Column index out of bounds
    let result = eval_expr("@2", &row, None);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Bounds);

    // Unknown function
    let result = eval_expr("unknown_func()", &row, None);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::UnknownName);
}
