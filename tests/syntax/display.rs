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
#[test_case("((1|abs()) as @a)|max(_,2)", "1 | abs() as @a | max(_, 2)"; "single binding in pipe")]
#[test_case("(x=>@x+1) as @f", "(x => @x + 1) as @f"; "binding the lambda")]
#[test_case("x=>(@x+1 as @v)", "x => @x + 1 as @v"; "binding inside lambda")]
#[test_case("1+(x=>@x)|abs()", "1 + (x => @x) | abs()"; "pipe outside lambda")]
#[test_case("1|f((_)=>@_)", "1 | f((_) => @_)"; "parameter inside pipe")]
#[test_case("(_) => @_", "_ => @_"; "underscore outside pipe")]
#[test_case("[1|f(g((_)=>@_)),_=>@_]", "[1 | f(g((_) => @_)), _ => @_]"; "placeholder scope ends after pipe call")]
#[test_case("q (1+2)", "q (1 + 2)"; "call is not q text")]
#[test_case("1|q (_)", "1 | q (_)"; "pipe target is not q text")]
#[test_case(r#"@'a"b':n"#, r#"@'a"b':n"#; "quoted name before field")]
#[test_case(r#"(@r:'q')(1)"#, r#"@r:"q"(1)"#; "field before call is not q text")]
fn grouping(source: &str, expected: &str) {
    let tree = parse(source).expect(source);
    assert_eq!(round_trip(&tree), expected, "{source}");
}

#[test_case(r#"len("\n")"#, r#"len("\n")"#; "line feed")]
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
