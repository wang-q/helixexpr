use super::*;

#[test]
fn test_replace_nth_basic() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let index = Value::Int(1);
    let new_value = Value::Int(99);

    let result = call("replace_nth", &[list.clone(), index, new_value]).unwrap();

    assert_eq!(
        result,
        Value::List([Value::Int(1), Value::Int(99), Value::Int(3),].into())
    );
}

#[test]
fn test_replace_nth_first_element() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("replace_nth", &[list, Value::Int(0), Value::Int(100)]).unwrap();

    assert_eq!(
        result,
        Value::List([Value::Int(100), Value::Int(2), Value::Int(3),].into())
    );
}

#[test]
fn test_replace_nth_last_element() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("replace_nth", &[list, Value::Int(2), Value::Int(99)]).unwrap();

    assert_eq!(
        result,
        Value::List([Value::Int(1), Value::Int(2), Value::Int(99),].into())
    );
}

#[test]
fn test_replace_nth_does_not_modify_original() {
    let original = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let _result = call(
        "replace_nth",
        &[original.clone(), Value::Int(0), Value::Int(100)],
    )
    .unwrap();

    // Original list should be unchanged
    assert_eq!(
        original,
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3),].into())
    );
}

#[test]
fn test_replace_nth_with_float_index() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result =
        call("replace_nth", &[list, Value::Float(1.0), Value::Int(99)]).unwrap();

    assert_eq!(
        result,
        Value::List([Value::Int(1), Value::Int(99), Value::Int(3),].into())
    );
}

#[test]
fn test_replace_nth_out_of_bounds() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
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
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call(
        "replace_nth",
        &[list, Value::Text("hello".into()), Value::Int(99)],
    );
    assert!(result.is_err());
}

#[test]
fn test_replace_nth_nested_list() {
    let list = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::List([Value::Int(3), Value::Int(4)].into()),
        ]
        .into(),
    );
    let new_value = Value::List([Value::Int(99), Value::Int(100)].into());
    let result = call("replace_nth", &[list, Value::Int(0), new_value]).unwrap();

    assert_eq!(
        result,
        Value::List(
            [
                Value::List([Value::Int(99), Value::Int(100)].into()),
                Value::List([Value::Int(3), Value::Int(4)].into()),
            ]
            .into()
        )
    );
}

#[test]
fn test_join() {
    assert_eq!(
        call(
            "join",
            &[
                Value::List(
                    [
                        Value::Text("a".into()),
                        Value::Text("b".into()),
                        Value::Text("c".into()),
                    ]
                    .into()
                ),
                Value::Text(",".into()),
            ]
        )
        .unwrap(),
        Value::Text("a,b,c".into())
    );
}

#[test]
fn test_first() {
    assert_eq!(
        call(
            "first",
            &[Value::List(
                [Value::Int(1), Value::Int(2), Value::Int(3),].into()
            )]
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
            &[Value::List(
                [Value::Int(1), Value::Int(2), Value::Int(3),].into()
            )]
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
            &[Value::List(
                [Value::Int(1), Value::Int(2), Value::Int(3),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(3), Value::Int(2), Value::Int(1)].into())
    );
    // Empty list
    assert_eq!(
        call("reverse", &[Value::List([].into())]).unwrap(),
        Value::List([].into())
    );
}

#[test]
fn test_nth() {
    let list = Value::List([Value::Int(10), Value::Int(20), Value::Int(30)].into());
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
            &[Value::List(
                [Value::Int(3), Value::Int(1), Value::Int(2),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into())
    );
    // Mixed types
    assert_eq!(
        call(
            "sort",
            &[Value::List(
                [Value::Float(2.5), Value::Int(1), Value::Float(1.5),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(1), Value::Float(1.5), Value::Float(2.5)].into())
    );
}

#[test]
fn test_unique() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(
                [Value::Int(1), Value::Int(2), Value::Int(1), Value::Int(3),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into())
    );
    // Strings
    assert_eq!(
        call(
            "unique",
            &[Value::List(
                [
                    Value::Text("a".into()),
                    Value::Text("b".into()),
                    Value::Text("a".into()),
                ]
                .into()
            )]
        )
        .unwrap(),
        Value::List([Value::Text("a".into()), Value::Text("b".into()),].into())
    );
}

#[test]
fn test_slice() {
    let list = Value::List(
        [
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4),
            Value::Int(5),
        ]
        .into(),
    );
    // slice(list, 1, end=3) -> [2, 3]
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(1), Value::Int(3)]).unwrap(),
        Value::List([Value::Int(2), Value::Int(3)].into())
    );
    // slice(list, 2) -> [3, 4, 5]
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(2)]).unwrap(),
        Value::List([Value::Int(3), Value::Int(4), Value::Int(5)].into())
    );
    // Out of bounds handling
    assert_eq!(
        call("slice", &[list.clone(), Value::Int(10)]).unwrap(),
        Value::List([].into())
    );
}

#[test]
fn test_range() {
    // range(0, 4) -> [0, 1, 2, 3]
    assert_eq!(
        call("range", &[Value::Int(4)]).unwrap(),
        Value::List([Value::Int(0), Value::Int(1), Value::Int(2), Value::Int(3)].into())
    );
    // range(2, 4) -> [2, 3]
    assert_eq!(
        call("range", &[Value::Int(2), Value::Int(4)]).unwrap(),
        Value::List([Value::Int(2), Value::Int(3)].into())
    );
    // range(0, 10, step=3) -> [0, 3, 6, 9]
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(10), Value::Int(3)]).unwrap(),
        Value::List([Value::Int(0), Value::Int(3), Value::Int(6), Value::Int(9)].into())
    );
    // range(0, -5, step=-1) -> [0, -1, -2, -3, -4]
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(-5), Value::Int(-1)]).unwrap(),
        Value::List(
            [
                Value::Int(0),
                Value::Int(-1),
                Value::Int(-2),
                Value::Int(-3),
                Value::Int(-4)
            ]
            .into()
        )
    );
    // range(0, 10, step=-1) -> [] (step direction doesn't match range direction)
    assert_eq!(
        call("range", &[Value::Int(0), Value::Int(10), Value::Int(-1)]).unwrap(),
        Value::List([].into())
    );

    assert_eq!(
        call("range", &[Value::Float(2.7), Value::Float(5.2)]).unwrap(),
        Value::List([Value::Float(2.7), Value::Float(3.7), Value::Float(4.7)].into())
    );
}

#[test]
fn test_range_errors() {
    // Step cannot be zero
    assert!(call("range", &[Value::Int(0), Value::Int(10), Value::Int(0)]).is_err());
    // Invalid argument type
    assert!(call("range", &[Value::Text("hello".into())]).is_err());
}

#[test]
fn test_join_mixed_types() {
    assert_eq!(
        call(
            "join",
            &[
                Value::List(
                    [Value::Int(1), Value::Text("a".into()), Value::Bool(true)].into()
                ),
                Value::Text("|".into()),
            ]
        )
        .unwrap(),
        Value::Text("1|a|true".into())
    );
}

#[test]
fn test_reverse_single_element() {
    assert_eq!(
        call("reverse", &[Value::List([Value::Int(1)].into())]).unwrap(),
        Value::List([Value::Int(1)].into())
    );
}

#[test]
fn test_nth_with_float() {
    let list = Value::List([Value::Int(10), Value::Int(20), Value::Int(30)].into());
    assert_eq!(call("nth", &[list, Value::Float(1.7)]), Err(Kind::Domain));
}

#[test]
fn test_nth_non_numeric_index() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    assert!(call("nth", &[list, Value::Text("hello".into())]).is_err());
}

#[test]
fn test_sort_strings() {
    assert_eq!(
        call(
            "sort",
            &[Value::List(
                [
                    Value::Text("banana".into()),
                    Value::Text("apple".into()),
                    Value::Text("cherry".into()),
                ]
                .into()
            )]
        )
        .unwrap(),
        Value::List(
            [
                Value::Text("apple".into()),
                Value::Text("banana".into()),
                Value::Text("cherry".into()),
            ]
            .into()
        )
    );
}

#[test]
fn test_sort_mixed_types() {
    let result = call(
        "sort",
        &[Value::List(
            [
                Value::Text("10".into()),
                Value::Int(2),
                Value::Text("1".into()),
            ]
            .into(),
        )],
    );
    assert_eq!(
        result,
        Ok(Value::List(
            [
                Value::Int(2),
                Value::Text("1".into()),
                Value::Text("10".into())
            ]
            .into()
        ))
    );
}

#[test]
fn test_unique_all_same() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(
                [Value::Int(1), Value::Int(1), Value::Int(1),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(1)].into())
    );
}

#[test]
fn test_unique_all_different() {
    assert_eq!(
        call(
            "unique",
            &[Value::List(
                [Value::Int(1), Value::Int(2), Value::Int(3),].into()
            )]
        )
        .unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into())
    );
}

#[test]
fn test_slice_end_less_than_start() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    // When end < start, end should be set to start
    assert_eq!(
        call("slice", &[list, Value::Int(2), Value::Int(1)]).unwrap(),
        Value::List([].into())
    );
}

#[test]
fn test_slice_with_float() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
    assert_eq!(
        call("slice", &[list, Value::Float(1.2), Value::Float(3.7)]),
        Err(Kind::Domain)
    );
}

#[test]
fn test_slice_non_numeric_start() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    assert!(call("slice", &[list, Value::Text("hello".into())]).is_err());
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
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    assert!(call("reduce", &[list, Value::Int(0), Value::Int(42)]).is_err());
}

#[test]
fn test_list_fns_with_datetime_simple() {
    let dt = Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap());

    // Test join
    let result = call("join", &[dt.clone(), Value::Text(",".into())]);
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
    // Fractional cut point
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    assert_eq!(call("take", &[list, Value::Float(2.5)]), Err(Kind::Domain));

    // Negative
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    assert_eq!(
        call("take", &[list, Value::Int(-1)]).unwrap(),
        Value::List([Value::Int(1), Value::Int(2)].into())
    );

    // Type error
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call("take", &[list, Value::Text("2".into())]);
    assert!(result.is_err());
}

#[test]
fn test_drop_edge_cases() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
    assert_eq!(call("drop", &[list, Value::Float(2.5)]), Err(Kind::Domain));

    // Negative
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    assert_eq!(
        call("drop", &[list, Value::Int(-1)]).unwrap(),
        Value::List([Value::Int(3)].into())
    );

    // Type error
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call("drop", &[list, Value::Text("2".into())]);
    assert!(result.is_err());
}

#[test]
fn test_contains_various() {
    // Int list
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    assert_eq!(
        call("contains", &[list.clone(), Value::Int(2)]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        call("contains", &[list.clone(), Value::Int(5)]).unwrap(),
        Value::Bool(false)
    );

    // String list
    let list = Value::List([Value::Text("a".into()), Value::Text("b".into())].into());
    assert_eq!(
        call("contains", &[list.clone(), Value::Text("a".into())]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        call("contains", &[list.clone(), Value::Text("c".into())]).unwrap(),
        Value::Bool(false)
    );

    // Substring search requires a value on both sides.
    assert_eq!(
        call("contains", &[Value::Null, Value::Int(1)]),
        Err(Kind::Type)
    );

    // Numeric substring searches require explicit text conversion.
    assert_eq!(
        call("contains", &[Value::Int(123), Value::Int(1)]),
        Err(Kind::Type)
    );
    let s = call("str", &[Value::Int(123)]).unwrap();
    let part = call("str", &[Value::Int(1)]).unwrap();
    assert_eq!(call("str:contains", &[s, part]), Ok(Value::Bool(true)));
}

#[test]
fn test_flatten_various() {
    // Basic nested lists
    let nested = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::List([Value::Int(3), Value::Int(4)].into()),
        ]
        .into(),
    );
    assert_eq!(
        call("flatten", &[nested]).unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into())
    );

    // Mix of lists and non-lists
    let mixed = Value::List(
        [
            Value::List([Value::Int(1), Value::Int(2)].into()),
            Value::Int(3),
            Value::List([Value::Int(4), Value::Int(5)].into()),
        ]
        .into(),
    );
    assert_eq!(
        call("flatten", &[mixed]).unwrap(),
        Value::List(
            [
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
                Value::Int(4),
                Value::Int(5),
            ]
            .into()
        )
    );

    // Empty list
    assert_eq!(
        call("flatten", &[Value::List([].into())]).unwrap(),
        Value::List([].into())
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
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Text("a".into()), Value::Text("b".into())].into());
    assert_eq!(
        call("zip", &[list1, list2]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Text("a".into())].into()),
                Value::List([Value::Int(2), Value::Text("b".into())].into()),
            ]
            .into()
        )
    );

    // Three lists
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Int(10), Value::Int(20)].into());
    let list3 = Value::List([Value::Int(100), Value::Int(200)].into());
    assert_eq!(
        call("zip", &[list1, list2, list3]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Int(10), Value::Int(100)].into()),
                Value::List([Value::Int(2), Value::Int(20), Value::Int(200)].into()),
            ]
            .into()
        )
    );

    // Truncates to shortest
    let list1 = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let list2 = Value::List([Value::Text("a".into()), Value::Text("b".into())].into());
    assert_eq!(
        call("zip", &[list1, list2]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Text("a".into())].into()),
                Value::List([Value::Int(2), Value::Text("b".into())].into()),
            ]
            .into()
        )
    );

    // Empty lists
    assert_eq!(
        call("zip", &[Value::List([].into()), Value::List([].into())]).unwrap(),
        Value::List([].into())
    );

    // No args
    assert_eq!(call("zip", &[]), Err(Kind::Arity));

    // Type error
    let result = call("zip", &[Value::Int(123), Value::List([].into())]);
    assert!(result.is_err());
}

#[test]
fn test_grouped_basic() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
    assert_eq!(
        call("grouped", &[list, Value::Int(2)]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Int(2)].into()),
                Value::List([Value::Int(3), Value::Int(4)].into()),
            ]
            .into()
        )
    );
}

#[test]
fn test_grouped_with_remainder() {
    let list = Value::List(
        [
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4),
            Value::Int(5),
        ]
        .into(),
    );
    assert_eq!(
        call("grouped", &[list, Value::Int(2)]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Int(2)].into()),
                Value::List([Value::Int(3), Value::Int(4)].into()),
                Value::List([Value::Int(5)].into()),
            ]
            .into()
        )
    );
}

#[test]
fn test_grouped_with_float() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
    assert_eq!(
        call("grouped", &[list, Value::Float(2.0)]).unwrap(),
        Value::List(
            [
                Value::List([Value::Int(1), Value::Int(2)].into()),
                Value::List([Value::Int(3), Value::Int(4)].into()),
            ]
            .into()
        )
    );
}

#[test]
fn test_grouped_zero_is_invalid() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    assert_eq!(call("grouped", &[list, Value::Int(0)]), Err(Kind::Domain));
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
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Int(3), Value::Int(4)].into());
    assert_eq!(
        call("concat", &[list1, list2]).unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into())
    );
}

#[test]
fn test_concat_three_lists() {
    let list1 = Value::List([Value::Int(1)].into());
    let list2 = Value::List([Value::Int(2)].into());
    let list3 = Value::List([Value::Int(3)].into());
    assert_eq!(
        call("concat", &[list1, list2, list3]).unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into())
    );
}

#[test]
fn test_concat_empty_lists() {
    assert_eq!(
        call("concat", &[Value::List([].into()), Value::List([].into())]).unwrap(),
        Value::List([].into())
    );
}

#[test]
fn test_concat_with_null() {
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Int(3), Value::Int(4)].into());
    assert_eq!(
        call("concat", &[list1, Value::Null, list2]).unwrap(),
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into())
    );
}

#[test]
fn test_concat_empty() {
    assert_eq!(call("concat", &[]), Err(Kind::Arity));
}

#[test]
fn test_concat_type_error() {
    let result = call("concat", &[Value::Int(123), Value::List([].into())]);
    assert!(result.is_err());
}

#[test]
fn test_len_with_null() {
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_len_scalar_dispatch() {
    let result = call("len", &[Value::Int(123)]);
    assert_eq!(result, Ok(Value::Int(1)));
}

#[test]
fn test_take_with_null() {
    assert_eq!(call("take", &[Value::Null, Value::Int(2)]), Ok(Value::Null));
}

#[test]
fn test_take_scalar_dispatch() {
    let result = call("take", &[Value::Int(123), Value::Int(2)]);
    assert_eq!(result, Err(Kind::Type));
    let text = call("str", &[Value::Int(123)]).unwrap();
    assert_eq!(
        call("str:take", &[text, Value::Int(2)]),
        Ok(Value::Text("12".into()))
    );
}

#[test]
fn test_drop_with_null() {
    assert_eq!(call("drop", &[Value::Null, Value::Int(2)]), Ok(Value::Null));
}

#[test]
fn test_drop_scalar_dispatch() {
    let result = call("drop", &[Value::Int(123), Value::Int(2)]);
    assert_eq!(result, Err(Kind::Type));
    let text = call("str", &[Value::Int(123)]).unwrap();
    assert_eq!(
        call("str:drop", &[text, Value::Int(2)]),
        Ok(Value::Text("3".into()))
    );
}

#[test]
fn test_slice_non_numeric_end() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("slice", &[list, Value::Int(0), Value::Text("hello".into())]);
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
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Int(10), Value::Int(20)].into());
    // Null should be treated as empty list
    let result = call("zip", &[list1, Value::Null, list2]);
    // Since null is treated as empty, result should be empty
    assert_eq!(result.unwrap(), Value::List([].into()));
}

#[test]
fn test_partition_non_lambda_error() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call("partition", &[list, Value::Int(42)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_flat_map_non_lambda_error() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call("flat_map", &[list, Value::Int(42)]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_grouped_non_numeric_error() {
    let list = Value::List([Value::Int(1), Value::Int(2)].into());
    let result = call("grouped", &[list, Value::Text("hello".into())]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_nth_with_float_index() {
    let list = Value::List([Value::Int(10), Value::Int(20), Value::Int(30)].into());
    assert_eq!(call("nth", &[list, Value::Float(1.4)]), Err(Kind::Domain));
}

#[test]
fn test_range_with_float_single_arg() {
    let result = call("range", &[Value::Float(3.7)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[0], Value::Float(0.));
            assert_eq!(vals[3], Value::Float(3.));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_from() {
    let result = call("range", &[Value::Float(1.2), Value::Int(4)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 3);
            assert_eq!(vals[0], Value::Float(1.2));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_upto() {
    let result = call("range", &[Value::Int(0), Value::Float(3.7)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[3], Value::Float(3.));
        }
        _ => panic!("Expected list"),
    }
}

#[test]
fn test_range_with_float_step() {
    let result =
        call("range", &[Value::Int(0), Value::Int(10), Value::Float(2.5)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[0], Value::Float(0.));
            assert_eq!(vals[1], Value::Float(2.5));
            assert_eq!(vals[3], Value::Float(7.5));
        }
        _ => panic!("Expected list"),
    }
}
