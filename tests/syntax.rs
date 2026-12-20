// Syntax tests from tva 5cd509f, with grammar cases adapted from Perl and JSONata.
#![allow(clippy::approx_constant)]
use helixexpr::ast::*;
use helixexpr::{Error, Kind, Value};
use std::ops::Range;

#[path = "support/discovery.rs"]
mod discovery;
#[path = "support/tva_names.rs"]
mod tva_names;

#[path = "syntax/ast.rs"]
mod ast;
#[path = "syntax/binary.rs"]
mod binary;
#[path = "syntax/builder.rs"]
mod builder;
#[path = "syntax/diagnostics.rs"]
mod diagnostics;
#[path = "syntax/expr.rs"]
mod expr;
#[path = "syntax/grouping.rs"]
mod grouping;
#[path = "syntax/lambda.rs"]
mod lambda;
#[path = "syntax/literal.rs"]
mod literal;
#[path = "syntax/parser.rs"]
mod parser;
#[path = "syntax/postfix.rs"]
mod postfix;
#[path = "syntax/precedence.rs"]
mod precedence;
#[path = "syntax/primary.rs"]
mod primary;
#[path = "syntax/tokens.rs"]
mod tokens;
#[path = "syntax/unary.rs"]
mod unary;
#[path = "syntax/util.rs"]
mod util;

fn reject(source: &str, kind: Kind, span: Range<usize>) {
    let expected = Error { kind, span };
    assert_eq!(parse(source).unwrap_err(), expected, "AST: {source:?}");
    assert_eq!(
        helixexpr::parse(source).unwrap_err(),
        expected,
        "program: {source:?}"
    );
}

fn value(source: &str, expected: Value) {
    let program = helixexpr::parse(source).unwrap().bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[]).unwrap(), expected, "{source:?}");
    }
}

#[test]
fn syntax_precedes_function_lookup_and_preserves_named_bindings() {
    let tree = parse("1 as @n; [@1, @n, @'two words', unregistered(@n) as @v]").unwrap();
    assert_eq!(
        tree.header_names(&["id".into()]),
        ["id", "n", "two words", "v"]
    );
    assert_eq!(
        parse("1 as @x; @x+1 as @x")
            .unwrap()
            .get_mutate_target()
            .as_deref(),
        Some("x")
    );
    assert!(helixexpr::parse("unregistered(@n)").is_err());
    assert!(parse("x => x+1").is_err());
    assert_eq!(parse("2 | pow(3,_)").unwrap().format(), "2 | pow(3, _)");
    assert_eq!(
        parse("2 | max(_+1,_*3)").unwrap().format(),
        "2 | max(_ + 1, _ * 3)"
    );
    assert_eq!(
        parse("[['x',@a],['y',2]]:x").unwrap().format(),
        r#"[["x", @a], ["y", 2]]:x"#
    );
}

#[test]
fn lambda_arity_is_independent_of_higher_order_calls() {
    for (src, want) in [
        ("(()=>42) as @f; @f()", 42),
        ("((x)=>@x+1) as @inc; @inc(2)", 3),
        ("((a,b,c)=>@a+@b*@c) as @f; @f(1,2,3)", 7),
    ] {
        let p = helixexpr::parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(helixexpr::Value::Int(want)));
        }
    }
    assert_eq!(
        helixexpr::parse("(x,y,x)=>@x").unwrap_err().kind,
        helixexpr::Kind::Duplicate
    );
    assert!(helixexpr::parse("(x,)=>@x").is_err());
}

#[test]
fn association_lists_are_arrays_in_the_syntax_tree() {
    let expr = parse("[['x',1],['x',2]]:x").unwrap();
    let Expr::Field(base, key) = expr else {
        panic!("expected a fixed key")
    };
    assert_eq!(key, "x");
    assert_eq!(
        *base,
        Expr::List(vec![
            Expr::List(vec![Expr::String("x".into()), Expr::Int(1)]),
            Expr::List(vec![Expr::String("x".into()), Expr::Int(2)]),
        ])
    );
    assert!(
        matches!(parse("lookup(@r,@key)").unwrap(), Expr::Call { name, args } if name=="lookup" && args.len()==2)
    );
}

#[test]
fn formatted_field_names_keep_required_quotes() {
    for source in [
        r#"@r:"unit price""#,
        r#"@r:"null""#,
        r#"@r:"01""#,
        r#"@r:"""#,
        r#"@r:'a"b'"#,
        r#"@r:"q"(1)"#,
    ] {
        let tree = parse(source).unwrap();
        assert_eq!(parse(&tree.format()).unwrap(), tree, "{source}");
    }
}
