# tva expression reference

These nine chapters come from the local [tva](https://github.com/wang-q/tva)
checkout at `5cd509f09c506d164b26a2bf8a111ca4e32d8641` under its [MIT license](LICENSE).
The source paths are relative to tva's `docs/`. Trailing spaces were removed
and overview links were adjusted for this directory.

| tva documentation | helixexpr examples |
| --- | --- |
| [Overview and output modes](expr.md) | [Overview](../../docs/EXAMPLES.md#overview) |
| [Literals](expr/literals.md) | [Literals](../../docs/EXAMPLES.md#literals) |
| [Variables and columns](expr/variables.md) | [Variables](../../docs/EXAMPLES.md#variables) |
| [Operators](expr/operators.md) | [Operators](../../docs/EXAMPLES.md#operators) |
| [Functions](expr/functions.md) | [Functions](../../docs/EXAMPLES.md#functions) |
| [String formatting](expr/fmt.md) | [Formatting](../../docs/EXAMPLES.md#formatting) |
| [Calls, pipes and lambdas](expr/syntax.md) | [Syntax](../../docs/EXAMPLES.md#syntax) |
| [Rosetta Code](expr/rosetta.md) | [All nine tasks](../../docs/EXAMPLES.md#rosetta-code) |
| [Command help](help/expr.md) | [Row examples](../../docs/EXAMPLES.md#cli) |

The CLI chapter also includes two appendices in the online viewer, the
[`tva --help-expr` output](help/quick.md) and the
[filter and select benchmarks](benchmarks.md) from tva's `docs/benchmarks.md`.
The timing measurements describe the original tva commands.

Use a tva checkout for the shell commands and relative paths such as
`docs/data/diamonds.tsv`. This snapshot preserves historical examples and
claims, including commands that may have changed in newer versions of tva.
The [language guide](../../docs/LANGUAGE.md) describes the shared evaluator.
The [example library](https://wang-q.github.io/helixexpr/library.html)
runs the adapted expressions and lets you search this snapshot separately.
