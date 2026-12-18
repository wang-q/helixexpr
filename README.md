# helixexpr

A Rust expression evaluator for HelixLang and tva. The crate is named
`helix-expr` and is currently unpublished. Both hosts still use their own
evaluators in production.

```rust
use helix_expr::{parse, Value::{Int, List}};

let tree = parse("map(@positions, p => @p - @start)").unwrap();
let program = tree.bind(&["positions", "start"]).unwrap();
let positions = List(vec![Int(180000000), Int(180000003), Int(180000010)]);
assert_eq!(program.eval(&[positions, Int(180000000)]),
           Ok(List(vec![Int(0), Int(3), Int(10)])));
```

Run `cargo test` without either host checkout. See the
[language guide](docs/LANGUAGE.md) for syntax, values and diagnostics.
