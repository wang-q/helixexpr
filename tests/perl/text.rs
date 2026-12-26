// split.t and split_unicode.t: delimiters are literal in HelixExpr.
use super::*;
use test_case::test_case;

#[test_case("split('aaa','aa')", &["","a"]; "nonoverlapping")]
#[test_case("split('a.b.','.')", &["a","b",""]; "literal dot")]
#[test_case("split('',',')", &[""]; "one empty field")]
#[test_case("split('','')", &[]; "no scalars")]
#[test_case("split('a\0b\0','\0')", &["a","b",""]; "embedded nul")]
#[test_case("split('甲\u{a0}乙 丙',' ')", &["甲\u{a0}乙","丙"]; "nonbreaking space")]
#[test_case("split('e\u{301}🙂','')", &["e","\u{301}","🙂"]; "combining mark")]
#[test_case("split('中🙂中🙂','中🙂')", &["","",""]; "adjacent multibyte")]
fn split(src: &str, fields: &[&str]) {
    check(
        src,
        List(fields.iter().map(|s| Text((*s).into())).collect()),
    );
}

// substr.t: intersect the requested interval with the input.
#[test_case("substr('abc',-7,length=2)",""; "entirely before")]
#[test_case("substr('abc',-5,length=3)","a"; "left overlap")]
#[test_case("substr('中🙂文',-2,length=-1)","🙂"; "negative endpoints")]
#[test_case("substr('e\u{301}中',1,length=1)","\u{301}"; "combining mark")]
#[test_case("substr('a\0b',1,length=2)","\0b"; "embedded nul")]
#[test_case("substr('abc',3,length=2)",""; "at end")]
fn substr(src: &str, want: &str) {
    check(src, Text(want.into()));
}

// index.t: check membership through the public predicate.
#[test_case("str:contains('','')",true; "empty in empty")]
#[test_case("str:contains('a\0b','\0b')",true; "across nul")]
#[test_case("str:contains('aaab','aab')",true; "second candidate")]
#[test_case("str:contains('é','e\u{301}')",false; "no normalization")]
fn contains(src: &str, want: bool) {
    check(src, Bool(want));
}

// op/lc.t: a single scalar can expand in either direction.
#[test_case("upper('aß中')","ASS中"; "sharp s")]
#[test_case("upper('ﬃ')","FFI"; "ligature")]
#[test_case("lower('İ')","i\u{307}"; "dotted i")]
#[test_case("lower('A\0B')","a\0b"; "embedded nul")]
#[test_case("lower('ΟΣ')","ος"; "final sigma")]
#[test_case("lower('ΟΣΑ')","οσα"; "medial sigma")]
fn unicode_case(src: &str, want: &str) {
    check(src, Text(want.into()));
}
