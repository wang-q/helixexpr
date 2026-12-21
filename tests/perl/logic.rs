// Perl op/cond.t and op/bool.t: compare constant conditions with bound inputs.
use super::*;
use helixexpr::Kind;
use test_case::test_case;

#[test_case("false and int('bad')",false; "and skips conversion")]
#[test_case("true or int('bad')",true; "or skips conversion")]
#[test_case("true or false and false",true; "and binds more tightly")]
#[test_case("not false and false",false; "not binds more tightly")]
#[test_case("null or '0'",true; "nonempty text")]
#[test_case("1 and []",false; "empty list")]
fn boolean(src: &str, want: bool) {
    check(src, Bool(want));
}

#[test_case("if(true,42,int('bad'))",Int(42); "skip false branch")]
#[test_case("if(false,int('bad'),'ok')",Text("ok".into()); "skip true branch")]
#[test_case("if(false,1,if(true,2,3))",Int(2); "nested condition")]
#[test_case("if(true,null,1)",Null; "preserve selected null")]
fn conditional(src: &str, want: Value) {
    check(src, want);
}

#[test_case("true or (1+)",Kind::Syntax,11,12; "syntax")]
#[test_case("if(true,1,abs())",Kind::Arity,10,13; "arity")]
#[test_case("if(true,1,unknown())",Kind::UnknownName,10,17; "function")]
fn parse_errors(src: &str, kind: Kind, start: usize, end: usize) {
    let e = parse(src).unwrap_err();
    assert_eq!((e.kind, e.span), (kind, start..end));
}

#[test_case("if(false,@missing,1)",9; "if")]
#[test_case("false and @missing",10; "and")]
#[test_case("true or @missing",8; "or")]
fn binding_errors(src: &str, start: usize) {
    let e = parse(src).unwrap().bind(&[]).unwrap_err();
    assert_eq!((e.kind, e.span), (Kind::UnknownName, start..start + 8));
}

#[test_case("if(@flag,1,int('坏'))",true,Int(1); "if")]
#[test_case("@flag and int('坏')",false,Bool(false); "and")]
#[test_case("@flag or int('坏')",true,Bool(true); "or")]
fn switch_branches(src: &str, skip: bool, want: Value) {
    let p = parse(src).unwrap().bind(&["flag"]).unwrap();
    let start = src.find("int").unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[Bool(skip)]), Ok(Some(want.clone())));
        let e = q.eval(&[Bool(!skip)]).unwrap_err();
        assert_eq!((e.kind, e.span), (Kind::Type, start..start + 3));
        assert_eq!(q.eval(&[Bool(skip)]), Ok(Some(want.clone())));
    }
}
