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
        (
            "split('中😀','')",
            List(vec![Text("中".into()), Text("😀".into())]),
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
        ("type()", Arity),
        ("is_numeric(1,2)", Arity),
        ("starts_with(1,2)", Type),
        ("ends_with(1,2)", Type),
        ("wordcount([])", Type),
        ("char_len([])", Type),
        ("substr('abc')", Arity),
        ("substr('abc',1,2,3)", Arity),
        ("substr('abc',NaN)", Domain),
        ("substr('abc',1,-Inf)", Domain),
        ("substr('abc',1e30)", Overflow),
        ("substr('abc','1')", Type),
        ("substr('abc',1,false)", Type),
        ("truncate('中',-1)", Bounds),
        ("truncate(1,2)", Type),
        ("truncate('a',2,1)", Type),
        ("truncate('a',2,'',1)", Arity),
        ("replace(1,2,3)", Type),
        (
            "replace(join(range(1000),''),'',join(range(1000),''))",
            Limit,
        ),
        ("concat()", Arity),
        ("zip([],1)", Type),
        ("concat([],1)", Type),
        ("nth(1,2)", Type),
        ("replace_nth([],0,1)", Bounds),
        ("filter_index([], (x,y)=>true)", Arity),
        ("flat_map([],1)", Type),
        ("range(1,2,3,4)", Arity),
        ("range(1,2,0)", Domain),
        ("range(9223372036854775807)", Limit),
        ("join(range(100000),'0123456789')", Limit),
        ("join([null,[]],',')", Type),
        ("split(1,'')", Type),
        ("split(1,2)", Type),
        ("join(1,2)", Type),
        ("reverse('ab')", Type),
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
        ("nth([1],-1)", Int(1)),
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
        ("grouped([1],1)", List(vec![List(vec![Int(1)])])),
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

#[test]
fn membership_and_text() {
    for (source, expected) in [
        (
            "unique([1,1.0,'1',true,null,null,1])",
            List(vec![Int(1), Text("1".into()), Bool(true), Null]),
        ),
        ("unique([0.0,-0.0,0])", List(vec![Float(0.0)])),
        (
            "unique([9007199254740993,9007199254740992.0]) | len()",
            Int(2),
        ),
        ("unique([[['x',[1]]],[['x',[1.0]]]]) | len()", Int(1)),
        ("contains([1],'1')", Bool(false)),
        ("contains([[1]],[1.0])", Bool(true)),
        ("contains([],null)", Bool(false)),
        ("contains('中文','文')", Bool(true)),
        ("starts_with('中文','中')", Bool(true)),
        ("ends_with('中文','中')", Bool(false)),
        ("char_len('中😀')", Int(2)),
        ("wordcount(' a　中  b ')", Int(3)),
        ("substr('中',-1,1)", Text("中".into())),
        ("substr('a',0,-1)", Text("".into())),
        ("substr('abc',1.9,1.9)", Text("b".into())),
        ("substr('abc',-4,2)", Text("a".into())),
        ("substr('abc',-5,2)", Text("".into())),
        ("substr('abc',1,0)", Text("".into())),
        ("substr('abc',2,-2)", Text("".into())),
        ("substr('abc',0,-9223372036854775808)", Text("".into())),
        ("substr('abc',-9223372036854775808,1)", Text("".into())),
        ("substr('abc',9223372036854775807,1)", Text("".into())),
        ("substr('a中😀b',-3.9,-1.9)", Text("中😀".into())),
        ("'abcdef'.substr(-3)", Text("def".into())),
        ("'abcdef' | substr(_,1,-2)", Text("bcd".into())),
        ("substr('a中😀b',1,2)", Text("中😀".into())),
        ("substr('abc',1,9223372036854775807)", Text("bc".into())),
        ("substr('abc',5,2)", Text("".into())),
        ("truncate('hello world',5)", Text("he...".into())),
        ("truncate('中文😀',2,'…')", Text("中…".into())),
        ("truncate('abc',2)", Text("...".into())),
        ("truncate('abc',3)", Text("abc".into())),
        ("replace('中😀','','-')", Text("-中-😀-".into())),
        ("replace('aaa','aa','x')", Text("xa".into())),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(expected.clone()), "{source}");
        }
    }
}

#[test]
fn inspect_types_without_coercion() {
    for (source, expected) in [
        (
            "map([null,true,1,1.0,'1',[],[['x',1]]],x=>type(@x))",
            List(
                ["null", "bool", "int", "float", "string", "list", "list"]
                    .map(|s| Text(s.into()))
                    .to_vec(),
            ),
        ),
        (
            "[is_list([['x',1]]),is_null(null),is_bool(true),is_int(1),is_float(1.0),is_string('001'),is_list([]),is_numeric(1),is_numeric(1.0)]",
            List(vec![Bool(true); 9]),
        ),
        (
            "[is_null(''),is_bool(1),is_int(1.0),is_float(1),is_string(1),is_list(null),is_numeric('001'),is_numeric(false)]",
            List(vec![Bool(false); 8]),
        ),
    ] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(expected.clone()), "{source}");
        }
    }
}

#[test]
fn text_ordering_requires_word_operators() {
    for (op, word, expected) in [
        ("<", "lt", true),
        ("<=", "le", true),
        (">", "gt", false),
        (">=", "ge", false),
    ] {
        let source = format!("'10' {op} '2'");
        let p = parse(&source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            let error = q.eval(&[]).unwrap_err();
            assert_eq!((error.kind, error.span), (Type, 5..5 + op.len()));
        }
        let source = format!("@左 {word} @右");
        let p = parse(&source).unwrap().bind(&["左", "右"]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(
                q.eval(&[Text("10".into()), Text("2".into())]),
                Ok(Bool(expected))
            );
            assert_eq!(
                q.eval(&[Text("中".into()), Text("中".into())]),
                Ok(Bool(op.ends_with('=')))
            );
        }
    }
}

#[test]
fn null_in_text_output() {
    for (src, want) in [
        ("concat('a',null)", "a"),
        ("concat(null,null)", ""),
        ("concat('a','null')", "anull"),
        ("concat('a',null,'b')", "ab"),
        ("concat(null,'x')", "x"),
        ("join([1,null,3],',')", "1,,3"),
        ("join([1,'null',3],',')", "1,null,3"),
        ("join([null,null],',')", ","),
        ("join([null],',')", ""),
        ("join([null,0,false,null],'|')", "|0|false|"),
        ("fmt('%()',null)", ""),
        ("fmt('[%(:>3)]',null)", "[   ]"),
        ("fmt('%(2)%[1]%{2}',null,'a')", "aa"),
        ("type(null)", "null"),
        ("type('null')", "string"),
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Text(want.into())), "{src}");
        }
    }
    let p=parse("[@x,type(@x),@x=='',@x=='null',is_null(@x),concat('a',@x),join([1,@x,3],','),fmt('%()',@x),concat(@x,'b'),join(@x,',')]").unwrap().bind(&["x"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[Null]),
            Ok(List(vec![
                Null,
                Text("null".into()),
                Bool(false),
                Bool(false),
                Bool(true),
                Text("a".into()),
                Text("1,,3".into()),
                Text("".into()),
                Text("b".into()),
                Null
            ]))
        );
    }
}
