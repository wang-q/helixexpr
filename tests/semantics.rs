use helix_expr::{
    Error,
    Kind::*,
    Value::{self, *},
    parse,
};

fn both(s: &str) -> Result<Value, Error> {
    let p = parse(s)?.bind(&[])?;
    let r = p.eval(&[]);
    assert_eq!(r, p.optimized().eval(&[]), "{s}");
    r
}

// Perl t/op/cond.t exercises both literal and runtime conditions.
#[test]
fn branches() {
    for s in [
        "not 2 == 1",
        "not not true",
        "true or false and false",
        "true or 1%false > 0",
        "5 == 5.0",
        "9007199254740993 > 9007199254740992.0",
        "9223372036854775807 < 9223372036854775808.0",
        "-1 > -1.5",
        "3 != 4",
        "2 <= 2 and 3 >= 2",
    ] {
        assert_eq!(both(s), Ok(Bool(true)), "{s}");
    }
    assert_eq!(both("false and (9223372036854775807 + 1)"), Ok(Bool(false)));
    assert_eq!(both("if(true, 7, 1 % false)"), Ok(Int(7)));
    let p = parse("if(@flag, 7, 1 % false)")
        .unwrap()
        .bind(&["flag"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        for flag in [true, false, true] {
            assert_eq!(
                program.eval(&[Bool(flag)]),
                if flag {
                    Ok(Int(7))
                } else {
                    Err(Error {
                        kind: Type,
                        span: 15..16,
                    })
                }
            );
        }
    }
    assert_eq!(
        both("if(true, 7, @missing)"),
        Err(Error {
            kind: UnknownName,
            span: 12..20
        })
    );
}

#[test]
fn names_and_errors() {
    assert_eq!(
        both("2 as @notice; @notice+1 as @truex; max(abs(-3),min(5,@truex))"),
        Ok(Int(3))
    );
    for (src, k) in [
        ("1 < 2 == true", Syntax),
        ("1 < 2 < 3", Syntax),
        ("abs()", Arity),
        ("if(true,1)", Arity),
        ("@x as @x; @x", UnknownName),
        ("let x=1; @x", Syntax),
        ("int(NaN)", Domain),
    ] {
        assert_eq!(both(src).unwrap_err().kind, k, "{src}");
    }
}

#[test]
fn collections() {
    assert_eq!(
        both(
            "180000000 as @start; [180000000,180000003,180000010] as @positions; @positions | map(p => @p - @start)"
        ),
        Ok(List(vec![Int(0), Int(3), Int(10)]))
    );
    assert_eq!(
        both("[1,2,3] | map(x => @x*@x) | filter(x => @x>1)"),
        Ok(List(vec![Int(4), Int(9)]))
    );
    assert_eq!(
        both("map([1,2], x => map([3], y => @x+@y))"),
        Ok(List(vec![List(vec![Int(4)]), List(vec![Int(5)])]))
    );
    assert_eq!(both("7 as @x; item(map([2], x => @x),0)+@x"), Ok(Int(9)));
    assert_eq!(both("map([],x=>1%false)"), Ok(List(vec![])));
    assert_eq!(both("item(sort([3,1,2]),0)"), Ok(Int(1)));
    assert_eq!(both("count([1,2])"), Ok(Int(2)));
    assert_eq!(both("len(\"中文\")"), Ok(Int(2)));
    assert_eq!(both("item([\"001\"],0)"), Ok(Text("001".into())));
    assert_eq!(both("item([],0)").unwrap_err().kind, Bounds);
}

#[test]
fn limits_and_boundaries() {
    assert_eq!(both("5 == 5.0"), Ok(Bool(true)));
    assert_eq!(both("-3 == -3.0"), Ok(Bool(true)));
    assert_eq!(both("sin_deg(90)"), Ok(Float(1.0)));
    assert_eq!(both("first([])"), Ok(Null));
    assert_eq!(both("last([1,2])"), Ok(Int(2)));
    assert_eq!(
        both("sort([2,1.0,1])"),
        Ok(List(vec![Float(1.), Int(1), Int(2)]))
    );
    assert_eq!(
        both("map([2], x=>@x+1) as @y; 4 as @v; map(@y,z=>@z+@v)"),
        Ok(List(vec![Int(7)]))
    );
    assert_eq!(
        both(&format!("{}1", "-".repeat(150))).unwrap_err().kind,
        Limit
    );
    let p = parse("item(@values,0)").unwrap().bind(&["values"]).unwrap();
    assert_eq!(
        p.eval(&[List(vec![Float(f64::INFINITY)])]),
        Ok(Float(f64::INFINITY))
    );
}

// Compare with the two-row tva file cases in design/22-expressions.md.
#[test]
fn null_is_distinct_from_zero_and_empty_text() {
    assert_eq!(both("null == null"), Ok(Bool(true)));
    assert_eq!(both("first([]) == null"), Ok(Bool(true)));
    for expr in [
        "null == 0",
        "null == ''",
        "true == 1",
        "[9007199254740993] == [9007199254740992.0]",
    ] {
        assert_eq!(both(expr), Ok(Bool(false)), "{expr}");
    }
    assert_eq!(both("null + 1").unwrap_err().kind, Type);
    assert_eq!(
        both("map([null,1,''],x=>@x==null)"),
        Ok(List(vec![Bool(true), Bool(false), Bool(false)]))
    );
    assert_eq!(both("[[['a',[1.0]]]] == [[['a',[1]]]]"), Ok(Bool(true)));
    assert_eq!(
        both("(x=>1%false) as @f; [type(@f),is_list(@f)]"),
        Ok(List(vec![Text("lambda".into()), Bool(false)]))
    );
}

#[test]
fn table_conditions_short_circuit_at_runtime() {
    let p = parse("if(@x,1,1%false)").unwrap().bind(&["x"]).unwrap();
    for q in [&p, &p.optimized()] {
        for x in [
            Float(f64::MIN_POSITIVE),
            Text("0".into()),
            List(vec![Null]),
            List(vec![List(vec![Text("x".into()), Null])]),
        ] {
            assert_eq!(q.eval(&[x]), Ok(Int(1)));
        }
        for x in [Null, Float(-0.0), Int(0), Text(String::new()), List(vec![])] {
            assert_eq!(
                q.eval(&[x]),
                Err(Error {
                    kind: Type,
                    span: 9..10
                })
            );
        }
    }
}
