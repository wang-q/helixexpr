use super::*;
use chrono::{Datelike, Timelike};

#[test]
fn test_strptime() {
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:00".into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    );
    assert!(result.is_ok(), "strptime failed: {:?}", result);
    match result.unwrap() {
        Value::DateTime(dt) => {
            assert_eq!(dt.year(), 2024);
            assert_eq!(dt.month(), 3);
            assert_eq!(dt.day(), 15);
        }
        _ => panic!("strptime should return DateTime"),
    }
}

#[test]
fn test_strptime_different_formats() {
    // Date only format with dashes (common format)
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15".into()),
            Value::Text("%Y-%m-%d".into()),
        ],
    );
    assert_eq!(result, Err(Kind::Domain));

    // Different time format
    let result = call(
        "date:parse",
        &[
            Value::Text("15-Mar-2024 14:30:00".into()),
            Value::Text("%d-%b-%Y %H:%M:%S".into()),
        ],
    );
    assert!(result.is_ok());
    match result.unwrap() {
        Value::DateTime(dt) => {
            assert_eq!(dt.year(), 2024);
            assert_eq!(dt.month(), 3);
            assert_eq!(dt.day(), 15);
        }
        _ => panic!("Expected DateTime"),
    }
}

#[test]
fn test_strptime_invalid_date() {
    // Invalid date should error
    let result = call(
        "date:parse",
        &[
            Value::Text("not-a-date".into()),
            Value::Text("%Y-%m-%d".into()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_strptime_invalid_format() {
    // Mismatched format should error
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15".into()),
            Value::Text("%d/%m/%Y".into()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_strftime() {
    // Parse and format
    let dt = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:00".into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    )
    .unwrap();

    let result = call("date:format", &[dt, Value::Text("%Y/%m/%d".into())]);
    assert_eq!(result.unwrap(), Value::Text("2024/03/15".into()));

    // Format from RFC 3339 text via the separate reader
    let parsed = call(
        "date:from_rfc3339",
        &[Value::Text("2024-03-15T14:30:00Z".into())],
    )
    .unwrap();
    let result = call("date:format", &[parsed, Value::Text("%d-%m-%Y".into())]);
    assert_eq!(result.unwrap(), Value::Text("15-03-2024".into()));
}

#[test]
fn test_strftime_various_formats() {
    let dt = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:45".into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    )
    .unwrap();

    // Full datetime format
    let result = call(
        "date:format",
        &[dt.clone(), Value::Text("%Y-%m-%d %H:%M:%S".into())],
    );
    assert_eq!(result.unwrap(), Value::Text("2024-03-15 14:30:45".into()));

    // Time only
    let result = call("date:format", &[dt.clone(), Value::Text("%H:%M".into())]);
    assert_eq!(result.unwrap(), Value::Text("14:30".into()));

    // Month name
    let result = call(
        "date:format",
        &[dt.clone(), Value::Text("%B %d, %Y".into())],
    );
    assert_eq!(result.unwrap(), Value::Text("March 15, 2024".into()));
}

#[test]
fn test_strftime_invalid_datetime_string() {
    // Invalid RFC3339 string should error
    let result = call("date:from_rfc3339", &[Value::Text("not-a-datetime".into())]);
    assert!(result.is_err());
}

#[test]
fn test_strftime_invalid_type() {
    // Text and other non-datetime types should error directly
    let result = call(
        "date:format",
        &[
            Value::Text("2024-03-15T14:30:00Z".into()),
            Value::Text("%Y-%m-%d".into()),
        ],
    );
    assert_eq!(result, Err(Kind::Type));
    let result = call(
        "date:format",
        &[Value::Int(123), Value::Text("%Y-%m-%d".into())],
    );
    assert!(result.is_err());

    let result = call(
        "date:format",
        &[Value::Float(3.14), Value::Text("%Y-%m-%d".into())],
    );
    assert!(result.is_err());

    let result = call(
        "date:format",
        &[Value::Bool(true), Value::Text("%Y-%m-%d".into())],
    );
    assert!(result.is_err());

    let result = call(
        "date:format",
        &[Value::Null, Value::Text("%Y-%m-%d".into())],
    );
    assert!(result.is_err());
}

#[test]
fn test_strptime_time_components() {
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:45".into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    );
    assert!(result.is_ok());
    match result.unwrap() {
        Value::DateTime(dt) => {
            assert_eq!(dt.hour(), 14);
            assert_eq!(dt.minute(), 30);
            assert_eq!(dt.second(), 45);
        }
        _ => panic!("Expected DateTime"),
    }
}

#[test]
fn test_roundtrip() {
    // Parse and format back should preserve the date
    let original = "2024-12-25 10:00:00";
    let dt = call(
        "date:parse",
        &[
            Value::Text(original.to_string().into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    )
    .unwrap();

    let formatted = call(
        "date:format",
        &[dt, Value::Text("%Y-%m-%d %H:%M:%S".into())],
    )
    .unwrap();
    assert_eq!(formatted, Value::Text(original.to_string().into()));
}

#[test]
fn test_strftime_with_datetime_value() {
    // Test strftime with DateTime value directly (not string)
    let dt = call(
        "date:parse",
        &[
            Value::Text("2024-06-15 18:30:00".into()),
            Value::Text("%Y-%m-%d %H:%M:%S".into()),
        ],
    )
    .unwrap();

    // Format with various format strings
    let result = call("date:format", &[dt.clone(), Value::Text("%Y".into())]);
    assert_eq!(result.unwrap(), Value::Text("2024".into()));

    let result = call("date:format", &[dt.clone(), Value::Text("%m/%d/%Y".into())]);
    assert_eq!(result.unwrap(), Value::Text("06/15/2024".into()));

    let result = call("date:format", &[dt.clone(), Value::Text("%H:%M".into())]);
    assert_eq!(result.unwrap(), Value::Text("18:30".into()));
}

#[test]
fn test_strftime_edge_cases() {
    let dt = call(
        "date:from_rfc3339",
        &[Value::Text("2024-03-15T14:30:00Z".into())],
    )
    .unwrap();
    // Test with RFC3339 format string
    let result = call(
        "date:format",
        &[dt.clone(), Value::Text("%Y-%m-%dT%H:%M:%SZ".into())],
    );
    assert!(result.is_ok());

    // Test with empty format string
    let result = call("date:format", &[dt, Value::Text("".into())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Text("".into()));
}

#[test]
fn test_strptime_edge_cases() {
    // Test with timezone offset
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:00 +05:00".into()),
            Value::Text("%Y-%m-%d %H:%M:%S %z".into()),
        ],
    );
    assert!(result.is_ok());

    // Test with milliseconds
    let result = call(
        "date:parse",
        &[
            Value::Text("2024-03-15 14:30:00.123".into()),
            Value::Text("%Y-%m-%d %H:%M:%S%.3f".into()),
        ],
    );
    assert!(result.is_ok());
}

#[test]
fn test_strftime_list_error() {
    // List should error
    let result = call(
        "date:format",
        &[
            Value::List([Value::Int(1)].into()),
            Value::Text("%Y".into()),
        ],
    );
    assert!(result.is_err());
}
