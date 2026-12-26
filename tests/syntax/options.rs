use super::*;
use test_case::test_case;

#[test]
fn option_defaults_are_ordered_expressions_in_the_parameter_scope() {
    let source = "(([x,y],宽=@x,高=@宽)=>@高)([1,2],高=3)";
    let param = |name: &str| Expr::LambdaParam(name.into());
    let tree = Expr::Apply {
        callee: Box::new(Expr::Lambda {
            params: vec![Pattern::List(vec!["x".into(), "y".into()])],
            options: vec![("宽".into(), param("x")), ("高".into(), param("宽"))],
            body: Box::new(param("高")),
        }),
        args: vec![
            Expr::List(vec![Expr::Int(1), Expr::Int(2)]),
            Expr::NamedArgument {
                name: "高".into(),
                value: Box::new(Expr::Int(3)),
            },
        ],
    };
    assert_eq!(parse(source), Ok(tree.clone()));
    let (_, result) = helixexpr::parse_with_result_ast(source, |_| None).unwrap();
    assert_eq!(result.as_ref(), Some(&tree));
    assert_eq!(
        display::round_trip(&tree),
        "(([x, y], 宽=@x, 高=@宽) => @高)([1, 2], 高=3)"
    );
    assert_eq!(tree.header_names(&[]), [tree.format()]);
}

#[test_case("(a=1)=>@a","(a=1) => @a"; "options only")]
#[test_case("((x,a=1+2*3)=>@x*@a)(2,a=1|abs())","((x, a=1 + 2 * 3) => @x * @a)(2, a=1 | abs())"; "grouping")]
#[test_case("(f=x=>@x+1,g=@f(1))=>@g","(f=x => @x + 1, g=@f(1)) => @g"; "function default")]
#[test_case("(x,a=1 as @v,b=@v)=>@b","(x, a=1 as @v, b=@v) => @b"; "binding stays local to default")]
#[test_case("3|@m:f(4,倍数=_)","3 | @m:f(4, 倍数=_)"; "named placeholder")]
#[test_case("@m:f(3,key=(1+2)*3)","@m:f(3, key=(1 + 2) * 3)"; "postfix named argument")]
fn format_options(source: &str, expected: &str) {
    let tree = parse(source).unwrap();
    assert_eq!(display::round_trip(&tree), expected);
    let (_, result) = helixexpr::parse_with_result_ast(source, |_| None).unwrap();
    assert_eq!(result.as_ref(), Some(&tree));
}

#[test_case("(x,步长=",1..2; "no closing delimiter or arrow")]
#[test_case("((x,步长=1)=>",15..15; "no body")]
#[test_case("1 | @m:f(步长=",16..16; "no field argument")]
#[test_case("@f(步长=1,",12..12; "missing option after comma")]
#[test_case("((x=1)=>@x)(x=1",15..15; "unclosed application")]
fn truncated(source: &str, span: Range<usize>) {
    reject(source, Kind::Syntax, span);
}

#[test]
fn defaults_contribute_to_both_written_and_executable_depth() {
    let n = helixexpr::MAX_DEPTH;
    let expr = format!("(x=1{})=>0", "+1".repeat(n - 1));
    let tree = parse(&expr).unwrap();
    display::round_trip(&tree);
    helixexpr::parse(&expr).unwrap();
    let deeper = format!("(x=1{})=>0", "+1".repeat(n));
    reject(&deeper, Kind::Limit, 0..1);
}
