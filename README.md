# helixexpr

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)

[Open the playground](https://wang-q.github.io/helixexpr/) to edit and run examples.
The browser runs the Rust evaluator locally in a Web Worker. Select an error
location to highlight its source. Use Ctrl+Enter or Command+Enter to run again.

helixexpr is a standalone Rust expression engine derived from tva expr.
It carries forward tva's general-purpose language and functions, replaces
the Pest parser with Chumsky, and reworks evaluation to preserve numeric
precision and fix inconsistencies in the original implementation.
See the [design principles](docs/DESIGN.md) for the pure expression core,
evaluation order, and the responsibilities of tva and HelixLang.

The crate is named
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

The playground shows `print` and `eprint` in call order, separately from the result.
Browser calls to `env` and `cwd` return `null`. Plain `parse` keeps environment
functions disabled. For trusted native expressions, enable the standard environment
to read process variables and write to stdout and stderr.

```rust
use helix_expr::{parse_with_registry, standard};

let p = parse_with_registry("print(version())", standard::arity).unwrap().bind(&[]).unwrap();
let mut env = standard::Environment::native(env!("CARGO_PKG_VERSION"));
p.eval_with(&[], &mut |name, args| env.call(name, args)).unwrap();
```

Run `cargo test` without either host checkout. See the
[language guide](docs/LANGUAGE.md) for syntax, values and diagnostics.
See the [tva migration checklist](docs/MIGRATION.md) for coverage and differences.

## Examples and tva compatibility

- [Browse and run examples](https://wang-q.github.io/helixexpr/library.html)
  from the [handbook](docs/EXAMPLES.md) and [one-line reference](docs/QUICK.md).
- Try [regular expressions](https://wang-q.github.io/helixexpr/#sample-ids),
  [UTC timestamps](https://wang-q.github.io/helixexpr/#utc) or
  [formatted labels](https://wang-q.github.io/helixexpr/#sample-labels).
- Try [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz),
  [word frequency](https://wang-q.github.io/helixexpr/#words) or
  [the prime sieve](https://wang-q.github.io/helixexpr/#sieve).
- [Search the tva reference](https://wang-q.github.io/helixexpr/library.html#tva)
  or read the [original chapters](reference/tva/README.md).
  Shell commands and file processing require tva.

## Local development

Use Rust 1.97.1 or newer. The playground build also uses Python 3 and Node.js 22.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
rustup target add wasm32-wasip1
python3 tools/pages.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/pages
```

Visit http://127.0.0.1:8000/ and rebuild after edits. The build compares each handbook
example on native Rust and WebAssembly, then checks browser diagnostics.
The editor accepts up to 16,384 UTF-16 code units and stops a run after
three seconds. GitHub Actions checks pull requests and deploys the tested
static site from main.
