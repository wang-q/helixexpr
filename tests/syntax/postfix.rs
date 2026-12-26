use super::*;

#[test]
fn test_func_call_no_args() {
    let expr = parse("date:now()").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "date:now");
            assert!(args.is_empty());
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_func_call_single_arg() {
    let expr = parse("abs(-5)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "abs");
            assert_eq!(args.len(), 1);
            assert!(matches!(args[0], Expr::Unary { .. }));
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_func_call_multiple_args() {
    let expr = parse("str:substr(@name, 0, length=5)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "str:substr");
            assert_eq!(args.len(), 3);
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_nested_func_calls() {
    let expr = parse("abs(min(1, 2))").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "abs");
            assert_eq!(args.len(), 1);
            assert!(matches!(args[0], Expr::Call { .. }));
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_func_call_with_expr_arg() {
    let expr = parse("abs(1 + 2)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "abs");
            assert_eq!(args.len(), 1);
            assert!(matches!(args[0], Expr::Binary { .. }));
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_func_call_with_multiple_expr_args() {
    // Function with multiple expression arguments
    let expr = parse("str:substr(@name, 1 + 2, length=3 * 4)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "str:substr");
            assert_eq!(args.len(), 3);
            assert!(matches!(args[0], Expr::ColumnRef(_)));
            assert!(matches!(args[1], Expr::Binary { .. }));
            assert!(
                matches!(&args[2], Expr::NamedArgument { name, value } if name=="length" && matches!(**value, Expr::Binary { .. }))
            );
        }
        _ => panic!("Expected Call expression"),
    }
}

// The original TVA inputs now fail on the first dot. Check the argument
// order and grouping of the corresponding call or pipeline as well.
fn pipe(left: Expr, name: &str) -> Expr {
    Expr::Pipe {
        left: Box::new(left),
        right: Box::new(PipeRight::Call {
            name: name.into(),
            args: vec![],
        }),
    }
}

#[test]
fn test_method_call_simple() {
    reject(r#""hello".upper()"#, Kind::Syntax, 7..8);
    assert_eq!(
        parse(r#"str:upper("hello")"#).unwrap(),
        Expr::call("str:upper", vec![Expr::string("hello")])
    );
}

#[test]
fn test_method_call_with_args() {
    reject(r#""hello".replace("l", "x")"#, Kind::Syntax, 7..8);
    assert_eq!(
        parse(r#"str:replace("hello", "l", "x")"#).unwrap(),
        Expr::call(
            "str:replace",
            vec![Expr::string("hello"), Expr::string("l"), Expr::string("x")]
        )
    );
}

#[test]
fn test_method_chain() {
    reject(r#""hello".upper().len()"#, Kind::Syntax, 7..8);
    assert_eq!(
        parse(r#""hello" | str:upper() | len()"#).unwrap(),
        pipe(pipe(Expr::string("hello"), "str:upper"), "len")
    );
}

#[test]
fn test_method_call_on_column() {
    reject("@name.upper()", Kind::Syntax, 5..6);
    assert_eq!(
        parse("str:upper(@name)").unwrap(),
        Expr::call("str:upper", vec![Expr::col_name("name")])
    );
}

#[test]
fn test_method_call_on_func_result() {
    reject("abs(@x).to_string()", Kind::Syntax, 7..8);
    assert_eq!(
        parse("to_string(abs(@x))").unwrap(),
        Expr::call(
            "to_string",
            vec![Expr::call("abs", vec![Expr::col_name("x")])]
        )
    );
}

#[test]
fn test_method_chain_three_levels() {
    reject(r#""hello".upper().trim().len()"#, Kind::Syntax, 7..8);
    assert_eq!(
        parse(r#""hello" | str:upper() | str:trim() | len()"#).unwrap(),
        pipe(
            pipe(pipe(Expr::string("hello"), "str:upper"), "str:trim"),
            "len"
        )
    );
}

#[test]
fn test_method_call_with_column_arg() {
    reject(r#""hello".concat(@name)"#, Kind::Syntax, 7..8);
    assert_eq!(
        parse(r#"str:concat("hello", @name)"#).unwrap(),
        Expr::call(
            "str:concat",
            vec![Expr::string("hello"), Expr::col_name("name")]
        )
    );
}

#[test]
fn test_func_call_followed_by_method_chain() {
    reject("date:now().to_string().upper()", Kind::Syntax, 10..11);
    assert_eq!(
        parse("date:now() | to_string() | str:upper()").unwrap(),
        pipe(
            pipe(Expr::call("date:now", vec![]), "to_string"),
            "str:upper"
        )
    );
}

#[test]
fn test_method_call_on_list_literal() {
    reject("[1, 2, 3].len()", Kind::Syntax, 9..10);
    assert_eq!(
        parse("len([1, 2, 3])").unwrap(),
        Expr::call(
            "len",
            vec![Expr::List(vec![Expr::int(1), Expr::int(2), Expr::int(3)])]
        )
    );
}

#[test]
fn test_method_call_on_binary_expr() {
    reject("(1 + 2).to_string()", Kind::Syntax, 7..8);
    assert_eq!(
        parse("1 + 2 | to_string()").unwrap(),
        pipe(
            Expr::binary(BinaryOp::Add, Expr::int(1), Expr::int(2)),
            "to_string"
        )
    );
}

#[test]
fn test_method_call_chained_on_column() {
    reject("@name.trim().upper()", Kind::Syntax, 5..6);
    assert_eq!(
        parse("@name | str:trim() | str:upper()").unwrap(),
        pipe(pipe(Expr::col_name("name"), "str:trim"), "str:upper")
    );
}

#[test]
fn test_parse_method_call() {
    reject("@name.trim()", Kind::Syntax, 5..6);
    assert_eq!(
        parse("str:trim(@name)").unwrap(),
        Expr::call("str:trim", vec![Expr::col_name("name")])
    );
}

#[test]
fn test_parse_method_call_with_args() {
    reject("@name.substr(0, 5)", Kind::Syntax, 5..6);
    assert_eq!(
        parse("str:substr(@name, 0, length=5)").unwrap(),
        Expr::call(
            "str:substr",
            vec![
                Expr::col_name("name"),
                Expr::int(0),
                Expr::NamedArgument {
                    name: "length".into(),
                    value: Box::new(Expr::int(5))
                }
            ]
        )
    );
}
