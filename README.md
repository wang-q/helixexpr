# helixexpr

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)

HelixExpr is a Rust expression engine for transforming data. Each successful
evaluation returns a value, such as a number, text or an array. A row can travel
as an ordered array of key-value pairs, such as `[["id","001"],["x",2]]`.
Read a value with `@row:x` or `lookup(@row,"x")`.

Embed the engine in Rust to evaluate a rule against many inputs, or use the
`hxe` command to filter TSV rows, add columns and keep running totals.

## Try it in the browser

[Open the playground](https://wang-q.github.io/helixexpr/) and paste this expression.
It converts genomic positions to offsets from the start of a region.

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions | map(p => @p - @start)
```

Press Ctrl+Enter or Command+Enter. The result is `[0, 3, 10]`.
Change the start to `179999999` and run again to get `[1, 4, 11]`.
Evaluation runs locally in a Web Worker. Select an error location to highlight the source.

## Documentation in Chinese

- [First expression](docs/LANGUAGE.md#第一条表达式) and [language guide](docs/LANGUAGE.md)
- [Compare HelixExpr with CEL, Starlark, Luau, JSONata, jq and Perl](docs/COMPARISON.md)
  on the same data, from filtering rows to handling missing values and tracking running totals
- [Language specification](docs/SPEC.md), [grammar](docs/spec/02-grammar.md) and
  [executable conformance cases](tests/conformance.rs)
- [Literals](docs/expr/literals.md), [variables and columns](docs/expr/variables.md),
  [operators](docs/expr/operators.md), [functions](docs/expr/functions.md),
  [formatting](docs/expr/fmt.md), [syntax](docs/expr/syntax.md) and
  [Rosetta Code](docs/expr/rosetta.md)
- [Runnable examples](docs/EXAMPLES.md) and [quick reference with expected results](docs/QUICK.md)
- [Embed in Rust](docs/HOST.md) with typed inputs, table rows and diagnostics
- [Run expressions and scripts with hxe](docs/CLI.md)
- [Design principles](docs/DESIGN.md) and [migration from tva](docs/MIGRATION.md)

## Embed in Rust

The `hxe` CLI uses the `helix-expr` crate in this workspace. The crate is
currently unpublished. See the [integration guide](docs/HOST.md) for a local
path dependency and runnable Rust examples.

```rust
use helix_expr::{parse, Value::{Int, List}};

let tree = parse("map(@positions, p => @p - @start)").unwrap();
let program = tree.bind(&["positions", "start"]).unwrap();
let positions = List(vec![Int(180000000), Int(180000003), Int(180000010)]);
assert_eq!(program.eval(&[positions, Int(180000000)]),
           Ok(List(vec![Int(0), Int(3), Int(10)])));
```

With unbounded resources, the core language is
[Turing-complete](docs/DESIGN.md#计算能力与终止性). Functions can
[recurse](docs/expr/syntax.md#用匿名函数递归) indefinitely. The Rust evaluator
reports `Limit` when evaluation exceeds its [depth or work budget](docs/spec/09-limits.md).
Time limits for native callbacks are up to the host.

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

## Examples and command line

- [Browse and run examples](https://wang-q.github.io/helixexpr/library.html)
  from the [handbook](docs/EXAMPLES.md) and [one-line reference](docs/QUICK.md).
- Try [regular expressions](https://wang-q.github.io/helixexpr/#sample-ids),
  [UTC timestamps](https://wang-q.github.io/helixexpr/#utc) or
  [formatted labels](https://wang-q.github.io/helixexpr/#sample-labels).
- Try [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz),
  [word frequency](https://wang-q.github.io/helixexpr/#words) or
  [the prime sieve](https://wang-q.github.io/helixexpr/#sieve).
- [Search the language manual](https://wang-q.github.io/helixexpr/library.html#manual)
  or compare [all five output modes](docs/CLI.md#用同一张表比较五种模式) on the same table.

Run the CLI from the repository root. No data source means one evaluation.
Pass `stdin` explicitly to process a pipe. Only run trusted scripts.

```sh
cargo run --locked -p hxe -- -E 'map([1,2,3], x => @x * 2)'
cargo run --locked -p hxe -- -HaE '@price / @carat as @unit' docs/data/diamonds.tsv
printf 'a\t3\nb\t7\n' | cargo run --locked -p hxe -- -fE '@2 > 5' stdin
```

## Local development

Use Rust 1.97.1 or newer. The playground build also uses Python 3 and Node.js 22.

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
rustup target add wasm32-wasip1
python3 tools/pages.py
python3 tools/regressions.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/pages
```

Visit http://127.0.0.1:8000/ and rebuild after edits. Workspace tests run the
conformance cases from the [language specification](docs/SPEC.md), check
function signatures and execute the manual's CLI examples. The site build
checks examples and browser diagnostics. `tools/regressions.py` runs the
core tests on WASI, then compares the native and WASI results for
the original tva cases.
The editor accepts up to 16,384 UTF-16 code units and stops a run after
three seconds. GitHub Actions checks pull requests and deploys the tested
static site from main.

## Project background

helixexpr is a standalone Rust expression engine derived from tva expr.
It carries forward tva's general-purpose language and functions, replaces
the Pest parser with Chumsky, and reworks evaluation to preserve numeric
precision and fix inconsistencies in the original implementation.
See the [design principles](docs/DESIGN.md) for the pure expression core,
evaluation order, and [how hxe and tva divide the work](docs/PROJECTS.md).
