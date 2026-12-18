use helix_expr::{
    Error,
    Kind::*,
    Number::{self, *},
    parse,
};

fn run(src: &str) -> Result<Number, Error> {
    parse(src)?.bind(&[])?.eval(&[])
}

#[test]
fn arithmetic() {
    for (src, want) in [
        ("1 + 2 * 3", Int(7)),
        ("(1 + 2) * 3", Int(9)),
        ("10-3-2", Int(5)),
        ("- -3 + +1", Int(4)),
        ("10/3*3", Float(10.0)),
        ("4/2", Float(2.0)),
        ("12 / 3 / 2", Float(2.0)),
        ("1 + 2.5", Float(3.5)),
        ("1.5e-2 * 1E+3", Float(15.0)),
        ("9007199254740993 - 9007199254740992", Int(1)),
        ("-9223372036854775808", Int(i64::MIN)),
    ] {
        assert_eq!(run(src), Ok(want), "{src}");
    }
}

#[test]
fn positions() {
    let tree = parse("@position - @start").unwrap();
    let program = tree.bind(&["position", "start"]).unwrap();
    for offset in [0, 3, 10] {
        assert_eq!(
            program.eval(&[Int(180000000 + offset), Int(180000000)]),
            Ok(Int(offset))
        );
        assert_eq!(
            program.eval(&[Float(180000000.0 + offset as f64), Float(180000000.0)]),
            Ok(Float(offset as f64))
        );
    }
    assert_eq!(
        tree.bind(&["start", "position"])
            .unwrap()
            .eval(&[Int(1), Int(4)]),
        Ok(Int(3))
    );
    assert_eq!(program.eval(&[]).unwrap_err().kind, Arity);
}

#[test]
fn diagnostics() {
    for (src, kind, span) in [
        ("1 + )", Syntax, 4..5),
        ("1 +", Syntax, 3..3),
        ("1 2", Syntax, 2..3),
        ("@x + @missing", UnknownName, 5..13),
        ("9223372036854775807 + 1", Overflow, 20..21),
        ("-(-9223372036854775808)", Overflow, 0..1),
        ("9223372036854775808", Overflow, 0..19),
        ("1e309", NonFinite, 0..5),
        ("1e308 * 1e308", NonFinite, 6..7),
        ("@x / 0", DivisionByZero, 3..4),
        ("@半径 / -0.0", DivisionByZero, 8..9),
        ("1/0 + 2/0", DivisionByZero, 1..2),
    ] {
        let error = parse(src)
            .and_then(|tree| tree.bind(&["x", "半径"]))
            .and_then(|p| p.eval(&[Int(1), Int(2)]))
            .unwrap_err();
        assert_eq!(error, Error { kind, span }, "{src}");
    }
    for src in [
        "", "()", "1e", "1.", "1..2", "1***2", "(2", "2)", "$x", "2x", "1 + * 2",
        "1e--2",
    ] {
        assert_eq!(run(src).unwrap_err().kind, Syntax, "{src}");
    }
    let p = parse("@note").unwrap().bind(&["note"]).unwrap();
    assert_eq!(p.eval(&[Float(f64::NAN)]).unwrap_err().kind, NonFinite);
}

#[test]
fn long_expression() {
    assert_eq!(
        run(&format!("{}1{}", "(".repeat(10000), ")".repeat(10000))),
        Ok(Int(1))
    );
}
