use super::*;

#[test]
fn test_parse_simple_int() {
    let result = parse("42");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Int(42)));
}

#[test]
fn test_parse_simple_float() {
    let result = parse("3.14");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Float(f) if (f - 3.14).abs() < 0.001));
}

#[test]
fn test_parse_simple_string() {
    let result = parse("\"hello\"");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::String(s) if s == "hello"));
}

#[test]
fn test_parse_simple_bool() {
    let result = parse("true");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Bool(true)));

    let result = parse("false");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Bool(false)));
}

#[test]
fn test_parse_null() {
    let result = parse("null");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Null));
}

#[test]
fn test_parse_column_ref_by_index() {
    let result = parse("@1");
    assert!(result.is_ok());
    match result.unwrap() {
        Expr::ColumnRef(ColumnRef::Index(idx)) => {
            assert_eq!(idx, 1);
        }
        _ => panic!("Expected ColumnRef::Index"),
    }
}

#[test]
fn test_parse_column_ref_by_name() {
    let result = parse("@name");
    assert!(result.is_ok());
    match result.unwrap() {
        Expr::ColumnRef(ColumnRef::Name(name)) => {
            assert_eq!(name, "name");
        }
        _ => panic!("Expected ColumnRef::Name"),
    }
}

#[test]
fn test_parse_arithmetic() {
    let result = parse("1 + 2 * 3");
    assert!(result.is_ok());
}

#[test]
fn test_parse_function_call() {
    let result = parse("abs(-5)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_lambda() {
    let result = parse("map([1,2,3], x => @x * 2)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_empty_input() {
    let result = parse("");
    assert!(result.is_err());
}

#[test]
fn test_parse_list() {
    let result = parse("[1, 2, 3]");
    assert!(result.is_ok());
    match result.unwrap() {
        Expr::List(items) => {
            assert_eq!(items.len(), 3);
        }
        _ => panic!("Expected List"),
    }
}

#[test]
fn test_parse_pipe() {
    let result = parse("[1,2,3] | len()");
    assert!(result.is_ok());
}

#[test]
fn test_parse_variable_bind() {
    let result = parse("1 + 2 as @result");
    assert!(result.is_ok());
}

#[test]
fn test_parse_single_quoted_string() {
    let result = parse("'hello world'");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::String(s) if s == "hello world"));
}

#[test]
fn test_parse_string_with_escapes() {
    let result = parse("\"hello\\nworld\"");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::String(s) if s == "hello\nworld"));
}

#[test]
fn test_parse_string_with_tab() {
    let result = parse("\"hello\\tworld\"");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::String(s) if s == "hello\tworld"));
}

#[test]
fn test_parse_negative_number() {
    let result = parse("-42");
    assert!(result.is_ok());
    assert!(
        matches!(result.unwrap(), Expr::Unary { op: UnaryOp::Neg, expr } if matches!(&*expr, Expr::Int(42)))
    );
}

#[test]
fn test_parse_negative_float() {
    let result = parse("-3.14");
    assert!(result.is_ok());
}

#[test]
fn test_parse_scientific_notation() {
    let result = parse("1e10");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Float(f) if (f - 1e10).abs() < 0.1));

    let result = parse("2.5e-3");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::Float(f) if (f - 0.0025).abs() < 0.0001));
}

#[test]
fn test_parse_column_ref_whole_row() {
    let result = parse("@0");
    assert!(result.is_ok());
    assert!(matches!(
        result.unwrap(),
        Expr::ColumnRef(ColumnRef::WholeRow)
    ));
}

#[test]
fn test_parse_column_ref_quoted_name() {
    let result = parse("@\"user name\"");
    assert!(result.is_ok());
    assert!(
        matches!(result.unwrap(), Expr::ColumnRef(ColumnRef::Name(name)) if name == "user name")
    );

    let result = parse("@'user name'");
    assert!(result.is_ok());
    assert!(
        matches!(result.unwrap(), Expr::ColumnRef(ColumnRef::Name(name)) if name == "user name")
    );
}

#[test]
fn test_parse_pipe_expression() {
    let result = parse("\"hello\" | str:upper()");
    assert!(result.is_ok());
}

#[test]
fn test_parse_pipe_with_placeholder() {
    let result = parse("\"hello world\" | str:substr(_, 0, length=5)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_lambda_single_param() {
    let result = parse("map([1,2,3], x => @x * 2)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_lambda_multi_param() {
    let result = parse("reduce([1,2,3], 0, (acc, x) => @acc + @x)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_lambda_no_param() {
    let result = parse("map([1,2,3], () => 42)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_string_concat() {
    let result = parse("str:concat('hello',' world')");
    assert!(result.is_ok());
}

#[test]
fn test_parse_power_function() {
    let result = parse("pow(2, 3)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_modulo_operator() {
    let result = parse("10 % 3");
    assert!(result.is_ok());
}

#[test]
fn test_parse_string_comparison_operators() {
    for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
        let src = format!(r#"str:{op}("a","b")"#);
        assert!(parse(&src).is_ok());
        assert_eq!(
            parse(&format!("str:{op}")).unwrap(),
            Expr::FunctionRef(format!("str:{op}"))
        );
        let prefix = "if(false,'中文' ";
        reject(
            &format!("{prefix}{op} 'b',true)"),
            Kind::Syntax,
            prefix.len()..prefix.len() + 2,
        );
    }
}

#[test]
fn test_parse_not_operator() {
    let result = parse("not true");
    assert!(result.is_ok());
}

#[test]
fn test_parse_parentheses() {
    let result = parse("(1 + 2) * 3");
    assert!(result.is_ok());
}

#[test]
fn test_parse_nested_parentheses() {
    let result = parse("((1 + 2) * 3)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_empty_list() {
    let result = parse("[]");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::List(items) if items.is_empty()));
}

#[test]
fn test_parse_nested_list() {
    let result = parse("[[1, 2], [3, 4]]");
    assert!(result.is_ok());
}

#[test]
fn test_parse_mixed_list() {
    let result = parse("[1, \"hello\", true, null]");
    assert!(result.is_ok());
}

#[test]
fn test_parse_if_expression() {
    let result = parse("if(true, 1, 0)");
    assert!(result.is_ok());
}

#[test]
fn test_parse_nested_function_calls() {
    let result = parse("str:upper(str:trim(\" hello \"))");
    assert!(result.is_ok());
}

#[test]
fn test_parse_complex_expression() {
    let expr = r#"
        @price * @qty as @total;
        @total * (1 + @tax_rate) as @with_tax;
        @with_tax
    "#;
    let result = parse(expr);
    assert!(result.is_ok());
}

#[test]
fn test_parse_comment() {
    let result = parse("1 + 2 // this is a comment");
    assert!(result.is_ok());
}

#[test]
fn test_parse_multiline_expression() {
    let expr = r#"
        @a + @b;
        @c * @d;
        @e - @f
    "#;
    let result = parse(expr);
    assert!(result.is_ok());
}

#[test]
fn test_parse_q_string() {
    let result = parse("q(hello world)");
    assert!(result.is_ok());
    assert!(matches!(result.unwrap(), Expr::String(s) if s == "hello world"));
}

#[test]
fn test_parse_q_string_with_quotes() {
    let result = parse("q(It's a \"test\")");
    assert!(result.is_ok());
}

#[test]
fn test_parse_invalid_syntax() {
    let result = parse("1 + * 2");
    assert!(result.is_err());

    let result = parse("@");
    assert!(result.is_err());

    let result = parse("()");
    assert!(result.is_err());
}

#[test]
fn test_parse_error_display() {
    let e = parse("1 + * 2").unwrap_err();
    assert_eq!(e.span, 4..5);
    assert!(format!("{e:?}").contains("Syntax"));
}
