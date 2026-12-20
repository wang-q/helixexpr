use super::*;

#[test]
fn test_unary_neg() {
    let expr = parse("-5").unwrap();
    match expr {
        Expr::Unary { op, expr } => {
            assert!(matches!(op, UnaryOp::Neg));
            assert!(matches!(expr.as_ref(), Expr::Int(5)));
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_not() {
    let expr = parse("not true").unwrap();
    match expr {
        Expr::Unary { op, expr } => {
            assert!(matches!(op, UnaryOp::Not));
            assert!(matches!(expr.as_ref(), Expr::Bool(true)));
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_double_neg() {
    let expr = parse("- -5").unwrap();
    match expr {
        Expr::Unary {
            op: outer_op,
            expr: outer_expr,
        } => {
            assert!(matches!(outer_op, UnaryOp::Neg));
            match outer_expr.as_ref() {
                Expr::Unary {
                    op: inner_op,
                    expr: inner_expr,
                } => {
                    assert!(matches!(inner_op, UnaryOp::Neg));
                    assert!(matches!(inner_expr.as_ref(), Expr::Int(5)));
                }
                _ => panic!("Expected nested Unary expression"),
            }
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_not_not() {
    let expr = parse("not not true").unwrap();
    match expr {
        Expr::Unary {
            op: outer_op,
            expr: outer_expr,
        } => {
            assert!(matches!(outer_op, UnaryOp::Not));
            match outer_expr.as_ref() {
                Expr::Unary {
                    op: inner_op,
                    expr: inner_expr,
                } => {
                    assert!(matches!(inner_op, UnaryOp::Not));
                    assert!(matches!(inner_expr.as_ref(), Expr::Bool(true)));
                }
                _ => panic!("Expected nested Unary expression"),
            }
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_mixed() {
    let expr = parse("not -5").unwrap();
    match expr {
        Expr::Unary { op, expr } => {
            assert!(matches!(op, UnaryOp::Not));
            match expr.as_ref() {
                Expr::Unary {
                    op: inner_op,
                    expr: inner_expr,
                } => {
                    assert!(matches!(inner_op, UnaryOp::Neg));
                    assert!(matches!(inner_expr.as_ref(), Expr::Int(5)));
                }
                _ => panic!("Expected nested Unary expression"),
            }
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_with_column_ref() {
    let expr = parse("-@price").unwrap();
    match expr {
        Expr::Unary { op, expr } => {
            assert!(matches!(op, UnaryOp::Neg));
            match expr.as_ref() {
                Expr::ColumnRef(ColumnRef::Name(name)) => {
                    assert_eq!(name, "price");
                }
                _ => panic!("Expected ColumnRef::Name expression"),
            }
        }
        _ => panic!("Expected Unary expression"),
    }
}

#[test]
fn test_unary_not_with_comparison() {
    assert_eq!(parse("not @1 > 5").unwrap(), parse("not (@1 > 5)").unwrap());
}

#[test]
fn test_unary_neg_with_float() {
    let expr = parse("-3.14").unwrap();
    match expr {
        Expr::Unary { op, expr } => {
            assert!(matches!(op, UnaryOp::Neg));
            assert!(matches!(expr.as_ref(), Expr::Float(f) if (f - 3.14).abs() < 0.001));
        }
        _ => panic!("Expected Unary expression"),
    }
}
