# Change Log

## Unreleased - ReleaseDate

### Added

- Embed HelixExpr in Rust to parse expressions, bind input names, and reuse a program across rows. Register host functions or use a session to retain state.
- Run scripts with `hxe` to filter TSV records, calculate columns, and process multiple files. Specify `stdin` to read a pipe.
- Split adjacent records by key with `chunk_by`, count occurrences with `frequency`, and choose the width and step of each sliding `window`.
- Group records by one or more fields with `collect_by`. Each group keeps its first key and all matching records in input order.
- Try examples in the browser and inspect diagnostics against the original source.
