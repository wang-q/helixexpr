# Change Log

## Unreleased - ReleaseDate

## 0.2.3 - 2026-12-29

### Probability and statistics

- Add 40 `dist:` functions for ten distributions, including direct upper
  tails, quantiles and reproducible samples with explicit seeds.
- Keep adjacent integer positions distinct in uniform and normal laws.
  Preserve discrete quantile jumps and resolve near-one ties in the
  smaller tail.
- Add 15 `stat:` functions for descriptive statistics, six hypothesis tests
  and p-value adjustment. Paired calculations retain complete observations.
  Pearson tests use residuals even when the reported correlation rounds
  to 1 or -1.
- Built-ins accept multiple named options in direct calls, pipelines and
  function values. Explicit arguments are evaluated in source order.
- The default `probability` feature reserves `dist:` and `stat:` and adds
  no dependencies. Library hosts can enable it independently of `cli`.
  Disable it to register custom functions under those prefixes.
- Report non-convergent numerical calculations as `LimitReason::Iterations`.

## 0.2.2 - 2026-12-27

### Rust library

- Hosts can set a shared evaluation limit with `WorkBudget::new(limit)`.
  Intermediate segment observations get a separate allowance of the same
  size. Both allowances still default to 1,000,000 units each.
- `with_profile()` enables source-level profiling without resetting the
  budget or existing records. `charged()` reports total evaluation work
  since construction, including work before profiling began and work
  charged before errors.

## 0.2.1 - 2026-12-27

### Functions and pipelines

- Calls can omit the `std:` prefix. Pass functions by qualified name, as
  in `map([-2,3],std:abs)`. A pipeline such as `@rows | @lib:mean()`
  can call a function stored in a field.
- Lambdas can declare named options with defaults, such as `(x,k=2)=>@x*@k`.
- Specify both endpoints in `range(0,10)`. Name optional arguments on
  `range` and `window` (`step=`), `slice` (`end=`), `str:substr` (`length=`),
  `str:truncate` (`suffix=`) and `str:regex_extract` (`group=`).
- Static checks follow function and callback signatures through aliases
  and pipe placeholders. `take_while` and `take_until` can stop upstream
  callbacks early even when called through local aliases.

### Built-ins

- `list(x)` keeps lists, turns `null` into `[]` and wraps every other value
  as one item. `len` and `is_empty` follow this rule. `default(x,y)`
  evaluates `y` only when `x` is `null`.
- `take`, `drop`, `reverse`, `contains` and `concat` operate on lists.
  `concat` skips `null`. `partition` uses the same truth test as `filter`.
- String operations use `str:` and require strings. `str`, `join` and `fmt`
  stay in `std`. `str:len` replaces `char_len`. For `"上海"`, `len` counts one
  item, `str:len` counts two Unicode scalars and `str:byte_len` counts six
  UTF-8 bytes. `str:truncate` includes the suffix in its length limit.
- `str:eq`, `str:ne`, `str:lt`, `str:le`, `str:gt` and `str:ge` replace infix
  text comparisons. Use `str:min` and `str:max` for strings, and `min` and
  `max` for numbers or datetimes.
- Scalar math requires numbers. `pow(x,y)` replaces `**`. With integer
  inputs and a nonnegative exponent, it returns an exact integer when
  the result fits in `i64`.
- `date:parse`, `date:format` and `date:now` replace `strptime`, `strftime`
  and `now`. New UTC functions parse RFC 3339 timestamps, construct dates,
  extract calendar and time fields, add seconds and round down to a unit.

### Rust library and hxe

- The AST adds `Expr::FunctionRef`, `PipeRight::Apply` and an `options`
  field on `Expr::Lambda`. Powers and text comparisons use `Expr::Call`.
  `ast::parse` checks syntax. Use `parse` for static signature checks.
- Hosts can register qualified names outside `std:`, `str:` and `date:`,
  plus the optional `date:now` clock.
- Query `builtin_named_arguments` for built-in options. `Function` and
  `Closure` accept named arguments.
- `Value::concat` joins lists and skips `Value::Null`.
- `hxe --inspect` and the Rust inspection API check literal regex patterns
  and date formats through known function references and aliases.

## 0.1.7 - 2026-12-26

### Rust library

- Use `WorkBudget::remaining()` before and after a call to measure evaluation
  work charged, even when the call fails. The reading excludes the separate
  allowance for intermediate segment observations.
- Use `WorkBudget::profiled()` and `sites()` to inspect visits, inclusive
  work and exclusive work after successful or failed evaluations. Sites
  with the same label and byte span stay separate across distinct source
  identities. Clone one `Arc<str>` to combine visits across repeated parses.

## 0.1.6 - 2026-12-25

### Rust library

- Hosts can share a `WorkBudget` across independent programs with
  `Program::eval_detailed_in`, `Program::eval_bindings_in` and
  `Program::eval_segments_in`. Work already done stays charged on failure.
  Intermediate closure exports share a separate allowance. Each evaluation
  keeps its own bindings and diagnostics.

- Opt into static library declarations with `embed::Source::imports` and
  `imports::Graph`. Hosts supply source identities and contents. Libraries
  initialize once per plan execution and can export closures.
- Compare `Graph::source_id` with diagnostic source IDs using `Arc::ptr_eq`
  to distinguish imported functions from same-named external functions.
- Library initialization failures now report a verified in-graph call site
  for external closures and preserve the original error in `Failure::detail`.
- Use `Session::eval_once_with_budget` to share work with initialization.

### hxe

- Add experimental `--imports DIR` for static imports. Check dependencies
  without executing them and protect their files from output writes.

## 0.1.5 - 2026-12-25

This release retries the interrupted 0.1.4 release with no code changes.
It includes named arguments for host functions, `step` for `window`, and
`sep` and `end` for `print` and `eprint`.

**Breaking change for Rust hosts upgrading from 0.1.3:** Exhaustive matches
on `ast::Expr` must handle `Expr::NamedArgument { name, value }`. See the
0.1.4 notes below for the full API and migration details.

## 0.1.4 - 2026-12-25

### Rust library

- **Breaking change:** Exhaustive matches on `ast::Expr` must handle
  `Expr::NamedArgument { name, value }`. Visitors should traverse `value`
  to inspect the expression on the right of `=`.
- `embed::Source::with_named_arguments` lets hosts declare which functions
  accept trailing `key=expression` arguments. The registered arity still
  counts only positional arguments. Opted-in callbacks receive one extra
  list of `[key, value]` pairs in source order, empty when no names are given.
- `embed::Source::program_with_result_ast` returns the parsed expression
  and an optional syntax tree for the result, preserving named arguments.
- Pair `standard::source` with `Environment::call_with_options` to enable
  named output options. Existing hosts using `parse_with_registry` and
  `Environment::call` keep the positional output API.

### Expressions

- `window(xs, size, step=2)` accepts the same stride as `window(xs, size, 2)`.
  Supplying both forms reports `Duplicate` at the conflicting `step`.

### hxe and playground

- `print` and `eprint` accept `sep` and `end` to control the separator and
  ending text. Both still return the last positional value. For example,
  `print("a", 42, sep="\t", end="")` writes two tab-separated fields
  without a newline and returns `42`.
- Native `print` flushes partial lines so that redirected output stays in
  call order with `eprint` and flush failures surface at the call site.

## 0.1.3 - 2026-12-24

### Rust library

- `embed::Source` tokenizes a host document once and reads whole programs,
  expression prefixes and binding targets at the original byte offsets.
- `Expression::bind_scoped` separates enclosing locals from physical input
  columns and extra host values, including quoted stream columns.
- `Source::sequence_with` and `Program::eval_segments_with` share lexical
  scope, inputs and work across source ranges separated by host statements.
  Intermediate function captures share a separate limit and preserve the
  program's final capture order and budget.
- `Expression::declarations`, `Source::prefix_in` and `Source::sequence_in`
  preserve static function arities in nested host scopes.
- `embed::field_key` reads a token using the selector's field-name rules.

## 0.1.2 - 2026-12-24

### Rust library

- `Program::eval_bindings` and `Program::eval_bindings_with` return the optional
  result and final visible `as` bindings from a single evaluation. Hosts can
  pass values and closures to later programs even after a trailing semicolon.

### Packaging

- The `helixexpr` package now includes `hxe` under the default `cli` feature.
  Install it from the repository root with `cargo install --locked --path .`
  or build it with `cargo build --locked --bin hxe`. Rust hosts can set
  `default-features = false` to omit the CLI dependencies.
- CI tests the unpacked crate and installs `hxe` from it. GitHub Releases
  continue to provide prebuilt binaries.
- Executing a release with `cargo release` now publishes `helixexpr` to
  crates.io by default. Use `--no-publish` for a GitHub-only release.

## 0.1.1 - 2026-12-23

### Release fixes

- `cargo release` now pushes the release commit and version tag by default,
  triggering the GitHub Release workflow.
- The release page now appears once version checks and tests pass. Linux,
  macOS, and Windows binaries become available as each build finishes, even
  if another platform is queued or fails. `SHA256SUMS` follows once all three
  builds succeed.

This patch leaves the expression language and `hxe` behavior unchanged.

## 0.1.0 - 2026-12-23

The first release of HelixExpr includes an expression language for data
transformation, the reusable `helixexpr` Rust library, the `hxe` tool for TSV,
and a browser playground.

### Expression language

- Compose calculations with pipelines, `as` bindings, lexical closures, and
  short-circuit conditions. Use blocks for local intermediate results and
  unpack fixed-length arrays in bindings and function parameters.
- Work with numbers, booleans, Unicode text, UTC timestamps, and arrays. Use
  `null` for missing values and ordered lists of key-value pairs for records.
  Built-in functions cover numeric and statistical calculations, regex
  processing, formatting, and date handling.
- Transform sequences with mapping, filtering, grouping, stable sorting,
  sliding windows, reductions, and scans. `take_while` and `take_until` can
  stop supported upstream stages once the requested prefix is known.

### Rust library

- Parse an expression, bind it to the host's input names, and reuse the same
  program with different values or rows. Inspect the syntax tree and input
  references before running a script.
- Register host functions, opt into the standard environment, and use a
  `Session` to carry state across rows. Diagnostics identify error categories
  and point to the relevant UTF-8 byte range when available.

### TSV command line

- Evaluate an expression once or run a script for each row of TSV files,
  including gzip-compressed files. Specify `stdin` to process a pipe. Refer
  to columns by name or position and preserve selected fields as text.
- Produce new rows, append calculated columns, replace a named column,
  skip null results, or filter the original rows. Generate headers from
  result expressions and use `--inspect` to check scripts before execution.

### Playground and documentation

The [browser playground](https://wang-q.github.io/helixexpr/) runs the same
Rust evaluator and highlights errors in the source. The
[searchable handbook](https://wang-q.github.io/helixexpr/library.html) groups
runnable Rosetta Code examples and practical data tasks by topic alongside
the language reference, function index, and integration guides.

### Distribution

Pin the Rust library to the GitHub release tag. The release provides native
`hxe` archives for Linux, macOS, and Windows. Building from source requires
Rust 1.97.1 or newer. Neither package is published to crates.io.
