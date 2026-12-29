# HelixExpr

[![Build](https://github.com/wang-q/helixexpr/actions/workflows/build.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/build.yml)
[![Playground](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml/badge.svg)](https://github.com/wang-q/helixexpr/actions/workflows/pages.yml)
[![License](https://img.shields.io/github/license/wang-q/helixexpr)](LICENSE)
[![Latest tag](https://img.shields.io/github/v/tag/wang-q/helixexpr?sort=semver)](https://github.com/wang-q/helixexpr/tags)

HelixExpr is a small Rust expression engine for transforming structured data.
It provides a reusable parser, binder, evaluator and diagnostic system, plus
`hxe`, a command-line tool for applying expressions to TSV records.

The [`helixexpr` package on crates.io](https://crates.io/crates/helixexpr)
contains both the [Rust library](#embed-in-rust) and the [`hxe` command](#run-hxe).
[GitHub releases](https://github.com/wang-q/helixexpr/releases) also provide
prebuilt binaries.

## What it does

- Parse expressions with variables, arrays, records, closures, pipelines and short-circuit conditions.
- Load static libraries explicitly with `imports::Graph` or [`hxe --imports DIR`](docs/cli/options.md#试用静态导入). Ordinary parsing never reads files. The [field path example](examples/library/locations.hxe) imports a [reusable reader](examples/library/field_path.hxe) for nested records.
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

With Rust 1.97.1 or newer, install `hxe` from crates.io.

```sh
cargo install --locked helixexpr
hxe --version
```

To install from a local checkout, run `cargo install --locked --path .`
in the repository root.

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

To add a calculated column, run this command from the repository root
with the [sample data](docs/data/diamonds-example.tsv).

```sh
hxe -HaE '@price / @carat as @unit' docs/data/diamonds-example.tsv
```

Use [`--inspect`](docs/cli/options.md#查看引用和检查列名) to check references,
column names and warnings without executing the script. The [CLI guide](docs/cli/README.md)
describes input selection, headers, output modes and protected output paths.

## Embed in Rust

Add `helixexpr` to your application's `Cargo.toml`. Disable default features
to keep `clap`, `flate2` and `helixtsv` out of the library build.

```toml
[dependencies]
helixexpr = { version = "0.2.3", default-features = false }
```

For development, you can also use a [local checkout](docs/host/README.md#从本地源码引入)
or [pin a Git tag](docs/host/README.md#通过-git-标签引入).

This checkout enables `cli` and `probability` by default. The latter
provides [distributions](docs/functions/probability.md) and
[statistics](docs/functions/statistics.md) without extra dependencies.
For a library-only build, enable just `probability` as shown below.
Releases through 0.2.2 do not include this feature.

```toml
helixexpr = { path = "../helixexpr", default-features = false, features = ["probability"] }
```

Use `map([0.025,0.5,0.975],dist:normal_quantile)` for theoretical quantiles.
Use `stat:quantile(@xs,0.25)` for the lower quartile of observed data.
`dist:normal_sample(1000,42,mean=10,sd=2)` generates a repeatable sample.
Each call starts from its explicit seed.

Parse and bind once, then reuse the program for multiple inputs:

```rust
use helixexpr::{parse, Value::{Int, List}};

fn main() {
    let tree = parse("map(@positions, p => @p - @start)").unwrap();
    let program = tree.bind(&["positions", "start"]).unwrap();
    let positions = List([Int(180000000), Int(180000003), Int(180000010)].into());

    assert_eq!(
        program.eval(&[positions, Int(180000000)]),
        Ok(Some(List([Int(0), Int(3), Int(10)].into()))),
    );
}
```

Since 0.1.2, [`Program::eval_bindings`](docs/host/README.md#读取程序结束时的绑定)
returns the optional result and all visible `as` bindings in one run. Use
`eval_bindings_with` when the program calls host functions.

Hosts can share a [`WorkBudget`](docs/host/README.md#跨程序共享工作量)
across programs with `eval_detailed_in`, `eval_bindings_in` and `eval_segments_in`.
Use `remaining()` to measure charges across calls. For a [breakdown by source location](docs/host/README.md#按源码位置查看工作量),
create the budget with `WorkBudget::profiled()` and read `sites()` after success or failure.
Reuse one `Arc<str>` with `with_source_id` across segments of a source. Separately
allocated labels keep same-named libraries and external functions distinct.

Use [`embed::Source`](docs/host/README.md#从宿主文档读取表达式)
to read individual expressions at byte offsets in a host document.
`Expression::bind_scoped` keeps the host's lexical bindings separate from
the original input row. Use `Source::sequence_with` and
`Program::eval_segments_with` to observe bindings across host statements
under a single work budget.

Use [qualified names](docs/spec/functions.md#注册函数的全名)
to pass registered functions as values, as in `map([-2,3], std:abs)`.
Calls can omit `std:`. A host can override `abs(-2)`, while `std:abs(-2)`
always selects the built-in. Register fixed-arity host functions under an
application prefix such as `app:`. The `std:`, `str:` and `date:` namespaces
are reserved. The only host entry in them is the optional `date:now` clock.
The `probability` feature also reserves all of `dist:` and `stat:`. Hosts can
use those prefixes for their own functions when the feature is disabled.

`len(x)` and `std:len(x)` count the outer items of `list(x)`.
Both `null` and `[]` count as zero. A string, including `""`, counts as one.
Use `str:len("上海")` to count Unicode scalar values (2) or
[`str:byte_len("上海")`](docs/functions/text.md#strbyte_len) to count UTF-8 bytes (6).
Use `count(xs)` to require an actual list.

Use `take`, `drop`, `reverse`, `contains` and `concat` for lists. Use their
`str:` counterparts for strings. For example, `reverse(["上海","北京"])`
reorders the cities and `map(["上海","北京"],str:reverse)` reverses the
characters in each name. `is_empty("")` is false because the string counts
as one item. `str:is_empty("")` is true.

[String functions](docs/functions/text.md) require the `str:` prefix in calls,
pipelines and function values. For example, `" a,b " | str:trim() | str:split(",")`
returns `["a","b"]`. Use `map(["a","b"],str:upper)` to uppercase each item.
Text arguments must be strings, including for `str:trim`, `str:upper` and
`str:lower`. Convert explicitly with `str:upper(str(true))` to get `"TRUE"`.
Value conversion (`str`), list joining (`join`) and formatting (`fmt`) stay in `std`.

[Date functions](docs/functions/datetime.md) use the `date:` prefix.
Read text with `date:parse(s, format)` or `date:from_rfc3339(s)`, then format
the UTC instant with `date:format(t, format)`. For example,
`date:from_rfc3339("2024-03-01T01:00:00+08:00") | date:format("%F")`
returns `"2024-02-29"`. Build UTC midnight from date fields with
`date:make(year, month, day)`, query month lengths with
`date:days_in_month(year, month)`, inspect weekdays with `date:weekday(t)`
(1 for Monday through 7 for Sunday), extract UTC integer fields with
`date:year(t)`, `date:month(t)`, `date:day(t)`, `date:day_of_year(t)`,
`date:hour(t)`, `date:minute(t)` and `date:second(t)`, shift by whole
seconds with `date:add_seconds(t, n)`, and floor to UTC boundaries with
`date:floor(t, unit)`. Plain `parse` has no clock. Hosts can register
`date:now` on its own with exactly zero arguments and no named options,
or use the [standard environment](docs/host/functions.md#注册标准环境).

Use [`str:eq`, `str:ne`, `str:lt`, `str:le`, `str:gt` and `str:ge`](docs/functions/text.md#文本比较)
to compare two strings in Unicode scalar order. For example, `str:lt("10","2")`
returns `true` and `10 < 2` returns `false`. `str:eq(10,"10")` raises `Type`.
Use `str:eq(str(10),"10")` to compare spellings or `10 == "10"` to compare values.

[`min` and `max`](docs/functions/numbers.md#min-和-max) compare numbers or
datetimes and skip `null`. Convert numeric strings and booleans explicitly.
For example, `min(int("10"),int("2"))` returns `2`.
[`str:min` and `str:max`](docs/functions/text.md#strmin-和-strmax) compare
two strings in Unicode scalar order. `str:min("10","2")` returns `"10"`.
Both work as callbacks, as in `reduce(["S03","S01"],"S05",str:min)`.

Built-ins and lambdas can take [named options](docs/spec/functions.md#声明命名选项).
For example, `((x, factor=2) => @x * @factor) as @scale; 3 | @scale(factor=4)`
returns `12`. The same function works as a unary callback in `map([1,2], @scale)`.
`Function::arity()` counts positional parameters. Both `Function` and `Closure`
expose `option_names()`, `call_with_options` and `call_detailed_with_options`.

For example, `range(0,6,step=2)` returns `[0,2,4]`. Check the
[function index](docs/functions/README.md) for the positional parameters
and named options, or inspect them with `builtin_arity` and `builtin_named_arguments`.

`ast::parse` preserves [named arguments](docs/host/functions.md#宿主的命名参数)
even for unregistered functions. Use `parse` to check static calls, or declare
host options on `embed::Source` and call `Source::program_with_result_ast`
to get the checked program and its result syntax. Built-ins, hosts and known
lambdas all check nested calls first, then positional counts and option names.
Known higher-order built-ins also check callback arity, even through local
aliases or a pipe placeholder. For example, `std:pow | map(@xs,_)` fails
before evaluation. Use `map(@xs,x=>pow(@x,2))` to square each number.
`filter` and `partition` use the same truth test for callback results.

In `hxe` and the playground, `print` and `eprint` accept `sep` and `end`.
For example, `print("a", 42, sep="\t", end="")` writes two tab-separated
fields without a trailing newline and returns `42`. To enable these options
in Rust, pair `standard::source` with `Environment::call_with_options`.

See the [Rust host guide](docs/host/README.md) for reusable programs,
row sessions, custom functions, diagnostics and shared values.
If you match `ast::Expr` exhaustively, handle `Expr::Compound(body)`
for braced programs, `Expr::NamedArgument { name, value }` for named arguments
and `Expr::FunctionRef(name)` for qualified function values.
The `options` field of `Expr::Lambda` stores names and default expressions
in declaration order. Use `options: vec![]` for a positional-only lambda.

You can [pipe into a function stored in a field](docs/spec/functions.md#调用字段中的函数),
as in `[["inc", x => @x+1]] as @ops; 2 | @ops:inc()`. This returns `3`.
When matching `ast::PipeRight` exhaustively, handle `Apply` by visiting
both the field expression in `callee` and the explicit arguments in `args`.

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
library and `hxe`. The other runs check each optional feature in isolation
and the library with both disabled.

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --locked --no-default-features
cargo test --locked --no-default-features --features probability
cargo test --locked --no-default-features --features cli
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

To also check a library-only WebAssembly build for non-WASI hosts, run

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --lib --target wasm32-unknown-unknown --no-default-features --features probability
```

The [maintenance guide](docs/maintenance/README.md) documents conformance
checks, host integration, release preparation and GitHub tag workflows.

## Project status

Current release: 0.2.3

GitHub Actions tests the source and the unpacked crate, installs `hxe`
from the crate and builds the browser playground. A full release uses
`cargo release` to publish `helixexpr` to crates.io and push the version
tag. GitHub Actions then builds the `hxe` binaries for that tag.
See [CHANGELOG.md](CHANGELOG.md) for release notes.

## License

HelixExpr is available under the [MIT License](LICENSE).
