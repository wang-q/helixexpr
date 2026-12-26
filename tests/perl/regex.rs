// Perl re/pat.t and re/subst.t inspire the cases. Templates follow Rust regex.
use super::*;
use test_case::test_case;

#[test_case("str:regex_extract('b','(a)?b',group=1)",Null; "absent optional group")]
#[test_case("str:regex_extract('b','(a*)b',group=1)",Text(String::new().into()); "participating empty group")]
#[test_case("str:regex_extract('aba','(a|b)+',group=1)",Text("a".into()); "last capture")]
#[test_case("str:regex_extract('ab','(a|b)+',group=1)",Text("b".into()); "changed capture")]
#[test_case("str:regex_extract('中','',group=0)",Text(String::new().into()); "empty full match")]
fn extract(src: &str, want: Value) {
    check(src, want);
}

#[test_case("str:regex_replace('中🙂','','-')","-中-🙂-"; "empty pattern")]
#[test_case("str:regex_replace('','','!')","!"; "empty input")]
#[test_case("str:regex_replace('ab','(a)','$$1')","$1b"; "literal dollar")]
#[test_case("str:regex_replace('ab','(a)','$1x')","b"; "longest group name")]
#[test_case("str:regex_replace('ab','(a)','${1}x')","axb"; "braced number")]
#[test_case("str:regex_replace('ab','(?P<n>a)','${n}x')","axb"; "braced name")]
#[test_case("str:regex_replace('ab b','(a)?b','<$1>')","<a> <>"; "optional capture resets")]
#[test_case("str:regex_replace('a\0b','\0','-')","a-b"; "nul pattern")]
#[test_case("str:regex_replace('aaa','aa','x')","xa"; "nonoverlapping matches")]
fn replace(src: &str, want: &str) {
    check(src, Text(want.into()));
}
