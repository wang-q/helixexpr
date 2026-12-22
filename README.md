# HelixExpr

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)
[![License](https://img.shields.io/github/license/wang-q/helixexpr)](LICENSE)
[![Latest tag](https://img.shields.io/github/v/tag/wang-q/helixexpr?sort=semver)](https://github.com/wang-q/helixexpr/tags)

HelixExpr is a small Rust expression engine for transforming structured data.
It provides a reusable parser, binder, evaluator and diagnostic system, plus
`hxe`, a command-line tool for applying expressions to TSV records.

The project is distributed from GitHub tags. The crates are intentionally not
published to crates.io. Pin a dependency to a tag when another project needs a
stable source revision.

## What it does

- Parse expressions with variables, arrays, records, closures, pipelines and short-circuit conditions.
- Bind one expression to many input layouts and evaluate it repeatedly.
- Register host functions and keep state across rows with `Session`.
- Report errors against the original UTF-8 byte range.
- Process TSV files with `hxe`, including filtering, calculated columns, headers and multiple output modes.
- Run the same core evaluator natively or in the browser playground.

## Try it now

Open the [browser playground](https://wang-q.github.io/helixexpr/) to edit and
run examples locally in your browser. The [documentation index](docs/README.md)
and [online manual](https://wang-q.github.io/helixexpr/library.html#manual) cover
the language, functions and command-line workflows.

A short expression can bind values, transform an array and return the result:

```text
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

```text
[0, 3, 10]
```

## Run `hxe`

Build the CLI from a checkout with Rust 1.97.1 or newer:

```sh
cargo install --locked --path cli
hxe --version
```

Evaluate one expression:

```sh
hxe -E 'map([1,2,3], x => @x * 2)'
# [2,4,6]
```

Filter TSV records by explicitly naming standard input:

```sh
printf 'sample\tdepth\na\t3\nb\t7\n' |
  hxe -fE '@2 > 5' stdin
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

## Use the library

Add the Git repository and pin a release tag in the consuming project's
`Cargo.toml`:

```toml
[dependencies]
helixexpr = { git = "https://github.com/wang-q/helixexpr.git", tag = "vX.Y.Z" }
```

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

See the [Rust host guide](docs/host/README.md) for reusable programs,
row sessions, custom functions, diagnostics and shared values. See the
[migration guide](docs/maintenance/migration.md) for scripts coming from TVA
or earlier HelixExpr versions.

## Documentation

- [Tutorial](docs/examples/tutorial.md)
- [Language specification](docs/spec/README.md)
- [Function index](docs/functions/README.md)
- [CLI guide](docs/cli/README.md)
- [Rust host guide](docs/host/README.md)
- [Examples](docs/examples/README.md)
- [Design and compatibility notes](docs/design/README.md)

## Development

The workspace contains the `helixexpr` library and the `hxe` CLI. Run the core
checks from the repository root:

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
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

HelixExpr is an active development project. The current branch is prepared for
GitHub-tagged releases. GitHub Actions tests the workspace and builds the
browser playground. See [CHANGELOG.md](CHANGELOG.md) for release notes.

## License

HelixExpr is available under the [MIT License](LICENSE).
