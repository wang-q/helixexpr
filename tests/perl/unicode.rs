use super::*;
use test_case::test_case;
#[test_case("str:len('中🙂')",Int(2); "astral")]
#[test_case("char_len('é')",Int(2); "combining sequence")]
#[test_case("char_len('👩\u{200d}💻')",Int(3); "joined emoji")]
#[test_case("wordcount('a　b')",Int(2); "wide space")]
#[test_case("wordcount('a\u{a0}b')",Int(2); "nonbreaking space")]
#[test_case("wordcount('a\u{200b}b')",Int(1); "zero width space")]
#[test_case("trim('　hello\u{a0}')",Text("hello".into()); "trim unicode")]
fn counts(src: &str, want: Value) {
    check(src, want);
}
#[test_case("regex_match('٣','^[[:digit:]]$')",Bool(false); "unicode digits")]
#[test_case("regex_match('Ω','^[Α-Ω]$')",Bool(true); "greek")]
#[test_case("regex_match('Σ','(?i)ς')",Bool(true); "unicode fold")]
#[test_case("regex_match('ba','^a')",Bool(false); "start anchor")]
#[test_case("regex_match('','^$')",Bool(true); "empty anchors")]
#[test_case("regex_extract('abc','a|ab')",Text("a".into()); "first alternative")]
#[test_case("regex_extract('abc','.+?')",Text("a".into()); "lazy")]
fn patterns(src: &str, want: Value) {
    check(src, want);
}
use helixexpr::Kind::*;
#[test_case("regex_match('a','(?=a)')",Domain,0,11; "lookahead")]
#[test_case("regex_match('a','(?<=a)')",Domain,0,11; "lookbehind")]
#[test_case("regex_match('a','[')",Domain,0,11; "unclosed class")]
fn errors(src: &str, kind: helixexpr::Kind, start: usize, end: usize) {
    check_error(src, kind, start..end);
}
