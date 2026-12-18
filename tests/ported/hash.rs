use super::*;

#[test]
fn test_md5() {
    let result = call("md5", &[Value::Text("hello".to_string())]);
    // MD5 of "hello" is 5d41402abc4b2a76b9719d911017c592
    assert_eq!(
        result.unwrap(),
        Value::Text("5d41402abc4b2a76b9719d911017c592".to_string())
    );
}

#[test]
fn test_md5_empty_string() {
    // MD5 of empty string is d41d8cd98f00b204e9800998ecf8427e
    let result = call("md5", &[Value::Text("".to_string())]);
    assert_eq!(
        result.unwrap(),
        Value::Text("d41d8cd98f00b204e9800998ecf8427e".to_string())
    );
}

#[test]
fn test_md5_long_string() {
    // Test with a longer string
    let result = call(
        "md5",
        &[Value::Text(
            "The quick brown fox jumps over the lazy dog".to_string(),
        )],
    );
    assert_eq!(
        result.unwrap(),
        Value::Text("9e107d9d372bb6826bd81d3542a419d6".to_string())
    );
}

#[test]
fn test_md5_unicode() {
    // Test with unicode string
    let result = call("md5", &[Value::Text("你好世界".to_string())]);
    assert!(result.is_ok());
    // Verify it's a valid hex string of correct length (32 chars)
    let hash = result.unwrap().to_string();
    assert_eq!(hash.len(), 32);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn test_sha256() {
    let result = call("sha256", &[Value::Text("hello".to_string())]);
    // SHA256 of "hello"
    assert_eq!(
        result.unwrap(),
        Value::Text(
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
                .to_string()
        )
    );
}

#[test]
fn test_sha256_empty_string() {
    // SHA256 of empty string
    let result = call("sha256", &[Value::Text("".to_string())]);
    assert_eq!(
        result.unwrap(),
        Value::Text(
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
                .to_string()
        )
    );
}

#[test]
fn test_sha256_long_string() {
    // Test with a longer string
    let result = call(
        "sha256",
        &[Value::Text(
            "The quick brown fox jumps over the lazy dog".to_string(),
        )],
    );
    assert_eq!(
        result.unwrap(),
        Value::Text(
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
                .to_string()
        )
    );
}

#[test]
fn test_base64() {
    let result = call("base64", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("aGVsbG8=".to_string()));

    // Empty string
    let result = call("base64", &[Value::Text("".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("".to_string()));
}

#[test]
fn test_base64_special_chars() {
    // Test with special characters
    let result = call("base64", &[Value::Text("Hello, World! @#$%".to_string())]);
    assert_eq!(
        result.unwrap(),
        Value::Text("SGVsbG8sIFdvcmxkISBAIyQl".to_string())
    );
}

#[test]
fn test_base64_unicode() {
    // Test with unicode (UTF-8)
    let result = call("base64", &[Value::Text("你好".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("5L2g5aW9".to_string()));
}

#[test]
fn test_base64_multiline() {
    // Test with multiline string
    let input = "Line 1\nLine 2\nLine 3".to_string();
    let result = call("base64", &[Value::Text(input.clone())]);
    let encoded = result.unwrap();
    // Verify round-trip
    let decoded = call("unbase64", &[encoded]).unwrap();
    assert_eq!(decoded, Value::Text(input));
}

#[test]
fn test_unbase64() {
    let result = call("unbase64", &[Value::Text("aGVsbG8=".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("hello".to_string()));

    // Round-trip
    let encoded = call("base64", &[Value::Text("test 123".to_string())]).unwrap();
    let result = call("unbase64", &[encoded]);
    assert_eq!(result.unwrap(), Value::Text("test 123".to_string()));
}

#[test]
fn test_unbase64_empty() {
    // Decode empty base64
    let result = call("unbase64", &[Value::Text("".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("".to_string()));
}

#[test]
fn test_unbase64_invalid() {
    // Invalid base64 string
    let result = call(
        "unbase64",
        &[Value::Text("not-valid-base64!!!".to_string())],
    );
    assert!(result.is_err());
}

#[test]
fn test_unbase64_invalid_chars() {
    // Base64 with invalid characters
    let result = call("unbase64", &[Value::Text("aGVsbG8@".to_string())]);
    assert!(result.is_err());
}

#[test]
fn test_unbase64_not_utf8() {
    // Valid base64 but decoded bytes are not valid UTF-8
    // This is the base64 encoding of some invalid UTF-8 bytes
    let result = call("unbase64", &[Value::Text("/w==".to_string())]);
    assert!(result.is_err());
}

#[test]
fn test_hash_consistency() {
    // Same input should produce same hash
    let result1 = call("md5", &[Value::Text("test".to_string())]).unwrap();
    let result2 = call("md5", &[Value::Text("test".to_string())]).unwrap();
    assert_eq!(result1, result2);

    let result1 = call("sha256", &[Value::Text("test".to_string())]).unwrap();
    let result2 = call("sha256", &[Value::Text("test".to_string())]).unwrap();
    assert_eq!(result1, result2);
}

#[test]
fn test_hash_different_inputs() {
    // Different inputs should produce different hashes
    let hash1 = call("md5", &[Value::Text("test1".to_string())]).unwrap();
    let hash2 = call("md5", &[Value::Text("test2".to_string())]).unwrap();
    assert_ne!(hash1, hash2);
}
