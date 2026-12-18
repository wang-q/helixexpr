use helix_expr::{Kind::*, Value::*, parse};

#[test]
fn sequences_and_text() {
    for (source, expected) in [
        ("range(3)", List(vec![Int(0), Int(1), Int(2)])),
        ("range(3,1)", List(vec![])),
        ("range(4,-1,-2)", List(vec![Int(4), Int(2), Int(0)])),
        (
            "range(9223372036854775806,9223372036854775807,2)",
            List(vec![Int(i64::MAX - 1)]),
        ),
        ("range(1,5) | reverse() | join(',')", Text("4,3,2,1".into())),
        (
            "' aß中 ' | trim() | upper() | lower()",
            Text("ass中".into()),
        ),
        (
            "split('中😀','') | reverse() | join('')",
            Text("😀中".into()),
        ),
        (
            "split('a,,b,',',')",
            List(vec![
                Text("a".into()),
                Text("".into()),
                Text("b".into()),
                Text("".into()),
            ]),
        ),
        ("split('','')", List(vec![])),
        (
            "map(range(1,4),n=>@n**2)",
            List(vec![Int(1), Int(4), Int(9)]),
        ),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(expected.clone()), "{source}");
        }
    }
}

#[test]
fn invalid_sequences() {
    for (s, kind) in [
        ("range()", Arity),
        ("range(1,2,3,4)", Arity),
        ("range(1,2,0)", Domain),
        ("range(1.0)", Type),
        ("range(9223372036854775807)", Limit),
        ("join(range(100000),'0123456789')", Limit),
        ("join([null],',')", Type),
        ("split(1,'')", Type),
        ("split(1,2)", Type),
        ("join(1,2)", Type),
        ("reverse('ab')", Type),
        ("trim(null)", Type),
    ] {
        let e = parse(s)
            .and_then(|t| t.bind(&[]))
            .and_then(|p| {
                let result = p.eval(&[]);
                assert_eq!(result, p.optimized().eval(&[]));
                result
            })
            .unwrap_err();
        assert_eq!(e.kind, kind, "{s}");
        assert_eq!(e.span, 0..s.find('(').unwrap());
    }
}
