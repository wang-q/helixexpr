use helix_expr::{Kind, Kind::*, Value, Value::*, parse};

fn check(source: &str, expected: Value) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[]), Ok(expected.clone()), "{source}");
    }
}

fn fails(source: &str, kind: Kind, token: &str) {
    let error = parse(source)
        .and_then(|e| e.bind(&[]))
        .and_then(|p| {
            let result = p.eval(&[]);
            assert_eq!(result, p.optimized().eval(&[]));
            result
        })
        .unwrap_err();
    let start = source.find(token).unwrap();
    assert_eq!(
        (error.kind, error.span),
        (kind, start..start + token.len()),
        "{source}"
    );
}

#[test]
fn numeric_and_defaults() {
    for (source, expected) in [
        ("int('9007199254740993')", Int(9007199254740993)),
        ("int('-3.8')", Int(-3)),
        ("float('1e3')", Float(1000.0)),
        ("int(true)", Int(1)),
        ("float(false)", Float(0.0)),
        ("float(null)", Null),
        ("round(-2.5)", Int(-3)),
        ("floor(-1.2)", Int(-2)),
        ("ceil(-1.2)", Int(-1)),
        ("ceil(9223372036854775807)", Int(i64::MAX)),
        ("sin(0)", Float(0.0)),
        ("cos(0)", Float(1.0)),
        ("tan(0)", Float(0.0)),
        ("ln(1)", Float(0.0)),
        ("log10(100)", Float(2.0)),
        ("exp(0)", Float(1.0)),
        ("pow(2,3)", Float(8.0)),
        ("pow(-1,9007199254740993)", Float(-1.0)),
        ("min(4,1,2)", Int(1)),
        ("max(2)", Int(2)),
        (
            "map([false,0,0.0,[],null,'','0'],x=>default(@x,7))",
            List(vec![
                Int(7),
                Int(7),
                Int(7),
                Int(7),
                Int(7),
                Int(7),
                Text("0".into()),
            ]),
        ),
    ] {
        check(source, expected)
    }
    for (source, kind, token) in [
        ("'中' as @x; int(@x)", Type, "int"),
        ("int('9223372036854775808')", Overflow, "int"),
        ("int('-9223372036854775809')", Overflow, "int"),
        ("round(1e30)", Overflow, "round"),
        ("sin('invalid')", Type, "sin"),
        ("min()", Arity, "min"),
        ("default(1,1%false)", Type, "%"),
    ] {
        fails(source, kind, token)
    }
}

#[test]
fn square_root_requires_explicit_rounding_for_oversized_integer_text() {
    fails("sqrt('9223372036854775808')", Overflow, "sqrt");
    let expected = Float(9.223372036854776e18_f64.sqrt());
    check("sqrt(float('9223372036854775808'))", expected.clone());
    check("sqrt('9.223372036854776e18')", expected);
}

#[test_case::test_case("min([x=>1])", Null; "only functions")]
#[test_case::test_case("min([x=>1,2])", Int(2); "minimum after function")]
#[test_case::test_case("max([x=>1,2])", Int(2); "maximum after function")]
#[test_case::test_case("max(null,[null,x=>1],3)", Int(3); "null and function")]
#[test_case::test_case("min(x=>1,[4,2])", Int(2); "scalar function")]
fn extrema_skip_functions(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case::test_case("min([true,2])", "min"; "boolean in list")]
#[test_case::test_case("max([x=>1,'2'])", "max"; "text after function")]
#[test_case::test_case("sum([x=>1,2])", "sum"; "sum rejects function")]
#[test_case::test_case("mean([x=>1,2])", "mean"; "mean rejects function")]
fn aggregate_element_errors(source: &str, token: &str) {
    fails(source, Type, token);
}

#[test_case::test_case("split(12,'2')"; "split input")]
#[test_case::test_case("split('12',2)"; "split separator")]
#[test_case::test_case("join([1,2],3)"; "join separator")]
#[test_case::test_case("starts_with('123',1)"; "prefix")]
#[test_case::test_case("starts_with(123,'1')"; "prefix input")]
#[test_case::test_case("ends_with('123',3)"; "suffix")]
#[test_case::test_case("ends_with(123,'3')"; "suffix input")]
#[test_case::test_case("replace(123,'2','x')"; "replace input")]
#[test_case::test_case("replace('123',2,'x')"; "replace pattern")]
#[test_case::test_case("replace('123','2',3)"; "replacement")]
#[test_case::test_case("substr(123,1,1)"; "substring input")]
#[test_case::test_case("truncate(123,2)"; "truncate input")]
#[test_case::test_case("truncate('abcd',2,3)"; "truncate suffix")]
#[test_case::test_case("char_len(123)"; "character count")]
#[test_case::test_case("wordcount(null)"; "word count")]
fn requires_text(source: &str) {
    fails(source, Type, source.split_once('(').unwrap().0);
}

#[test]
fn text_codecs_and_patterns() {
    for (source, expected) in [
        ("md5('abc')", "900150983cd24fb0d6963f7d28e17f72"),
        (
            "sha256('abc')",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        ("base64('中文')", "5Lit5paH"),
        ("unbase64('5Lit5paH')", "中文"),
        ("regex_extract('中文123','[0-9]+')", "123"),
        ("regex_extract('r12','r([0-9]+)',1)", "12"),
        ("regex_replace('x12y34','([0-9]+)','<$1>')", "x<12>y<34>"),
        ("regex_replace('ab','(?P<n>.)','${n}-$n-$$')", "a-a-$b-b-$"),
    ] {
        check(source, Text(expected.into()))
    }
    check("regex_match('中文','^中')", Bool(true));
    check("regex_extract('a','b')", Null);
    check("regex_extract('a','(b)?a',1)", Null);
    check("regex_extract('a','a',4)", Null);
    for (source, kind, token) in [
        ("regex_match('a','[')", Domain, "regex_match"),
        ("regex_match(1,2)", Type, "regex_match"),
        ("regex_extract('x','.',-1)", Bounds, "regex_extract"),
        ("regex_extract('x','.',-0.5)", Bounds, "regex_extract"),
        ("regex_extract('x','.',1e30)", Overflow, "regex_extract"),
        (
            "regex_replace(join(range(2000),''),'',join(range(2000),''))",
            Limit,
            "regex_replace",
        ),
        ("unbase64('!')", Domain, "unbase64"),
        ("unbase64('/w==')", Domain, "unbase64"),
        ("md5(1)", Type, "md5"),
        ("base64(null)", Type, "base64"),
    ] {
        fails(source, kind, token)
    }
}

#[test]
fn utc_dates() {
    let date = "strptime('2024-02-29 01:02:03','%F %T')";
    check(&format!("type({date})"), Text("datetime".into()));
    check(
        &format!("strftime({date},'%Y%m%d')"),
        Text("20240229".into()),
    );
    check(&format!("{date} == {date}"), Bool(true));
    check(
        "strftime('2020-01-01T00:01:00+02:00','%F %R')",
        Text("2019-12-31 22:01".into()),
    );
    for (source, kind, token) in [
        (
            "strptime('2023-02-29 00:00:00','%F %T')",
            Domain,
            "strptime",
        ),
        ("strftime('2024-01-01T00:00:00Z','%Q')", Domain, "strftime"),
        ("strftime(1,2)", Type, "strftime"),
        ("strptime(1,2)", Type, "strptime"),
    ] {
        fails(source, kind, token)
    }
}

#[test]
fn formatting() {
    for (source, result) in [
        ("fmt('%(1:08b)',42)", "00101010"),
        ("fmt('%(:#X) %(:#o) %(:#b)',255,8,5)", "0XFF 0o10 0b101"),
        ("fmt('%[:+05] %{:>5.2}',42,3.125)", "+0042  3.12"),
        ("fmt('%(:*^6.2)','中文文本')", "**中文**"),
        ("fmt('%(:.2e)',12.5)", "1.25e1"),
        ("fmt('%(2:.3) %()',1,2)", "002 1"),
    ] {
        check(source, Text(result.into()))
    }
    fails("fmt('%(:100000000)',1)", Limit, "fmt");
    fails("fmt('%(:.10000000)',1.0)", Limit, "fmt");
    fails("fmt('%(:wat)',1)", Syntax, "fmt");
}

#[test]
fn format_counts_literal_bytes_and_each_escaped_percent_once() {
    // Four nodes leave 999996 output bytes, including one three-byte scalar.
    check("len(fmt('中%(:999992)%%',0))", Int(999_994));
    check("len(fmt('%(:999992)%%中',0))", Int(999_994));
    fails("len(fmt('中%(:999994)',0))", Limit, "fmt");
    fails("len(fmt('%(:999996)%%',0))", Limit, "fmt");
    fails("0 as @n; len(fmt('%(@n:999994)中'))", Limit, "fmt");
    check("if(false,fmt('%(:999996)中中',0),1)", Int(1));
}

#[test]
fn pipe_positions() {
    check("2 | pow(3,_)", Float(9.0));
    check("2 | max(_+1, _*3)", Int(6));
    check("2 | map([1,2],x=>@x+_)", List(vec![Int(3), Int(4)]));
    check("2 | max(_,3 | min(_,4))", Int(3));
    check(r"q(a\(b\)\\)", Text("a(b)\\".into()));
    fails("_", Syntax, "_");
    let expr =
        helix_expr::parse_with_functions("tick(1) | max(tick(2),_+_)", &[("tick", 1)])
            .unwrap();
    let p = expr.bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let mut seen = Vec::new();
        let v = q.eval_with(&[], &mut |_, args| {
            seen.push(args[0].clone());
            Ok(args[0].clone())
        });
        assert_eq!(v, Ok(Int(2)));
        assert_eq!(seen, [Int(1), Int(2)]);
    }
}

#[test]
fn host_can_supply_degree_functions() {
    check("sin(90)", Float(90f64.sin()));
    let p = helix_expr::parse_with_functions("sin(90)", &[("sin", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let result = q.eval_with(&[], &mut |name, args| {
            assert_eq!((name, args), ("sin", [Int(90)].as_slice()));
            Ok(Float(1.0))
        });
        assert_eq!(result, Ok(Float(1.0)));
    }
}

#[test]
fn repeated_patterns_and_string_escapes() {
    check(r"'a\tb\nc\rd'", Text("a\tb\nc\rd".into()));
    check(r"q(a\nb)", Text(r"a\nb".into()));
    check(r"regex_extract('a12','\d+')", Text("12".into()));
    check("if(false,regex_match('a','['),true)", Bool(true));
    check(
        "map(['x','y'],p=>regex_match('xx',@p))",
        List(vec![Bool(true), Bool(false)]),
    );
    check(
        "filter(['x','y','xx'],v=>regex_match(@v,'^x+$'))",
        List(vec![Text("x".into()), Text("xx".into())]),
    );
    fails("fmt('%(:.100000)',1.0)", Limit, "fmt");
}

#[test]
fn pipe_branch_scope() {
    check("true | if(_ as @ok,@ok,false)", Bool(true));
    check("1 | if(true as @ok,_,@ok)", Int(1));
    assert_eq!(
        parse("true | if(1 as @x,0); @x")
            .unwrap()
            .bind(&[])
            .unwrap_err()
            .kind,
        UnknownName
    );
}

#[test]
fn process_state_and_output_are_host_calls() {
    let signatures = [
        ("now", 0),
        ("env", 1),
        ("cwd", 0),
        ("version", 0),
        ("platform", 0),
        ("print", 1),
        ("eprint", 1),
    ];
    for source in [
        "now()",
        "env('TEST')",
        "cwd()",
        "version()",
        "platform()",
        "print(1)",
        "eprint(2)",
    ] {
        let name = source.split_once('(').unwrap().0;
        fails(source, UnknownName, name);
        let p = helix_expr::parse_with_functions(source, &signatures)
            .unwrap()
            .bind(&[])
            .unwrap();
        for q in [&p, &p.optimized()] {
            let mut calls = 0;
            let value = q.eval_with(&[], &mut |called, _| {
                assert_eq!(called, name);
                calls += 1;
                Ok(Int(11))
            });
            assert_eq!(value, Ok(Int(11)));
            assert_eq!(calls, 1);
        }
    }
}

#[test]
fn explicit_text_conversion() {
    for (src, want) in [
        ("str(null)", ""),
        ("str('null')", "null"),
        ("str(true)", "true"),
        ("str(1.5)", "1.5"),
        ("str(9007199254740993)", "9007199254740993"),
        ("str(-Inf)", "-Inf"),
        ("str([])", "[]"),
        ("str(zip([],[]))", "[]"),
        (
            "str([['z',null],['a',[1,1.0,'1',true,-0.0,Inf,-Inf,NaN]]])",
            r#"[["z",null],["a",[1,1.0,"1",true,-0.0,Inf,-Inf,NaN]]]"#,
        ),
        ("str([null,'null',''])", r#"[null,"null",""]"#),
        ("concat('x=',str([1,2]))", "x=[1,2]"),
        ("concat(123,str([]))", "123[]"),
        ("fmt('%()',str([1,2,3]))", "[1,2,3]"),
        ("[[1,2],[3]] | map(x=>str(@x)) | join(';')", "[1,2];[3]"),
    ] {
        check(src, Text(want.into()));
    }
    check("concat([1],[2])", List(vec![Int(1), Int(2)]));
    for (src, k, token) in [
        ("str()", Arity, "str"),
        ("str(1,2)", Arity, "str"),
        ("concat('x=',[1])", Type, "concat"),
        ("join([[1]],',')", Type, "join"),
        ("concat('x=',[['a',1]])", Type, "concat"),
        ("fmt('%()',[['x',1]])", Type, "fmt"),
    ] {
        fails(src, k, token);
    }
}

#[test]
fn structured_text_escapes_and_limits() {
    let p = parse("str(@v)").unwrap().bind(&["v"]).unwrap();
    for q in [&p, &p.optimized()] {
        let v = List(vec![List(vec![
            Text("a\"".into()),
            List(vec![
                Text("中😀\n\r\t\\\"\0".into()),
                DateTime("2024-01-01T00:00:00Z".parse().unwrap()),
            ]),
        ])]);
        assert_eq!(
            q.eval(&[v]),
            Ok(Text(
                r#"[["a\"",["中😀\n\r\t\\\"\u0000","2024-01-01T00:00:00+00:00"]]]"#
                    .into()
            ))
        );
        let e = q
            .eval(&[List(vec![Text("\0".repeat(180000))])])
            .unwrap_err();
        assert_eq!((e.kind, e.span), (Limit, 0..3));
    }
}

#[test_case::test_case("fmt(('%(@x)'))", "1"; "grouped literal")]
#[test_case::test_case("'%(@x)'.fmt()", "1"; "method")]
#[test_case::test_case("'%(@x)' | fmt()", "1"; "implicit pipe")]
#[test_case::test_case("2 | fmt('%(@x) %()',_)", "1 2"; "piped data")]
#[test_case::test_case("fmt('ok',x=>1)", "ok"; "unused function argument")]
fn literal_templates(call: &str, result: &str) {
    check(&format!("1 as @x; {call}"), Text(result.into()));
}

#[test]
fn a_placeholder_passes_a_template_as_a_value() {
    fails("1 as @x; '%(@x)' | fmt(_)", Syntax, "fmt");
    check("'%()' | fmt(_,2)", Text("2".into()));
}

#[test]
fn template_scope_and_alignment() {
    for (source, result) in [
        ("2 as @x; fmt('%(@x) %()',3 as @x)", "2 3"),
        ("12.345 as @price; fmt('%(@price:.2)')", "12.35"),
        (
            "1 as @x; 2 as @x; fmt('%[@x] %() %{@x} %(1) %()',10,20)",
            "2 10 2 10 20",
        ),
        ("fmt('%%(@missing)')", "%(@missing)"),
        ("'X%()' as @t; fmt(@t,3)", "X3"),
        ("fmt('%(:5)|%(:<5)|%(:^5)',42,42,42)", "   42|42   | 42  "),
        (
            "fmt('%(:05)|%(:0>5)|%(:#06x)',-42,-42,42)",
            "-0042|00-42|0x002a",
        ),
        (
            "fmt('%(:6.2)|%(:06.2)|%(:.0)',1.5,-1.5,2.5)",
            "  1.50|-01.50|2",
        ),
        ("fmt('%(:6)|%(:4)',true,'中')", "true  |中   "),
        ("map([1,2],x=>fmt('N%(@x:03)')) | join(',')", "N001,N002"),
    ] {
        check(source, Text(result.into()));
    }
    fails("fmt('中文%(@未定义)')", UnknownName, "@未定义");
    fails("fmt('%(@x)',3 as @x)", UnknownName, "@x");
    let source = r#"fmt("%%(@x)\n%(@x)")"#;
    let at = source.rfind("@x").unwrap();
    assert_eq!(
        parse(source).unwrap().bind(&[]).unwrap_err().span,
        at..at + 2
    );
    let p = parse("x=>fmt('%(@label):%(@x)')")
        .unwrap()
        .bind(&["label"])
        .unwrap();
    let closure = p.capture(&[Text("A".into())]).unwrap();
    assert_eq!(closure.call(Int(3)), Ok(Text("A:3".into())));
    fails("1 as @x; fmt(concat('%(@x)',''))", Syntax, "fmt");
    fails("1 as @x; fmt('%(@x) %(1)')", Arity, "fmt");
    fails("1 as @x; fmt('%(@x) %()')", Arity, "fmt");
    let p = parse("fmt('%(@0) %(@1) %(@price) %(@__sum)')")
        .unwrap()
        .bind_row(&["price"], &["__sum"])
        .unwrap();
    assert_eq!(p.input_indices(), &[0, 1, 2]);
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[Text("row".into()), Int(3), Int(7)]),
            Ok(Text("row 3 3 7".into()))
        );
    }
}

#[test]
fn pipeline_scope_and_static_call_checks() {
    check("[1,2] | join(',')", Text("1,2".into()));
    check("'abc' | first([_.upper()])", Text("ABC".into()));
    check("10 | max(2 | pow(_,_))", Int(10));
    check("2 | pow(3 | max(_,4),_)", Float(16.));
    check("if(true,1,int('bad'))", Int(1));
    fails("int('bad') | if(true,1,_)", Type, "int");
    fails("if(true,1,@missing)", UnknownName, "@missing");
    fails("if(true,1,missing())", UnknownName, "missing");
    fails("if(true,1,2 + )", Syntax, ")");
    for (source, name) in [
        ("1 | pow(2,3)", "pow"),
        ("truncate('abc',1,'!','?')", "truncate"),
        ("[1,2].slice(0,1,2)", "slice"),
        ("'ab' | regex_extract('(a)',1,2)", "regex_extract"),
        ("if(true,1,map([],(a,b)=>@a))", "map"),
        ("map(null,(a,b)=>@a)", "map"),
        ("(x=>@x) as @f; null | reduce(0,@f)", "reduce"),
        ("if(true,1,abs(1,2))", "abs"),
    ] {
        fails(source, Arity, name);
    }
}

#[test]
fn utc_offsets_are_validated_before_conversion() {
    for (input, fmt, want) in [
        (
            "2024-01-01 00:30:00 +08:00",
            "%F %T %z",
            "2023-12-31 16:30:00 +0000",
        ),
        (
            "2024-12-31 23:30:00 -03:30",
            "%F %T %:z",
            "2025-01-01 03:00:00 +0000",
        ),
        ("2024-01-01 00:30:00", "%F %T", "2024-01-01 00:30:00 +0000"),
        (
            "2024-01-01 00:30:00 %Z",
            "%F %T %%Z",
            "2024-01-01 00:30:00 +0000",
        ),
        ("2024-01-01T00:30:00Z", "%+", "2024-01-01 00:30:00 +0000"),
    ] {
        check(
            &format!("strftime(strptime('{input}','{fmt}'),'%F %T %z')"),
            Text(want.into()),
        );
    }
    for (zone, fmt) in [
        ("+25:00", "%z"),
        ("-24:00", "%:z"),
        ("+05:60", "%z"),
        ("PST", "%Z"),
        ("America/New_York", "%Z"),
    ] {
        fails(
            &format!("strptime('2024-01-01 00:30:00 {zone}','%F %T {fmt}')"),
            Domain,
            "strptime",
        );
    }
}
