# Change Log

## Unreleased - ReleaseDate

### Expressions

- **Breaking change**. Remove infix `**` and use `pow(x, y)`. The public
  syntax tree also removes `ast::BinaryOp::Pow`; construct
  `Expr::call("std:pow", ...)` instead. `pow` and the other scalar math
  functions `abs`, `ceil`, `floor`, `round`, `sqrt`, `sin`,
  `sin_rad`, `sin_deg`, `cos`, `tan`, `exp`, `ln` and `log10`
  now accept only integers and floats, rejecting text, booleans and
  `null` with `Type`. Use `int` or `float` explicitly to convert and
  guard missing values with `if`. `pow` preserves exact integer results
  when both operands are integers, the exponent is nonnegative and the
  result fits in signed 64-bit range, matching the former operator;
  `Value::pow` keeps the same rules.
- **Breaking change**. A placeholder used directly as a call target
  (`_` in pipe position) now checks the known signature of the left side:
  positional arity, named options and known callback arity. Errors point
  at the call's opening parenthesis or option name. Unknown dynamic targets
  are still checked at runtime.
- **Breaking change**. `str:truncate` now guarantees
  `str:len(result) <= n`. Only the first `n` suffix scalars are kept when
  the suffix is longer than the limit; otherwise the prefix takes the
  remaining room. Truncation charges UTF-8 bytes read from the full source
  plus bytes written for the kept prefix and suffix; unchanged text charges
  nodes only.
- **Breaking change**. Known built-in functions referenced directly or
  through local aliases (including chained aliases) now retain per-item
  prefix traversal with `take_while`/`take_until`; output order, callback
  counts and the first error can change compared with full materialization.
  If the work budget runs out on entry, the error points to the alias call.
  Errors inside the call retain their original spans and call frames,
  including the alias frame when the result exceeds the depth limit.
  Aliases can read integer ranges, windows and zipped rows on demand
  while charging the full input cost.
  Bound results, dynamic containers, user function boundaries and host
  overrides still evaluate fully.
- Add UTC date field accessors `date:year(t)`, `date:month(t)`, `date:day(t)`,
  `date:day_of_year(t)`, `date:hour(t)`, `date:minute(t)` and
  `date:second(t)`. Each takes one datetime, returns an integer and accepts
  no named options. `date:second` returns 60 for leap seconds without
  rounding fractional seconds. Other input types, including `null`, raise
  `Type`.
- Add `date:make(year, month, day)`, `date:days_in_month(year, month)`,
  `date:weekday(t)`, `date:add_seconds(t, n)` and `date:floor(t, unit)`.
  Dates start at UTC midnight and weekdays run from Monday (1) to
  Sunday (7). Whole-second shifts preserve fractional seconds.
  Floors cover `hour`, `day`, `week`, `month` and `year` in UTC.
  After checking argument types, `date:floor` charges one work unit per
  UTF-8 byte of the unit name before checking whether the name is valid.
  Invalid calendar fields and units raise `Domain`. Integer overflow
  and arithmetic outside the supported time range raise `Overflow`.
- **Breaking change**. Move date functions into the reserved `date:` namespace.
  Replace `strptime(s, format)` with `date:parse(s, format)`,
  `strftime(t, format)` with `date:format(t, format)`, and `now()` with
  `date:now()`. `date:format` requires a datetime. Read RFC 3339 text with
  `date:from_rfc3339(s)` before formatting. The old short names and
  `std:` spellings are unavailable by default. Update function references
  and use `as` to keep generated column names stable. Move custom `date:`
  functions to an application prefix such as `app:`. Only `date:now`
  uses the host registry, and it requires exactly zero positional
  arguments and no named options.
- **Breaking change**. Replace infix `eq`, `ne`, `lt`, `le`, `gt` and `ge`
  with `str:eq`, `str:ne`, `str:lt`, `str:le`, `str:gt` and `str:ge`.
  Each takes exactly two strings and returns a boolean. Rewrite `"10" lt "2"`
  as `str:lt("10","2")` and `10 eq "10"` as `str:eq(str(10),"10")`.
  The old syntax raises `Syntax`. Non-string arguments raise `Type`.
  Symbolic comparisons are unchanged.
- Add `str:min(a, b)` and `str:max(a, b)`. They compare two strings in
  Unicode scalar order and return the selected string. Both work as
  callbacks in `reduce` and `scan`. For example, `str:min("10","2")`
  returns `"10"`.
- **Breaking change**. `min` and `max` reject strings and booleans with
  `Type`, whether passed directly or inside a list. To compare by number,
  use `min(int("10"),int("2"))` or `max(int(true),int(false))`. Use
  `float` for fractional values. Both functions still skip `null` and
  accept either numbers or datetimes.
- Add `str:byte_len(s)` to count UTF-8 bytes in a string. For example,
  `str:byte_len("上海")` returns 6 and `str:len("上海")` returns 2.
- **Breaking change**. Use the `str:` prefix for `trim`, `upper`, `lower`,
  `wordcount`, `starts_with`, `ends_with`, `replace`, `split`, `substr`,
  `truncate`, `regex_match`, `regex_extract`, `regex_replace`, `base64`,
  `unbase64`, `md5` and `sha256`. Replace `char_len` with `str:len`.
  The former short and `std:` names are no longer built-ins. Update
  pipelines, function values such as `map(@xs,str:upper)` and host
  signature lookups. Use `as` to keep generated column names stable.
  `str`, `join` and `fmt` stay in `std`.
- **Breaking change**. `str:trim`, `str:upper` and `str:lower` require
  strings. Other inputs, including `null`, raise `Type`. Use
  `str:upper(str(true))` for `"TRUE"` or `if(is_null(@s),null,str:lower(@s))`
  to preserve missing values.
- **Breaking change**. Check callback arity before evaluation when the
  higher-order built-in and the callback are known. This includes calls
  through local aliases, parenthesized references and callbacks passed
  directly through `_`, even with null inputs or in skipped branches.
  For example, replace `std:pow | map(@xs,_)` with `map(@xs,x=>pow(@x,2))`
  to square each number.
- **Breaking change**. `partition` now uses the same truth test as `filter`.
  To keep only boolean true in the first group, use a predicate such as
  `x=>is_bool(@x) and @x`.
- `hxe --inspect`, `Expression::regex_warnings` and `Expression::date_warnings`
  check literal patterns and formats at calls through known built-in
  references and their local aliases.
- **Breaking change**. `len(x)` now counts the outer items of `list(x)`.
  `null` and `[]` count as zero. Lists keep every position, including
  `null` elements. All other values count as one, including the empty
  string and functions. Use `str:len(s)` for Unicode
  scalar counts, `str:len(str(n))` for formatted numbers and `count(xs)`
  to require a list.
- **Breaking change**. `take`, `drop`, `reverse`, `contains` and `concat`
  now operate on lists. `concat` skips `null` in any position and returns
  `[]` if all arguments are null. `is_empty(x)` now means `len(x) == 0`,
  so both `""` and functions give `false`.
  Use `str:take`, `str:drop`, `str:reverse`, `str:contains`, `str:concat`
  and `str:is_empty` for strings. Text arguments require actual strings.
  Use `str:concat("id=",str(42))` or `join(["id=",42],"")` for mixed inputs.
- Call `std` built-ins by short or qualified name. `len` can still be overridden
  by a host. `std:len` always selects the built-in. Pass fixed-arity
  functions by full name, as in `map([-2,3],std:abs)` and
  `sort_by(@words,str:len)`. Use a lambda for `if`, `default`, `fmt`
  and variadic functions.
- **Breaking change**. Six built-ins now take exactly two positional
  arguments. Write `range(0,n)` for `range(n)` and `n | range(0,_)` for
  `n | range()`. Name the former third argument with `step=` for `range`
  and `window`, `end=` for `slice`, `length=` for `str:substr`, `suffix=` for
  `str:truncate`, and `group=` for `str:regex_extract`. An extra positional argument
  raises `Arity`. An explicit zero origin costs one more unit of work.
- Lambdas can declare named options. For example, `((x, k=2) => @x*@k)`
  still takes one positional argument. Each call evaluates omitted
  defaults in declaration order, after explicit arguments and destructuring.
  An explicit `null` overrides a default. Options travel with the closure.
- Calls through a dynamic value check option names at invocation. A skipped
  call such as `if(false,0(1,bad=2),42)` now returns `42` where it previously
  failed to parse. Known lambdas still get checked in skipped branches.
- Static calls check nested calls first, then positional counts and option
  names. `abs(-2,x=1)` now reports `UnknownName` at `x` and
  `window([1,2],size=2)` reports `Arity` at `window`. Pass the width as
  the second positional argument, as in `window([1,2],2)`.
- **Breaking**: `default(x, y)` now evaluates `y` only when `x` is `null`.
  It preserves zero, `false`, empty strings and empty lists. Bindings in
  `y` stay local to that branch. Use `x | if(_, _, y)` for truthiness
  fallback, or bind both operands first to preserve eager evaluation.
- Add `list(x)` to turn `null` into `[]`, reuse an existing list, or wrap
  any other value as one item. Strings stay intact. Hosts that check
  `builtin_arity` for name conflicts should account for the new name.
- Pipe a value into a function stored in a field, including nested fields.
  Use `@rows` as the first argument in `@rows | @lib:stats:mean()` or use
  `_` to choose its position. The left operand runs once before field lookup.

### Rust library

- **Breaking change**. Remove `StrEq`, `StrNe`, `StrLt`, `StrLe`, `StrGt`
  and `StrGe` from `ast::BinaryOp`. Build text comparisons with
  `Expr::call("str:lt", vec![a, b])` and match `Expr::Call`.
  `embed::is_infix` returns false for all six former operators.
- **Breaking change**. `Value::concat` follows list concatenation and
  skips `Value::Null` on either side. Two nulls produce an empty list.
  Other non-list operands return `Kind::Type`. Use `format!` for strings.
- **Breaking change** for exhaustive matches on `ast::Expr`. Handle
  `FunctionRef(String)` for a qualified function value. Direct calls and
  pipe targets keep the qualified name in the existing call variants.
- `builtin_arity` and `builtin_named_arguments` accept qualified names.
  The `std:` and `str:` namespaces are reserved for built-ins. Hosts can
  register their own qualified names. Function values retain the resolved
  signature and use the invoking host for external calls.
- **Breaking change**. `ast::parse` preserves named arguments on any call,
  including calls with unknown function or option names. It still rejects
  duplicate names and positional arguments after options. For static
  signature checks use `parse` or `Source::program_with_registry`.
- **Breaking change**. When constructing `ast::Expr::Lambda`, supply
  `options: vec![]` for a positional-only lambda. Match with `..` or visit
  each `(name, default)` in order. Calls preserve `Expr::NamedArgument`.
- `builtin_arity` counts positional arguments. Use `builtin_named_arguments`
  to query the accepted options. Existing short host names still take
  precedence and retain their own positional ranges and option names.
- `Function` and `Closure` expose `option_names`, `call_with_options` and
  `call_detailed_with_options`. Existing call methods use the defaults.
- **Breaking change** for exhaustive matches on `ast::PipeRight`. Handle
  `Apply { callee, args, has_placeholder }` by visiting the field expression
  and the written arguments. When `has_placeholder` is false, the pipeline
  supplies an extra first argument. Existing named and reference calls keep
  their `Call` or `CallWithPlaceholder` representation.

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
