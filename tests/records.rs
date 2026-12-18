use helix_expr::{
    Error,
    Kind::*,
    Value::{self, *},
    parse,
};

fn both(source: &str) -> Result<Value, Error> {
    let p = parse(source)?.bind(&[])?;
    let result = p.eval(&[]);
    assert_eq!(result, p.optimized().eval(&[]), "{source}");
    result
}

#[test]
fn references_and_declarations() {
    for bad in [
        "x",
        "let @x=1; @x",
        "@",
        "@@x",
        "@ x",
        "$x",
        "map([1], @x=>@x)",
        "let x=1; x",
    ] {
        assert_eq!(both(bad).unwrap_err().kind, Syntax, "{bad}");
    }
    assert_eq!(
        both("let 中文=1; let notice=2; map([3], 中文=>@中文+@notice)"),
        Ok(List(vec![Int(5)]))
    );
    assert_eq!(
        both("let x=1; @x + @missing"),
        Err(Error {
            kind: UnknownName,
            span: 14..22
        })
    );
    assert_eq!(both("let x=1; '@x'"), Ok(Text("@x".into())));
}

#[test]
fn record_array() {
    assert_eq!(
        both(r#"let r={"unit price":3}; @r:"unit price""#),
        Ok(Int(3))
    );
    assert_eq!(both(r#"{a:1,"a":2}"#).unwrap_err().kind, Duplicate);
    let src = r#"let rows=[{id:"003",x:2},{id:"002",x:1},{id:"001",x:1}];
    @rows | sort_by(r => @r:x) | map(r => @r:id)"#;
    assert_eq!(
        both(src),
        Ok(List(["002", "001", "003"].map(|s| Text(s.into())).to_vec()))
    );
    assert_eq!(
        both("let r={子:{值:[[1,2]]}}; @r:子:值"),
        Ok(List(vec![List(vec![Int(1), Int(2)])]))
    );
    assert_eq!(
        both("let r={a:null,b:''}; [@r:a,@r:b]"),
        Ok(List(vec![Null, Text(String::new())]))
    );
    assert_eq!(
        both("let r={}; @r:空"),
        Err(Error {
            kind: UnknownName,
            span: 13..16
        })
    );
    assert_eq!(
        both("{x:1,x:2}"),
        Err(Error {
            kind: Duplicate,
            span: 5..6
        })
    );
    for s in ["{x:}", "{x 1}", "{x:1,}", "@r:"] {
        assert_eq!(both(s).unwrap_err().kind, Syntax, "{s}");
    }
    assert_eq!(both("map([{x:1},2],r=>@r:x)").unwrap_err().kind, Type);
}

#[test]
fn capture_record_inputs() {
    let p = parse("n=>{value:@row:价格+@n}")
        .unwrap()
        .bind(&["row"])
        .unwrap();
    let capture = |x| {
        p.capture(&[Record([("价格".into(), Int(x))].into())])
            .unwrap()
    };
    let a = capture(10);
    let b = capture(20);
    for (f, n) in [(b, 21), (a, 11)] {
        assert_eq!(
            f.call(Int(1)),
            Ok(Record([("value".into(), Int(n))].into()))
        );
    }
}

#[test]
fn sort_rows_once_and_read_only_the_selected_field() {
    let n = 4096;
    let rows = List(
        (0..n)
            .rev()
            .map(|x| {
                Record(
                    [
                        ("x".into(), Int(x)),
                        ("unused".into(), Text("a".repeat(90))),
                    ]
                    .into(),
                )
            })
            .collect(),
    );
    let p = helix_expr::parse_with_functions(
        "@rows | sort_by(r=>key(@r:x)) | map(r=>@r:x)",
        &[("key", 1)],
    )
    .unwrap()
    .bind(&["rows"])
    .unwrap();
    let mut calls = 0;
    let sorted = p
        .eval_with(&[rows], &mut |_, args| {
            calls += 1;
            Ok(args[0].clone())
        })
        .unwrap();
    assert_eq!(calls, n);
    assert_eq!(sorted, List((0..n).map(Int).collect()));
}
