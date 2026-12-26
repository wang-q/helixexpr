use crate::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value::*, builtin_arity, builtin_named_arguments, parse};
use test_case::test_case;

#[test_case("upper")]
#[test_case("lower")]
#[test_case("trim")]
#[test_case("wordcount")]
#[test_case("starts_with")]
#[test_case("ends_with")]
#[test_case("replace")]
#[test_case("split")]
#[test_case("substr")]
#[test_case("truncate")]
#[test_case("regex_match")]
#[test_case("regex_extract")]
#[test_case("regex_replace")]
#[test_case("base64")]
#[test_case("unbase64")]
#[test_case("md5")]
#[test_case("sha256")]
#[test_case("char_len")]
fn former_text_names_are_no_longer_builtins(name: &str) {
    for old in [name.to_owned(), format!("std:{name}")] {
        assert_eq!(builtin_arity(&old), None);
        assert_eq!(builtin_named_arguments(&old), None);
        fails_on(
            &format!("if(false,{old}('中'),7)"),
            Check,
            UnknownName,
            &old,
        );
    }
    let target = format!("std:{name}");
    fails_on(&format!("map([], {target})"), Check, UnknownName, &target);
}

#[test_case("true"; "boolean")]
#[test_case("123"; "integer")]
#[test_case("-3.5"; "float")]
#[test_case("null"; "missing")]
#[test_case("date:parse('2000-01-01 00:00:00','%F %T')"; "datetime")]
#[test_case("[1]"; "list")]
#[test_case("std:abs"; "function")]
fn text_cleanup_checks_function_values_only_when_called(value: &str) {
    for name in ["str:upper", "str:lower", "str:trim"] {
        for expression in [
            format!("map(['abc',{value}],{name})"),
            format!("{name} as @f; @f({value})"),
        ] {
            fails_on(&expression, Eval, Type, name);
        }
        check(&format!("if(false,{name}({value}),7)"), Int(7));
    }
}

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
#[test_case("date:parse('2000-01-01 00:00:00','%F %T')", 1; "date")]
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
    for source in [
        format!("is_empty({input})"),
        format!("std:is_empty({input})"),
        format!("first(map([{input}],std:is_empty))"),
    ] {
        check(&source, Bool(expected == 0));
    }
}

#[test_case("contains(['上海'],'上')", Bool(false); "whole item")]
#[test_case("str:contains('上海','上')", Bool(true); "substring")]
#[test_case("concat(null,[1])", List([Int(1)].into()); "missing first list")]
#[test_case("concat(null,null)", List([].into()); "all lists missing")]
#[test_case("str:concat('')", Text("".into()); "one empty string")]
#[test_case("str:take('中😀',-9223372036854775808)", Text("".into()); "minimum cut")]
#[test_case("str:drop('中😀',9223372036854775807)", Text("".into()); "maximum cut")]
#[test_case("str:is_empty(default(null,''))", Bool(true); "missing field treated as empty")]
#[test_case("map(['','中'],str:is_empty)", List([Bool(true),Bool(false)].into()); "empty strings")]
#[test_case("map(['上海','中😀'],str:reverse)", List([Text("海上".into()),Text("😀中".into())].into()); "reverse each string")]
#[test_case("str:take as @f; 1 | @f('中😀',_)", Text("中".into()); "bound text operation")]
#[test_case("if(false,str:reverse([1]),42)", Int(42); "skipped type check")]
fn operation_selected_by_name(source: &str, expected: helixexpr::Value) {
    check(source, expected);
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
#[test_case("((cmp,a,b)=>@cmp(@a,@b))(str:lt,'10','2')", Bool(true); "pass a text comparison by name")]
#[test_case("str:ge as @cmp; 'a' | @cmp('b',_)", Bool(true); "second operand via a bound comparison")]
#[test_case("['S03','S01','S04'] as @xs; reduce(@xs,first(@xs),str:min)", Text("S01".into()); "minimum code")]
#[test_case("scan(['10','2','12'],'',str:max)", List([Text("10".into()),Text("2".into()),Text("2".into())].into()); "running maximum code")]
#[test_case("[] as @xs; reduce(@xs,first(@xs),str:min)", Null; "empty reduction skips text comparison")]
#[test_case("if(false,str:max('a',null),42)", Int(42); "skipped text extremum")]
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
#[test_case("if(false,map([],str:min),0)", Arity, "map"; "text minimum is binary")]
#[test_case("if(false,map([],str:eq),0)", Arity, "map"; "text comparison is binary")]
#[test_case("lt('a','b')", UnknownName, "lt"; "text comparisons require the string namespace")]
#[test_case("std:eq('a','b')", UnknownName, "std:eq"; "no text equality in std")]
#[test_case("str:max(['a','b'])", Arity, "str:max"; "text maximum does not unpack a list")]
#[test_case("std:if", Type, "std:if"; "branch")]
#[test_case("std:default", Type, "std:default"; "fallback")]
#[test_case("std:fmt", Type, "std:fmt"; "template")]
#[test_case("std:min", Type, "std:min"; "variable arity")]
#[test_case("str:concat", Type, "str:concat"; "variadic text operation")]
#[test_case("false and str:concat()", Arity, "str:concat"; "nonempty argument list")]
#[test_case("std:print('x')", UnknownName, "std:print"; "no implicit environment")]
#[test_case("str:char_len('中')", UnknownName, "str:char_len"; "use str len")]
#[test_case("byte_len('中')", UnknownName, "byte_len"; "byte length needs the string namespace")]
#[test_case("std:byte_len('中')", UnknownName, "std:byte_len"; "no byte length in std")]
#[test_case("str:join([],',')", UnknownName, "str:join"; "join belongs to std")]
#[test_case("str:fmt('')", UnknownName, "str:fmt"; "fmt belongs to std")]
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
#[test_case("map(['中',null],str:byte_len)", "str:byte_len"; "byte length callback location")]
#[test_case("reduce(['中',null],'文',str:min)", "str:min"; "minimum rejects missing item")]
#[test_case("scan(['中',1],'文',str:max)", "str:max"; "maximum rejects numeric item")]
#[test_case("str:min('中',std:abs)", "str:min"; "a function cannot be a candidate")]
#[test_case("'中'; null | str:max('a',_)", "str:max"; "missing second text in pipe")]
#[test_case("count('上海')", "count"; "strict array count")]
#[test_case("count(null)", "count"; "strict count rejects missing")]
#[test_case("std:abs == std:abs", "=="; "function equality")]
#[test_case("take('上海',1)", "take"; "take whole items only")]
#[test_case("drop('上海',1)", "drop"; "drop whole items only")]
#[test_case("'上海' | std:reverse()", "std:reverse"; "list reversal only")]
#[test_case("contains('上海','上')", "contains"; "membership only")]
#[test_case("concat('上','海')", "concat"; "list concatenation only")]
#[test_case("concat(null,1)", "concat"; "missing first list cannot enable text output")]
#[test_case("std:take(123,1)", "std:take"; "no implicit list wrapping")]
#[test_case("str:take([1],1)", "str:take"; "no lists for text prefix")]
#[test_case("str:drop(null,1)", "str:drop"; "no missing text")]
#[test_case("str:reverse(['上海'])", "str:reverse"; "no lists for text reversal")]
#[test_case("map(['上海',[1]],str:reverse)", "str:reverse"; "heterogeneous text callback")]
#[test_case("map([[1],'上海'],std:reverse)", "std:reverse"; "heterogeneous list callback")]
#[test_case("str:contains([1],1)", "str:contains"; "no membership fallback")]
#[test_case("str:contains('123',1)", "str:contains"; "no implicit substring conversion")]
#[test_case("str:concat([1],[2])", "str:concat"; "no list fallback")]
#[test_case("str:concat('a',null)", "str:concat"; "no implicit empty text")]
#[test_case("str:concat('a',42)", "str:concat"; "no implicit numeric formatting")]
#[test_case("str:is_empty([])", "str:is_empty"; "no empty list")]
#[test_case("str:is_empty(null)", "str:is_empty"; "no missing string")]
#[test_case("str:is_empty(str:split('', ''))", "str:is_empty"; "no split query optimization")]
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
        "std:str:take",
        "str:std:reverse",
        "str:str:concat",
        "str:char_len",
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
