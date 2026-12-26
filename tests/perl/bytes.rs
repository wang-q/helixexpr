use super::*;
use test_case::test_case;
#[test_case("str:base64('')",Text("".into()); "empty")]
#[test_case("str:base64('f')",Text("Zg==".into()); "one byte")]
#[test_case("str:base64('fo')",Text("Zm8=".into()); "two bytes")]
#[test_case("str:base64('foo')",Text("Zm9v".into()); "three bytes")]
#[test_case("str:base64('中🙂')",Text("5Lit8J+Zgg==".into()); "unicode")]
#[test_case("str:base64('a\0b')",Text("YQBi".into()); "embedded nul")]
#[test_case("str:base64('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa')",Text("YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYQ==".into()); "block boundary")]
fn base64(src: &str, want: Value) {
    check(src, want);
}
#[test_case("str:sha256('')",Text("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into()); "empty")]
#[test_case("str:sha256('f')",Text("252f10c83610ebca1a059c0bae8255eba2f95be4d1d7bcfa89d7248a82d9f111".into()); "one byte")]
#[test_case("str:sha256('fo')",Text("9c3aee7110b787f0fb5f81633a36392bd277ea945d44c874a9a23601aefe20cf".into()); "two bytes")]
#[test_case("str:sha256('foo')",Text("2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae".into()); "three bytes")]
#[test_case("str:sha256('中🙂')",Text("2deeca10b5c8ad371a410e78b17f34e3bdc64045c9f9474dbb475af0e4a4a075".into()); "unicode")]
#[test_case("str:sha256('a\0b')",Text("59b271ae1bbcb1d31d41929817f4b16fb439eb4f31520b5ad1d5ce98920a7138".into()); "embedded nul")]
#[test_case("str:sha256('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa')",Text("ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb".into()); "block boundary")]
fn sha256(src: &str, want: Value) {
    check(src, want);
}
#[test_case("str:md5('')",Text("d41d8cd98f00b204e9800998ecf8427e".into()); "empty")]
#[test_case("str:md5('f')",Text("8fa14cdd754f91cc6554c9e71929cce7".into()); "one byte")]
#[test_case("str:md5('fo')",Text("eed807024939b808083f0031a56e9872".into()); "two bytes")]
#[test_case("str:md5('foo')",Text("acbd18db4cc2f85cedef654fccc4a4d8".into()); "three bytes")]
#[test_case("str:md5('中🙂')",Text("4baf1df556724497be7cf4d5a23ba2b7".into()); "unicode")]
#[test_case("str:md5('a\0b')",Text("70350f6027bce3713f6b76473084309b".into()); "embedded nul")]
#[test_case("str:md5('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa')",Text("014842d480b571495a4a0363793f7367".into()); "block boundary")]
fn md5(src: &str, want: Value) {
    check(src, want);
}
#[test_case("str:unbase64('')",Text("".into()); "empty")]
#[test_case("str:unbase64('Zg==')",Text("f".into()); "one byte")]
#[test_case("str:unbase64('Zm8=')",Text("fo".into()); "two bytes")]
#[test_case("str:unbase64('Zm9v')",Text("foo".into()); "three bytes")]
#[test_case("str:unbase64('5Lit8J+Zgg==')",Text("中🙂".into()); "unicode")]
#[test_case("str:unbase64('YQBi')",Text("a\0b".into()); "embedded nul")]
#[test_case("str:unbase64('YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYQ==')",Text("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into()); "block boundary")]
fn decode(src: &str, want: Value) {
    check(src, want);
}
use helixexpr::Kind::*;
#[test_case("str:unbase64('Zg')",Domain,0,12; "missing padding")]
#[test_case("str:unbase64('Zg===')",Domain,0,12; "surplus padding")]
#[test_case("str:unbase64('/w==')",Domain,0,12; "invalid utf8")]
#[test_case("str:unbase64('Z g==')",Domain,0,12; "whitespace")]
#[test_case("str:unbase64('Zh==')",Domain,0,12; "bad trailing bits")]
fn errors(src: &str, kind: helixexpr::Kind, start: usize, end: usize) {
    check_error(src, kind, start..end);
}
