use helixexpr::{
    Error, Kind, ReferenceKind::*, Session, Value, parse, parse_with_registry, standard,
};

#[test]
fn external_references_preserve_spelling_and_lookup_mode() {
    let source = r#"[@0,@2,@__file,@__index,@"__index",@__sum]"#;
    let expr = parse(source).unwrap();
    let refs = expr.references();
    let expected = [
        (Row, "@0", 1..3),
        (Column(2), "@2", 4..6),
        (Name("__file"), "@__file", 7..14),
        (Name("__index"), "@__index", 15..23),
        (QuotedColumn("__index"), r#"@"__index""#, 24..34),
        (Name("__sum"), "@__sum", 35..41),
    ];
    assert_eq!(refs.len(), expected.len());
    for (r, (kind, spelling, span)) in refs.iter().zip(expected) {
        assert_eq!((r.kind, r.spelling, &r.span), (kind, spelling, &span));
        assert_eq!(&source[r.span.clone()], spelling);
    }
    let names = ["__index", "__file", "__sum"];
    assert_eq!(
        expr.bind_row(&names, &[]).unwrap().input_indices(),
        &[0, 1, 2, 3]
    );
    let err = Session::new(&expr, &names, &[]).err().unwrap();
    assert_eq!(
        err,
        Error {
            kind: Kind::UnknownName,
            span: 35..41
        }
    );
}

#[test]
fn scope_is_resolved_before_reporting_dependencies() {
    let source = r#"@'unit cost' as @price; (x => @x+@price+@tax) as @f;
        map(@items, @f); 1 as @__s; if(true,1 as @__inner,0);
        fmt("%(@__s) %(@id)",print(@convert(@id)))"#;
    let expr = parse_with_registry(source, standard::arity).unwrap();
    let refs = expr.references();
    assert_eq!(refs[0].spelling, "@'unit cost'");
    assert_eq!(
        refs.iter().map(|r| r.kind).collect::<Vec<_>>(),
        [
            Name("unit cost"),
            Name("tax"),
            Name("items"),
            SessionTarget("__s"),
            Name("id"),
            HostCall("print"),
            Name("convert"),
            Name("id")
        ]
    );
}

#[test]
fn source_order_and_binding_order_can_differ() {
    let expr = parse(r#"fmt("中\n%(@甲)",@乙)"#).unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 2);
    assert_eq!((refs[0].spelling, &refs[0].span), ("@甲", &(12..16)));
    assert_eq!((refs[1].spelling, &refs[1].span), ("@乙", &(19..23)));
    assert_eq!(
        expr.bind(&[]).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span: 19..23
        }
    );
}

#[test]
fn literal_pattern_warnings_preserve_source_order_and_spans() {
    let source = r#"["".regex_match("["), "x" | regex_extract("("), regex_replace("x","[",""), regex_match("","ok")]"#;
    let expr = parse(source).unwrap();
    let warnings = [16..19, 42..45, 66..69].map(|span| Error {
        kind: Kind::Domain,
        span,
    });
    assert_eq!(expr.regex_warnings(), warnings);
    for p in [expr.bind(&[]).unwrap(), expr.bind(&[]).unwrap().optimized()] {
        assert_eq!(
            p.eval(&[]),
            Err(Error {
                kind: Kind::Domain,
                span: 4..15
            })
        );
    }
}

#[test]
fn inspection_leaves_invalid_patterns_lazy() {
    let expr = parse(r#"if(true,1,regex_match("x","["))"#).unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [Error {
            kind: Kind::Domain,
            span: 26..29
        }]
    );
    let p = expr.bind(&[]).unwrap();
    assert_eq!(p.eval(&[]), Ok(Value::Int(1)));
    assert_eq!(p.optimized().eval(&[]), Ok(Value::Int(1)));
}

#[test]
fn oversized_literal_pattern_warns_about_the_limit() {
    let expr = parse(r#"regex_match("x","a{1000000}")"#).unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [Error {
            kind: Kind::Limit,
            span: 16..28
        }]
    );
}

#[test]
fn inspect_only_builtin_calls_with_literal_patterns() {
    let source = r#"regex_match("x","["); regex_extract("x",concat("[","")); regex_replace("x",@pattern,"")"#;
    let expr =
        parse_with_registry(source, |name| (name == "regex_match").then_some(2..=2))
            .unwrap();
    assert!(expr.regex_warnings().is_empty());
    let refs = expr.references();
    assert_eq!(refs[0].kind, HostCall("regex_match"));
    assert_eq!(refs[1].kind, Name("pattern"));
}
