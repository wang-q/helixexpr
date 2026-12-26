use super::*;

#[test]
fn test_regex_match() {
    let result = call(
        "str:regex_match",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"hello.*".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    let result = call(
        "str:regex_match",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"^foo".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_regex_match_empty_string() {
    // Empty string should match empty pattern
    let result = call(
        "str:regex_match",
        &[
            Value::Text("".into()),
            Value::Text(r"^$".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    // Empty string should not match non-empty pattern
    let result = call(
        "str:regex_match",
        &[
            Value::Text("".into()),
            Value::Text(r".+".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(false));
}

#[test]
fn test_regex_match_case_sensitive() {
    // Regex is case-sensitive by default
    let result = call(
        "str:regex_match",
        &[
            Value::Text("Hello World".into()),
            Value::Text(r"hello".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(false));

    // Case-insensitive match
    let result = call(
        "str:regex_match",
        &[
            Value::Text("Hello World".into()),
            Value::Text(r"(?i)hello".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_regex_match_special_chars() {
    // Special regex characters should be handled
    let result = call(
        "str:regex_match",
        &[
            Value::Text("hello.world".into()),
            Value::Text(r"hello\.world".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    // Dot matches any character
    let result = call(
        "str:regex_match",
        &[
            Value::Text("helloXworld".into()),
            Value::Text(r"hello.world".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_regex_match_invalid_pattern() {
    let result = call(
        "str:regex_match",
        &[
            Value::Text("hello".into()),
            Value::Text(r"[invalid".to_string().into()),
        ],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Domain);
}

#[test]
fn test_regex_extract() {
    // Extract full match (group 0)
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello 123 world".into()),
            Value::Text(r"\d+".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("123".into()));

    // Extract specific group
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello 123 world".into()),
            Value::Text(r"(\d+)".to_string().into()),
            Value::Int(1),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("123".into()));

    // No match
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"\d+".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Null);
}

#[test]
fn test_regex_extract_multiple_groups() {
    // Extract from multiple capture groups
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("Date: 2024-03-15".into()),
            Value::Text(r"(\d{4})-(\d{2})-(\d{2})".to_string().into()),
            Value::Int(0),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("2024-03-15".into()));

    let result = call(
        "str:regex_extract",
        &[
            Value::Text("Date: 2024-03-15".into()),
            Value::Text(r"(\d{4})-(\d{2})-(\d{2})".to_string().into()),
            Value::Int(1),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("2024".into()));

    let result = call(
        "str:regex_extract",
        &[
            Value::Text("Date: 2024-03-15".into()),
            Value::Text(r"(\d{4})-(\d{2})-(\d{2})".to_string().into()),
            Value::Int(2),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("03".into()));

    let result = call(
        "str:regex_extract",
        &[
            Value::Text("Date: 2024-03-15".into()),
            Value::Text(r"(\d{4})-(\d{2})-(\d{2})".to_string().into()),
            Value::Int(3),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("15".into()));
}

#[test]
fn test_regex_extract_group_out_of_bounds() {
    // Group index out of bounds should return null
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello 123".into()),
            Value::Text(r"(\d+)".to_string().into()),
            Value::Int(5),
        ],
    );
    assert_eq!(result.unwrap(), Value::Null);
}

#[test]
fn test_regex_extract_with_float_group() {
    // An integer-valued float selects the same group as an integer.
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello 123 world".into()),
            Value::Text(r"(\d+)".to_string().into()),
            Value::Float(1.0),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("123".into()));
}

#[test]
fn test_regex_extract_invalid_group_type() {
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello 123".into()),
            Value::Text(r"(\d+)".to_string().into()),
            Value::Text("group".into()),
        ],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Type);
}

#[test]
fn test_regex_extract_invalid_pattern() {
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("hello".into()),
            Value::Text(r"[invalid".to_string().into()),
        ],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Domain);
}

#[test]
fn test_regex_extract_empty_string() {
    // Extract from empty string should return null
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("".into()),
            Value::Text(r"\d+".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Null);
}

#[test]
fn test_regex_replace() {
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello 123 world 456".into()),
            Value::Text(r"\d+".to_string().into()),
            Value::Text("XXX".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("hello XXX world XXX".into()));

    // Replace with capture group reference
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"(world)".to_string().into()),
            Value::Text("$1!".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("hello world!".into()));
}

#[test]
fn test_regex_replace_no_match() {
    // No match should return original string
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"\d+".to_string().into()),
            Value::Text("XXX".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("hello world".into()));
}

#[test]
fn test_regex_replace_empty_pattern() {
    // Empty pattern should match at every position
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("ab".into()),
            Value::Text(r"".to_string().into()),
            Value::Text("-".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("-a-b-".into()));
}

#[test]
fn test_regex_replace_empty_replacement() {
    // Empty replacement should delete matches
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello 123 world 456".into()),
            Value::Text(r"\d+".to_string().into()),
            Value::Text("".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("hello  world ".into()));
}

#[test]
fn test_regex_replace_special_chars() {
    // Replacement with capture group reference
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"(world)".to_string().into()),
            Value::Text("[$1]".into()),
        ],
    );
    // $1 is replaced with the captured group
    assert_eq!(result.unwrap(), Value::Text("hello [world]".into()));

    // Escape $ in replacement using $$
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"world".to_string().into()),
            Value::Text(r"$$100".to_string().into()),
        ],
    );
    // $$ becomes literal $
    assert_eq!(result.unwrap(), Value::Text("hello $100".into()));
}

#[test]
fn test_regex_replace_invalid_pattern() {
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello".into()),
            Value::Text(r"[invalid".to_string().into()),
            Value::Text("replacement".into()),
        ],
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), Kind::Domain);
}

#[test]
fn test_regex_replace_with_named_groups() {
    // Named capture groups
    let result = call(
        "str:regex_replace",
        &[
            Value::Text("hello world".into()),
            Value::Text(r"(?<name>world)".to_string().into()),
            Value::Text("$name".into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("hello world".into()));
}

#[test]
fn test_regex_complex_patterns() {
    // Email pattern
    let result = call(
        "str:regex_match",
        &[
            Value::Text("user@example.com".into()),
            Value::Text(r"^\S+@\S+\.\S+$".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    // URL pattern
    let result = call(
        "str:regex_match",
        &[
            Value::Text("https://example.com/path".into()),
            Value::Text(r"^https?://".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    // Phone number extraction
    let result = call(
        "str:regex_extract",
        &[
            Value::Text("Call me at 123-456-7890".into()),
            Value::Text(r"(\d{3}-\d{3}-\d{4})".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("123-456-7890".into()));
}

#[test]
fn test_regex_unicode() {
    // Unicode support
    let result = call(
        "str:regex_match",
        &[
            Value::Text("你好世界".into()),
            Value::Text(r"你好".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));

    // Unicode character class
    let result = call(
        "str:regex_match",
        &[
            Value::Text("你好123".into()),
            Value::Text(r"\p{Han}+".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}

#[test]
fn test_regex_multiline() {
    // Multiline matching with anchors
    let text = "line1\nline2\nline3";
    let result = call(
        "str:regex_match",
        &[
            Value::Text(text.to_string().into()),
            Value::Text(r"^line2$".to_string().into()),
        ],
    );
    // By default, ^ and $ match start/end of string, not lines
    assert_eq!(result.unwrap(), Value::Bool(false));

    // With multiline flag
    let result = call(
        "str:regex_match",
        &[
            Value::Text(text.to_string().into()),
            Value::Text(r"(?m)^line2$".to_string().into()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}
