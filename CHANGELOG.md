# Change Log

## Unreleased - ReleaseDate

### Added

- Embed HelixExpr in Rust to parse expressions, bind input names, and reuse a program across rows. Register host functions or use a session to retain state.
- Run scripts with `hxe` to filter TSV records, calculate columns, and process multiple files. Specify `stdin` to read a pipe.
- Try examples in the browser and inspect diagnostics against the original source.

### Migration

- See the [migration guide](docs/maintenance/migration.md) for changes from TVA, including trailing semicolons, function calls, and column access.
