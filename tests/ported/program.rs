use super::*;
use helixexpr::{ParseCache, Value::*};
#[test]
fn test_cache_size_empty() {
    let mut cache = ParseCache::default();
    assert!(cache.is_empty());
    assert_eq!(cache.parse("1+").unwrap_err().kind, Kind::Syntax);
    assert!(cache.is_empty());
}
#[test]
fn test_parse_cached_basic() {
    let mut cache = ParseCache::default();
    for _ in 0..3 {
        assert_eq!(
            cache.parse("2*3").unwrap().bind(&[]).unwrap().eval(&[]),
            Ok(Some(Int(6)))
        );
    }
    assert_eq!(cache.len(), 1);
}
#[test]
fn test_clear_cache() {
    let mut cache = ParseCache::default();
    cache.parse("@1").unwrap();
    cache.parse("@a").unwrap();
    assert_eq!(cache.len(), 2);
    cache.clear();
    assert!(cache.is_empty());
}
#[test]
fn test_eval_expr_cached_resolved() {
    let mut cache = ParseCache::default();
    for (headers, want) in [(["a", "b"], Int(3)), (["b", "a"], Int(-3))] {
        let p = cache
            .parse("@a-@b")
            .unwrap()
            .bind_row(&headers, &[])
            .unwrap();
        for program in [&p, &p.optimized()] {
            assert_eq!(
                program.eval(&[Null, Int(5), Int(2)]),
                Ok(Some(want.clone()))
            );
        }
    }
    assert_eq!(cache.len(), 1);
}
#[test]
fn test_parse_value() {
    for (field, expected) in [
        ("", Null),
        ("9007199254740993", Int(9007199254740993)),
        ("1.2e2", Float(120.)),
        ("chr1", Text("chr1".into())),
        (" 5", Text(" 5".into())),
    ] {
        assert_eq!(Value::parse_field(field), Ok(expected));
    }
    for s in ["9223372036854775808", "-9223372036854775809"] {
        assert_eq!(Value::parse_field(s), Err(Kind::Overflow));
    }
    for s in ["1e400", "NaN", "inf"] {
        let v = Value::parse_field(s).unwrap();
        assert!(if s == "NaN" {
            v.is_nan()
        } else {
            v == Value::Float(f64::INFINITY)
        });
    }
}

#[test]
fn resolve_column_references() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, expected) in [
        ("@a", Int(4)),
        ("@1", Int(4)),
        ("@a+1", Int(5)),
        ("-@a", Int(-4)),
        ("str:trim(@b)", Text("ab".into())),
        ("@b | str:trim(_)", Text("ab".into())),
        ("[@a,@1]", List([Int(4), Int(4)].into())),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Ok(expected), "{src}");
    }
}

#[test]
fn resolve_columns_in_scopes() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, expected) in [
        ("map([2],x=>@x+@a)", List([Int(6)].into())),
        ("@a as @v; @v+@a", Int(8)),
        ("@a as @b", Int(4)),
        ("3 as @a;fmt('%()',@a)", Text("3".into())),
        ("map([2],x=>fmt('%()',@x))", List([Text("2".into())].into())),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Ok(expected), "{src}");
    }
}

#[test]
fn resolve_columns_in_pipes() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, expected) in [
        ("@b | str:trim()", Text("ab".into())),
        ("@b | str:replace(_,'a','A')", Text(" Ab ".into())),
        ("@b | str:upper(str:trim(_))", Text("AB".into())),
        ("@b | fmt('%()-%()',@a,_)", Text("4- ab ".into())),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Ok(expected), "{src}");
    }
}

#[test]
fn missing_columns() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, k) in [("@missing", Kind::UnknownName), ("@3", Kind::Bounds)] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Err(k), "{src}");
    }
}

#[test]
fn reject_bare_names() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, k) in [
        ("a", Kind::Syntax),
        ("a+1", Kind::Syntax),
        ("str:trim(b)", Kind::Syntax),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Err(k), "{src}");
    }
}

#[test]
fn lambda_parameter_does_not_escape() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    assert_eq!(
        evaluate("map([1],x=>@x);@x", &row, &["a", "b"]),
        Err(Kind::UnknownName)
    );
}

#[test]
fn fold_arithmetic_and_literals() {
    for (src, expected) in [
        ("-1.25", Float(-1.25)),
        ("str:concat('a','b')", Text("ab".into())),
        ("(1+2)*3", Int(9)),
        ("[2*3,1+2]", List([Int(6), Int(3)].into())),
        ("pow(2,1000)", Float(2f64.powi(1000))),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn fold_calls_and_pipelines() {
    for (src, expected) in [
        ("abs(1-3)", Int(2)),
        ("1+2 | abs()", Int(3)),
        ("2 | pow(_,1+2)", Int(8)),
        ("2 | max(1+3)", Int(4)),
        ("abs(-3)", Int(3)),
        ("pow(2,1+2)", Int(8)),
        ("map([1],x=>@x+(1+2))", List([Int(4)].into())),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn fold_numeric_boundaries() {
    for (src, k) in [
        ("int(NaN)", Kind::Domain),
        ("pow(2,62) * 2", Kind::Overflow),
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(k));
    }
    assert_eq!(eval_expr("1/0", &[], None), Ok(Float(f64::INFINITY)));
}

#[test]
fn fold_keeps_dynamic_arguments() {
    let p = parse("str:trim(@x)")
        .unwrap()
        .bind(&["x"])
        .unwrap()
        .optimized();
    for text in [" a ", " b "] {
        assert_eq!(
            p.eval(&[Text(text.into())]),
            Ok(Some(Text(text.trim().into())))
        );
    }
}

#[test]
fn pipe_chaining() {
    for (src, want) in [
        ("'hello' | str:substr(_,1,length=2)", "el"),
        ("'hello' | str:upper() | str:substr(_,1,length=3)", "ELL"),
        (
            "'hello' | str:replace(_,'l','L') | str:replace(_,'o','O')",
            "heLLO",
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(Text(want.into())), "{src}");
    }
    for (src, expected) in [
        ("'hello' | str:upper()", Text("HELLO".into())),
        (
            "'hello' | str:upper() | str:replace(_, 'L', 'X')",
            Text("HEXXO".into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn format_bound_values() {
    for (src, want) in [
        ("'Alice' as @name; fmt('Hello, %(@name)!')", "Hello, Alice!"),
        ("42 | fmt('value: %()',_)", "value: 42"),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(Text(want.into())), "{src}");
    }
}

#[test]
fn pipe_in_nested_operations() {
    for (src, expected) in [
        ("1 | concat([_,2,3])", List([Int(1), Int(2), Int(3)].into())),
        ("5 | first([-_])", Int(-5)),
        ("3 | first([_*2])", Int(6)),
        ("true | first([not _])", Bool(false)),
        ("'a' | first([str:concat(_,'b')])", Text("ab".into())),
        ("2 | max(_+1,_*3)", Int(6)),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn placeholder_in_nested_calls() {
    for (src, expected) in [
        ("'x' | fmt('%()',fmt('%()',_))", Text("x".into())),
        ("'x' | fmt('%()',str:upper(_))", Text("X".into())),
        (
            "'e' | first([str:replace('hello',_,'a')])",
            Text("hallo".into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn invalid_placeholders() {
    for src in ["_", "len(_)", "1 | pow()"] {
        assert!(eval_expr(src, &[], None).is_err(), "{src}");
    }
}

#[test]
fn session_accumulation() {
    let source =
        parse("default(@__sum,0)+@1 as @__sum; fmt('count: %(@__sum)')").unwrap();
    let mut session = helixexpr::Session::new(&source, &["value"], &[]).unwrap();
    for (i, total) in [(1, 10), (2, 30), (3, 60)] {
        assert_eq!(
            session.eval("", &[Int(i * 10)], i, "file.tsv"),
            Ok(Some(Text(format!("count: {total}").into())))
        );
        assert_eq!(session.get("__sum"), Some(&Int(total)));
    }
}

#[test]
fn explicit_row_metadata() {
    let p = parse("@__sum+@price as @__sum; [@__sum,@__index,fmt('%()',@__file)]")
        .unwrap()
        .bind_row(&["price"], &["__sum", "__index", "__file"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut total = Int(0);
        for (i, price, want) in [(1, 2, 2), (2, 3, 5), (3, 4, 9)] {
            let row = [Null, Int(price), total, Int(i), Text("data.tsv".into())];
            let result = program.eval(&row).unwrap().expect("row result");
            assert_eq!(
                result,
                List([Int(want), Int(i), Text("data.tsv".into())].into())
            );
            let List(values) = result else { unreachable!() };
            total = values[0].clone();
        }
    }
}

#[test]
fn unknown_global() {
    assert_eq!(
        parse("@__missing").unwrap().bind(&[]).unwrap_err().kind,
        Kind::UnknownName
    );
}

#[test]
fn lambda_capture_and_shadowing() {
    for (src, expected) in [
        ("1 as @x; (n=>@n+@x) as @add; 9 as @x; @add(3)", Int(4)),
        ("type(x=>@x)", Text("lambda".into())),
        (
            "map([1,2],x=>map([10],x=>@x))",
            List([List([Int(10)].into()), List([Int(10)].into())].into()),
        ),
        (
            "map([1,2],x=>map([10],y=>@x+@y))",
            List([List([Int(11)].into()), List([Int(12)].into())].into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn filter_and_reduce() {
    for (src, expected) in [
        ("reduce([2,3],1,(a,x)=>@a*@x)", Int(6)),
        ("filter([0,1,2],x=>@x)", List([Int(1), Int(2)].into())),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn take_while_prefix() {
    for (src, expected) in [
        ("take_while([1,0,2],x=>@x)", List([Int(1)].into())),
        ("take_while([],x=>true)", List([].into())),
        ("take_while([1,2],x=>true)", List([Int(1), Int(2)].into())),
        ("take_while([1,2,3],x=>@x<3)", List([Int(1), Int(2)].into())),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn matching_indices() {
    for (src, expected) in [
        (
            "filter_index([3,4,5],x=>@x>3)",
            List([Int(1), Int(2)].into()),
        ),
        ("filter_index([],x=>true)", List([].into())),
        ("filter_index([1,2],x=>false)", List([].into())),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn flat_map_results() {
    for (src, expected) in [
        (
            "flat_map([1,2],x=>[@x,@x])",
            List([Int(1), Int(1), Int(2), Int(2)].into()),
        ),
        ("flat_map([1,2],x=>@x)", List([Int(1), Int(2)].into())),
        ("flat_map([],x=>[@x])", List([].into())),
        (
            "flat_map([1,2],x=>[@x,@x*2])",
            List([Int(1), Int(2), Int(2), Int(4)].into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn partition_by_boolean() {
    for (src, expected) in [
        (
            "partition([true,1],x=>@x)",
            List([List([Bool(true), Int(1)].into()), List([].into())].into()),
        ),
        (
            "partition([true,1],x=>is_bool(@x) and @x)",
            List([List([Bool(true)].into()), List([Int(1)].into())].into()),
        ),
        (
            "partition([1,2,3],x=>@x==2)",
            List([List([Int(2)].into()), List([Int(1), Int(3)].into())].into()),
        ),
        (
            "partition([],x=>true)",
            List([List([].into()), List([].into())].into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn extrema_reject_functions() {
    for src in ["min(x=>@x,5)", "max(x=>1,x=>2)", "min(x=>1,x=>2)"] {
        let program = parse(src).unwrap().bind(&[]).unwrap();
        for p in [&program, &program.optimized()] {
            assert_eq!(
                p.eval(&[]),
                Err(helixexpr::Error {
                    kind: Kind::Type,
                    span: 0..3,
                }),
                "{src}"
            );
        }
    }
}

#[test]
fn lambda_arity() {
    for src in [
        "map([],()=>1)",
        "reduce([1],0,x=>@x)",
        "sort_by([1],()=>1)",
        "reduce([1],0,()=>1)",
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Arity), "{src}");
    }
}
#[test]
fn functions_reject_non_data_arguments() {
    for src in [
        "join(x=>@x,',')",
        "reverse(x=>@x)",
        "unique(x=>@x)",
        "nth(x=>@x,0)",
        "slice(x=>@x,0,end=1)",
        "replace_nth(x=>@x,0,1)",
        "reduce(x=>@x,0,(a,x)=>@a+@x)",
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
    for arg in [
        "x=>@x",
        "date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')",
    ] {
        for name in [
            "map",
            "filter",
            "sort_by",
            "take_while",
            "filter_index",
            "partition",
            "flat_map",
        ] {
            let src = format!("{name}({arg},x=>@x)");
            assert_eq!(eval_expr(&src, &[], None), Err(Kind::Type), "{src}");
        }
        let range = format!("range(0,{arg})");
        assert_eq!(eval_expr(&range, &[], None), Err(Kind::Type), "{range}");
        for name in [
            "first", "last", "sort", "flatten", "int", "float", "sin", "cos", "exp",
            "sqrt", "abs", "ceil", "floor", "round", "ln", "tan", "log10",
        ] {
            let src = format!("{name}({arg})");
            assert_eq!(eval_expr(&src, &[], None), Err(Kind::Type), "{src}");
        }
    }
    for src in [
        "date:format(x=>@x,'%Y')",
        "pow(x=>@x,2)",
        "(x=>@x)==(x=>@x)",
        "sort_by([1],x=>[['k',y=>@x]])",
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
}

#[test]
fn raw_fields_only_infer_referenced_columns() {
    let fields = ["9007199254740993", "9223372036854775808", ""];
    let names = ["id", "bad", "missing"];
    assert_eq!(
        helixexpr::eval_row("[@id,@3]", &fields, Some(&names)),
        Ok(Some(List([Int(9007199254740993), Null].into())))
    );
    assert_eq!(
        helixexpr::eval_row("@0", &fields, None),
        Ok(Some(Text(fields.join("\t").into())))
    );
    let err = helixexpr::eval_row("1 + @bad", &fields, Some(&names)).unwrap_err();
    assert_eq!((err.kind, err.span), (Kind::Overflow, 4..8));
    assert_eq!(
        helixexpr::eval_row("@1", &fields, Some(&["id"]))
            .unwrap_err()
            .kind,
        Kind::Arity
    );
}

fn check_row(cases: &[(&str, Value)]) {
    let fields = ["100", " hello ", "3.5"];
    let headers = ["value", "name", "factor"];
    for &(src, ref expected) in cases {
        assert_eq!(
            eval_expr(
                src,
                &fields.map(str::to_owned),
                Some(&headers.map(str::to_owned))
            ),
            Ok(expected.clone()),
            "{src}"
        );
    }
}

#[test]
fn column_lookup() {
    check_row(&[("@value", Int(100)), ("@1", Int(100))]);
}

#[test]
fn template_arguments() {
    check_row(&[
        ("fmt('value: %(@1)')", Text("value: 100".into())),
        (
            "map([42],x=>fmt('value: %(@x)'))",
            List([Text("value: 42".into())].into()),
        ),
        ("fmt('%()',@1)", Text("100".into())),
        ("2 | first([fmt('%()',_)])", Text("2".into())),
        ("3 | fmt('%() %()',_,fmt('%()',_))", Text("3 3".into())),
    ]);
}

#[test]
fn local_bindings() {
    check_row(&[
        ("@value as @x; @x", Int(100)),
        ("1 as @x; @x+2 as @y; @x+@y", Int(4)),
        ("1 as @x; map([2],x=>@x+1); @x", Int(1)),
    ]);
}

#[test]
fn arithmetic_operations() {
    check_row(&[
        ("@1/0", Float(f64::INFINITY)),
        ("1+@factor", Float(4.5)),
        ("-@factor", Float(-3.5)),
        ("pow(2,3)", Int(8)),
        ("@value%3", Int(1)),
    ]);
}

#[test]
fn comparisons() {
    check_row(&[
        ("1<2", Bool(true)),
        ("@factor>3.49", Bool(true)),
        ("str:gt('b','a')", Bool(true)),
    ]);
}

#[test]
fn list_expressions() {
    check_row(&[
        ("[1,2,3]", List([Int(1), Int(2), Int(3)].into())),
        ("[1+1,[3]]", List([Int(2), List([Int(3)].into())].into())),
    ]);
}

#[test]
fn calls_on_named_fields() {
    check_row(&[
        ("str:upper(str:trim(@name))", Text("HELLO".into())),
        ("str:replace(@name,'h','H')", Text(" Hello ".into())),
    ]);
}

#[test]
fn scalar_literals() {
    check_row(&[
        ("42", Int(42)),
        ("true", Bool(true)),
        ("null", Null),
        ("'hi'", Text("hi".into())),
    ]);
}

#[test]
fn logical_operations() {
    check_row(&[("not 0", Bool(true)), ("true and false", Bool(false))]);
}

#[test]
fn function_calls() {
    check_row(&[
        ("str:concat('a','b')", Text("ab".into())),
        ("abs(-3)", Int(3)),
        ("max(@1,2)", Int(100)),
    ]);
}

#[test]
fn pipe_arguments() {
    check_row(&[
        ("@2 | str:trim() | str:upper()", Text("HELLO".into())),
        ("@name | str:replace(_, 'h','H')", Text(" Hello ".into())),
    ]);
}

#[test]
fn invalid_operands() {
    for (src, kind) in [
        ("int(NaN)", Kind::Domain),
        ("-'a'", Kind::Type),
        ("1+'x'", Kind::Type),
        ("true<3", Kind::Type),
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(kind), "{src}");
    }
}

#[test]
fn invalid_calls() {
    for (src, kind) in [("unknown()", Kind::UnknownName), ("abs()", Kind::Arity)] {
        assert_eq!(eval_expr(src, &[], None), Err(kind), "{src}");
    }
}

#[test]
fn unbound_names() {
    for (src, kind) in [
        ("@value", Kind::UnknownName),
        ("map([1],x=>@x);@x", Kind::UnknownName),
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(kind), "{src}");
    }
}

#[test]
fn empty_expression() {
    assert_eq!(eval_expr("", &[], None), Err(Kind::Syntax));
}

#[test]
fn nested_pipe_scope() {
    assert_eq!(eval_expr("2 | max(_,3 | abs(_))", &[], None), Ok(Int(3)));
}
#[test]
fn test_eval_expr_cached_basic() {
    let mut cache = ParseCache::default();
    for (raw, expected) in [("10", Int(20)), ("1.5", Float(3.0))] {
        let p = cache.parse("@1*2").unwrap().bind_row(&[""], &[]).unwrap();
        assert_eq!(p.eval_row(&[raw]), Ok(Some(expected)));
    }
    assert_eq!(cache.len(), 1);
}

#[test]
fn lambda_syntax_and_clone() {
    let tree = helixexpr::ast::parse("x=>@x+1").unwrap();
    assert_eq!(tree.clone(), tree);
    assert_eq!(tree.format(), "x => @x + 1");
    let v = parse("x=>@x+1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap();
    let Some(Lambda(f)) = v.clone() else { panic!() };
    assert_eq!(f.call(vec![Int(41)]), Ok(Int(42)));
}

#[test]
fn lambda_truthiness() {
    let v = parse("x=>@x+1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .expect("function");
    assert!(v.as_bool());
    assert_eq!(eval_expr("if(x=>@x,1,2)", &[], None), Ok(Int(1)));
}

#[test]
fn lambda_display() {
    let v = parse("x=>@x+1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .expect("function");
    assert_eq!(v.to_string(), "<lambda>");
}

#[test]
fn lambda_comparisons() {
    let v = parse("x=>@x+1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .expect("function");
    assert_eq!(v.compare(&v), None);
    for list in [List([v.clone()].into()), List([List([v].into())].into())] {
        assert_eq!(list.compare(&list.clone()), None);
    }
    assert_eq!(eval_expr("(x=>@x)==(x=>@x)", &[], None), Err(Kind::Type));
    for src in ["(x=>@x)<(x=>@x)", "fmt('%()',x=>@x)"] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
}

#[test]
fn capture_external_input() {
    let p = parse("x=>@x+@inc").unwrap().bind(&["inc"]).unwrap();
    let f = p.capture(&[Int(2)]).unwrap();
    assert_eq!(f.call(Int(3)), Ok(Int(5)));
}

#[test]
fn reject_datetime_sequences() {
    let dt = DateTime("2024-01-01T00:00:00Z".parse().unwrap());
    for src in [
        "join(@1,',')",
        "reverse(@1)",
        "unique(@1)",
        "nth(@1,0)",
        "slice(@1,0,end=1)",
        "replace_nth(@1,0,99)",
    ] {
        assert_eq!(
            evaluate(src, &[Null, dt.clone()], &[""]),
            Err(Kind::Type),
            "{src}"
        );
    }
}

#[test]
fn sort_by_computed_keys() {
    for (src, expected) in [
        (
            "sort_by(['cherry','apple','pear'],s=>str:len(@s))",
            List(["pear", "apple", "cherry"].map(|s| Text(s.into())).into()),
        ),
        (
            "sort_by([3,-1,2],x=>abs(@x))",
            List([Int(-1), Int(2), Int(3)].into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
}

#[test]
fn higher_order_null_and_type_errors() {
    for name in [
        "map",
        "filter",
        "take_while",
        "filter_index",
        "partition",
        "flat_map",
        "sort_by",
    ] {
        for (args, expected) in [("null,x=>true", Ok(Null)), ("[1],3", Err(Kind::Type))]
        {
            let src = format!("{name}({args})");
            assert_eq!(eval_expr(&src, &[], None), expected, "{src}");
        }
    }
}

#[test]
fn datetime_sorting() {
    let early = DateTime("2024-01-01T00:00:00Z".parse().unwrap());
    let late = DateTime("2025-01-01T00:00:00Z".parse().unwrap());
    let items = List([late.clone(), early.clone()].into());
    assert_eq!(
        evaluate("sort_by(@1,x=>@x)", &[Null, items], &[""]),
        Ok(List([early.clone(), late.clone()].into()))
    );
    assert_eq!(Null.compare(&early), Some(std::cmp::Ordering::Less));
    assert_eq!(
        List([].into()).compare(&late),
        Some(std::cmp::Ordering::Less)
    );
}

#[test]
fn extrema_reject_mixed_datetime_number_and_function() {
    let early = DateTime("2024-01-01T00:00:00Z".parse().unwrap());
    for name in ["min", "max"] {
        let source = format!("{name}(@1,5,x=>@x)");
        let program = parse(&source).unwrap().bind_row(&[""], &[]).unwrap();
        for p in [&program, &program.optimized()] {
            assert_eq!(
                p.eval(&[Null, early.clone()]),
                Err(helixexpr::Error {
                    kind: Kind::Type,
                    span: 0..name.len(),
                }),
                "{source}"
            );
        }
    }
}
#[test]
fn parser_name_resolution() {
    use helixexpr::ast::{self, ColumnRef, Expr};
    assert_eq!(ast::parse("a").unwrap_err().kind, Kind::Syntax);
    assert_eq!(
        ast::parse("@a").unwrap(),
        Expr::ColumnRef(ColumnRef::Name("a".into()))
    );
    let Expr::Lambda { body, .. } = ast::parse("a=>@a").unwrap() else {
        panic!("expected lambda")
    };
    assert_eq!(*body, Expr::LambdaParam("a".into()));
}
#[test]
fn test_type_errors() {
    for name in ["abs", "round", "int", "float", "ceil", "floor", "sqrt"] {
        assert_eq!(call(name, &[List([].into())]), Err(Kind::Type), "{name}");
    }
}
#[test]
fn test_eval_expr_parse_error() {
    assert_eq!(
        helixexpr::eval_row("1 + * 2", &[], None).unwrap_err().kind,
        Kind::Syntax
    );
}
#[test]
fn raw_row_requires_column_bindings() {
    for p in [
        parse("@x").unwrap().bind(&["x"]).unwrap(),
        parse("@x").unwrap().bind_row(&[], &["x"]).unwrap(),
    ] {
        assert_eq!(p.eval_row(&[]).unwrap_err().kind, Kind::Arity);
    }
}
