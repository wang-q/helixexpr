# Change Log

## Unreleased - ReleaseDate

### Added

- Embed HelixExpr in Rust to parse expressions, bind input names, and reuse a program across rows. Register host functions or use a session to retain state.
- Run scripts with `hxe` to filter TSV records, calculate columns, and process multiple files. Specify `stdin` to read a pipe.
- Split adjacent records by key with `chunk_by`, count occurrences with `frequency`, and choose the width and step of each sliding `window`.
- Group records by one or more fields with `collect_by`. Each group keeps its first key and all matching records in input order.
- Unpack fixed-length lists with `as [@x,@y]` or `[x,y] => @x * @y`. Each list parameter takes one argument.
- Try examples in the browser and inspect diagnostics against the original source.

### Changed

- In the Rust syntax tree, `Expr::Lambda` takes `params: Vec<Pattern>` and `Expr::Bind` takes `target: Pattern` in place of `name: String`. Use `ast::Pattern::Name` for a single name and `ast::Pattern::List` for positional names.
