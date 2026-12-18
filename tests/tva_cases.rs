// Adapted from tva 5cd509f, src/libs/expr/{functions/{numeric,string},mod}.rs.
// A trailing tva comment preserves the old expectation where behavior differs.
use helix_expr::{
    Kind::{self, *},
    Value::{self, *},
    parse,
};

#[track_caller]
fn check(source: &str, expected: Result<Value, Kind>) {
    let program = match parse(source).and_then(|p| p.bind(&[])) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(source, "concat()");
            assert_eq!(e.span, 0..6);
            assert_eq!(Err(e.kind), expected);
            return;
        }
    };
    let actual = program.eval(&[]);
    assert_eq!(actual, program.optimized().eval(&[]), "{source}");
    let result = actual.map_err(|e| e.kind);
    if let (Ok(Float(a)), Ok(Float(b))) = (&result, &expected) {
        assert!((a - b).abs() < 1e-10, "{source}: {a} vs {b}");
    } else {
        assert_eq!(result, expected, "{source}");
    }
}

#[test]
#[allow(clippy::approx_constant)] // Preserve tva decimal fixtures.
fn numeric() {
    check("abs(-5)", Ok(Int(5)));
    check("abs(5)", Ok(Int(5)));
    check("abs(0)", Ok(Int(0)));
    check("abs(-3.5)", Ok(Float(3.5)));
    check("abs(3.14)", Ok(Float(3.14)));
    check("abs(0.0)", Ok(Float(0.0)));
    check("abs(null)", Err(Type)); // tva: Ok(Null)
    check("abs(true)", Err(Type)); // tva: Ok(Int(1))
    check("abs(false)", Err(Type)); // tva: Ok(Int(0))
    check("round(3.7)", Ok(Int(4)));
    check("round(3.2)", Ok(Int(3)));
    check("round(5.0)", Ok(Int(5)));
    check("round(2.5)", Ok(Int(3)));
    check("round(3.5)", Ok(Int(4)));
    check("round(-2.3)", Ok(Int(-2)));
    check("round(-2.7)", Ok(Int(-3)));
    check("round(5)", Ok(Int(5)));
    check("round(null)", Ok(Null));
    check("round(true)", Ok(Int(1)));
    check("round(false)", Ok(Int(0)));
    check("min(3, 1, 2)", Ok(Int(1)));
    check("min(3.5, 1.2, 2.8)", Ok(Float(1.2)));
    check("min(42)", Ok(Int(42)));
    check("min(null)", Err(Type)); // tva: Ok(Null)
    check("min(null, null)", Err(Type)); // tva: Ok(Null)
    check("min(true, false)", Err(Type)); // tva: Ok(Int(0))
    check("min(\"10\", \"5\")", Ok(Text("10".into()))); // tva: Ok(Int(5))
    check("min(3, 1.5, \"2\")", Err(Type)); // tva: Ok(Float(1.5))
    check("max(3, 5, 2)", Ok(Int(5)));
    check("max(3.5, 5.2, 2.8)", Ok(Float(5.2)));
    check("max(42)", Ok(Int(42)));
    check("max(null)", Err(Type)); // tva: Ok(Null)
    check("max(null, null)", Err(Type)); // tva: Ok(Null)
    check("max(true, false)", Err(Type)); // tva: Ok(Int(1))
    check("max(\"10\", \"5\")", Ok(Text("5".into()))); // tva: Ok(Int(10))
    check("int(3.7)", Ok(Int(3)));
    check("int(-3.7)", Ok(Int(-3)));
    check("int(42)", Ok(Int(42)));
    check("int(null)", Ok(Null));
    check("int(true)", Ok(Int(1)));
    check("int(false)", Ok(Int(0)));
    check("float(42)", Ok(Float(42.0)));
    check("float(-42)", Ok(Float(-42.0)));
    check("float(null)", Ok(Null));
    check("float(true)", Ok(Float(1.0)));
    check("float(false)", Ok(Float(0.0)));
    check("ceil(3.2)", Ok(Int(4)));
    check("ceil(-3.7)", Ok(Int(-3)));
    check("ceil(-3.2)", Ok(Int(-3)));
    check("ceil(-3.8)", Ok(Int(-3)));
    check("ceil(5)", Ok(Int(5)));
    check("ceil(null)", Ok(Null));
    check("ceil(true)", Ok(Int(1)));
    check("ceil(false)", Ok(Int(0)));
    check("floor(3.7)", Ok(Int(3)));
    check("floor(-3.2)", Ok(Int(-4)));
    check("floor(5)", Ok(Int(5)));
    check("floor(null)", Ok(Null));
    check("floor(true)", Ok(Int(1)));
    check("floor(false)", Ok(Int(0)));
    check("sqrt(16.0)", Ok(Float(4.0)));
    check("sqrt(9)", Ok(Float(3.0)));
    check("sqrt(16)", Ok(Float(4.0)));
    check("sqrt(0.0)", Ok(Float(0.0)));
    check("sqrt(1.0)", Ok(Float(1.0)));
    check("sqrt(true)", Err(Type)); // tva: Ok(Float(1.0))
    check("sqrt(false)", Err(Type)); // tva: Ok(Float(0.0))
    check("sqrt(null)", Err(Type)); // tva: Ok(Null)
    check("sqrt(-4.0)", Err(Domain));
    check("pow(2.0, 3.0)", Ok(Float(8.0)));
    check("pow(2, 10)", Ok(Float(1024.0)));
    check("pow(5, 0)", Ok(Float(1.0)));
    check("pow(0, 5)", Ok(Float(0.0)));
    check("pow(2, -1)", Ok(Float(0.5)));
    check("pow(null, 2)", Err(Type)); // tva: Ok(Null)
    check("pow(2, null)", Err(Type)); // tva: Ok(Null)
    check("sin(0.0)", Ok(Float(0.0)));
    check("sin(3.141592653589793 / 2.0)", Ok(Float(1.0)));
    check("sin(null)", Err(Type)); // tva: Ok(Null)
    check("cos(0.0)", Ok(Float(1.0)));
    check("cos(3.141592653589793)", Ok(Float(-1.0)));
    check("cos(null)", Err(Type)); // tva: Ok(Null)
    check("tan(0.0)", Ok(Float(0.0)));
    check("tan(3.141592653589793 / 4.0)", Ok(Float(1.0)));
    check("tan(null)", Err(Type)); // tva: Ok(Null)
    check("ln(1.0)", Ok(Float(0.0)));
    check("ln(2.718281828459045)", Ok(Float(1.0)));
    check("ln(null)", Err(Type)); // tva: Ok(Null)
    check("ln(true)", Err(Type)); // tva: Ok(Float(0.0))
    check("log10(1.0)", Ok(Float(0.0)));
    check("log10(10.0)", Ok(Float(1.0)));
    check("log10(100.0)", Ok(Float(2.0)));
    check("log10(null)", Err(Type)); // tva: Ok(Null)
    check("log10(true)", Err(Type)); // tva: Ok(Float(0.0))
    check("exp(0.0)", Ok(Float(1.0)));
    check("exp(1.0)", Ok(Float(2.718281828459045)));
    check("exp(null)", Err(Type)); // tva: Ok(Null)
    check("exp(true)", Err(Type)); // tva: Ok(Float(2.718281828459045))
    check("abs(\"-42\")", Err(Type)); // tva: Ok(Int(42))
    check("abs(\"-3.14\")", Err(Type)); // tva: Ok(Float(3.14))
    check("abs(\"0\")", Err(Type)); // tva: Ok(Int(0))
    check("abs(\"abc\")", Err(Type));
    check("int(\"42\")", Ok(Int(42)));
    check("int(\"3.14\")", Ok(Int(3)));
    check("int(\"-42\")", Ok(Int(-42)));
    check("int(\"abc\")", Err(Type));
    check("float(\"3.14\")", Ok(Float(3.14)));
    check("float(\"-3.14\")", Ok(Float(-3.14)));
    check("float(\"abc\")", Err(Type));
    check("ceil(\"3.2\")", Err(Type)); // tva: Ok(Int(4))
    check("ceil(\"abc\")", Err(Type));
    check("floor(\"3.7\")", Err(Type)); // tva: Ok(Int(3))
    check("floor(\"abc\")", Err(Type));
    check("sqrt(\"16\")", Err(Type)); // tva: Ok(Float(4.0))
    check("sqrt(\"abc\")", Err(Type));
    check("round(\"3.7\")", Err(Type)); // tva: Ok(Int(4))
    check("round(\"3.2\")", Err(Type)); // tva: Ok(Int(3))
    check("round(\"abc\")", Err(Type));
}

#[test]
fn strings() {
    check("trim(null)", Err(Type)); // tva: Ok(Null)
    check("upper(null)", Err(Type)); // tva: Ok(Null)
    check("lower(null)", Err(Type)); // tva: Ok(Null)
    check("trim(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("trim(true)", Err(Type)); // tva: Ok(Text("true".into()))
    check("upper(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("lower(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("contains(\"hello world\", \"foo\")", Ok(Bool(false)));
    check("starts_with(\"hello\", \"lo\")", Ok(Bool(false)));
    check("ends_with(\"hello\", \"he\")", Ok(Bool(false)));
    check("wordcount(\"hello\")", Ok(Int(1)));
    check("char_len(\"\")", Ok(Int(0)));
    check("trim(\"  hello  \")", Ok(Text("hello".into())));
    check("upper(\"hello\")", Ok(Text("HELLO".into())));
    check("lower(\"HELLO\")", Ok(Text("hello".into())));
    check("len(\"hello\")", Ok(Int(5)));
    check("is_empty(\"\")", Ok(Bool(true)));
    check("is_empty(\"hello\")", Ok(Bool(false)));
    check("is_empty(null)", Err(Type)); // tva: Ok(Bool(true))
    check("is_empty(123)", Err(Type)); // tva: Ok(Bool(false))
    check("is_empty(true)", Err(Type)); // tva: Ok(Bool(false))
    check("take(\"hello\", 2)", Ok(Text("he".into())));
    check("take(\"hello\", 10)", Ok(Text("hello".into())));
    check("take(\"hello\", 0)", Ok(Text("".into())));
    check("drop(\"hello\", 2)", Ok(Text("llo".into())));
    check("drop(\"hello\", 10)", Ok(Text("".into())));
    check("drop(\"hello\", 0)", Ok(Text("hello".into())));
    check(
        "concat(\"hello\", \"world\")",
        Ok(Text("helloworld".into())),
    );
    check("concat(\"a\", \"b\", \"c\")", Ok(Text("abc".into())));
    check("concat()", Err(Arity)); // tva function directly returned empty text
    check("concat(\"hello\")", Ok(Text("hello".into())));
    check("fmt(\"hello\")", Ok(Text("hello".into())));
    check(
        "fmt(\"Hello, %()!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check(
        "fmt(\"%(1) + %(2) = %(3)\", \"1\", \"2\", \"3\")",
        Ok(Text("1 + 2 = 3".into())),
    );
    check(
        "fmt(\"Hello, %[]!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check(
        "fmt(\"Hello, %{}!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check("fmt(\"100%% complete\")", Ok(Text("100% complete".into())));
    check("fmt(\"%(1:08b)\", 42)", Ok(Text("00101010".into())));
    check("fmt(\"%(1:.2)\", 3.14159)", Ok(Text("3.14".into())));
    check("fmt(\"%(1:>10)\", \"hi\")", Ok(Text("        hi".into())));
    check("fmt(\"Hello, %()!\")", Err(Arity));
    check("fmt(\"%(5)\", \"1\")", Err(Arity));
}

#[test]
#[allow(clippy::approx_constant)]
fn fold() {
    check("- 42", Ok(Int(-42)));
    check("not true", Ok(Bool(false)));
    check("10 + 5", Ok(Int(15)));
    check("10 - 3", Ok(Int(7)));
    check("6 * 7", Ok(Int(42)));
    check("20 / 4", Ok(Float(5.0))); // tva: Ok(Int(5))
    check("17 % 5", Ok(Int(2)));
    check("2 ** 10", Ok(Int(1024)));
    check("10 + 2.5", Ok(Float(12.5)));
    check("10 - 3.5", Ok(Float(6.5)));
    check("5 * 2.5", Ok(Float(12.5)));
    check("10 / 2.5", Ok(Float(4.0)));
    check("5 < 10", Ok(Bool(true)));
    check("10 >= 5", Ok(Bool(true)));
    check("5 == 5", Ok(Bool(true)));
    check("5 != 10", Ok(Bool(true)));
    check("3.14 >= 2.71", Ok(Bool(true)));
    check("3.14 == 3.14", Ok(Bool(true)));
    check("3.14 != 2.71", Ok(Bool(true)));
    check("2.71 < 3.14", Ok(Bool(true)));
    check("3.14 <= 3.14", Ok(Bool(true)));
    check("3.14 > 2.71", Ok(Bool(true)));
    check("\"test\" eq \"test\"", Ok(Bool(true)));
    check("\"a\" ne \"b\"", Ok(Bool(true)));
    check("\"a\" lt \"b\"", Ok(Bool(true)));
    check("\"a\" le \"a\"", Ok(Bool(true)));
    check("\"b\" gt \"a\"", Ok(Bool(true)));
    check("\"b\" ge \"a\"", Ok(Bool(true)));
    check("1.5 + 2.5", Ok(Float(4.0)));
    check("5.0 - 3.0", Ok(Float(2.0)));
    check("2.5 * 4.0", Ok(Float(10.0)));
    check("10.0 / 2.0", Ok(Float(5.0)));
    check("2.0 ** 3.0", Ok(Float(8.0)));
    check("10.5 - 3", Ok(Float(7.5)));
    check("2.5 * 4", Ok(Float(10.0)));
    check("10.0 / 4", Ok(Float(2.5)));
    check("true and false", Ok(Bool(false)));
    check("true and true", Ok(Bool(true)));
    check("false or true", Ok(Bool(true)));
    check("false or false", Ok(Bool(false)));
}
