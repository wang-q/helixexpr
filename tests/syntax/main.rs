// Syntax tests from tva 5cd509f, with cases adapted from CEL, Perl and JSONata.
#![allow(clippy::approx_constant)]
use helixexpr::ast::*;
use helixexpr::{Error, Kind, Value};
use std::ops::Range;
use support::check as value;

#[path = "../support/discovery.rs"]
mod discovery;
#[path = "../support/mod.rs"]
mod support;
#[path = "../support/tva_names.rs"]
mod tva_names;

mod ast;
mod binary;
mod blocks;
mod builder;
mod chains;
mod composition;
mod destructuring;
mod diagnostics;
mod display;
mod expr;
mod field_pipe;
mod grouping;
mod lambda;
mod literal;
mod namespaces;
mod options;
mod parser;
mod postfix;
mod precedence;
mod primary;
mod tokens;
mod unary;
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
fn window_step_option_preserves_named_form_in_format_and_headers() {
    for (source, formatted) in [
        (
            "window([1,2,3,4], 2, step=1)",
            "window([1, 2, 3, 4], 2, step=1)",
        ),
        (
            "[1,2,3,4] | window(2, step=1)",
            "[1, 2, 3, 4] | window(2, step=1)",
        ),
    ] {
        let tree = parse(source).unwrap();
        assert_eq!(tree.format(), formatted, "{source}");
        assert_eq!(parse(formatted).unwrap(), tree, "{source}");
        assert_eq!(tree.header_name(&[]), formatted, "{source}");
        assert_eq!(tree.header_names(&[]), [formatted], "{source}");
    }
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
            assert_eq!(q.eval(&[]), Ok(Some(helixexpr::Value::Int(want))));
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
