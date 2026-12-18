use super::*;
use helix_expr::{ParseCache, Value::*};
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
            Ok(Int(6))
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
            assert_eq!(program.eval(&[Null, Int(5), Int(2)]), Ok(want.clone()));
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
fn resolve_columns_in_nested_expressions() {
    let row = [Text("4\t ab ".into()), Int(4), Text(" ab ".into())];
    for (src, expected) in [
        ("@a", Int(4)),
        ("@1", Int(4)),
        ("@a+1", Int(5)),
        ("-@a", Int(-4)),
        ("trim(@b)", Text("ab".into())),
        ("@b.trim()", Text("ab".into())),
        ("[@a,@1]", List(vec![Int(4), Int(4)])),
        ("map([2],x=>@x+@a)", List(vec![Int(6)])),
        ("@a as @v; @v+@a", Int(8)),
        ("@a as @b", Int(4)),
        ("@b | trim()", Text("ab".into())),
        ("@b | replace(_,'a','A')", Text(" Ab ".into())),
        ("@b | upper(trim(_))", Text("AB".into())),
        ("@b | fmt('%()-%()',@a,_)", Text("4- ab ".into())),
        ("3 as @a;fmt('%()',@a)", Text("3".into())),
        ("map([2],x=>fmt('%()',@x))", List(vec![Text("2".into())])),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Ok(expected), "{src}");
    }
    for (src, k) in [
        ("@missing", Kind::UnknownName),
        ("@3", Kind::Bounds),
        ("a", Kind::Syntax),
        ("a+1", Kind::Syntax),
        ("trim(b)", Kind::Syntax),
        ("map([1],x=>@x);@x", Kind::UnknownName),
    ] {
        assert_eq!(evaluate(src, &row, &["a", "b"]), Err(k), "{src}");
    }
}

#[test]
fn fold_constants_in_expressions() {
    for (src, expected) in [
        ("-1.25", Float(-1.25)),
        ("concat('a','b')", Text("ab".into())),
        ("(1+2)*3", Int(9)),
        ("[2*3,1+2]", List(vec![Int(6), Int(3)])),
        ("abs(1-3)", Int(2)),
        ("1+2 | abs()", Int(3)),
        ("2**1000", Float(2f64.powi(1000))),
        ("2 | pow(_,1+2)", Float(8.)),
        ("2 | max(1+3)", Int(4)),
        ("(-3).abs()", Int(3)),
        ("2.pow(1+2)", Float(8.)),
        ("map([1],x=>@x+(1+2))", List(vec![Int(4)])),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
    for (src, k) in [("int(NaN)", Kind::Domain), ("2**62 * 2", Kind::Overflow)] {
        assert_eq!(eval_expr(src, &[], None), Err(k));
    }
    let p = parse("@x.trim()")
        .unwrap()
        .bind(&["x"])
        .unwrap()
        .optimized();
    for text in [" a ", " b "] {
        assert_eq!(p.eval(&[Text(text.into())]), Ok(Text(text.trim().into())));
    }
}
#[test]
fn pipe_placeholders() {
    for (src, want) in [
        ("'hello' | substr(_,1,2)", "el"),
        ("'hello' | upper() | substr(_,1,3)", "ELL"),
        ("'hello' | replace(_,'l','L') | replace(_,'o','O')", "heLLO"),
        ("'Alice' as @name; fmt('Hello, %(@name)!')", "Hello, Alice!"),
        ("42 | fmt('value: %()',_)", "value: 42"),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(Text(want.into())), "{src}");
    }
    for (src, expected) in [
        ("'hello' | upper()", Text("HELLO".into())),
        (
            "'hello' | upper() | replace(_, 'L', 'X')",
            Text("HEXXO".into()),
        ),
        ("1 | concat([_,2,3])", List(vec![Int(1), Int(2), Int(3)])),
        ("5 | first([-_])", Int(-5)),
        ("3 | first([_*2])", Int(6)),
        ("true | first([not _])", Bool(false)),
        ("'a' | first([concat(_,'b')])", Text("ab".into())),
        ("2 | max(_+1,_*3)", Int(6)),
        ("'x' | fmt('%()',fmt('%()',_))", Text("x".into())),
        ("'x' | fmt('%()',_.upper())", Text("X".into())),
        (
            "'e' | first(['hello'.replace(_,'a')])",
            Text("hallo".into()),
        ),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
    for src in ["_", "len(_)", "1 | pow()"] {
        assert!(eval_expr(src, &[], None).is_err(), "{src}");
    }
}
#[test]
fn row_state_is_an_explicit_input() {
    let source =
        parse("default(@__sum,0)+@1 as @__sum; fmt('count: %(@__sum)')").unwrap();
    let mut session = helix_expr::Session::new(&source, &["value"], &[]).unwrap();
    for (i, total) in [(1, 10), (2, 30), (3, 60)] {
        assert_eq!(
            session.eval("", &[Int(i * 10)], i, "file.tsv"),
            Ok(Text(format!("count: {total}")))
        );
        assert_eq!(session.get("__sum"), Some(&Int(total)));
    }
    let p = parse("@__sum+@price as @__sum; [@__sum,@__index,fmt('%()',@__file)]")
        .unwrap()
        .bind_row(&["price"], &["__sum", "__index", "__file"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut total = Int(0);
        for (i, price, want) in [(1, 2, 2), (2, 3, 5), (3, 4, 9)] {
            let row = [Null, Int(price), total, Int(i), Text("data.tsv".into())];
            let result = program.eval(&row).unwrap();
            assert_eq!(
                result,
                List(vec![Int(want), Int(i), Text("data.tsv".into())])
            );
            let List(mut values) = result else {
                unreachable!()
            };
            total = values.remove(0);
        }
    }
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
            List(vec![List(vec![Int(10)]), List(vec![Int(10)])]),
        ),
        (
            "map([1,2],x=>map([10],y=>@x+@y))",
            List(vec![List(vec![Int(11)]), List(vec![Int(12)])]),
        ),
        ("reduce([2,3],1,(a,x)=>@a*@x)", Int(6)),
        ("filter([0,1,2],x=>@x)", List(vec![Int(1), Int(2)])),
        ("take_while([1,0,2],x=>@x)", List(vec![Int(1)])),
        ("filter_index([3,4,5],x=>@x>3)", List(vec![Int(1), Int(2)])),
        ("filter_index([],x=>true)", List(vec![])),
        (
            "flat_map([1,2],x=>[@x,@x])",
            List(vec![Int(1), Int(1), Int(2), Int(2)]),
        ),
        ("flat_map([1,2],x=>@x)", List(vec![Int(1), Int(2)])),
        (
            "partition([true,1],x=>@x)",
            List(vec![List(vec![Bool(true)]), List(vec![Int(1)])]),
        ),
        ("min(x=>@x,5)", Int(5)),
        ("max(x=>1,x=>2)", Null),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(expected), "{src}");
    }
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
        "slice(x=>@x,0,1)",
        "replace_nth(x=>@x,0,1)",
        "reduce(x=>@x,0,(a,x)=>@a+@x)",
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
    for arg in [
        "x=>@x",
        "strptime('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')",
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
        for name in [
            "first", "last", "sort", "flatten", "range", "int", "float", "sin", "cos",
            "exp", "sqrt", "abs", "ceil", "floor", "round", "ln", "tan", "log10",
        ] {
            let src = format!("{name}({arg})");
            assert_eq!(eval_expr(&src, &[], None), Err(Kind::Type), "{src}");
        }
    }
    for src in [
        "strftime(x=>@x,'%Y')",
        "pow(x=>@x,2)",
        "(x=>@x)==(x=>@x)",
        "sort_by([1],x=>{k:@x})",
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
}

#[test]
fn raw_fields_only_infer_referenced_columns() {
    let fields = ["9007199254740993", "9223372036854775808", ""];
    let names = ["id", "bad", "missing"];
    assert_eq!(
        helix_expr::eval_row("[@id,@3]", &fields, Some(&names)),
        Ok(List(vec![Int(9007199254740993), Null]))
    );
    assert_eq!(
        helix_expr::eval_row("@0", &fields, None),
        Ok(Text(fields.join("\t")))
    );
    let err = helix_expr::eval_row("1 + @bad", &fields, Some(&names)).unwrap_err();
    assert_eq!((err.kind, err.span), (Kind::Overflow, 4..8));
    assert_eq!(
        helix_expr::eval_row("@1", &fields, Some(&["id"]))
            .unwrap_err()
            .kind,
        Kind::Arity
    );
}

#[test]
fn runtime_values_and_calls() {
    let fields = ["100", " hello ", "3.5"];
    let headers = ["value", "name", "factor"];
    for (src, expected) in [
        ("@value", Int(100)),
        ("fmt('value: %(@1)')", Text("value: 100".into())),
        (
            "map([42],x=>fmt('value: %(@x)'))",
            List(vec![Text("value: 42".into())]),
        ),
        ("@value as @x; @x", Int(100)),
        ("@1/0", Float(f64::INFINITY)),
        ("1<2", Bool(true)),
        ("[1,2,3]", List(vec![Int(1), Int(2), Int(3)])),
        ("@1", Int(100)),
        ("@name.trim().upper()", Text("HELLO".into())),
        ("@name.replace('h','H')", Text(" Hello ".into())),
        ("1+@factor", Float(4.5)),
        ("42", Int(42)),
        ("true", Bool(true)),
        ("null", Null),
        ("'hi'", Text("hi".into())),
        ("not 0", Bool(true)),
        ("true and false", Bool(false)),
        ("-@factor", Float(-3.5)),
        ("@factor>3.49", Bool(true)),
        ("'b' gt 'a'", Bool(true)),
        ("concat('a','b')", Text("ab".into())),
        ("2**3", Int(8)),
        ("@value%3", Int(1)),
        ("[1+1,[3]]", List(vec![Int(2), List(vec![Int(3)])])),
        ("1 as @x; @x+2 as @y; @x+@y", Int(4)),
        ("abs(-3)", Int(3)),
        ("max(@1,2)", Int(100)),
        ("fmt('%()',@1)", Text("100".into())),
        ("@2 | trim() | upper()", Text("HELLO".into())),
        ("2 | first([fmt('%()',_)])", Text("2".into())),
        ("3 | fmt('%() %()',_,fmt('%()',_))", Text("3 3".into())),
        ("@name | replace(_, 'h','H')", Text(" Hello ".into())),
        ("1 as @x; map([2],x=>@x+1); @x", Int(1)),
    ] {
        assert_eq!(
            eval_expr(
                src,
                &fields.map(str::to_owned),
                Some(&headers.map(str::to_owned))
            ),
            Ok(expected),
            "{src}"
        );
    }
    for (src, kind) in [
        ("", Kind::Syntax),
        ("int(NaN)", Kind::Domain),
        ("-'a'", Kind::Type),
        ("1+'x'", Kind::Type),
        ("true<3", Kind::Type),
        ("unknown()", Kind::UnknownName),
        ("abs()", Kind::Arity),
        ("@value", Kind::UnknownName),
        ("map([1],x=>@x);@x", Kind::UnknownName),
    ] {
        assert_eq!(eval_expr(src, &[], None), Err(kind), "{src}");
    }
}
#[test]
fn test_eval_expr_cached_basic() {
    let mut cache = ParseCache::default();
    for (raw, expected) in [("10", Int(20)), ("1.5", Float(3.0))] {
        let p = cache.parse("@1*2").unwrap().bind_row(&[""], &[]).unwrap();
        assert_eq!(p.eval_row(&[raw]), Ok(expected));
    }
    assert_eq!(cache.len(), 1);
}

#[test]
fn lambda_values_are_syntax_and_callable_closures() {
    let tree = helix_expr::ast::parse("x=>@x+1").unwrap();
    assert_eq!(tree.clone(), tree);
    assert_eq!(tree.format(), "x => @x + 1");
    let v = parse("x=>@x+1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap();
    assert!(v.as_bool());
    assert_eq!(v.to_string(), "<lambda>");
    assert_eq!(v.compare(&v), None);
    let Lambda(f) = v.clone() else { panic!() };
    assert_eq!(f.call(vec![Int(41)]), Ok(Int(42)));
    for list in [List(vec![v.clone()]), List(vec![List(vec![v])])] {
        assert_eq!(list.compare(&list.clone()), None);
    }
    assert_eq!(eval_expr("(x=>@x)==(x=>@x)", &[], None), Err(Kind::Type));
    assert_eq!(eval_expr("if(x=>@x,1,2)", &[], None), Ok(Int(1)));
    for src in ["(x=>@x)<(x=>@x)", "fmt('%()',x=>@x)"] {
        assert_eq!(eval_expr(src, &[], None), Err(Kind::Type), "{src}");
    }
    let p = parse("x=>@x+@inc").unwrap().bind(&["inc"]).unwrap();
    let f = p.capture(&[Int(2)]).unwrap();
    assert_eq!(f.call(Int(3)), Ok(Int(5)));
}
#[test]
fn higher_order_function_edges() {
    let dt = DateTime("2024-01-01T00:00:00Z".parse().unwrap());
    for src in [
        "join(@1,',')",
        "reverse(@1)",
        "unique(@1)",
        "nth(@1,0)",
        "slice(@1,0,1)",
        "replace_nth(@1,0,99)",
    ] {
        assert_eq!(
            evaluate(src, &[Null, dt.clone()], &[""]),
            Err(Kind::Type),
            "{src}"
        );
    }
    for (src, want) in [
        (
            "sort_by(['cherry','apple','pear'],s=>len(@s))",
            List(["pear", "apple", "cherry"].map(|s| Text(s.into())).into()),
        ),
        (
            "sort_by([3,-1,2],x=>abs(@x))",
            List(vec![Int(-1), Int(2), Int(3)]),
        ),
        ("take_while([],x=>true)", List(vec![])),
        ("take_while([1,2],x=>true)", List(vec![Int(1), Int(2)])),
        ("take_while([1,2,3],x=>@x<3)", List(vec![Int(1), Int(2)])),
        (
            "partition([1,2,3],x=>@x==2)",
            List(vec![List(vec![Int(2)]), List(vec![Int(1), Int(3)])]),
        ),
        (
            "partition([],x=>true)",
            List(vec![List(vec![]), List(vec![])]),
        ),
        ("filter_index([1,2],x=>false)", List(vec![])),
        ("flat_map([],x=>[@x])", List(vec![])),
        (
            "flat_map([1,2],x=>[@x,@x*2])",
            List(vec![Int(1), Int(2), Int(2), Int(4)]),
        ),
        ("min(x=>1,x=>2)", Null),
    ] {
        assert_eq!(eval_expr(src, &[], None), Ok(want), "{src}");
    }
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
    let early = DateTime("2024-01-01T00:00:00Z".parse().unwrap());
    let late = DateTime("2025-01-01T00:00:00Z".parse().unwrap());
    let items = List(vec![late.clone(), early.clone()]);
    assert_eq!(
        evaluate("sort_by(@1,x=>@x)", &[Null, items], &[""]),
        Ok(List(vec![early.clone(), late.clone()]))
    );
    assert_eq!(Null.compare(&early), Some(std::cmp::Ordering::Less));
    assert_eq!(List(vec![]).compare(&late), Some(std::cmp::Ordering::Less));
    for name in ["min", "max"] {
        assert_eq!(
            evaluate(
                &format!("{name}(@1,5,x=>@x)"),
                &[Null, early.clone()],
                &[""]
            ),
            Ok(Int(5))
        );
    }
}
#[test]
fn parser_name_resolution() {
    use helix_expr::ast::{self, ColumnRef, Expr};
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
        assert_eq!(call(name, &[List(vec![])]), Err(Kind::Type), "{name}");
    }
}
#[test]
fn test_eval_expr_parse_error() {
    assert_eq!(
        helix_expr::eval_row("1 + * 2", &[], None).unwrap_err().kind,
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
