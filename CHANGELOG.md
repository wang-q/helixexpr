# Change Log

## Unreleased - ReleaseDate

### Added

- Embed HelixExpr in Rust to parse expressions, bind input names, and reuse a program across rows. Register host functions or use a session to retain state.
- Run scripts with `hxe` to filter TSV records, calculate columns, and process multiple files. Specify `stdin` to read a pipe.
- Split adjacent records by key with `chunk_by`, count occurrences with `frequency`, and choose the width and step of each sliding `window`.
- Group records by one or more fields with `collect_by`. Each group keeps its first key and all matching records in input order.
- Use `take_until` to take a prefix through the first item that matches a stopping condition.
- Unpack fixed-length lists with `as [@x,@y]` or `[x,y] => @x * @y`. Each list parameter takes one argument.
- Use a nonempty block such as `{ @x + 1 as @y; @y * @y }` anywhere an expression is allowed. Bindings are local to the block. A final semicolon makes its value `null`.
- Try examples in the browser and inspect diagnostics against the original source.

### Changed

- `take_while` and `take_until` process adjacent built-in `map`, `filter`, `flat_map`, and `scan` calls item by item. When the prefix is known, those calls skip the remaining items. Bind an intermediate result to a name to complete that step before testing the predicate.
- Built-in `sum` and `mean` can aggregate a direct `map` without storing its integer outputs. They still run every callback in order and preserve the usual numeric and error behavior.
- Exhaustive matches on `ast::Expr` need an arm for `Expr::Compound(Box<Expr>)`. Its body uses the same representation as a top-level program.
- Diagnostics for malformed blocks now point to the unexpected token inside the braces or the end of input. For example, `{}` reports `Syntax` at bytes `1..2`.
- In the Rust syntax tree, `Expr::Lambda` takes `params: Vec<Pattern>` and `Expr::Bind` takes `target: Pattern` in place of `name: String`. Use `ast::Pattern::Name` for a single name and `ast::Pattern::List` for positional names.

### Fixed

- Generate automatic headers when an earlier statement exceeds only the written syntax tree depth limit.
