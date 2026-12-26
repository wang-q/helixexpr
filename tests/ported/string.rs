use super::*;

#[test]
fn test_trim() {
    assert_eq!(
        call("str:trim", &[Value::Text("  hello  ".into())]).unwrap(),
        Value::Text("hello".into())
    );
}

#[test]
fn test_upper() {
    assert_eq!(
        call("str:upper", &[Value::Text("hello".into())]).unwrap(),
        Value::Text("HELLO".into())
    );
}

#[test]
fn test_lower() {
    assert_eq!(
        call("str:lower", &[Value::Text("HELLO".into())]).unwrap(),
        Value::Text("hello".into())
    );
}

#[test]
fn test_len() {
    assert_eq!(
        call("str:len", &[Value::Text("hello".into())]).unwrap(),
        Value::Int(5)
    );
    // Null returns 0
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_substr() {
    assert_eq!(
        call(
            "str:substr",
            &[
                Value::Text("hello world".into()),
                Value::Int(0),
                Value::Int(5),
            ]
        )
        .unwrap(),
        Value::Text("hello".into())
    );
}

#[test]
fn test_split() {
    match call(
        "str:split",
        &[Value::Text("a,b,c".into()), Value::Text(",".into())],
    )
    .unwrap()
    {
        Value::List(vals) => {
            assert_eq!(vals.len(), 3);
            assert_eq!(vals[0], Value::Text("a".into()));
        }
        _ => panic!("Expected List"),
    }
}

#[test]
fn test_contains() {
    assert_eq!(
        call(
            "str:contains",
            &[
                Value::Text("hello world".into()),
                Value::Text("world".into()),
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
            "str:starts_with",
            &[Value::Text("hello".into()), Value::Text("he".into()),]
        )
        .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn test_ends_with() {
    assert_eq!(
        call(
            "str:ends_with",
            &[Value::Text("hello".into()), Value::Text("lo".into()),]
        )
        .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn test_replace() {
    assert_eq!(
        call(
            "str:replace",
            &[
                Value::Text("hello world".into()),
                Value::Text("world".into()),
                Value::Text("rust".into()),
            ]
        )
        .unwrap(),
        Value::Text("hello rust".into())
    );
}

#[test]
fn test_truncate() {
    // "hello world" is 11 bytes, limit 8, end "..." is 3 bytes
    assert_eq!(
        call(
            "str:truncate",
            &[Value::Text("hello world".into()), Value::Int(8)]
        )
        .unwrap(),
        Value::Text("hello...".into())
    );

    // Custom ending
    assert_eq!(
        call(
            "str:truncate",
            &[
                Value::Text("hello world".into()),
                Value::Int(8),
                Value::Text(">>".into()),
            ]
        )
        .unwrap(),
        Value::Text("hello >>".into())
    );

    // String shorter than limit - return as-is
    assert_eq!(
        call("str:truncate", &[Value::Text("hi".into()), Value::Int(10)]).unwrap(),
        Value::Text("hi".into())
    );
}

#[test]
fn test_wordcount() {
    assert_eq!(
        call(
            "str:wordcount",
            &[Value::Text("hello world foo bar".into())]
        )
        .unwrap(),
        Value::Int(4)
    );
    assert_eq!(
        call(
            "str:wordcount",
            &[Value::Text("   multiple   spaces   ".into())]
        )
        .unwrap(),
        Value::Int(2)
    );
    assert_eq!(
        call("str:wordcount", &[Value::Text("".into())]).unwrap(),
        Value::Int(0)
    );
}

#[test]
fn test_char_len() {
    assert_eq!(
        call("str:len", &[Value::Text("hello".into())]).unwrap(),
        Value::Int(5)
    );
    // UTF-8 characters
    assert_eq!(
        call("str:len", &[Value::Text("你好世界".into())]).unwrap(),
        Value::Int(4)
    );
}

#[test]
fn test_len_null() {
    assert_eq!(call("len", &[Value::Null]).unwrap(), Value::Int(0));
}

#[test]
fn test_len_non_string() {
    assert_eq!(call("len", &[Value::Int(12345)]).unwrap(), Value::Int(1));
    assert_eq!(call("len", &[Value::Bool(true)]).unwrap(), Value::Int(1));
}

#[test]
fn test_substr_start_beyond_length() {
    // When start >= string length, return empty string
    assert_eq!(
        call(
            "str:substr",
            &[Value::Text("hello".into()), Value::Int(10), Value::Int(5),]
        )
        .unwrap(),
        Value::Text("".into())
    );
}

#[test]
fn test_truncate_with_float() {
    // truncate with Float length
    // "hello world" (11 chars), limit 8, end "..." (3 chars)
    // truncated = 8 - 3 = 5 chars from original = "hello" + "..." = "hello..."
    assert_eq!(
        call(
            "str:truncate",
            &[Value::Text("hello world".into()), Value::Float(8.0)]
        )
        .unwrap(),
        Value::Text("hello...".into())
    );

    assert_eq!(
        call(
            "str:truncate",
            &[Value::Text("hello world".into()), Value::Float(8.7)]
        ),
        Err(Kind::Domain)
    );
}

#[test]
fn test_truncate_type_error() {
    // truncate with non-number should return error
    let result = call(
        "str:truncate",
        &[Value::Text("hello".into()), Value::Text("5".into())],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_split_empty() {
    match call(
        "str:split",
        &[Value::Text("".into()), Value::Text(",".into())],
    )
    .unwrap()
    {
        Value::List(vals) => {
            assert_eq!(vals.len(), 1);
            assert_eq!(vals[0], Value::Text("".into()));
        }
        _ => panic!("Expected List"),
    }
}

#[test]
fn test_replace_no_match() {
    // Replace when pattern not found
    assert_eq!(
        call(
            "str:replace",
            &[
                Value::Text("hello world".into()),
                Value::Text("foo".into()),
                Value::Text("bar".into()),
            ]
        )
        .unwrap(),
        Value::Text("hello world".into())
    );
}

#[test]
fn test_substr_partial() {
    assert_eq!(
        call(
            "str:substr",
            &[Value::Text("hello".into()), Value::Int(3), Value::Int(10),]
        )
        .unwrap(),
        Value::Text("lo".into())
    );
}

#[test]
fn test_take_string_with_float() {
    assert_eq!(
        call(
            "str:take",
            &[Value::Text("hello".into()), Value::Float(2.5)]
        ),
        Err(Kind::Domain)
    );
}

#[test]
fn test_take_string_negative() {
    assert_eq!(
        call("str:take", &[Value::Text("hello".into()), Value::Int(-1)]).unwrap(),
        Value::Text("hell".into())
    );
}

#[test]
fn test_take_string_type_error() {
    let result = call(
        "str:take",
        &[Value::Text("hello".into()), Value::Text("2".into())],
    );
    assert!(result.is_err());
}

#[test]
fn test_drop_string_with_float() {
    assert_eq!(
        call(
            "str:drop",
            &[Value::Text("hello".into()), Value::Float(2.5)]
        ),
        Err(Kind::Domain)
    );
}

#[test]
fn test_drop_string_negative() {
    assert_eq!(
        call("str:drop", &[Value::Text("hello".into()), Value::Int(-1)]).unwrap(),
        Value::Text("o".into())
    );
}

#[test]
fn test_drop_string_type_error() {
    let result = call(
        "str:drop",
        &[Value::Text("hello".into()), Value::Text("2".into())],
    );
    assert!(result.is_err());
}

#[test]
fn test_concat_with_numbers() {
    let numbers = [1, 2, 3].map(|n| call("str", &[Value::Int(n)]).unwrap());
    assert_eq!(
        call("str:concat", &numbers).unwrap(),
        Value::Text("123".into())
    );
    let count = call("str", &[Value::Int(42)]).unwrap();
    assert_eq!(
        call("str:concat", &[Value::Text("count: ".into()), count]).unwrap(),
        Value::Text("count: 42".into())
    );
}

#[test]
fn test_fmt_empty_args() {
    let result = call("fmt", &[]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Arity);
}
