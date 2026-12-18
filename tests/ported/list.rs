use super::*;

#[test]
fn test_replace_nth_basic() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let index = Value::Int(1);
    let new_value = Value::Int(99);

    let result = call("replace_nth", &[list.clone(), index, new_value]).unwrap();

    assert_eq!(
        result,
        Value::List(vec![Value::Int(1), Value::Int(99), Value::Int(3),])
    );
}

#[test]
fn test_replace_nth_first_element() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("replace_nth", &[list, Value::Int(0), Value::Int(100)]).unwrap();

    assert_eq!(
        result,
        Value::List(vec![Value::Int(100), Value::Int(2), Value::Int(3),])
    );
}

#[test]
fn test_replace_nth_last_element() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("replace_nth", &[list, Value::Int(2), Value::Int(99)]).unwrap();

    assert_eq!(
        result,
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(99),])
    );
}

#[test]
fn test_replace_nth_does_not_modify_original() {
    let original = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let _result = call(
        "replace_nth",
        &[original.clone(), Value::Int(0), Value::Int(100)],
    )
    .unwrap();

    // Original list should be unchanged
    assert_eq!(
        original,
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3),])
    );
}

#[test]
fn test_replace_nth_with_float_index() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result =
        call("replace_nth", &[list, Value::Float(1.0), Value::Int(99)]).unwrap();

    assert_eq!(
        result,
        Value::List(vec![Value::Int(1), Value::Int(99), Value::Int(3),])
    );
}

#[test]
fn test_replace_nth_out_of_bounds() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("replace_nth", &[list, Value::Int(5), Value::Int(99)]);

    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Bounds);
}

#[test]
fn test_replace_nth_with_null_list() {
    let result =
        call("replace_nth", &[Value::Null, Value::Int(0), Value::Int(99)]).unwrap();
    assert_eq!(result, Value::Null);
}

#[test]
fn test_replace_nth_with_non_list() {
    let result = call(
        "replace_nth",
        &[Value::Int(42), Value::Int(0), Value::Int(99)],
    );
    assert!(result.is_err());
}

#[test]
fn test_replace_nth_with_non_numeric_index() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call(
        "replace_nth",
        &[list, Value::Text("hello".to_string()), Value::Int(99)],
    );
    assert!(result.is_err());
}

#[test]
fn test_replace_nth_nested_list() {
    let list = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::List(vec![Value::Int(3), Value::Int(4)]),
    ]);
    let new_value = Value::List(vec![Value::Int(99), Value::Int(100)]);
    let result = call("replace_nth", &[list, Value::Int(0), new_value]).unwrap();

    assert_eq!(
        result,
        Value::List(vec![
            Value::List(vec![Value::Int(99), Value::Int(100)]),
            Value::List(vec![Value::Int(3), Value::Int(4)]),
        ])
    );
}

#[test]
fn test_join() {
    assert_eq!(
        call(
            "join",
            &[
                Value::List(vec![
                    Value::Text("a".to_string()),
                    Value::Text("b".to_string()),
                    Value::Text("c".to_string()),
                ]),
                Value::Text(",".to_string()),
            ]
        )
        .unwrap(),
        Value::Text("a,b,c".to_string())
    );
}

#[test]
fn test_first() {
    assert_eq!(
        call(
            "first",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
            ])]
        )
        .unwrap(),
        Value::Int(1)
    );
}

#[test]
fn test_last() {
    assert_eq!(
        call(
            "last",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
            ])]
        )
        .unwrap(),
        Value::Int(3)
    );
}

#[test]
fn test_reverse() {
    assert_eq!(
        call(
            "reverse",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(3), Value::Int(2), Value::Int(1)])
    );
    // Empty list
    assert_eq!(
        call("reverse", &[Value::List(vec![])]).unwrap(),
        Value::List(vec![])
    );
}

#[test]
fn test_nth() {
    let list = Value::List(vec![Value::Int(10), Value::Int(20), Value::Int(30)]);
    assert_eq!(
        call("nth", &[list.clone(), Value::Int(0)]).unwrap(),
        Value::Int(10)
    );
    assert_eq!(
        call("nth", &[list.clone(), Value::Int(2)]).unwrap(),
        Value::Int(30)
    );
    // Out of bounds
    assert_eq!(
        call("nth", &[list.clone(), Value::Int(5)]).unwrap(),
        Value::Null
    );
}

#[test]
fn test_sort() {
    assert_eq!(
        call(
            "sort",
            &[Value::List(vec![
                Value::Int(3),
                Value::Int(1),
                Value::Int(2),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
    // Mixed types
    assert_eq!(
        call(
            "sort",
            &[Value::List(vec![
                Value::Float(2.5),
                Value::Int(1),
                Value::Float(1.5),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(1), Value::Float(1.5), Value::Float(2.5)])
    );
}

#[test]
fn test_unique() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(1),
                Value::Int(3),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
    // Strings
    assert_eq!(
        call(
            "unique",
            &[Value::List(vec![
                Value::Text("a".to_string()),
                Value::Text("b".to_string()),
                Value::Text("a".to_string()),
            ])]
        )
        .unwrap(),
        Value::List(vec![
            Value::Text("a".to_string()),
            Value::Text("b".to_string()),
        ])
    );
}

#[test]
fn test_slice() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
        Value::Int(5),
    ]);
    // slice(list, 1, 3) -> [2, 3]
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(1), Value::Int(3)]).unwrap(),
        Value::List(vec![Value::Int(2), Value::Int(3)])
    );
    // slice(list, 2) -> [3, 4, 5]
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(2)]).unwrap(),
        Value::List(vec![Value::Int(3), Value::Int(4), Value::Int(5)])
    );
    // Out of bounds handling
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(10)]).unwrap(),
        Value::List(vec![])
    );
}

#[test]
fn test_range() {
    // range(4) -> [0, 1, 2, 3]
    assert_eq!(
        call("range", &[Value::Int(4)]).unwrap(),
        Value::List(vec![
            Value::Int(0),
            Value::Int(1),
            Value::Int(2),
            Value::Int(3)
        ])
    );
    // range(2, 4) -> [2, 3]
    assert_eq!(
        call("range", &[Value::Int(2), Value::Int(4)]).unwrap(),
        Value::List(vec![Value::Int(2), Value::Int(3)])
    );
    // range(0, 10, 3) -> [0, 3, 6, 9]
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(10), Value::Int(3)]).unwrap(),
        Value::List(vec![
            Value::Int(0),
            Value::Int(3),
            Value::Int(6),
            Value::Int(9)
        ])
    );
    // range(0, -5, -1) -> [0, -1, -2, -3, -4]
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(-5), Value::Int(-1)]).unwrap(),
        Value::List(vec![
            Value::Int(0),
            Value::Int(-1),
            Value::Int(-2),
            Value::Int(-3),
            Value::Int(-4)
        ])
    );
    // range(0, 10, -1) -> [] (step direction doesn't match range direction)
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(10), Value::Int(-1)]).unwrap(),
        Value::List(vec![])
    );
    // range with float arguments (rounded to nearest integer)
    assert_eq!(
        call("range", &[Value::Float(2.7), Value::Float(5.2)]).unwrap(),
        Value::List(vec![Value::Int(3), Value::Int(4)])
    );
}

#[test]
fn test_range_errors() {
    // Step cannot be zero
    assert!(call("range", &[Value::Int(0), Value::Int(10), Value::Int(0)]).is_err());
    // Invalid argument type
    assert!(call("range", &[Value::Text("hello".to_string())]).is_err());
}

#[test]
fn test_join_mixed_types() {
    assert_eq!(
        call(
            "join",
            &[
                Value::List(vec![
                    Value::Int(1),
                    Value::Text("a".to_string()),
                    Value::Bool(true)
                ]),
                Value::Text("|".to_string()),
            ]
        )
        .unwrap(),
        Value::Text("1|a|true".to_string())
    );
}

#[test]
fn test_reverse_single_element() {
    assert_eq!(
        call("reverse", &[Value::List(vec![Value::Int(1)])]).unwrap(),
        Value::List(vec![Value::Int(1)])
    );
}

#[test]
fn test_nth_with_float() {
    let list = Value::List(vec![Value::Int(10), Value::Int(20), Value::Int(30)]);
    assert_eq!(
        call("nth", &[list, Value::Float(1.7)]).unwrap(),
        Value::Int(20)
    );
}

#[test]
fn test_nth_non_numeric_index() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert!(call("nth", &[list, Value::Text("hello".to_string())]).is_err());
}

#[test]
fn test_sort_strings() {
    assert_eq!(
        call(
            "sort",
            &[Value::List(vec![
                Value::Text("banana".to_string()),
                Value::Text("apple".to_string()),
                Value::Text("cherry".to_string()),
            ])]
        )
        .unwrap(),
        Value::List(vec![
            Value::Text("apple".to_string()),
            Value::Text("banana".to_string()),
            Value::Text("cherry".to_string()),
        ])
    );
}

#[test]
fn test_sort_mixed_types() {
    let result = call(
        "sort",
        &[Value::List(vec![
            Value::Text("10".to_string()),
            Value::Int(2),
            Value::Text("1".to_string()),
        ])],
    );
    assert_eq!(
        result,
        Ok(Value::List(vec![
            Value::Int(2),
            Value::Text("1".into()),
            Value::Text("10".into())
        ]))
    );
}

#[test]
fn test_unique_all_same() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(1),
                Value::Int(1),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(1)])
    );
}

#[test]
fn test_unique_all_different() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
            ])]
        )
        .unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
}

#[test]
fn test_slice_end_less_than_start() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    // When end < start, end should be set to start
    assert_eq!(
        call("slice", &[list, Value::Int(2), Value::Int(1)]).unwrap(),
        Value::List(vec![])
    );
}

#[test]
fn test_slice_with_float() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    // Fractional endpoints truncate towards zero.
    assert_eq!(
        call("slice", &[list, Value::Float(1.2), Value::Float(3.7)]).unwrap(),
        Value::List(vec![Value::Int(2), Value::Int(3)])
    );
}

#[test]
fn test_slice_non_numeric_start() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert!(call("slice", &[list, Value::Text("hello".to_string())]).is_err());
}

#[test]
fn test_range_negative_step_wrong_direction() {
    let result =
        call("range", &[Value::Int(10), Value::Int(0), Value::Int(-1)]).unwrap();
    if let Value::List(vals) = result {
        assert_eq!(vals.len(), 10);
        assert_eq!(vals[0], Value::Int(10));
        assert_eq!(vals[9], Value::Int(1));
    } else {
        panic!("Expected List");
    }
}

#[test]
fn test_reduce_non_lambda() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert!(call("reduce", &[list, Value::Int(0), Value::Int(42)]).is_err());
}

#[test]
fn test_list_fns_with_datetime_simple() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());

    // Test join
    let result = call("join", &[dt.clone(), Value::Text(",".to_string())]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);

    // Test first
    let result = call("first", std::slice::from_ref(&dt));
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);

    // Test last
    let result = call("last", std::slice::from_ref(&dt));
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);

    // Test reverse
    let result = call("reverse", &[dt]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_is_empty_scalar_dispatch() {
    let result = call("is_empty", &[Value::Int(123)]);
    assert_eq!(result, Ok(Value::Bool(false)));
}

#[test]
fn test_take_edge_cases() {
    // Float
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(
        call("take", &[list, Value::Float(2.5)]).unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );

    // Negative
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(
        call("take", &[list, Value::Int(-1)]).unwrap(),
        Value::List(vec![])
    );

    // Type error
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call("take", &[list, Value::Text("2".to_string())]);
    assert!(result.is_err());
}

#[test]
fn test_drop_edge_cases() {
    // Float (2.5 rounds to 3)
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    assert_eq!(
        call("drop", &[list, Value::Float(2.5)]).unwrap(),
        Value::List(vec![Value::Int(4)])
    );

    // Negative
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(
        call("drop", &[list, Value::Int(-1)]).unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );

    // Type error
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call("drop", &[list, Value::Text("2".to_string())]);
    assert!(result.is_err());
}

#[test]
fn test_contains_various() {
    // Int list
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(
        call("contains", &[list.clone(), Value::Int(2)]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        call("contains", &[list.clone(), Value::Int(5)]).unwrap(),
        Value::Bool(false)
    );

    // String list
    let list = Value::List(vec![
        Value::Text("a".to_string()),
        Value::Text("b".to_string()),
    ]);
    assert_eq!(
        call("contains", &[list.clone(), Value::Text("a".to_string())]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        call("contains", &[list.clone(), Value::Text("c".to_string())]).unwrap(),
        Value::Bool(false)
    );

    // Null
    assert_eq!(
        call("contains", &[Value::Null, Value::Int(1)]).unwrap(),
        Value::Bool(false)
    );

    // The public dispatcher handles scalar arguments as strings.
    assert_eq!(
        call("contains", &[Value::Int(123), Value::Int(1)]),
        Ok(Value::Bool(true))
    );
}

#[test]
fn test_flatten_various() {
    // Basic nested lists
    let nested = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::List(vec![Value::Int(3), Value::Int(4)]),
    ]);
    assert_eq!(
        call("flatten", &[nested]).unwrap(),
        Value::List(vec![
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4)
        ])
    );

    // Mix of lists and non-lists
    let mixed = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::Int(3),
        Value::List(vec![Value::Int(4), Value::Int(5)]),
    ]);
    assert_eq!(
        call("flatten", &[mixed]).unwrap(),
        Value::List(vec![
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4),
            Value::Int(5),
        ])
    );

    // Empty list
    assert_eq!(
        call("flatten", &[Value::List(vec![])]).unwrap(),
        Value::List(vec![])
    );

    // Null
    assert_eq!(call("flatten", &[Value::Null]).unwrap(), Value::Null);

    // Type error
    let result = call("flatten", &[Value::Int(123)]);
    assert!(result.is_err());
}

#[test]
fn test_zip_various() {
    // Basic two lists
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![
        Value::Text("a".to_string()),
        Value::Text("b".to_string()),
    ]);
    assert_eq!(
        call("zip", &[list1, list2]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Text("a".to_string())]),
            Value::List(vec![Value::Int(2), Value::Text("b".to_string())]),
        ])
    );

    // Three lists
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![Value::Int(10), Value::Int(20)]);
    let list3 = Value::List(vec![Value::Int(100), Value::Int(200)]);
    assert_eq!(
        call("zip", &[list1, list2, list3]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(10), Value::Int(100)]),
            Value::List(vec![Value::Int(2), Value::Int(20), Value::Int(200)]),
        ])
    );

    // Truncates to shortest
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let list2 = Value::List(vec![
        Value::Text("a".to_string()),
        Value::Text("b".to_string()),
    ]);
    assert_eq!(
        call("zip", &[list1, list2]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Text("a".to_string())]),
            Value::List(vec![Value::Int(2), Value::Text("b".to_string())]),
        ])
    );

    // Empty lists
    assert_eq!(
        call("zip", &[Value::List(vec![]), Value::List(vec![])]).unwrap(),
        Value::List(vec![])
    );

    // No args
    assert_eq!(call("zip", &[]), Err(Kind::Arity));

    // Type error
    let result = call("zip", &[Value::Int(123), Value::List(vec![])]);
    assert!(result.is_err());
}

#[test]
fn test_grouped_basic() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    assert_eq!(
        call("grouped", &[list, Value::Int(2)]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::List(vec![Value::Int(3), Value::Int(4)]),
        ])
    );
}

#[test]
fn test_grouped_with_remainder() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
        Value::Int(5),
    ]);
    assert_eq!(
        call("grouped", &[list, Value::Int(2)]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::List(vec![Value::Int(3), Value::Int(4)]),
            Value::List(vec![Value::Int(5)]),
        ])
    );
}

#[test]
fn test_grouped_with_float() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    assert_eq!(
        call("grouped", &[list, Value::Float(2.0)]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::List(vec![Value::Int(3), Value::Int(4)]),
        ])
    );
}

#[test]
fn test_grouped_zero_becomes_one() {
    // Zero or negative should become 1
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(
        call("grouped", &[list.clone(), Value::Int(0)]).unwrap(),
        Value::List(vec![
            Value::List(vec![Value::Int(1)]),
            Value::List(vec![Value::Int(2)]),
            Value::List(vec![Value::Int(3)]),
        ])
    );
}

#[test]
fn test_grouped_null() {
    assert_eq!(
        call("grouped", &[Value::Null, Value::Int(2)]).unwrap(),
        Value::Null
    );
}

#[test]
fn test_grouped_type_error() {
    let result = call("grouped", &[Value::Int(123), Value::Int(2)]);
    assert!(result.is_err());
}

#[test]
fn test_concat_lists() {
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![Value::Int(3), Value::Int(4)]);
    assert_eq!(
        call("concat", &[list1, list2]).unwrap(),
        Value::List(vec![
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4)
        ])
    );
}

#[test]
fn test_concat_three_lists() {
    let list1 = Value::List(vec![Value::Int(1)]);
    let list2 = Value::List(vec![Value::Int(2)]);
    let list3 = Value::List(vec![Value::Int(3)]);
    assert_eq!(
        call("concat", &[list1, list2, list3]).unwrap(),
        Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
}

#[test]
fn test_concat_empty_lists() {
    assert_eq!(
        call("concat", &[Value::List(vec![]), Value::List(vec![])]).unwrap(),
        Value::List(vec![])
    );
}

#[test]
fn test_concat_with_null() {
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![Value::Int(3), Value::Int(4)]);
    assert_eq!(
        call("concat", &[list1, Value::Null, list2]).unwrap(),
        Value::List(vec![
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4)
        ])
    );
}

#[test]
fn test_concat_empty() {
    assert_eq!(call("concat", &[]), Err(Kind::Arity));
}

#[test]
fn test_concat_type_error() {
    let result = call("concat", &[Value::Int(123), Value::List(vec![])]);
    assert!(result.is_err());
}

#[test]
fn test_len_with_null() {
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_len_scalar_dispatch() {
    let result = call("len", &[Value::Int(123)]);
    assert_eq!(result, Ok(Value::Int(3)));
}

#[test]
fn test_take_with_null() {
    assert_eq!(
        call("take", &[Value::Null, Value::Int(2)]).unwrap(),
        Value::Text("nu".into())
    );
}

#[test]
fn test_take_scalar_dispatch() {
    let result = call("take", &[Value::Int(123), Value::Int(2)]);
    assert_eq!(result, Ok(Value::Text("12".into())));
}

#[test]
fn test_drop_with_null() {
    assert_eq!(
        call("drop", &[Value::Null, Value::Int(2)]).unwrap(),
        Value::Text("ll".into())
    );
}

#[test]
fn test_drop_scalar_dispatch() {
    let result = call("drop", &[Value::Int(123), Value::Int(2)]);
    assert_eq!(result, Ok(Value::Text("3".into())));
}

#[test]
fn test_slice_non_numeric_end() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call(
        "slice",
        &[list, Value::Int(0), Value::Text("hello".to_string())],
    );
    assert!(result.is_err());
}

#[test]
fn test_reduce_null_list_returns_initial() {
    let result = call("reduce", &[Value::Null, Value::Int(42), Value::Int(1)]);
    // Should return initial value when list is null
    assert_eq!(result.unwrap(), Value::Int(42));
}

#[test]
fn test_zip_with_null_element() {
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![Value::Int(10), Value::Int(20)]);
    // Null should be treated as empty list
    let result = call("zip", &[list1, Value::Null, list2]);
    // Since null is treated as empty, result should be empty
    assert_eq!(result.unwrap(), Value::List(vec![]));
}

#[test]
fn test_partition_non_lambda_error() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call("partition", &[list, Value::Int(42)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_flat_map_non_lambda_error() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call("flat_map", &[list, Value::Int(42)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_grouped_non_numeric_error() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let result = call("grouped", &[list, Value::Text("hello".to_string())]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_nth_with_float_index() {
    let list = Value::List(vec![Value::Int(10), Value::Int(20), Value::Int(30)]);
    // 1.4 truncates to 1
    assert_eq!(
        call("nth", &[list, Value::Float(1.4)]).unwrap(),
        Value::Int(20)
    );
}

#[test]
fn test_range_with_float_single_arg() {
    // range(3.7) should round to 4
    let result = call("range", &[Value::Float(3.7)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[0], Value::Int(0));
            assert_eq!(vals[3], Value::Int(3));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_from() {
    // range(1.2, 4) -> [1, 2, 3]
    let result = call("range", &[Value::Float(1.2), Value::Int(4)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 3);
            assert_eq!(vals[0], Value::Int(1));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_upto() {
    // range(0, 3.7) -> [0, 1, 2, 3]
    let result = call("range", &[Value::Int(0), Value::Float(3.7)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[3], Value::Int(3));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_step() {
    // range(0, 10, 2.5) -> 2.5 rounds to 3, so [0, 3, 6, 9]
    let result =
        call("range", &[Value::Int(0), Value::Int(10), Value::Float(2.5)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[0], Value::Int(0));
            assert_eq!(vals[1], Value::Int(3));
            assert_eq!(vals[3], Value::Int(9));
        }
        _ => panic!("Expected list"),
    }
}
