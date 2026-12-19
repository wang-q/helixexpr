use helix_expr::{Kind::*, Value::*, parse};

#[test]
fn floating_results() {
    const INF: f64 = f64::INFINITY;
    const NAN: f64 = f64::NAN;
    const NEG: f64 = f64::NEG_INFINITY;
    for (src, expected) in [
        ("1e309", INF),
        ("1e308 * 1e308", INF),
        ("max('NaN',1)", NAN),
        ("pow(0,-1)", INF),
        ("float('NaN')", NAN),
        ("Inf", INF),
        ("-Inf", NEG),
        ("NaN", NAN),
        ("1/0", INF),
        ("-1/0", NEG),
        ("1/-0.0", NEG),
        ("0/0", NAN),
        ("1%0", NAN),
        ("0%0", NAN),
        ("1%(-0.0)", NAN),
        ("5.0%2", 1.0),
        ("1.0%0", NAN),
        ("0 ** -1", INF),
        ("(-1)**0.5", NAN),
        ("pow(-1,0.5)", NAN),
        ("sqrt(-1)", NAN),
        ("ln(0)", NEG),
        ("log10(0)", NEG),
        ("ln(-1)", NAN),
        ("exp(1000)", INF),
        ("sin(Inf)", NAN),
        ("exp(-Inf)", 0.),
        ("Inf-Inf", NAN),
        ("0*Inf", NAN),
        ("1/Inf", 0.),
        ("float('iNfiNity')", INF),
        ("float('-inf')", NEG),
        ("float('nan')", NAN),
        ("sum([1,Inf,3])", INF),
        ("sum([1e308,1e308])", INF),
        ("mean([1e308,1e308])", 1e308),
        ("mean([1e308,1e308,-1e308,-1e308])", 0.),
        ("mean([1e308,1e308,-Inf])", NEG),
        ("mean([-Inf,2])", NEG),
        ("sum([Inf,-Inf])", NAN),
        ("mean([1,NaN])", NAN),
        ("max(1,Inf)", INF),
        ("min(-Inf,1)", NEG),
        ("min(1,NaN,2)", NAN),
        ("max(NaN,1)", NAN),
        ("min([NaN,1])", NAN),
        ("max([1,NaN])", NAN),
        ("[1,NaN,Inf,2]|filter(x=>is_finite(@x))|mean()", 1.5),
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            let Ok(Float(x)) = q.eval(&[]) else {
                panic!("{src}")
            };
            assert!(
                x == expected || x.is_nan() && expected.is_nan(),
                "{src}: {x}"
            );
        }
    }
}

#[test]
fn comparisons_and_sorting() {
    for src in [
        "NaN != NaN",
        "not (NaN == 0)",
        "not (NaN == NaN)",
        "not (NaN <= Inf)",
        "not (0 < NaN)",
        "not (NaN > 1)",
        "not (NaN >= NaN)",
        "Inf == Inf",
        "-Inf < 0",
        "[NaN] != [NaN]",
        "[['a',NaN]] != [['a',NaN]]",
        "contains([NaN],NaN)",
        "len(unique([NaN,NaN,0]))==2",
        "contains([[['a',[NaN,1]]]],[['a',[0/0,1.0]]])",
        "not contains([NaN],null)",
        "not contains([NaN],'NaN')",
        "len(unique([[['a',[NaN,1]]],[['a',[0/0,1.0]]]]))==1",
        "len(unique([null,NaN,null,NaN]))==2",
        "is_float(first(unique([1.0,1])))",
        "len(unique([0,-0.0,false,'0']))==3",
        "len(unique([9007199254740993,9007199254740992.0]))==2",
        "not contains([9007199254740993],9007199254740992.0)",
        "[['a',[1]]]==[['a',[1.0]]]",
        "is_numeric(NaN)",
        "is_float(Inf)",
        "is_inf(-Inf)",
        "not is_null(NaN)",
        "not is_finite('1')",
        "not is_nan(null)",
        "not is_inf(x=>@x)",
        "is_nan(last(sort([NaN,1,Inf])))",
        "sort_by([1,2,3],x=>if(@x==2,1,NaN))==[2,1,3]",
        "first(sort([NaN,Inf,-Inf,0])) == -Inf",
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Bool(true)), "{src}");
        }
    }
}

#[test]
fn nonfinite_fields_and_diagnostics() {
    let p = parse("fmt('%() %(:.2) %()',@1,@2,@3)")
        .unwrap()
        .bind_row(&["", "", ""], &[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval_row(&["Infinity", "-inf", "nan"]),
            Ok(Text("Inf -Inf NaN".into()))
        );
    }
    for (src, k) in [
        ("range(Inf)", Domain),
        ("nth([1],NaN)", Domain),
        ("int(NaN)", Domain),
        ("int(-Inf)", Overflow),
        ("int(Inf)", Overflow),
        ("sqrt('abc')", Type),
        ("sum([NaN,'x'])", Type),
    ] {
        let p = parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            let e = q.eval(&[]).unwrap_err();
            assert_eq!((e.kind, e.span), (k, 0..src.find('(').unwrap()), "{src}");
        }
    }
}

#[test]
fn distinct_nan_payloads_match_only_in_collections() {
    let p = parse("[@x==@y,contains([@x],@y),len(unique([@x,@y]))]")
        .unwrap()
        .bind(&["x", "y"])
        .unwrap();
    let args = [
        Float(f64::from_bits(0x7ff8000000000001)),
        Float(f64::from_bits(0xfff8000000000002)),
    ];
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&args),
            Ok(List(vec![Bool(false), Bool(true), Int(1)]))
        );
    }
}
