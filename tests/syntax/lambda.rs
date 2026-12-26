use super::*;

#[test]
fn test_parse_lambda() {
    // x => @x + 1
    let expr = parse("x => @x + 1").unwrap();
    match expr {
        Expr::Lambda { params, body, .. } => {
            assert_eq!(params, vec![Pattern::Name("x".into())]);
            match *body {
                Expr::Binary {
                    op: BinaryOp::Add,
                    left,
                    right,
                } => {
                    assert!(matches!(*left, Expr::LambdaParam(s) if s == "x"));
                    assert!(matches!(*right, Expr::Int(1)));
                }
                _ => {
                    panic!("Expected Add expression in lambda body, got {:?}", body)
                }
            }
        }
        _ => panic!("Expected Lambda expression, got {:?}", expr),
    }
}

#[test]
fn test_parse_lambda_multi_params() {
    // (x, y) => @x + @y
    let expr = parse("(x, y) => @x + @y").unwrap();
    match expr {
        Expr::Lambda { params, body, .. } => {
            assert_eq!(
                params,
                vec![Pattern::Name("x".into()), Pattern::Name("y".into())]
            );
            match *body {
                Expr::Binary {
                    op: BinaryOp::Add,
                    left,
                    right,
                } => {
                    assert!(matches!(*left, Expr::LambdaParam(s) if s == "x"));
                    assert!(matches!(*right, Expr::LambdaParam(s) if s == "y"));
                }
                _ => {
                    panic!("Expected Add expression in lambda body, got {:?}", body)
                }
            }
        }
        _ => panic!("Expected Lambda expression, got {:?}", expr),
    }
}

#[test]
fn test_parse_lambda_with_call() {
    // x => abs(@x)
    let expr = parse("x => abs(@x)").unwrap();
    match expr {
        Expr::Lambda { params, body, .. } => {
            assert_eq!(params, vec![Pattern::Name("x".into())]);
            match *body {
                Expr::Call { name, args } => {
                    assert_eq!(name, "abs");
                    assert_eq!(args.len(), 1);
                    assert!(matches!(&args[0], Expr::LambdaParam(s) if s == "x"));
                }
                _ => {
                    panic!("Expected Call expression in lambda body, got {:?}", body)
                }
            }
        }
        _ => panic!("Expected Lambda expression, got {:?}", expr),
    }
}

#[test]
fn test_parse_lambda_with_pipe() {
    // x => @x | abs()
    let expr = parse("x => @x | abs()").unwrap();
    match expr {
        Expr::Lambda { params, body, .. } => {
            assert_eq!(params, vec![Pattern::Name("x".into())]);
            match *body {
                Expr::Pipe { left, right } => {
                    assert!(matches!(*left, Expr::LambdaParam(s) if s == "x"));
                    match *right {
                        PipeRight::Call { name, args } => {
                            assert_eq!(name, "abs");
                            assert!(args.is_empty());
                        }
                        _ => panic!("Expected Call in pipe right, got {:?}", right),
                    }
                }
                _ => {
                    panic!("Expected Pipe expression in lambda body, got {:?}", body)
                }
            }
        }
        _ => panic!("Expected Lambda expression, got {:?}", expr),
    }
}

#[test]
fn test_parse_lambda_with_pipe_placeholder() {
    // x => @x | pow(_, 2)
    let expr = parse("x => @x | pow(_, 2)").unwrap();
    match expr {
        Expr::Lambda { params, body, .. } => {
            assert_eq!(params, vec![Pattern::Name("x".into())]);
            match *body {
                Expr::Pipe { left, right } => {
                    assert!(matches!(*left, Expr::LambdaParam(s) if s == "x"));
                    match *right {
                        PipeRight::CallWithPlaceholder { name, args } => {
                            assert_eq!(name, "pow");
                            assert_eq!(args.len(), 2);
                            assert!(matches!(&args[0], Expr::Underscore));
                            assert!(matches!(&args[1], Expr::Int(2)));
                        }
                        _ => panic!(
                            "Expected CallWithPlaceholder in pipe right, got {:?}",
                            right
                        ),
                    }
                }
                _ => {
                    panic!("Expected Pipe expression in lambda body, got {:?}", body)
                }
            }
        }
        _ => panic!("Expected Lambda expression, got {:?}", expr),
    }
}
