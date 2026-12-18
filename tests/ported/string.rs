use super::*;

#[test]
fn test_trim() {
    assert_eq!(
        call("trim", &[Value::Text("  hello  ".to_string())]).unwrap(),
        Value::Text("hello".to_string())
    );
}

#[test]
fn test_upper() {
    assert_eq!(
        call("upper", &[Value::Text("hello".to_string())]).unwrap(),
        Value::Text("HELLO".to_string())
    );
}

#[test]
fn test_lower() {
    assert_eq!(
        call("lower", &[Value::Text("HELLO".to_string())]).unwrap(),
        Value::Text("hello".to_string())
    );
}

#[test]
fn test_len() {
    assert_eq!(
        call("len", &[Value::Text("hello".to_string())]).unwrap(),
        Value::Int(5)
    );
    // Null returns 0
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_substr() {
    assert_eq!(
        call(
            "substr",
            &[
                Value::Text("hello world".to_string()),
                Value::Int(0),
                Value::Int(5),
            ]
        )
        .unwrap(),
        Value::Text("hello".to_string())
    );
}

#[test]
fn test_split() {
    match call(
        "split",
        &[
            Value::Text("a,b,c".to_string()),
            Value::Text(",".to_string()),
        ],
    )
    .unwrap()
    {
        Value::List(vals) => {
            assert_eq!(vals.len(), 3);
            assert_eq!(vals[0], Value::Text("a".to_string()));
        }
        _ => panic!("Expected List"),
    }
}

#[test]
fn test_contains() {
    assert_eq!(
        call(
            "contains",
            &[
                Value::Text("hello world".to_string()),
                Value::Text("world".to_string()),
            ]
        )
        .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn test_starts_with() {
    assert_eq!(
        call(
            "starts_with",
            &[
                Value::Text("hello".to_string()),
                Value::Text("he".to_string()),
            ]
        )
        .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn test_ends_with() {
    assert_eq!(
        call(
            "ends_with",
            &[
                Value::Text("hello".to_string()),
                Value::Text("lo".to_string()),
            ]
        )
        .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn test_replace() {
    assert_eq!(
        call(
            "replace",
            &[
                Value::Text("hello world".to_string()),
                Value::Text("world".to_string()),
                Value::Text("rust".to_string()),
            ]
        )
        .unwrap(),
        Value::Text("hello rust".to_string())
    );
}

#[test]
fn test_truncate() {
    // "hello world" is 11 bytes, limit 8, end "..." is 3 bytes
    assert_eq!(
        call(
            "truncate",
            &[Value::Text("hello world".to_string()), Value::Int(8)]
        )
        .unwrap(),
        Value::Text("hello...".to_string())
    );

    // Custom ending
    assert_eq!(
        call(
            "truncate",
            &[
                Value::Text("hello world".to_string()),
                Value::Int(8),
                Value::Text(">>".to_string()),
            ]
        )
        .unwrap(),
        Value::Text("hello >>".to_string())
    );

    // String shorter than limit - return as-is
    assert_eq!(
        call("truncate", &[Value::Text("hi".to_string()), Value::Int(10)]).unwrap(),
        Value::Text("hi".to_string())
    );
}

#[test]
fn test_wordcount() {
    assert_eq!(
        call(
            "wordcount",
            &[Value::Text("hello world foo bar".to_string())]
        )
        .unwrap(),
        Value::Int(4)
    );
    assert_eq!(
        call(
            "wordcount",
            &[Value::Text("   multiple   spaces   ".to_string())]
        )
        .unwrap(),
        Value::Int(2)
    );
    assert_eq!(
        call("wordcount", &[Value::Text("".to_string())]).unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_char_len() {
    assert_eq!(
        call("char_len", &[Value::Text("hello".to_string())]).unwrap(),
        Value::Int(5)
    );
    // UTF-8 characters
    assert_eq!(
        call("char_len", &[Value::Text("你好世界".to_string())]).unwrap(),
        Value::Int(4)
    );
}

#[test]
fn test_len_null() {
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_len_non_string() {
    assert_eq!(call("len", &[Value::Int(12345)]).unwrap(), Value::Int(5));
    assert_eq!(call("len", &[Value::Bool(true)]).unwrap(), Value::Int(4));
}

#[test]
fn test_substr_start_beyond_length() {
    // When start >= string length, return empty string
    assert_eq!(
        call(
            "substr",
            &[
                Value::Text("hello".to_string()),
                Value::Int(10),
                Value::Int(5),
            ]
        )
        .unwrap(),
        Value::Text("".to_string())
    );
}

#[test]
fn test_truncate_with_float() {
    // truncate with Float length
    // "hello world" (11 chars), limit 8, end "..." (3 chars)
    // truncated = 8 - 3 = 5 chars from original = "hello" + "..." = "hello..."
    assert_eq!(
        call(
            "truncate",
            &[Value::Text("hello world".to_string()), Value::Float(8.0)]
        )
        .unwrap(),
        Value::Text("hello...".to_string())
    );
    // Float rounding: 8.7 rounds to 9
    // truncated = 9 - 3 = 6 chars from original = "hello " + "..." = "hello ..."
    assert_eq!(
        call(
            "truncate",
            &[Value::Text("hello world".to_string()), Value::Float(8.7)]
        )
        .unwrap(),
        Value::Text("hello ...".to_string())
    );
}

#[test]
fn test_truncate_type_error() {
    // truncate with non-number should return error
    let result = call(
        "truncate",
        &[
            Value::Text("hello".to_string()),
            Value::Text("5".to_string()),
        ],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_split_empty() {
    match call(
        "split",
        &[Value::Text("".to_string()), Value::Text(",".to_string())],
    )
    .unwrap()
    {
        Value::List(vals) => {
            assert_eq!(vals.len(), 1);
            assert_eq!(vals[0], Value::Text("".to_string()));
        }
        _ => panic!("Expected List"),
    }
}

#[test]
fn test_replace_no_match() {
    // Replace when pattern not found
    assert_eq!(
        call(
            "replace",
            &[
                Value::Text("hello world".to_string()),
                Value::Text("foo".to_string()),
                Value::Text("bar".to_string()),
            ]
        )
        .unwrap(),
        Value::Text("hello world".to_string())
    );
}

#[test]
fn test_substr_partial() {
    assert_eq!(
        call(
            "substr",
            &[
                Value::Text("hello".to_string()),
                Value::Int(3),
                Value::Int(10),
            ]
        )
        .unwrap(),
        Value::Text("lo".to_string())
    );
}

#[test]
fn test_take_string_with_float() {
    assert_eq!(
        call(
            "take",
            &[Value::Text("hello".to_string()), Value::Float(2.5)]
        )
        .unwrap(),
        Value::Text("hel".to_string())
    );
}

#[test]
fn test_take_string_negative() {
    assert_eq!(
        call("take", &[Value::Text("hello".to_string()), Value::Int(-1)]).unwrap(),
        Value::Text("".to_string())
    );
}

#[test]
fn test_take_string_type_error() {
    let result = call(
        "take",
        &[
            Value::Text("hello".to_string()),
            Value::Text("2".to_string()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_drop_string_with_float() {
    assert_eq!(
        call(
            "drop",
            &[Value::Text("hello".to_string()), Value::Float(2.5)]
        )
        .unwrap(),
        Value::Text("lo".to_string())
    );
}

#[test]
fn test_drop_string_negative() {
    assert_eq!(
        call("drop", &[Value::Text("hello".to_string()), Value::Int(-1)]).unwrap(),
        Value::Text("hello".to_string())
    );
}

#[test]
fn test_drop_string_type_error() {
    let result = call(
        "drop",
        &[
            Value::Text("hello".to_string()),
            Value::Text("2".to_string()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_concat_with_numbers() {
    assert_eq!(
        call("concat", &[Value::Int(1), Value::Int(2), Value::Int(3)]).unwrap(),
        Value::Text("123".to_string())
    );
    assert_eq!(
        call(
            "concat",
            &[Value::Text("count: ".to_string()), Value::Int(42)]
        )
        .unwrap(),
        Value::Text("count: 42".to_string())
    );
}

#[test]
fn test_fmt_empty_args() {
    let result = call("fmt", &[]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Arity);
}
