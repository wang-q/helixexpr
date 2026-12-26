use helixexpr::{
    Error,
    Kind::*,
    Value::{self, *},
    parse,
};
use test_case::test_case;

use crate::errors::{Stage::*, fails_at};
use crate::support::{both, check};

#[test_case("x", 0..1; "bare name")]
#[test_case("let @x=1; @x", 0..3; "let declaration")]
#[test_case("@", 1..1; "missing name")]
#[test_case("@@x", 1..2; "repeated at sign")]
#[test_case("@ x", 1..2; "space before name")]
#[test_case("$x", 0..1; "dollar prefix")]
#[test_case("map([1], @x=>@x)", 11..13; "at sign on parameter")]
#[test_case("1 as @x; x", 9..10; "bare name after binding")]
fn invalid_references_and_declarations(source: &str, span: std::ops::Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test]
fn unicode_parameter_shadows_the_outer_binding() {
    check(
        "1 as @中文; 2 as @notice; map([3], 中文=>@中文+@notice)",
        List([Int(5)].into()),
    );
}

#[test]
fn missing_reference_after_binding() {
    fails_at("1 as @x; @x + @missing", Bind, UnknownName, 14..22);
}

#[test]
fn quoted_at_sign_is_text() {
    check("1 as @x; '@x'", Text("@x".into()));
}

#[test_case(r#"[["unit price",3]] as @r; @r:"unit price""#, Int(3); "spaces")]
#[test_case("[['子',[['值',[[1,2]]]]]] as @r; @r:子:值",List([List([Int(1),Int(2)].into())].into()); "nested unicode keys")]
#[test_case("[['a',null],['b','']] as @r; [@r:a,@r:b]",List([Null,Text(String::new().into())].into()); "null and empty text")]
#[test_case("[] as @r; @r:空",Null; "absent from empty row")]
#[test_case("[['',4]]:''",Int(4); "empty key")]
#[test_case("[['01',7]]:'01'",Int(7); "quoted number")]
#[test_case("[['as',8]]:'as'",Int(8); "quoted keyword")]
#[test_case(r#"[["\n",1],[q(\n),2]]:"\n""#,Int(2); "quoted field names are raw")]
#[test_case(r#"lookup([["\n",1],[q(\n),2]],"\n")"#,Int(1); "dynamic strings interpret escapes")]
#[test_case("lookup([['é',1]],'e\u{301}')",Null; "no unicode normalization")]
#[test_case("lookup([['A',1]],'a')",Null; "case sensitive")]
#[test_case("zip(['x','x'],[1,2]) as @r; [@r:x,last(@r)]",List([Int(1),pair("x",Int(2))].into()); "duplicate columns remain accessible")]
#[test_case("lookup([['x',9007199254740993]],'x')",Int(9007199254740993); "preserve large integer")]
#[test_case("lookup([['id','001']],'id')",Text("001".into()); "preserve identifier")]
#[test_case("lookup([['f',x=>@x+1]],'f')(2)",Int(3); "dynamic function")]
#[test_case("last(assoc([['f',x=>@x+1]],'f'))(2)",Int(3); "function in returned pair")]
#[test_case("lookup([['x',[1,2,3]]],'x')",List([Int(1),Int(2),Int(3)].into()); "values need not be pairs")]
#[test_case("item([[1,2],[3,4]],1)",List([Int(3),Int(4)].into()); "ordinary matrix")]
#[test_case("lookup([[str:upper('x'),3]],'X')",Int(3); "computed key in pair")]
#[test_case("[['x',1]] as @r; lookup(@r,'x' as @k) + lookup(@r,@k)",Int(2); "visible key binding")]
#[test_case("[['x',1]] as @r; lookup(@r,last([[['x',2]] as @r,'x'])) + @r:x",Int(3); "new binding cannot overwrite earlier argument")]
#[test_case("fmt('%{1}',q({x:1}))",Text("{x:1}".into()); "braces in text and format template")]
fn association_values(source: &str, expected: Value) {
    check(source, expected);
}

fn pair(key: &str, value: Value) -> Value {
    List([Text(key.into()), value].into())
}

#[test_case("lookup(ROW,'x')",Null; "lookup")]
#[test_case("ROW | lookup('x')",Null; "implicit pipe")]
#[test_case("'x' | lookup(ROW,_)",Null; "explicit pipe")]
#[test_case("ROW:x",Null; "field")]
#[test_case("assoc(ROW,'x')",pair("x",Null); "pair")]
#[test_case("ROW | assoc('x')",pair("x",Null); "pair implicit pipe")]
#[test_case("'x' | assoc(ROW,_)",pair("x",Null); "pair explicit pipe")]
#[test_case("assoc(ROW,'missing')",Null; "missing pair")]
#[test_case("is_null(assoc(ROW,'x'))",Bool(false); "present despite null")]
#[test_case("lookup(ROW,'missing')",Null; "missing key")]
#[test_case("ROW:missing",Null; "missing fixed key")]
fn first_match_from_literal_binding_and_host(expr: &str, expected: Value) {
    let literal = "[['x',null],['x',2]]";
    assert_eq!(both(&expr.replace("ROW", literal)), Ok(expected.clone()));
    let source = expr.replace("ROW", "@row");
    assert_eq!(
        both(&format!("{literal} as @row; {source}")),
        Ok(expected.clone())
    );
    let p = parse(&source).unwrap().bind(&["row"]).unwrap();
    let inputs = [List([pair("x", Null), pair("x", Int(2))].into())];
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&inputs),
            Ok(Some(expected.clone())),
            "{source}"
        );
    }
}

#[test_case("null"; "null row")]
#[test_case("1"; "scalar row")]
#[test_case("['x',1]"; "bare pair")]
#[test_case("[[]]"; "empty item")]
#[test_case("[['x']]"; "missing value")]
#[test_case("[['x',1,2]]"; "extra value")]
#[test_case("[[1,2]]"; "integer key")]
#[test_case("[[null,1]]"; "null key")]
#[test_case("[[[],1]]"; "array key")]
#[test_case("[[x=>@x,1]]"; "function key")]
#[test_case("[['x',1],null]"; "scalar after hit")]
#[test_case("[['x',1],[false,2]]"; "invalid key after hit")]
#[test_case("[['x',1],['x']]"; "incomplete duplicate after hit")]
fn malformed_associations_fail_at_the_access(row: &str) {
    for (expr, token) in [
        ("ROW:x", "x"),
        ("ROW:'单价'", "'单价'"),
        ("lookup(ROW,'x')", "lookup"),
        ("assoc(ROW,'x')", "assoc"),
        ("ROW | lookup('x')", "lookup"),
    ] {
        for source in [
            expr.replace("ROW", row),
            format!("{row} as @r; {}", expr.replace("ROW", "@r")),
        ] {
            let at = source.rfind(token).unwrap();
            assert_eq!(
                both(&source),
                Err(Error {
                    kind: Type,
                    span: at..at + token.len()
                }),
                "{source}"
            );
        }
    }
}

#[test_case("lookup([],null)",Type,0..6)]
#[test_case("assoc([],false)",Type,0..5)]
#[test_case("assoc([['1',1]],1)",Type,0..5)]
#[test_case("[['x',1]] as @r; @r | lookup([])",Type,22..28)]
#[test_case("null:x",Type,5..6)]
#[test_case("[['x',null]]:x:y",Type,15..16)]
#[test_case("[]:missing:值",Type,11..14)]
#[test_case("map([[['x',1]],2],r=>@r:x)",Type,24..25)]
#[test_case("lookup([],int('bad'))",Type,10..13)]
#[test_case("[1] as @r; assoc(@r,int('bad'))",Type,20..23)]
#[test_case("lookup([])",Arity,0..6)]
#[test_case("assoc([],'x',1)",Arity,0..5)]
#[test_case("if(false,[] | lookup(),2)",Arity,14..20)]
#[test_case("[] | assoc()",Arity,5..10)]
#[test_case("@r:x",UnknownName,0..2)]
fn errors(source: &str, kind: helixexpr::Kind, span: std::ops::Range<usize>) {
    assert_eq!(both(source), Err(Error { kind, span }));
}

#[test_case("{}"; "empty")]
#[test_case("{x:1}"; "single key")]
#[test_case("{x:1,x:2}"; "duplicate keys")]
#[test_case(r#"{a:1,"a":2}"#; "quoted duplicate")]
#[test_case("{x:}"; "missing value")]
#[test_case("{x 1}"; "missing colon")]
#[test_case("{x:1,}"; "trailing comma")]
fn braces_do_not_construct_records(source: &str) {
    fails_at(source, Grammar, Syntax, 1..2);
}

#[test]
fn missing_key_after_colon() {
    fails_at("@r:", Grammar, Syntax, 3..3);
}

#[test]
fn stable_row_sort() {
    let src = r#"[[["id","003"],["x",2]],[["id","002"],["x",1]],[["id","001"],["x",1]]] as @rows;
    @rows | sort_by(r => @r:x) | map(r => @r:id)"#;
    assert_eq!(
        both(src),
        Ok(List(
            ["002", "001", "003"]
                .map(|s| Text(s.into()))
                .to_vec()
                .into()
        ))
    );
}

#[test]
fn capture_row_inputs() {
    let p = parse("n=>[['value',@row:价格+@n]]")
        .unwrap()
        .bind(&["row"])
        .unwrap();
    let capture = |x| p.capture(&[List([pair("价格", Int(x))].into())]).unwrap();
    let a = capture(10);
    let b = capture(20);
    for (f, n) in [(b, 21), (a, 11)] {
        assert_eq!(f.call(Int(1)), Ok(List([pair("value", Int(n))].into())));
    }
}

#[test]
fn host_can_override_calls_but_not_the_colon() {
    let source = "[['x',1]] as @r; [lookup(@r),@r | assoc(),@r:x]";
    let p = helixexpr::parse_with_functions(source, &[("lookup", 1), ("assoc", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = Vec::new();
        let result = program.eval_with(&[], &mut |name, args| {
            assert_eq!(args, [List([pair("x", Int(1))].into())]);
            calls.push(name.to_owned());
            Ok(Int(9))
        });
        assert_eq!(result, Ok(Some(List([Int(9), Int(9), Int(1)].into()))));
        assert_eq!(calls, ["lookup", "assoc"]);
    }
}

#[test_case("@r:x"; "field")]
#[test_case("lookup(@r,'x')"; "lookup")]
#[test_case("last(assoc(@r,'x'))"; "assoc")]
fn bound_row_shares_the_selected_part(expr: &str) {
    let inputs = [List(
        [
            pair("x", Int(2)),
            pair("unused", Text("z".repeat(600_000).into())),
        ]
        .into(),
    )];
    let p = parse(expr).unwrap().bind(&["r"]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&inputs), Ok(Some(Int(2))));
    }
}

#[test_case("@r:x"; "field")]
#[test_case("lookup(@r,'x')"; "lookup")]
#[test_case("assoc(@r,'x')"; "assoc")]
#[test_case("item(@r,0)"; "item")]
#[test_case("nth(@r,0)"; "nth")]
fn shared_row_obeys_runtime_depth(access: &str) {
    // Both expressions fit the parser limit. The call adds the two depths.
    for outer in [46, 47] {
        let source = format!(
            "first([r=>{}{access}]) as @f; {}@f([['x',2]])",
            "not ".repeat(48),
            "not ".repeat(outer),
        );
        let at = source.find("@r").unwrap();
        let expected = if outer == 46 {
            Ok(Bool(true))
        } else {
            Err(Error {
                kind: Limit,
                span: at..at + 2,
            })
        };
        assert_eq!(both(&source), expected, "{access}, {outer}");
    }
}

#[test_case("@r:x"; "field")]
#[test_case("lookup(@r,'x')"; "lookup")]
#[test_case("assoc(@r,'x')"; "assoc")]
fn selected_values_share_their_storage(expr: &str) {
    let text = helixexpr::SharedText::from("z".repeat(600_000));
    let row = pair("x", Text(text.clone()));
    let inputs = [List([row.clone()].into())];
    let p = parse(expr).unwrap().bind(&["r"]).unwrap();
    for program in [&p, &p.optimized()] {
        let result = program.eval(&inputs).unwrap().unwrap();
        let value = if expr.starts_with("assoc") {
            let (List(result), List(input)) = (&result, &row) else {
                panic!()
            };
            assert_eq!(input.as_ptr(), result.as_ptr());
            &result[1]
        } else {
            &result
        };
        let Text(selected) = value else { panic!() };
        assert_eq!(selected.len(), text.len());
        assert_eq!(selected.as_ptr(), text.as_ptr());
    }
}

#[test_case("@r:x", "x")]
#[test_case("lookup(@r,'x')", "lookup")]
#[test_case("assoc(@r,'x')", "assoc")]
fn repeated_checks_of_long_rows_share_the_evaluation_budget(expr: &str, token: &str) {
    let inputs = [List(vec![pair("x", Int(1)); 2000].into())];
    let source = format!("map(range(0,1000),i=>{expr})");
    let p = parse(&source).unwrap().bind(&["r"]).unwrap();
    let at = source.find(token).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&inputs),
            Err(Error {
                kind: Limit,
                span: at..at + token.len()
            })
        );
    }
}

#[test_case("@r:x"; "fixed key")]
#[test_case("lookup(@r,'x')"; "dynamic key")]
#[test_case("last(assoc(@r,'x'))"; "whole pair")]
fn sort_rows_once_and_read_only_the_selected_field(access: &str) {
    let n = 4096;
    let inputs = [List(
        (0..n)
            .rev()
            .map(|x| {
                List(
                    [
                        pair("x", Int(x)),
                        pair("unused", Text("a".repeat(90).into())),
                    ]
                    .into(),
                )
            })
            .collect(),
    )];
    let source = format!("@rows | sort_by(r=>key({access})) | map(r=>{access})");
    let p = helixexpr::parse_with_functions(&source, &[("key", 1)])
        .unwrap()
        .bind(&["rows"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let sorted = program
            .eval_with(&inputs, &mut |_, args| {
                calls += 1;
                Ok(args[0].clone())
            })
            .unwrap();
        assert_eq!(calls, n);
        assert_eq!(sorted, Some(List((0..n).map(Int).collect())));
    }
}
