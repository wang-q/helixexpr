use super::*;
use chrono::{Datelike, Timelike};

#[test]
fn test_strptime() {
    let result = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:00".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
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
        "strptime",
        &[
            Value::Text("2024-03-15".to_string()),
            Value::Text("%Y-%m-%d".to_string()),
        ],
    );
    assert_eq!(result, Err(Kind::Domain));

    // Different time format
    let result = call(
        "strptime",
        &[
            Value::Text("15-Mar-2024 14:30:00".to_string()),
            Value::Text("%d-%b-%Y %H:%M:%S".to_string()),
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
        "strptime",
        &[
            Value::Text("not-a-date".to_string()),
            Value::Text("%Y-%m-%d".to_string()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_strptime_invalid_format() {
    // Mismatched format should error
    let result = call(
        "strptime",
        &[
            Value::Text("2024-03-15".to_string()),
            Value::Text("%d/%m/%Y".to_string()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_strftime() {
    // Parse and format
    let dt = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:00".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
        ],
    )
    .unwrap();

    let result = call("strftime", &[dt, Value::Text("%Y/%m/%d".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("2024/03/15".to_string()));

    // Format from string
    let result = call(
        "strftime",
        &[
            Value::Text("2024-03-15T14:30:00Z".to_string()),
            Value::Text("%d-%m-%Y".to_string()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("15-03-2024".to_string()));
}

#[test]
fn test_strftime_various_formats() {
    let dt = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:45".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
        ],
    )
    .unwrap();

    // Full datetime format
    let result = call(
        "strftime",
        &[dt.clone(), Value::Text("%Y-%m-%d %H:%M:%S".to_string())],
    );
    assert_eq!(
        result.unwrap(),
        Value::Text("2024-03-15 14:30:45".to_string())
    );

    // Time only
    let result = call("strftime", &[dt.clone(), Value::Text("%H:%M".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("14:30".to_string()));

    // Month name
    let result = call(
        "strftime",
        &[dt.clone(), Value::Text("%B %d, %Y".to_string())],
    );
    assert_eq!(result.unwrap(), Value::Text("March 15, 2024".to_string()));
}

#[test]
fn test_strftime_invalid_datetime_string() {
    // Invalid RFC3339 string should error
    let result = call(
        "strftime",
        &[
            Value::Text("not-a-datetime".to_string()),
            Value::Text("%Y-%m-%d".to_string()),
        ],
    );
    assert!(result.is_err());
}

#[test]
fn test_strftime_invalid_type() {
    // Non-datetime, non-string types should error
    let result = call(
        "strftime",
        &[Value::Int(123), Value::Text("%Y-%m-%d".to_string())],
    );
    assert!(result.is_err());

    let result = call(
        "strftime",
        &[Value::Float(3.14), Value::Text("%Y-%m-%d".to_string())],
    );
    assert!(result.is_err());

    let result = call(
        "strftime",
        &[Value::Bool(true), Value::Text("%Y-%m-%d".to_string())],
    );
    assert!(result.is_err());

    let result = call(
        "strftime",
        &[Value::Null, Value::Text("%Y-%m-%d".to_string())],
    );
    assert!(result.is_err());
}

#[test]
fn test_strptime_time_components() {
    let result = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:45".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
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
        "strptime",
        &[
            Value::Text(original.to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
        ],
    )
    .unwrap();

    let formatted = call(
        "strftime",
        &[dt, Value::Text("%Y-%m-%d %H:%M:%S".to_string())],
    )
    .unwrap();
    assert_eq!(formatted, Value::Text(original.to_string()));
}

#[test]
fn test_strftime_with_datetime_value() {
    // Test strftime with DateTime value directly (not string)
    let dt = call(
        "strptime",
        &[
            Value::Text("2024-06-15 18:30:00".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S".to_string()),
        ],
    )
    .unwrap();

    // Format with various format strings
    let result = call("strftime", &[dt.clone(), Value::Text("%Y".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("2024".to_string()));

    let result = call(
        "strftime",
        &[dt.clone(), Value::Text("%m/%d/%Y".to_string())],
    );
    assert_eq!(result.unwrap(), Value::Text("06/15/2024".to_string()));

    let result = call("strftime", &[dt.clone(), Value::Text("%H:%M".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("18:30".to_string()));
}

#[test]
fn test_strftime_edge_cases() {
    // Test with RFC3339 format string
    let result = call(
        "strftime",
        &[
            Value::Text("2024-03-15T14:30:00Z".to_string()),
            Value::Text("%Y-%m-%dT%H:%M:%SZ".to_string()),
        ],
    );
    assert!(result.is_ok());

    // Test with empty format string
    let result = call(
        "strftime",
        &[
            Value::Text("2024-03-15T14:30:00Z".to_string()),
            Value::Text("".to_string()),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Text("".to_string()));
}

#[test]
fn test_strptime_edge_cases() {
    // Test with timezone offset
    let result = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:00 +05:00".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S %z".to_string()),
        ],
    );
    assert!(result.is_ok());

    // Test with milliseconds
    let result = call(
        "strptime",
        &[
            Value::Text("2024-03-15 14:30:00.123".to_string()),
            Value::Text("%Y-%m-%d %H:%M:%S%.3f".to_string()),
        ],
    );
    assert!(result.is_ok());
}

#[test]
fn test_strftime_list_error() {
    // List should error
    let result = call(
        "strftime",
        &[
            Value::List(vec![Value::Int(1)]),
            Value::Text("%Y".to_string()),
        ],
    );
    assert!(result.is_err());
}
