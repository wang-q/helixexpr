# HelixExpr

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)
[![License](https://img.shields.io/github/license/wang-q/helixexpr)](LICENSE)
[![Latest tag](https://img.shields.io/github/v/tag/wang-q/helixexpr?sort=semver)](https://github.com/wang-q/helixexpr/tags)

HelixExpr is a small Rust expression engine for transforming structured data.
It provides a reusable parser, binder, evaluator and diagnostic system, plus
`hxe`, a command-line tool for applying expressions to TSV records.

The `helixexpr` Cargo package contains both the library and the `hxe`
executable. GitHub releases also provide prebuilt binaries. For the new
host API, use a [local checkout](#embed-in-rust) until its first release.

## What it does

- Parse expressions with variables, arrays, records, closures, pipelines and short-circuit conditions.
- Unpack fixed-length arrays in bindings and function parameters.
- Use [blocks](https://wang-q.github.io/helixexpr/#block-price) to keep intermediate bindings local to a calculation.
- Bind one expression to many input layouts and evaluate it repeatedly.
- Register host functions and keep state across rows with `Session`.
- Report errors against the original UTF-8 byte range.
- Process TSV files with `hxe`, including filtering, calculated columns, headers and multiple output modes.
- Run the same core evaluator natively or in the browser playground.

## Try it now

[Run this example in the playground](https://wang-q.github.io/helixexpr/#trace-values)
to see each number double before the pipeline adds up the results.

```helixexpr
eprint("Doubling each value");
[1, 2, 3]
  | map(x => print(@x * 2))
  | sum()
```

The playground shows the output separately from the result.

| Channel | What you see |
| --- | --- |
| Standard error | `Doubling each value` |
| Standard output | `2`, `4`, `6` on separate lines |
| Return value | `12` |

Each call to `print` returns the number it prints, so `map` passes `[2, 4, 6]`
to `sum`. Try replacing `print(@x * 2)` with `@x * 2`. The three lines
disappear and the result stays `12`.

For a multi-step callback, try `x => { @x * 2 as @n; print(@n) }`.
The last expression supplies the block's value. Add a semicolon after
`print(@n)` and each block returns `null`. The three lines still print
and `sum` returns `0`.

## Run `hxe`

With Rust 1.97.1 or newer, install the command from the repository root.

```sh
cargo install --locked --path .
hxe --version
```

Once the package is available on crates.io, `cargo install --locked helixexpr`
will install the same `hxe` command.

Evaluate one expression:

```sh
hxe -E 'map([1,2,3], x => @x * 2)'
# 2	4	6
```

An array result prints as tab-separated fields. To multiply each price by
its quantity, give the two items in each row a name. Each row must contain
exactly two items.

```sh
hxe -E '[[100,2],[50,3]] | map([price,qty] => @price * @qty) | sum()'
# 350
```

[Try splitting the orders into two groups](https://wang-q.github.io/helixexpr/#unpack-orders)
with `as [@orders,@skipped]`.

Use `-H` to read the header and `stdin` to filter records from a pipe.

```sh
printf 'sample\tdepth\na\t3\nb\t7\n' |
  hxe -HfE '@2 > 5' stdin
# sample	depth
# b	7
```

Process a file and add a calculated column:

```sh
hxe -HaE '@price / @carat as @unit' docs/data/diamonds-example.tsv
```

Use [`--inspect`](docs/cli/options.md#查看引用和检查列名) to check references,
column names and warnings without executing the script. The [CLI guide](docs/cli/README.md)
describes input selection, headers, output modes and protected output paths.

## Embed in Rust

For the development version, check out `helixexpr` next to your application
and add it to the application's `Cargo.toml`. Disable the default `cli`
feature to keep `clap`, `flate2` and `helixtsv` out of the library build.

```toml
[dependencies]
helixexpr = { path = "../helixexpr", default-features = false }
```

You can also [pin a Git tag](docs/host/README.md#通过-git-标签引入) for a
released revision. The `v0.1.1` tag predates `Program::eval_bindings`.

Parse and bind once, then reuse the program for multiple inputs:

```rust
use helixexpr::{parse, Value::{Int, List}};

let tree = parse("map(@positions, p => @p - @start)").unwrap();
let program = tree.bind(&["positions", "start"]).unwrap();
let positions = List([Int(180000000), Int(180000003), Int(180000010)].into());

assert_eq!(
    program.eval(&[positions, Int(180000000)]),
    Ok(Some(List([Int(0), Int(3), Int(10)].into()))),
);
```

On the development branch, [`Program::eval_bindings`](docs/host/README.md#读取程序结束时的绑定)
returns the optional result and all visible `as` bindings in one run. Use
`eval_bindings_with` when the program calls host functions.

See the [Rust host guide](docs/host/README.md) for reusable programs,
row sessions, custom functions, diagnostics and shared values.
If you match `ast::Expr` exhaustively, handle `Expr::Compound(body)`
for braced programs. The body retains all its statements.

## Documentation

[Documentation index](docs/README.md) · [Online manual](https://wang-q.github.io/helixexpr/library.html#manual)

- [Examples](docs/examples/README.md#按主题选示例) · [Word frequency](docs/examples/text-and-groups.md#word-frequency) · [Run-length encoding](docs/examples/text-and-groups.md#run-length-encoding) · [Pascal's triangle](docs/examples/stepwise-algorithms.md#pascals-triangle)
- [TSV workflows](docs/examples/README.md#记录查询与统计)
- [Language specification](docs/spec/README.md) · [Quick reference](docs/spec/quick.md)
- [Function index](docs/functions/README.md)
- [CLI guide](docs/cli/README.md)
- [Rust host guide](docs/host/README.md)
- [Design rationale and language comparisons](docs/design/README.md)

## Local development

Run the checks from the repository root. The default test run covers the
library and `hxe`. The second run checks the library on its own.

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --locked --no-default-features
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo package --locked -p helixexpr
```

To rebuild and preview the playground, install Python 3, Node.js 24 and the
`wasm32-wasip1` Rust target:

```sh
rustup target add wasm32-wasip1
python3 tools/pages.py
python3 tools/regressions.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/pages
```

The [maintenance guide](docs/maintenance/README.md) documents conformance
checks, host compatibility, release preparation and GitHub tag workflows.

## Project status

Current release: 0.1.1

GitHub Actions tests the source and the unpacked crate, installs `hxe`
from the crate and builds the browser playground. A full release uses
`cargo release` to publish `helixexpr` to crates.io and push the version
tag. GitHub Actions then builds the `hxe` binaries for that tag.
See [CHANGELOG.md](CHANGELOG.md) for release notes.

## License

HelixExpr is available under the [MIT License](LICENSE).
