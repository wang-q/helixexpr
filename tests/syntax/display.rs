use super::*;
use test_case::test_case;

#[track_caller]
pub(super) fn round_trip(tree: &Expr) -> String {
    // Keep the statements in scope when the final expression reads a binding.
    let mut source = String::new();
    for statement in tree.statements() {
        source.push_str(&statement.format());
        source.push(';');
    }
    if let Some(result) = tree.result_expr() {
        source.push_str(&result.format());
    }
    assert_eq!(&parse(&source).expect(&source), tree, "{source}");
    source
}

// As in CEL-Go's unparser tests, check the spelling as well as the tree.
// Printing every pair of parentheses would pass a round trip alone.
#[test_case("((1+2))*3", "(1 + 2) * 3"; "sum before product")]
#[test_case("1+(2*3)", "1 + 2 * 3"; "redundant product group")]
#[test_case("1-(2-3)", "1 - (2 - 3)"; "right difference")]
#[test_case("1+(2+3)", "1 + (2 + 3)"; "right sum may overflow first")]
#[test_case("2**(3**4)", "2 ** 3 ** 4"; "right power")]
#[test_case("(2**3)**4", "(2 ** 3) ** 4"; "left power")]
#[test_case("(-@x)**2", "(-@x) ** 2"; "signed base")]
#[test_case("-(@x**2)", "-@x ** 2"; "negated power")]
#[test_case("(-9223372036854775808)**0", "(-9223372036854775808) ** 0"; "minimum integer base")]
#[test_case("(-9223372036854775808):n", "(-9223372036854775808):n"; "minimum integer before field")]
#[test_case("(-9223372036854775808)(0)", "(-9223372036854775808)(0)"; "minimum integer before application")]
#[test_case("2**(-3**2)", "2 ** -3 ** 2"; "signed exponent")]
#[test_case("-(2*3)", "-(2 * 3)"; "negated product")]
#[test_case("1+(not 2)", "1 + not 2"; "prefix on the right")]
#[test_case("1+(not 2)==3", "1 + (not 2) == 3"; "outer comparison after prefix")]
#[test_case("1+2*(not 3)<4", "1 + 2 * (not 3) < 4"; "prefix several levels before comparison")]
#[test_case("-(not 1)*2", "-(not 1) * 2"; "prefix inside prefix")]
#[test_case("(not 1)==2", "(not 1) == 2"; "negated operand")]
#[test_case("not (1==2)", "not 1 == 2"; "negated comparison")]
#[test_case("not (1 and 2)", "not (1 and 2)"; "negated conjunction")]
#[test_case("(1<2) eq (3>=4)", "(1 < 2) eq (3 >= 4)"; "nested relations")]
#[test_case("1==(not (2<3))", "1 == not 2 < 3"; "new relation under not")]
#[test_case("(@x|abs())+1", "(@x | abs()) + 1"; "pipe before binary")]
#[test_case("5-(8|abs())", "5 - (8 | abs())"; "pipe on right")]
#[test_case("-(1|abs())", "-(1 | abs())"; "negated pipe")]
#[test_case("(@xs|first()):n", "(@xs | first()):n"; "field on pipe result")]
#[test_case("(@r as @x):n", "(@r as @x):n"; "field on binding")]
#[test_case("(@x+@y):n", "(@x + @y):n"; "field on sum")]
#[test_case("(@f)(2)", "(@f)(2)"; "apply differs from named call")]
#[test_case("(x=>(@x)(2))(abs(3))", "(x => (@x)(2))(abs(3))"; "applied parameter")]
#[test_case("(@fs|first())(2)", "(@fs | first())(2)"; "apply pipe result")]
#[test_case("first(@fs)(2):n", "first(@fs)(2):n"; "chained suffixes")]
#[test_case("(1 as @a) as @b", "(1 as @a) as @b"; "second binding")]
#[test_case("(1 as @a | abs()) as @b", "(1 as @a | abs()) as @b"; "second binding across pipe")]
#[test_case("(1 as @a | abs() | abs()) as @b", "(1 as @a | abs() | abs()) as @b"; "second binding across two pipes")]
#[test_case("((1|abs()) as @a)|max(_,2)", "1 | abs() as @a | max(_, 2)"; "single binding in pipe")]
#[test_case("(x=>@x+1) as @f", "(x => @x + 1) as @f"; "binding the lambda")]
#[test_case("x=>(@x+1 as @v)", "x => @x + 1 as @v"; "binding inside lambda")]
#[test_case("1+(x=>@x)|abs()", "1 + (x => @x) | abs()"; "pipe outside lambda")]
#[test_case("1|f((_)=>@_)", "1 | f((_) => @_)"; "parameter inside pipe")]
#[test_case("[1] | map(_,if(1 | abs(),(_)=>@_,(_)=>0))", "[1] | map(_, if(1 | abs(), (_) => @_, (_) => 0))"; "parameter after nested pipe")]
#[test_case("(_) => @_", "_ => @_"; "underscore outside pipe")]
#[test_case("[1|f(g((_)=>@_)),_=>@_]", "[1 | f(g((_) => @_)), _ => @_]"; "placeholder scope ends after pipe call")]
#[test_case("q (1+2)", "q (1 + 2)"; "call is not q text")]
#[test_case("1|q (_)", "1 | q (_)"; "pipe target is not q text")]
#[test_case(r#"@'a"b':n"#, r#"@'a"b':n"#; "quoted name before field")]
#[test_case(r#"@"__x"+1"#, r#"@"__x" + 1"#; "physical column bypasses stream lookup")]
#[test_case(r#"(@r:'q')(1)"#, r#"@r:"q"(1)"#; "field before call is not q text")]
fn grouping(source: &str, expected: &str) {
    let tree = parse(source).expect(source);
    assert_eq!(round_trip(&tree), expected, "{source}");
}

#[test_case("[1,1.0,1e0]", "[1, 1.0, 1.0]"; "integral float")]
#[test_case("(-0.0)**3", "(-0.0) ** 3"; "signed zero")]
#[test_case("1.25E+02", "125.0"; "whole result of an exponent")]
#[test_case("1e20", "1e20"; "outside the integer range")]
#[test_case("1.7976931348623157e308", "1.7976931348623157e308"; "largest finite float")]
#[test_case("5e-324", "5e-324"; "smallest positive float")]
#[test_case("[1e999,-Inf]", "[Inf, -Inf]"; "infinities")]
#[test_case(r#"len('a"b')"#, r#"len('a"b')"#; "double quote")]
#[test_case(r#"q(It's OK)"#, r#""It's OK""#; "single quote")]
#[test_case(r#"q(He said "It's OK!")"#, r#"q(He said "It's OK!")"#; "both quotes")]
#[test_case(r#"q('"\\\(\))"#, r#"q('"\\\(\))"#; "backslash and parentheses in q text")]
#[test_case(r#"q(\n)"#, r#""\\n""#; "raw backslash n")]
#[test_case(r#""a\""#, r#""a\\""#; "trailing backslash")]
#[test_case(r#"'\d+\t'"#, r#""\\d+\t""#; "unknown and known escapes")]
#[test_case("len('中\t文\r\n')", r#"len("中\t文\r\n")"#; "actual control characters")]
#[test_case("q('\"\t中\n)", "q('\"\t中\n)"; "controls inside q text")]
fn literal(source: &str, expected: &str) {
    assert_eq!(round_trip(&parse(source).expect(source)), expected);
}

// Exercise both ends of each finite binary64 exponent, including subnormals.
#[test_case(0; "lowest significand")]
#[test_case(1; "next significand")]
#[test_case((1_u64 << 52) - 1; "highest significand")]
fn finite_float_round_trip(fraction: u64) {
    for exponent in 0..0x7ff_u64 {
        let n = f64::from_bits(exponent << 52 | fraction);
        round_trip(&Expr::float(n));
    }
}

#[test_case("中"; "plain text")]
#[test_case("中'"; "single quote")]
#[test_case("中\""; "double quote")]
#[test_case("中'\""; "both quotes")]
fn adjacent_escapes_round_trip(prefix: &str) {
    let mut labels = std::collections::BTreeSet::new();
    let characters = [
        '\\', '\'', '"', '(', ')', '\t', '\r', '\n', '\0', 't', 'r', 'n', '0',
    ];
    for a in characters {
        for b in characters {
            let tree = Expr::string(format!("{prefix}{a}{b}"));
            round_trip(&tree);
            let label = tree.header_name(&[]);
            assert!(!label.contains(char::is_control), "{tree:?}");
            assert!(labels.insert(label), "{tree:?}");
        }
    }
}

#[test]
fn nan_is_still_a_float_literal() {
    let text = Expr::float(f64::NAN).format();
    assert_eq!(text, "NaN");
    assert!(matches!(parse(&text), Ok(Expr::Float(n)) if n.is_nan()));
}

#[test_case(r#"len("\n")"#, r#"len("\n")"#; "line feed")]
#[test_case(r#"len("\\n")"#, r#"len("\\n")"#; "literal backslash n")]
#[test_case("len(q('\"\t中\n))", r#"len(q('"\t中\n))"#; "controls in q text")]
#[test_case(r#"len(q('"\t中\n))"#, r#"len(q('"\\t中\\n))"#; "backslashes in q text")]
#[test_case(r#"@'a\n':"b\t""#, r#"@"a\\n":"b\\t""#; "backslashes in column and key")]
#[test_case(r#"@'a\n'(1)"#, r#"@'a\\n'(1)"#; "quoted callee")]
#[test_case(r#"1 | @"a\r"(_)"#, r#"1 | @"a\\r"(_)"#; "quoted pipe target")]
#[test_case("@r:'\"\\\n'", r#"@r:'"\\\n'"#; "backslash before newline in a single quoted key")]
#[test_case("len('中\t文\r\n')", r#"len("中\t文\r\n")"#; "literal controls")]
#[test_case("1 | f(_,q(a\tb))", r#"1 | f(_, "a\tb")"#; "in a pipe argument")]
#[test_case("@r:'a\nb'", r#"@r:"a\nb""#; "in a field name")]
#[test_case("@'a\tb'", r#"a\tb"#; "quoted column")]
#[test_case("len('a\0\u{1b}b')", r#"len("a\0\u{1b}b")"#; "other control characters")]
#[test_case("len('a\nb') as @size", "size"; "explicit label")]
fn column_label(source: &str, expected: &str) {
    let tree = parse(source).expect(source);
    assert_eq!(tree.header_name(&[]), expected);
    assert_eq!(tree.header_names(&[]), [expected]);
    round_trip(&tree);
}

#[test_case(r#"@r:"KEY""#; "field")]
#[test_case(r#"len(@"KEY")"#; "column in expression")]
#[test_case(r#"@"KEY"(1)"#; "callee")]
#[test_case(r#"1 | @"KEY"(_)"#; "pipe target")]
fn only_labels_escape_backslashes_in_quoted_names(source: &str) {
    for control in ['\n', '\r', '\t', '\0', '\u{1b}'] {
        let escaped = control.escape_debug().to_string();
        let literal = source.replace("KEY", &escaped);
        let raw = source.replace("KEY", &control.to_string());
        let a = parse(&raw).unwrap();
        let b = parse(&literal).unwrap();
        assert_eq!(round_trip(&a), raw);
        assert_eq!(round_trip(&b), literal);
        assert_eq!(a.header_name(&[]), literal);
        assert_eq!(
            b.header_name(&[]),
            source.replace("KEY", &format!("\\{escaped}"))
        );
    }
}

#[test]
fn direct_projection_preserves_representable_input_names() {
    for name in ["x\ry", "a\0b", "中\u{1b}", r"x\ry", r"a\0b"] {
        let headers = [name.to_owned()];
        for source in ["@1".to_owned(), format!("@\"{name}\"")] {
            let tree = parse(&source).unwrap();
            assert_eq!(tree.header_name(&headers), name);
            assert_eq!(tree.header_names(&headers), headers);
        }
    }
    let tree = parse("[@1,@2,@3,@1]").unwrap();
    let headers = ["c\r".into(), "a\tb".into(), "x\ny".into()];
    assert_eq!(
        tree.header_names(&headers),
        ["c\r", r"a\tb", r"x\ny", r"c\r"]
    );
}

#[test]
fn labels_use_only_the_result_and_keep_the_input_names() {
    let tree = parse("1 as @n; [@1,(-@n)**2, -@n**2,('abc' as @name)]").unwrap();
    assert_eq!(
        tree.header_names(&["price".into()]),
        ["price", "(-@n) ** 2", "-@n ** 2", "name"]
    );
    assert_eq!(
        tree.format(),
        "[@1, (-@n) ** 2, -@n ** 2, \"abc\" as @name]"
    );
    round_trip(&tree);
}
