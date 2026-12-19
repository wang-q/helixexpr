use helix_expr::{
    Error,
    Kind::*,
    Value::{self, *},
    parse,
};

fn both(src: &str) -> Result<Value, Error> {
    let p = parse(src)?.bind(&[])?;
    let r = p.eval(&[]);
    assert_eq!(r, p.optimized().eval(&[]), "{src}");
    r
}

#[test]
fn slices() {
    for src in ["slice(1,2)", "item(1,2)", "slice(1.5,2)"] {
        assert_eq!(both(src).unwrap_err().kind, Type);
    }
    for (src, expected) in [
        ("slice([1,2,3],1,3)", vec![Int(2), Int(3)]),
        ("[1,2,3] | slice(2)", vec![Int(3)]),
        ("slice([1],2)", vec![]),
        ("slice([1,2],1,0)", vec![]),
        ("slice([1],0,10)", vec![Int(1)]),
    ] {
        assert_eq!(both(src), Ok(List(expected)));
    }
    assert_eq!(both("slice([1],-1)"), Ok(List(vec![Int(1)])));
    assert_eq!(both("slice([1],0.1)"), Ok(List(vec![Int(1)])));
}

#[test]
fn reductions() {
    for (src, n) in [
        ("reduce([1,2,3],0,(acc,x)=>@acc+@x)", 6),
        ("((a,b)=>@a+@b) as @add; [1,2] | reduce(10,@add)", 13),
        ("((a,b)=>@a-@b) as @sub; @sub(8,3)", 5),
        ("reduce([],7,(a,b)=>1/0)", 7),
        (
            "10 as @x; reduce([[['v',3]],[['v',4]]],@x,(x,r)=>@x+@r:v)+@x",
            27,
        ),
        ("reduce([[1,2],[3]],0,(a,x)=>reduce(@x,@a,(s,x)=>@s+@x))", 6),
    ] {
        assert_eq!(both(src), Ok(Int(n)), "{src}");
    }
    assert_eq!(both("reduce([],0,(a,a)=>@a)").unwrap_err().kind, Duplicate);
    assert_eq!(both("reduce([],0,x=>@x)").unwrap_err().kind, Arity);
    assert_eq!(both("map([],(a,b)=>@a)").unwrap_err().kind, Arity);
}

#[test]
fn statistics() {
    for (src, v) in [
        ("sum([])", Int(0)),
        ("mean([])", Null),
        ("sum([1,2,3])", Int(6)),
        ("mean([1,2,3])", Float(2.)),
        ("mean([9007199254740993,-9007199254740992])", Float(0.5)),
        ("sum([1,2.5])", Float(3.5)),
        ("mean([1,2.5])", Float(1.75)),
        ("[['xs',[3,2,1]]] as @r; min(@r:xs)", Int(1)),
        ("max([1,2.5])", Float(2.5)),
        ("min([])", Null),
        (
            "max([9007199254740993,9007199254740992.0])",
            Int(9007199254740993),
        ),
    ] {
        assert_eq!(both(src), Ok(v), "{src}");
    }
    for src in ["sum(['1'])", "max(['1'])"] {
        assert_eq!(both(src).unwrap_err().kind, Type);
    }
    assert_eq!(
        both("sum([9223372036854775807,1])").unwrap_err().kind,
        Overflow
    );
    let p = parse("sum(@xs)").unwrap().bind(&["xs"]).unwrap();
    assert_eq!(p.eval(&[List(vec![Int(1), Int(2)])]), Ok(Int(3)));
}

#[test]
fn array_operations_share_input_rules() {
    for (expr, want) in [
        ("slice(@xs,1)", List(vec![Int(3)])),
        ("sum(@xs)", Int(5)),
        ("mean(@xs)", Float(2.5)),
        ("min(@xs)", Int(2)),
        ("max(@xs)", Int(3)),
        ("reduce(@xs,1,(a,x)=>@a*@x)", Int(6)),
        (
            "fmt('%(2) %() %%',first(@xs),last(@xs))",
            Text("3 2 %".into()),
        ),
    ] {
        for src in [
            expr.to_owned(),
            expr.replace("@xs", "@row:xs"),
            expr.replace("@xs", "[2,3]"),
        ] {
            let xs = List(vec![Int(2), Int(3)]);
            let args = [xs.clone(), List(vec![List(vec![Text("xs".into()), xs])])];
            let p = parse(&src).unwrap().bind(&["xs", "row"]).unwrap();
            for program in [&p, &p.optimized()] {
                assert_eq!(program.eval(&args), Ok(want.clone()), "{src}");
            }
        }
    }
}

#[test]
fn explicit_format_arguments() {
    assert_eq!(
        both("fmt('%[2] %{1} %()', '001', '中文')"),
        Ok(Text("中文 001 001".into()))
    );
    for (expr, kind) in [
        ("fmt()", Arity),
        ("fmt('%()')", Arity),
        ("fmt('%(0)',2)", Bounds),
        ("fmt('%(x)',1)", Syntax),
        ("fmt('%(@x+1)',1)", Syntax),
        ("fmt('%')", Syntax),
        ("fmt('%()',[])", Type),
    ] {
        assert_eq!(
            both(expr).unwrap_err(),
            Error { kind, span: 0..3 },
            "{expr}"
        );
    }
}

#[test]
fn failures_keep_the_operator_location_across_input_sources() {
    for (expr, kind, token) in [
        ("slice(@xs,NaN)", Domain, "slice"),
        ("item(@xs,-3)", Bounds, "item"),
        ("nth(@xs,Inf)", Domain, "nth"),
        ("replace_nth(@xs,-3,1)", Bounds, "replace_nth"),
        ("sum(@xs)", Type, "sum"),
        ("mean(@xs)", Type, "mean"),
        ("min(@xs)", Type, "min"),
        ("max(@xs)", Type, "max"),
        ("reduce(@xs,0,(a,x)=>@a+@x)", Type, "+"),
        ("fmt('%(2)',first(@xs))", Arity, "fmt"),
    ] {
        for input in ["@xs", "@row:xs", "[1,'bad']"] {
            let src = expr.replace("@xs", input);
            let xs = List(vec![Int(1), Text("bad".into())]);
            let args = [xs.clone(), List(vec![List(vec![Text("xs".into()), xs])])];
            let p = parse(&src).unwrap().bind(&["xs", "row"]).unwrap();
            let at = src.find(token).unwrap();
            let loc = at..at + token.len();
            for program in [&p, &p.optimized()] {
                assert_eq!(
                    program.eval(&args).unwrap_err(),
                    Error {
                        kind,
                        span: loc.clone()
                    },
                    "{src}"
                );
            }
        }
    }
}

#[test]
fn borrowed_and_literal_indices_match() {
    let p = parse("nth(@xs,1.5)").unwrap().bind(&["xs"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[List(vec![Int(1), Int(2), Int(3)])]), Ok(Int(2)));
        assert_eq!(q.eval(&[Null]), Ok(Null));
    }
    assert_eq!(both("item([1],0.1)"), Ok(Int(1)));
    assert_eq!(both("range(1e30)").unwrap_err().kind, Limit);
    assert_eq!(both("len(range(0,3,0.4))"), Ok(Int(8)));
    assert_eq!(both("take('中文',0.5)"), Ok(Text("".into())));
}

#[test]
fn relative_indices_and_slice_endpoints() {
    for (expr, result) in [
        ("item(@xs,-1.9)", Int(30)),
        ("nth(@xs,-3)", Int(10)),
        ("nth(@xs,-4)", Null),
        ("item(@xs,-0.9)", Int(10)),
        ("nth(@xs,-9223372036854775808)", Null),
        (
            "replace_nth(@xs,-2.8,0)",
            List(vec![Int(10), Int(0), Int(30)]),
        ),
        ("slice(@xs,-3.9,-1.1)", List(vec![Int(10), Int(20)])),
        ("slice(@xs,-999,1.99)", List(vec![Int(10)])),
        ("slice(@xs,-1,-2)", List(vec![])),
        ("slice(@xs,0,-999)", List(vec![])),
    ] {
        let xs = List(vec![Int(10), Int(20), Int(30)]);
        let p = parse(expr).unwrap().bind(&["xs"]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(
                q.eval(std::slice::from_ref(&xs)),
                Ok(result.clone()),
                "{expr}"
            );
        }
        assert_eq!(
            both(&expr.replace("@xs", "[10,20,30]")),
            Ok(result),
            "{expr}"
        );
    }
}

#[test]
fn direct_and_identity_sorts_agree() {
    for (xs, expected) in [
        (
            "['10',2,'1',null,true,false,[]]",
            "[null,false,true,2,'1','10',[]]",
        ),
        ("[2,10,'11']", "[2,10,'11']"),
        ("[10,'11',2]", "[2,10,'11']"),
        ("['11',2,10]", "[2,10,'11']"),
        (
            "[[1,10],[],[1,2],[1],[1,null]]",
            "[[],[1],[1,null],[1,2],[1,10]]",
        ),
        ("[1.0,1,1.0]", "[1.0,1,1.0]"),
        (
            "[9007199254740993,9007199254740992.0]",
            "[9007199254740992.0,9007199254740993]",
        ),
        ("[null,null]", "[null,null]"),
    ] {
        let want = both(expected).unwrap();
        for src in [format!("sort({xs})"), format!("sort_by({xs},x=>@x)")] {
            assert_eq!(both(&src), Ok(want.clone()), "{src}");
        }
    }
    for xs in ["[[['x',1]]]", "[1,[[[['x',2]]]]]"] {
        let expected = both(xs).unwrap();
        for src in [format!("sort({xs})"), format!("sort_by({xs},x=>@x)")] {
            assert_eq!(both(&src), Ok(expected.clone()), "{src}");
        }
    }
    for xs in ["[[['x',x=>1]]]", "[1,[[[['x',x=>2]]]]]"] {
        for (name, tail) in [("sort", ""), ("sort_by", ",x=>@x")] {
            let src = format!("{name}({xs}{tail})");
            assert_eq!(
                both(&src),
                Err(Error {
                    kind: Type,
                    span: 0..name.len()
                }),
                "{src}"
            );
        }
    }
    assert_eq!(
        both("sort_by([[['x',2]],[['x',1]]],r=>@r:x)"),
        both("[[['x',1]],[['x',2]]]")
    );
    assert_eq!(both("1 < '2'").unwrap_err().kind, Type);
}

#[test]
fn sequence_boundaries() {
    for (src, expected) in [
        ("take('中😀文',-1.9)", Text("中😀".into())),
        ("drop('中😀文',-1.9)", Text("文".into())),
        ("take([1,2],-5)", List(vec![])),
        ("drop([1,2],-5)", List(vec![Int(1), Int(2)])),
        ("truncate('中文本',1.9,'')", Text("中".into())),
        (
            "grouped([1,2],1.9)",
            List(vec![List(vec![Int(1)]), List(vec![Int(2)])]),
        ),
        ("len(range(0,0.9,0.3))", Int(3)),
        ("len(range(0.9,0,-0.3))", Int(3)),
        ("range(1,0,-0.5)", List(vec![Float(1.), Float(0.5)])),
        (
            "range(-1e308,1e308,1e308)",
            List(vec![Float(-1e308), Float(0.)]),
        ),
        ("range(0,1e-20,1.0)", List(vec![Float(0.)])),
        ("sum([null,null])", Int(0)),
        ("mean([1,null,3])", Float(2.)),
        ("mean([null])", Null),
        ("sum([null,1.5,2])", Float(3.5)),
        ("min([1,2],5)", Int(1)),
        ("max([null,2],1,[3.0])", Float(3.)),
        ("min([null])", Null),
        ("is_nan(max([null,NaN],5))", Bool(true)),
    ] {
        assert_eq!(both(src), Ok(expected), "{src}");
    }
    for (src, kind) in [
        ("grouped([1],0.9)", Domain),
        ("grouped([],-1)", Domain),
        ("truncate('abc',-1)", Bounds),
        ("range(0,Inf)", Domain),
        ("range(0,1,1e-30)", Limit),
        ("range(1e20,2e20,1)", Domain),
        ("min([[1]],2)", Type),
        ("max(1,['2'])", Type),
    ] {
        let e = both(src).unwrap_err();
        assert_eq!((e.kind, e.span), (kind, 0..src.find('(').unwrap()), "{src}");
    }
}
