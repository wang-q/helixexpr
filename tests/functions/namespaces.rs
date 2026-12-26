use crate::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value::*, builtin_arity, builtin_named_arguments, parse};
use test_case::test_case;

#[test_case("null", 0; "missing")]
#[test_case("[]", 0; "empty list")]
#[test_case("[null]", 1; "missing element")]
#[test_case("[[1,2]]", 1; "nested list")]
#[test_case("[1,null,[]]", 3; "outer positions")]
#[test_case("0", 1; "zero")]
#[test_case("123", 1; "integer")]
#[test_case("false", 1; "false")]
#[test_case("NaN", 1; "nan")]
#[test_case("Inf", 1; "infinity")]
#[test_case("''", 1; "empty text")]
#[test_case("'上海'", 1; "whole text")]
#[test_case("strptime('2000-01-01 00:00:00','%F %T')", 1; "date")]
#[test_case("x=>item([],0)", 1; "uninvoked function")]
#[test_case("std:abs", 1; "registered function")]
fn len_counts_outer_items_like_list(input: &str, expected: i64) {
    for source in [
        format!("count(list({input}))"),
        format!("len({input})"),
        format!("std:len({input})"),
        format!("({input}) | len()"),
        format!("({input}) | std:len(_)"),
        format!("(std:len)({input})"),
        format!("first([std:len])({input})"),
        format!("first(map([{input}],std:len))"),
    ] {
        check(&source, Int(expected));
    }
}

#[test_case("map([-2,3],std:abs)", List([Int(2), Int(3)].into()); "pass function")]
#[test_case("map(['上海','👩‍💻',''],str:len)", List([Int(2),Int(3),Int(0)].into()); "text lengths")]
#[test_case("['上海','洛杉矶'] as @xs; [len(@xs),std:len(@xs),map(@xs,str:len)]", List([Int(2),Int(2),List([Int(2),Int(3)].into())].into()); "two ways to count")]
#[test_case("str:len as @f; '上海' | @f()", Int(2); "bind then call")]
#[test_case("'上海' | str:len(_)", Int(2); "explicit text pipe")]
#[test_case("'上海' | str:len()", Int(2); "implicit text pipe")]
#[test_case("[['len',x=>42]] as @str; [str:len('上海'),@str:len('上海')]", List([Int(2),Int(42)].into()); "separate field and namespace")]
#[test_case("[['f',std:pow]] as @m; 3 | @m:f(2,_)", Float(8.); "function stored in a field")]
#[test_case("reduce([2,3],2,std:pow)", Float(64.); "binary callback")]
#[test_case("(std:map)([-2,3],std:abs)", List([Int(2),Int(3)].into()); "nested function values")]
#[test_case("((f=>x=>@f(@x))(std:abs))(-3)", Int(3); "lexical capture")]
#[test_case("type(std:abs)", Text("lambda".into()); "same public type")]
#[test_case("std:if(true,42,item([],1))", Int(42); "lazy branch")]
#[test_case("42 | std:default(item([],1))", Int(42); "lazy fallback")]
#[test_case("42 | std:if(true,_,item([],1))", Int(42); "lazy explicit pipe")]
#[test_case("42 as @n; std:fmt('%(@n)')", Text("42".into()); "literal captures")]
fn calls_and_values(source: &str, expected: helixexpr::Value) {
    check(source, expected);
}

#[test_case("true or str:missing", UnknownName, "str:missing"; "unknown reference")]
#[test_case("true or 库 : 不存在(2)", UnknownName, "库 : 不存在"; "full source spelling")]
#[test_case("1 | m:f()", UnknownName, "m:f"; "unknown namespace")]
#[test_case("if(false,str:len(),0)", Arity, "str:len"; "missing argument")]
#[test_case("true or std:abs(-1,x=3)", UnknownName, "x"; "unknown option")]
#[test_case("if(false,map([],std:pow),0)", Arity, "map"; "known binary callback")]
#[test_case("std:if", Type, "std:if"; "branch")]
#[test_case("std:default", Type, "std:default"; "fallback")]
#[test_case("std:fmt", Type, "std:fmt"; "template")]
#[test_case("std:min", Type, "std:min"; "variable arity")]
#[test_case("std:print('x')", UnknownName, "std:print"; "no implicit environment")]
fn check_registered_names(source: &str, kind: helixexpr::Kind, token: &str) {
    fails_on(source, Check, kind, token);
}

#[test]
fn bound_reference_retains_its_static_signature() {
    let source = "std:abs as @f; true or @f()";
    let at = source.rfind("@f").unwrap();
    crate::errors::fails_at(source, Check, Arity, at..at + 2);
}

#[test_case("str:len([1])", "str:len"; "list is not text")]
#[test_case("str:len(null)", "str:len"; "null is not text")]
#[test_case("str:len(123)", "str:len"; "no implicit string conversion")]
#[test_case("map(['中',1],str:len)", "str:len"; "callback body location")]
#[test_case("count('上海')", "count"; "strict array count")]
#[test_case("count(null)", "count"; "strict count rejects missing")]
#[test_case("std:abs == std:abs", "=="; "function equality")]
fn runtime_type_checks(source: &str, token: &str) {
    fails_on(source, Eval, Type, token);
}

#[test]
fn public_signatures_accept_only_canonical_names_and_short_builtins() {
    assert_eq!(builtin_arity("str:len"), Some(1..=1));
    assert_eq!(builtin_named_arguments("str:len"), None);
    for name in [
        "str:abs",
        "std:str:len",
        "std:std:abs",
        "str:len()",
        "std: abs",
        "std:env",
    ] {
        assert_eq!(builtin_arity(name), None, "{name}");
    }
}

#[test]
fn registered_function_outlives_its_program_and_exposes_options() {
    let Some(Lambda(f)) = parse("std:range")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(f.arity(), 2);
    assert_eq!(f.option_names().collect::<Vec<_>>(), ["step"]);
    assert_eq!(
        f.call(vec![Int(1), Int(3)]),
        Ok(List([Int(1), Int(2)].into()))
    );
    assert_eq!(
        f.call_with_options(
            vec![Int(1), Int(4)],
            &[("step", Int(2))],
            &mut |_, _| unreachable!()
        ),
        Ok(List([Int(1), Int(3)].into()))
    );
    let p = parse("str:len").unwrap().bind(&[]).unwrap();
    assert_eq!(
        p.capture(&[]).unwrap().call(Text("上海".into())),
        Ok(Int(2))
    );
    let p = parse("@f(3,0,step=-1)").unwrap().bind(&["f"]).unwrap();
    assert_eq!(
        p.eval(&[Lambda(f)]),
        Ok(Some(List([Int(3), Int(2), Int(1)].into())))
    );
}
