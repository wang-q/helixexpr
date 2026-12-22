# helixexpr

Current release: unreleased

See the [change log](CHANGELOG.md) for release notes.

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)

HelixExpr is a Rust expression engine for transforming data. Each semicolon
ends a statement and discards its value. A final expression without a semicolon
supplies the program's result. A row can travel as an ordered array of
key-value pairs, such as `[["id","001"],["x",2]]`.
Read a value with `@row:x` or `lookup(@row,"x")`.

Call a function directly with `abs(-1)` or pass a value through a pipe
with `-1 | abs()`. Both return `1`. For multiple steps, try
`@name | trim() | upper()`.

Embed the engine in Rust to evaluate a rule against many inputs, or use the
`hxe` command to filter TSV rows, add columns and keep running totals.

## Try it in the browser

[Open the playground](https://wang-q.github.io/helixexpr/) and select **Offsets**.
It converts genomic positions to offsets from the start of a region.

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

The result is `[0, 3, 10]`. Change the start to `179999999` and press
Ctrl+Enter or Command+Enter to get `[1, 4, 11]`.
Evaluation runs locally in a Web Worker. Select an error location to highlight the source.

## Documentation in Chinese

Use the [documentation index](docs/README.md) or read the [online manual](https://wang-q.github.io/helixexpr/library.html#manual).

- [Work through the tutorial](docs/examples/tutorial.md) from your first expression to [running a script on a TSV file](docs/examples/tutorial.md#保存脚本并处理-tsv).
- [Look up a function](docs/functions/README.md), [find a CLI option](docs/cli/options.md) or [troubleshoot a script](docs/examples/troubleshooting.md).
- [Process a TSV file with hxe](docs/cli/README.md) or try [common table tasks](docs/examples/README.md#表格处理实例).
- [Embed the engine in Rust](docs/host/README.md), [evaluate rows](docs/host/rows.md) or [register a function](docs/host/functions.md).
- [Look up language rules and worked examples](docs/spec/README.md).

## Embed in Rust

The `helixexpr` crate powers the `hxe` CLI. The crate is currently unpublished,
so add it as a [local path dependency](docs/host/README.md#从本地源码引入).

```rust
use helixexpr::{parse, Value::{Int, List}};

let tree = parse("map(@positions, p => @p - @start)").unwrap();
let program = tree.bind(&["positions", "start"]).unwrap();
let positions = List([Int(180000000), Int(180000003), Int(180000010)].into());
assert_eq!(program.eval(&[positions, Int(180000000)]),
           Ok(Some(List([Int(0), Int(3), Int(10)].into()))));
```

Reuse the program for each input. If the column order changes, bind the same
expression again or [rebind a session](docs/host/rows.md#行宽与列名).
Readers that already index their fields can implement [`TextRow`](docs/host/rows.md#按列号提供文本)
to supply just the columns the script references. To generate output headers
while checking a script, use [`parse_with_result_ast`](docs/host/README.md#不执行脚本也能取得列名).

`Value::Text` and `Value::List` use [immutable shared storage](docs/host/README.md#构造和共享文本与数组).
Convert a string or vector with `.into()`. Cloning a value shares its contents.

A successful evaluation yields `Some(value)` or `None`. For example, `null`
returns `Some(Value::Null)`, while `null;` returns `None`. Use
[`returns_value()`](docs/host/README.md#判断程序有没有返回值) to check before running.

With unbounded resources, the core language is
[Turing-complete](docs/design/README.md#计算能力与终止性). Functions can
[recurse](docs/spec/functions.md#用匿名函数递归) indefinitely. The Rust evaluator
reports `Limit` when evaluation exceeds its [depth or work budget](docs/spec/diagnostics.md#资源限制).
Time limits for native callbacks are up to the host.
Use [`with_source_id` and `eval_detailed`](docs/host/functions.md#定位回调和定义源码)
to locate a failing callback across scripts, including its input index.

The playground shows `print` and `eprint` in call order, separately from the result.
Browser calls to `env` and `cwd` return `null`. Plain `parse` keeps environment
functions disabled. For trusted native expressions, enable the standard environment
to read process variables and write to stdout and stderr.

```rust
use helixexpr::{parse_with_registry, standard};

let p = parse_with_registry("print(version());", standard::arity).unwrap().bind(&[]).unwrap();
let mut env = standard::Environment::native(env!("CARGO_PKG_VERSION"));
assert_eq!(p.eval_with(&[], &mut |name, args| env.call(name, args)), Ok(None));
```

## Examples and command line

- [Browse and run examples](https://wang-q.github.io/helixexpr/library.html)
  from the [example index](docs/examples/README.md) and [one-line reference](docs/examples/quick.md).
- Try [regular expressions](https://wang-q.github.io/helixexpr/#sample-ids),
  [UTC timestamps](https://wang-q.github.io/helixexpr/#utc) or
  [formatted labels](https://wang-q.github.io/helixexpr/#sample-labels).
- Try [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz),
  [word frequency](https://wang-q.github.io/helixexpr/#words) or
  [the prime sieve](https://wang-q.github.io/helixexpr/#sieve).
- [Search the language manual](https://wang-q.github.io/helixexpr/library.html#manual)
  or compare [all five output modes](docs/cli/README.md#用同一张表比较五种模式) on the same table.

Both packages are unpublished. To install the CLI from a checkout, run
`cargo install --locked --path cli` at the repository root. Check the installed
command with `hxe --version`.

Run the CLI from the repository root with Cargo as shown below. No data source means one evaluation.
Pass `stdin` explicitly to process a pipe. Only run trusted scripts.
Use [`--inspect`](docs/cli/options.md#查看引用和检查列名) to list references
and warnings about literal regex patterns, `fmt` templates and date formats
without executing the script. Add `-n` to check a column layout.

```sh
cargo run --locked -p hxe -- -E 'map([1,2,3], x => @x * 2)'
cargo run --locked -p hxe -- --inspect -n price,qty -E '@price * @qty'
cargo run --locked -p hxe -- --text-column @id -n id,price -r 001,30 -E '[@id,@price+1]'
cargo run --locked -p hxe -- -HaE '@price / @carat as @unit' docs/data/diamonds-example.tsv
printf 'a\t3\nb\t7\n' | cargo run --locked -p hxe -- -fE '@2 > 5' stdin
```

For a full-table workflow, [filter the 53,940-row diamonds table](docs/cli/README.md#筛选完整的钻石表)
or [process a month of flights](docs/examples/flights.md) and add a calculated
column while preserving missing values. Both TSV files are in the repository.

## Local development

Use Rust 1.97.1 or newer. The playground build also uses Python 3 and Node.js 24.

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo test --workspace --locked
rustup target add wasm32-wasip1
python3 tools/pages.py
python3 tools/regressions.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/pages
```

Visit http://127.0.0.1:8000/ and rebuild after edits. Workspace tests need
no local checkout of tva or HelixLang. They run the [conformance cases](tests/conformance/main.rs)
from the [specification appendix](docs/spec/cases.md), check function signatures
and execute the manual's CLI transcripts and Rust integration examples. The site build
checks examples and browser diagnostics. `tools/regressions.py` runs the
core tests on WASI, then compares the native and WASI results for
the original tva cases. The [maintenance guide](docs/maintenance/README.md)
shows which tests read each part of the manual.

The editor accepts up to 16,384 UTF-16 code units and stops a run after
three seconds. GitHub Actions checks pull requests and deploys the tested
static site from main.

The library and CLI share one Git tag per release. See the
[release checklist](docs/maintenance/README.md#发布前核对) for verification
and instructions for pinning a dependency to a tag.

## Project background

helixexpr is a standalone Rust expression engine derived from tva expr.
It carries forward tva's general-purpose language and functions, replaces
the Pest parser with Chumsky, and reworks evaluation to preserve numeric
precision and fix inconsistencies in the original implementation.
See the [design principles](docs/design/README.md) for the pure expression core,
evaluation order, and [how hxe and tva divide the work](docs/design/hosts.md#项目分工).
See how to [update scripts written for tva or earlier HelixExpr versions](docs/maintenance/migration.md).
