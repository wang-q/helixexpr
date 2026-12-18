// Syntax and structure tests ported from tva 5cd509f.
#![allow(clippy::approx_constant)]
use helix_expr::ast::*;

#[path = "syntax/ast.rs"]
mod ast;
#[path = "syntax/binary.rs"]
mod binary;
#[path = "syntax/builder.rs"]
mod builder;
#[path = "syntax/expr.rs"]
mod expr;
#[path = "syntax/lambda.rs"]
mod lambda;
#[path = "syntax/literal.rs"]
mod literal;
#[path = "syntax/parser.rs"]
mod parser;
#[path = "syntax/postfix.rs"]
mod postfix;
#[path = "syntax/primary.rs"]
mod primary;
#[path = "syntax/unary.rs"]
mod unary;
#[path = "syntax/util.rs"]
mod util;

#[test]
fn syntax_precedes_function_lookup_and_preserves_named_bindings() {
    let tree = parse("1 as @n; [@1, @n, @'two words', lookup(@n) as @v]").unwrap();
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
    assert!(helix_expr::parse("lookup(@n)").is_err());
    assert!(parse("x => x+1").is_err());
    assert_eq!(parse("2 | pow(3,_)").unwrap().format(), "2 | pow(3, _)");
    assert_eq!(
        parse("2 | max(_+1,_*3)").unwrap().format(),
        "2 | max(_ + 1, _ * 3)"
    );
    assert_eq!(parse("{x:@a,y:2}:x").unwrap().format(), "{x: @a, y: 2}:x");
}

#[test]
fn lambda_arity_is_independent_of_higher_order_calls() {
    for (src, want) in [
        ("(()=>42) as @f; @f()", 42),
        ("((x)=>@x+1) as @inc; @inc(2)", 3),
        ("((a,b,c)=>@a+@b*@c) as @f; @f(1,2,3)", 7),
    ] {
        let p = helix_expr::parse(src).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(helix_expr::Value::Int(want)));
        }
    }
    assert_eq!(
        helix_expr::parse("(x,y,x)=>@x").unwrap_err().kind,
        helix_expr::Kind::Duplicate
    );
    assert!(helix_expr::parse("(x,)=>@x").is_err());
}
