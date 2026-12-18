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
        ("zip([])", Arity),
        ("concat()", Arity),
        ("zip([],1)", Type),
        ("concat([],1)", Type),
        ("take(1,2)", Type),
        ("drop([],1.0)", Type),
        ("nth(1,2)", Type),
        ("replace_nth([],0,1)", Bounds),
        ("grouped(null,1)", Type),
        ("partition([1],x=>@x)", Type),
        ("take_while([1],x=>null)", Type),
        ("filter_index([], (x,y)=>true)", Arity),
        ("flat_map([],1)", Type),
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

#[test]
fn sequence_transforms() {
    for (source, expected) in [
        ("nth([3],0)", Int(3)),
        ("nth([],0)", Null),
        ("[1] as @a; nth(@a,1)", Null),
        ("nth([1],-1)", Null),
        (
            "[1] as @a; [replace_nth(@a,0,2),@a]",
            List(vec![List(vec![Int(2)]), List(vec![Int(1)])]),
        ),
        ("take([1],-1)", List(vec![])),
        ("drop([1],9223372036854775807)", List(vec![])),
        ("take('中😀a',2)", Text("中😀".into())),
        ("drop('中😀a',2)", Text("a".into())),
        ("is_empty([])", Bool(true)),
        ("is_empty(' ')", Bool(false)),
        ("concat('中','a')", Text("中a".into())),
        ("concat([1],[],[2])", List(vec![Int(1), Int(2)])),
        (
            "flatten([1,[],[[2]]])",
            List(vec![Int(1), List(vec![Int(2)])]),
        ),
        (
            "zip([1,2],[3],[4])",
            List(vec![List(vec![Int(1), Int(3), Int(4)])]),
        ),
        ("zip([], [1])", List(vec![])),
        (
            "grouped([1,2,3],2)",
            List(vec![List(vec![Int(1), Int(2)]), List(vec![Int(3)])]),
        ),
        ("grouped([1],0)", List(vec![List(vec![Int(1)])])),
        (
            "partition([2,1,3],x=>@x>1)",
            List(vec![List(vec![Int(2), Int(3)]), List(vec![Int(1)])]),
        ),
        (
            "partition([],x=>true)",
            List(vec![List(vec![]), List(vec![])]),
        ),
        (
            "[1,0,2] | take_while(x=>if(@x==2,1/0,true) and @x>0)",
            List(vec![Int(1)]),
        ),
        (
            "1 as @n; filter_index([2,1,3],x=>@x>@n)",
            List(vec![Int(0), Int(2)]),
        ),
        (
            "flat_map([1,2],x=>if(@x==1,@x,[@x,@x]))",
            List(vec![Int(1), Int(2), Int(2)]),
        ),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(expected.clone()), "{source}");
        }
    }
}
