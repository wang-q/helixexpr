use helixexpr::{
    Error, Kind, Value,
    Value::*,
    ast::{self, Expr},
    parse, parse_with_functions,
};
use std::ops::Range;
use test_case::test_case;

#[test_case(" | abs()", 96; "implicit first argument")]
#[test_case(" | abs(_)", 48; "explicit placeholder")]
fn pipe_depth_before_and_after_lowering(suffix: &str, steps: usize) {
    let source = format!("1{}", suffix.repeat(steps));
    ast::parse(&source).unwrap();
    let program = parse(&source).unwrap().bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(Int(1))));
    }
    let longer = source + suffix;
    let start = longer.rfind("abs").unwrap();
    let error = Error {
        kind: Kind::Limit,
        span: start..start + 3,
    };
    if steps == 96 {
        assert_eq!(ast::parse(&longer).unwrap_err(), error);
    } else {
        ast::parse(&longer).unwrap();
    }
    assert_eq!(parse(&longer).unwrap_err(), error);
}

#[test]
fn syntax_tree_uses_builtin_if_scopes_without_a_registry() {
    let source = "if(true,2 as @x,@x); @x";
    let tree = ast::parse(source).unwrap();
    let [Expr::Call { args, .. }] = tree.statements() else {
        panic!("expected an if statement");
    };
    assert_eq!(args[2], Expr::col_name("x"));
    assert_eq!(tree.result_expr(), Some(&Expr::col_name("x")));
}

#[test]
fn syntax_tree_preserves_a_direct_lambda_binding() {
    let source = format!("(x=>@x{}) as @f; 0", "+1".repeat(95));
    let start = source.find("as").unwrap();
    assert_eq!(
        ast::parse(&source).unwrap_err(),
        Error {
            kind: Kind::Limit,
            span: start..start + 2,
        }
    );
    let program = parse(&source).unwrap().bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(Int(0))));
    }
}

#[test_case("**0"; "power")]
#[test_case(" // next line\n **2"; "comment before power")]
#[test_case(" :key"; "field")]
#[test_case("()"; "postfix call")]
fn postfix_or_power_binds_before_minimum_integer(suffix: &str) {
    for digits in ["9223372036854775808", "009223372036854775808"] {
        let prefix = "- // 负号\n ";
        let source = format!("{prefix}{digits}{suffix}");
        let expected = Error {
            kind: Kind::Overflow,
            span: prefix.len()..prefix.len() + digits.len(),
        };
        assert_eq!(ast::parse(&source).unwrap_err(), expected, "{source}");
        assert_eq!(parse(&source).unwrap_err(), expected, "{source}");
    }
}

#[test_case("-9223372036854775808", Int(i64::MIN); "bare minimum")]
#[test_case("- 009223372036854775808", Int(i64::MIN); "leading zeroes")]
#[test_case("-9223372036854775808+1", Int(i64::MIN + 1); "addition")]
#[test_case("-9223372036854775808%(-1)", Int(0); "remainder")]
#[test_case("-9223372036854775808 | str()", Text(i64::MIN.to_string().into()); "pipe")]
#[test_case("str(-9223372036854775808)", Text(i64::MIN.to_string().into()); "ordinary call")]
#[test_case("-9223372036854775807**0", Int(-1); "ordinary negation")]
#[test_case("2**-9223372036854775808", Float(0.); "minimum exponent")]
fn valid_signed_operands(source: &str, expected: Value) {
    ast::parse(source).unwrap();
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), Ok(Some(expected.clone())));
    }
}

#[test_case("q(1+(2))", 4..5; "unescaped parenthesis")]
#[test_case("q(中(文))", 5..6; "multibyte prefix")]
#[test_case(r"q(\\(abc))", 4..5; "even backslashes")]
#[test_case("q(中 // \n (", 11..12; "comments are text")]
#[test_case("q(中", 5..5; "unterminated text")]
#[test_case(r"q(x\)", 5..5; "last parenthesis escaped")]
#[test_case("[]:q(key)", 3..9; "fixed key")]
#[test_case("(q(a))=>3", 1..5; "formal parameter")]
#[test_case("1.q(x)(2)", 1..2; "dot before q text")]
#[test_case("1 | q(x)(2)", 4..8; "pipe name")]
fn q_text_never_falls_back_to_a_name(source: &str, span: Range<usize>) {
    let expected = Error {
        kind: Kind::Syntax,
        span,
    };
    assert_eq!(ast::parse(source).unwrap_err(), expected);
    assert_eq!(parse(source).unwrap_err(), expected);
    assert_eq!(
        parse_with_functions(source, &[("q", 1)]).unwrap_err(),
        expected
    );
}

#[test_case("q (1+(2))"; "space")]
#[test_case("q// comment\n(1+2)"; "comment")]
#[test_case("3 | q (_)"; "explicit pipe")]
#[test_case("3 | q ()"; "pipe")]
fn spaced_q_can_still_be_called(source: &str) {
    ast::parse(source).unwrap();
    let p = parse_with_functions(source, &[("q", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut count = 0;
        let result = program.eval_with(&[], &mut |name, args| {
            count += 1;
            assert_eq!(name, "q");
            assert_eq!(args, [Int(3)]);
            Ok(Int(7))
        });
        assert_eq!(result, Ok(Some(Int(7))));
        assert_eq!(count, 1);
    }
}

#[test_case("1==not 0<1", "1==(not (0<1))"; "comparison in right operand")]
#[test_case("2**-2**2", "2**(-(2**2))"; "signed exponent")]
#[test_case("1- -2", "1-(-2)"; "two minuses")]
#[test_case("1+ +2", "1+(+2)"; "two pluses")]
#[test_case("1 | max(2 | pow(_,_))", "1 | max((2 | pow(_,_)))"; "nested pipe")]
fn grouping(source: &str, grouped: &str) {
    assert_eq!(ast::parse(source).unwrap(), ast::parse(grouped).unwrap());
}

#[test_case("(x=>@x)()", 7..8; "missing argument")]
#[test_case("(x=>@x)(1,2)", 7..8; "extra argument")]
#[test_case("(() => 1)(2)", 9..10; "nullary lambda")]
fn postfix_arity_belongs_to_static_checks(source: &str, span: Range<usize>) {
    assert!(matches!(ast::parse(source).unwrap(), Expr::Apply { .. }));
    assert_eq!(
        parse(source).unwrap_err(),
        Error {
            kind: Kind::Arity,
            span
        }
    );
}

#[test_case(false; "column")]
#[test_case(true; "column in literal template")]
fn column_number_must_fit_before_checking_row_width(template: bool) {
    let max = usize::MAX as u128;
    for n in [max, max + 1] {
        let column = format!("@{n}");
        let source = if template {
            format!("fmt(\"%({column})\",1)")
        } else {
            column.clone()
        };
        let at = source.find('@').unwrap();
        let span = at..at + column.len();
        if n == max {
            ast::parse(&source).unwrap();
            let err = parse(&source).unwrap().bind_row(&["a"], &[]).unwrap_err();
            assert_eq!(
                err,
                Error {
                    kind: Kind::Bounds,
                    span
                }
            );
        } else {
            let err = Error {
                kind: Kind::Overflow,
                span,
            };
            if template {
                ast::parse(&source).unwrap();
            } else {
                assert_eq!(ast::parse(&source).unwrap_err(), err);
            }
            assert_eq!(parse(&source).unwrap_err(), err);
        }
    }
}
