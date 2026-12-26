use super::*;

#[test]
fn test_parse_int() {
    let expr = parse("123").unwrap();
    assert!(matches!(expr, Expr::Int(123)));
}

#[test]
fn test_parse_float() {
    // Decimal notation
    let expr = parse("3.14").unwrap();
    assert!(matches!(expr, Expr::Float(n) if (n - 3.14).abs() < 0.001));

    let expr = parse("-0.5").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
        } => {
            assert!(matches!(*expr, Expr::Float(n) if (n - 0.5).abs() < 0.001));
        }
        _ => panic!("Expected Neg unary expression for negative float"),
    }

    // Scientific notation: 1e10, 2.5e-3, -1.5E+6
    let expr = parse("1e10").unwrap();
    assert!(matches!(expr, Expr::Float(n) if (n - 1e10).abs() < 0.1));

    let expr = parse("2.5e-3").unwrap();
    assert!(matches!(expr, Expr::Float(n) if (n - 0.0025).abs() < 0.0001));

    let expr = parse("-1.5e6").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
        } => {
            assert!(matches!(*expr, Expr::Float(n) if (n - 1.5e6).abs() < 0.1));
        }
        _ => {
            panic!("Expected Neg unary expression for negative scientific notation")
        }
    }
}

#[test]
fn test_parse_bool() {
    let expr = parse("true").unwrap();
    assert!(matches!(expr, Expr::Bool(true)));

    let expr = parse("false").unwrap();
    assert!(matches!(expr, Expr::Bool(false)));
}

#[test]
fn test_parse_null() {
    let expr = parse("null").unwrap();
    assert!(matches!(expr, Expr::Null));
}

#[test]
fn test_parse_addition() {
    let expr = parse("@1 + @2").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::Add,
            left,
            right,
        } => {
            assert!(matches!(*left, Expr::ColumnRef(ColumnRef::Index(1))));
            assert!(matches!(*right, Expr::ColumnRef(ColumnRef::Index(2))));
        }
        _ => panic!("Expected Add expression"),
    }
}

#[test]
fn test_parse_precedence() {
    let expr = parse("@1 + @2 * 3").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::Add,
            left,
            right,
        } => {
            assert!(matches!(*left, Expr::ColumnRef(ColumnRef::Index(1))));
            match *right {
                Expr::Binary {
                    op: BinaryOp::Mul,
                    left,
                    right,
                } => {
                    assert!(matches!(*left, Expr::ColumnRef(ColumnRef::Index(2))));
                    assert!(matches!(*right, Expr::Int(3)));
                }
                _ => panic!("Expected Mul on right side"),
            }
        }
        _ => panic!("Expected Add expression with precedence"),
    }
}

#[test]
fn test_parse_parentheses() {
    let expr = parse("(@1 + @2) * 3").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::Mul,
            left,
            right,
        } => {
            match *left {
                Expr::Binary {
                    op: BinaryOp::Add, ..
                } => {}
                _ => panic!("Expected Add inside parentheses"),
            }
            assert!(matches!(*right, Expr::Int(3)));
        }
        _ => panic!("Expected Mul expression"),
    }
}

#[test]
fn test_parse_comparison() {
    let expr = parse("@1 > 10").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::Gt, ..
        } => {}
        _ => panic!("Expected Gt expression"),
    }
}

#[test]
fn test_parse_logical() {
    let expr = parse("@1 > 0 and @2 < 100").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::And, ..
        } => {}
        _ => panic!("Expected And expression"),
    }
}

#[test]
fn test_parse_logical_word() {
    let expr = parse("@1 > 0 and @2 < 100").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::And, ..
        } => {}
        _ => panic!("Expected And expression with 'and' keyword"),
    }
}

#[test]
fn test_parse_unary() {
    let expr = parse("-@1").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Neg, ..
        } => {}
        _ => panic!("Expected Neg unary expression"),
    }
}

#[test]
fn test_parse_negative_number() {
    let expr = parse("-42").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
        } => {
            assert!(matches!(*expr, Expr::Int(42)));
        }
        _ => panic!("Expected Neg unary expression for negative int"),
    }

    let expr = parse("-3.14").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
        } => {
            assert!(matches!(*expr, Expr::Float(n) if (n - 3.14).abs() < 0.001));
        }
        _ => panic!("Expected Neg unary expression for negative float"),
    }
}

#[test]
fn test_parse_not_operator() {
    // 'not' keyword is supported
    let expr = parse("not @valid").unwrap();
    match expr {
        Expr::Unary {
            op: UnaryOp::Not,
            expr,
        } => {
            assert!(
                matches!(*expr, Expr::ColumnRef(ColumnRef::Name(s)) if s == "valid")
            );
        }
        _ => panic!("Expected Not unary expression with 'not' keyword"),
    }

    // '!' operator is not supported by grammar
    assert!(parse("!true").is_err());
}

#[test]
fn test_parse_all_operators() {
    // Arithmetic
    assert!(matches!(
        parse("@1 - @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Sub,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 * @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 / @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Div,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 % @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Mod,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 ** @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));

    // Comparison
    assert!(matches!(
        parse("@1 == @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Eq,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 != @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Ne,
            ..
        }
    ));
    // <> is not supported
    assert!(parse("@1 <> @2").is_err());
    assert!(matches!(
        parse("@1 < @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Lt,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 <= @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Le,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 > @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Gt,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 >= @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Ge,
            ..
        }
    ));

    // String comparison
    assert!(matches!(
        parse("@1 eq @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrEq,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 ne @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrNe,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 lt @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrLt,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 le @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrLe,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 gt @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrGt,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 ge @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::StrGe,
            ..
        }
    ));

    // Logical - using word operators
    assert!(matches!(
        parse("@1 and @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::And,
            ..
        }
    ));
    assert!(matches!(
        parse("@1 or @2").unwrap(),
        Expr::Binary {
            op: BinaryOp::Or,
            ..
        }
    ));

    // Only the words "and" and "or" are logical connectives.
    reject("@1 && @2", Kind::Syntax, 3..4);
    reject("@1 || @2", Kind::Syntax, 4..5);
}

#[test]
fn test_parse_string_concat() {
    let expr = parse("str:concat(@first,' ',@last)").unwrap();
    assert!(matches!(expr,Expr::Call{name,args} if name=="str:concat" && args.len()==3));
}

#[test]
fn test_parse_variable_bind() {
    let expr = parse("@price * @qty as @total").unwrap();
    match expr {
        Expr::Bind {
            target: Pattern::Name(name),
            ..
        } => {
            assert_eq!(name, "total");
        }
        _ => panic!("Expected Bind expression"),
    }
}

#[test]
fn test_parse_pipe() {
    // @name | str:trim() | str:upper() should parse as ((@name | str:trim()) | str:upper())
    let expr = parse("@name | str:trim() | str:upper()").unwrap();
    match expr {
        Expr::Pipe { left, right } => {
            // left should be (@name | str:trim())
            match *left {
                Expr::Pipe {
                    left: inner_left,
                    right: inner_right,
                } => {
                    assert!(
                        matches!(*inner_left, Expr::ColumnRef(ColumnRef::Name(s)) if s == "name")
                    );
                    match *inner_right {
                        PipeRight::Call { name, .. } => assert_eq!(name, "str:trim"),
                        _ => panic!("Expected Call pipe right for trim"),
                    }
                }
                _ => panic!("Expected nested Pipe expression for left side"),
            }
            // right should be str:upper()
            match *right {
                PipeRight::Call { name, .. } => assert_eq!(name, "str:upper"),
                _ => panic!("Expected Call pipe right for upper"),
            }
        }
        _ => panic!("Expected Pipe expression"),
    }
}

#[test]
fn placeholder_in_a_list_marks_the_enclosing_pipe_call() {
    assert_eq!(
        parse("3 | count([_])").unwrap(),
        Expr::Pipe {
            left: Box::new(Expr::Int(3)),
            right: Box::new(PipeRight::CallWithPlaceholder {
                name: "count".into(),
                args: vec![Expr::List(vec![Expr::Underscore])],
            }),
        }
    );
}

#[test]
fn test_parse_pipe_with_placeholder() {
    let expr = parse("@desc | str:substr(_, 0, length=50)").unwrap();
    match expr {
        Expr::Pipe { right, .. } => match *right {
            PipeRight::CallWithPlaceholder { name, .. } => {
                assert_eq!(name, "str:substr")
            }
            _ => panic!("Expected CallWithPlaceholder"),
        },
        _ => panic!("Expected Pipe expression"),
    }
}

#[test]
fn test_parse_multiple_exprs() {
    let expr = parse("@price as @p; @qty as @q; @p * @q").unwrap();
    match expr {
        Expr::Block(exprs) => {
            assert_eq!(exprs.len(), 3);
        }
        _ => panic!("Expected Block expression"),
    }
}

#[test]
fn test_parse_comment() {
    // Comments should be ignored
    let expr = parse("@1 + @2 // this is a comment").unwrap();
    match expr {
        Expr::Binary {
            op: BinaryOp::Add, ..
        } => {}
        _ => panic!("Expected Add expression"),
    }
}

#[test]
fn test_parse_errors() {
    assert!(parse("@").is_err());
    // @0 is now valid (refers to whole row)
    assert!(parse("").is_err());
}

#[test]
fn quoted_stream_name_bypasses_a_local_binding() {
    let tree = parse(r#"1 as @__x; @"__x""#).unwrap();
    assert_eq!(tree.result_expr(), Some(&Expr::col_name("__x")));
}

#[test]
fn quoted_parameter_is_still_a_lambda_parameter() {
    assert_eq!(
        parse(r#"x=>@"x""#).unwrap(),
        Expr::Lambda {
            options: vec![],
            params: vec![Pattern::Name("x".into())],
            body: Box::new(Expr::LambdaParam("x".into())),
        }
    );
}

#[test]
fn quoted_callee_preserves_the_name_delimiters() {
    assert_eq!(
        parse(r#"@"a b"(1)"#).unwrap(),
        Expr::call(r#"@"a b""#, vec![Expr::Int(1)])
    );
}

#[test]
fn test_parse_function_call() {
    // Basic function call
    let expr = parse("str:trim(@name)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "str:trim");
            assert_eq!(args.len(), 1);
        }
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_parse_function_call_no_args() {
    let expr = parse("now()").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "now");
            assert!(args.is_empty());
        }
        _ => panic!("Expected Call with no args"),
    }
}

#[test]
fn test_parse_function_call_multiple_args() {
    let expr = parse("str:substr(@name, 0, length=5)").unwrap();
    match expr {
        Expr::Call { name, args } => {
            assert_eq!(name, "str:substr");
            assert_eq!(args.len(), 3);
        }
        _ => panic!("Expected Call with multiple args"),
    }
}
