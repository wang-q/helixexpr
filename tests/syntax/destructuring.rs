use super::*;
use test_case::test_case;

#[test]
fn one_list_parameter_and_one_plain_parameter_bind_three_names() {
    let tree = parse("(n,[x,y]) => [@n,@x,@y] as [@a,@b,@c]").unwrap();
    assert_eq!(
        tree,
        Expr::Lambda {
            options: vec![],
            params: vec![
                Pattern::Name("n".into()),
                Pattern::List(vec!["x".into(), "y".into()])
            ],
            body: Box::new(Expr::Bind {
                expr: Box::new(Expr::List(vec![
                    Expr::LambdaParam("n".into()),
                    Expr::LambdaParam("x".into()),
                    Expr::LambdaParam("y".into()),
                ])),
                target: Pattern::List(vec!["a".into(), "b".into(), "c".into()]),
            }),
        }
    );
    assert_eq!(tree.get_mutate_target(), None);
}

#[test_case("([x,y])=>@x*@y", "[x, y] => @x * @y"; "one argument")]
#[test_case("([x]=>@x)([2])", "([x] => @x)([2])"; "singleton and suffix call")]
#[test_case("([x,y]=>@x) as @f", "([x, y] => @x) as @f"; "binding the function")]
#[test_case("[[1,2]] | map([_,y]=>@_+@y)", "[[1, 2]] | map([_, y] => @_ + @y)"; "underscores in list patterns")]
#[test_case("[[1,2]] | map(_,([x,y])=>@y)", "[[1, 2]] | map(_, [x, y] => @y)"; "explicit input with grouped parameter")]
#[test_case("[1,2] as [@x,@y] | sum()", "[1, 2] as [@x, @y] | sum()"; "pipeline after binding")]
#[test_case("([1,2] as [@x,@y] | sum()) as @n", "([1, 2] as [@x, @y] | sum()) as @n"; "necessary grouping")]
#[test_case("[1,2] as [@x,@y]; [@x,@y]", "[1, 2] as [@x, @y];[@x, @y]"; "array of variables after binding")]
#[test_case("[x, // a comment\n y] // another\n => @x", "[x, y] => @x"; "comments around delimiters")]
#[test_case("([s,t],[价,量])=>[@s+@价*@量,@t+1]", "([s, t], [价, 量]) => [@s + @价 * @量, @t + 1]"; "multiple patterns")]
#[test_case("first([[x,y]=>@y])([1,2])", "first([[x, y] => @y])([1, 2])"; "lambda inside an array")]
fn format_and_reparse(source: &str, expected: &str) {
    let tree = parse(source).unwrap();
    let (_, result) = helixexpr::parse_with_result_ast(source, |_| None).unwrap();
    assert_eq!(tree.result_expr(), result.as_ref());
    assert_eq!(display::round_trip(&tree), expected);
}

#[test_case("[x,]=>1", 3..4; "trailing comma")]
#[test_case("[[x]]=>1", 1..2; "nested parameter")]
#[test_case("[1] as []", 8..9; "empty binding")]
#[test_case("[1] as [[@x]]", 8..9; "nested binding")]
#[test_case("[1] as [@'x']", 8..12; "quoted binding")]
#[test_case("[1] as [x]", 8..9; "bare binding")]
#[test_case("[@x]=>1", 1..3; "parameter with at")]
#[test_case("[true]=>1", 1..5; "reserved parameter")]
#[test_case("[x=1]=>1", 2..3; "default value")]
#[test_case("[x,*xs]=>1", 3..4; "rest parameter")]
#[test_case("[1] as [@x] as @n", 12..14; "second binding at same level")]
#[test_case("[1] as [@x] | len() as @n", 20..22; "second binding after pipe")]
#[test_case("[1] as [@x", 10..10; "missing closing bracket")]
#[test_case("[1] as [@x,", 11..11; "missing second name")]
#[test_case("([x,y]=>0", 9..9; "missing closing parenthesis")]
#[test_case("[x,y]=>", 7..7; "missing body")]
#[test_case("[x,y]", 1..2; "array without an arrow")]
#[test_case("([x,y],a=>0", 2..3; "truncated parameter list")]
fn malformed(source: &str, span: Range<usize>) {
    reject(source, Kind::Syntax, span);
}

#[test_case("[_,_]=>0", 3..4; "underscores are names")]
#[test_case("([x,y],x)=>0", 7..8; "name after list")]
#[test_case("([x,y],[y,z])=>0", 8..9; "second list")]
#[test_case("[a,量,量]=>0", 7..10; "second multibyte name")]
#[test_case("[1,2] as [@x,@x]", 13..15; "binding includes at")]
fn duplicate(source: &str, span: Range<usize>) {
    reject(source, Kind::Duplicate, span);
}

#[test]
fn only_outer_patterns_supply_multiple_labels() {
    let source = "[1,2] as [@x,@y]";
    let tree = parse(source).unwrap();
    assert_eq!(tree.header_names(&[]), ["x", "y"]);
    assert_eq!(tree.header_name(&[]), "[1, 2] as [@x, @y]");
    assert_eq!(tree.get_mutate_target(), None);
    let nested = parse(&format!("[{source},@x]")).unwrap();
    assert_eq!(nested.header_names(&[]), ["[1, 2] as [@x, @y]", "x"]);
    assert_eq!(parse("[1] as [@x]").unwrap().get_mutate_target(), None);
    let named = parse(&format!("({source}) as @row")).unwrap();
    assert_eq!(named.get_mutate_target().as_deref(), Some("row"));
    assert_eq!(named.header_names(&[]), ["row"]);
}

#[test]
fn wide_parameters_shadow_bindings_without_leaking_after_indexed_lookups() {
    let names: Vec<_> = (0..300).map(|i| format!("x{i}")).collect();
    let source = format!(
        "range(0,300) as [@{}]; [([{}]=>@x0+@x1+@x2+@x3+@x4+@x5+@x299)(range(1,301)),@x0,@x299]",
        names.join(",@"),
        names.join(",")
    );
    let tree = parse(&source).unwrap();
    let Expr::Bind { target, .. } = &tree.statements()[0] else {
        panic!("expected a list binding")
    };
    assert_eq!(target.names(), names);
    let (_, result) = helixexpr::parse_with_result_ast(&source, |_| None).unwrap();
    assert_eq!(tree.result_expr(), result.as_ref());
    value(
        &source,
        Value::List([Value::Int(321), Value::Int(0), Value::Int(299)].into()),
    );
}

#[test_case("([价,量] => @价 * @量)([2,5])"; "suffix call")]
#[test_case("([x],[y,z],w)=>[@x,@y,@z,@w]"; "several parameter boundaries")]
#[test_case("reduce([[1,2]],0,(累,[价,量])=>@累+@价*@量)"; "reducer")]
#[test_case("[2,5] as [@价,@量] | sum()"; "pipe")]
fn truncated_patterns_report_utf8_boundaries(source: &str) {
    for (end, _) in source.char_indices() {
        let prefix = &source[..end];
        for error in [parse(prefix).err(), helixexpr::parse(prefix).err()]
            .into_iter()
            .flatten()
        {
            assert!(
                prefix.get(error.span.clone()).is_some(),
                "{prefix:?}: {error:?}"
            );
        }
    }
}
