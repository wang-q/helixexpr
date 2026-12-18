## Expr Syntax

The `expr` command supports a rich expression language for data transformation.

- **Column references**: `@1`, `@2` (1-based) or `@name` (when headers provided)
- **Whole row reference**: `@0` (original row data)
- **Variables**: `@var_name` (bound by `as`, persists across rows)
- **Global variables**: `@__index`, `@__file`, `@__row` (built-in)
- **Arithmetic**: `+`, `-`, `*`, `/`, `%`, `**`
- **Comparison**: `==`, `!=`, `<`, `<=`, `>`, `>=`
- **String comparison**: `eq`, `ne`, `lt`, `le`, `gt`, `ge`
- **Logical**: `and`, `or`, `not`
- **String concatenation**: `++`
- **Functions**: `trim()`, `upper()`, `lower()`, `len()`, `abs()`, `round()`, `min()`, `max()`,
  `if()`, `default()`, `substr()`, `replace()`, `split()`, `join()`, `range()`, `map()`, `filter()`,
   `reduce()`
- **Pipe operator**: `|` for chaining functions (e.g., `@name | trim() | upper()`)
- **Underscore placeholder**: `_` for piped values in multi-argument functions (e.g.,
  `@name | substr(_, 0, 3)`)
- **Lambda expressions**: `x => x + 1` or `(x, y) => x + y`
- **List literals**: `[1, 2, 3]` or `[@a, @b, @c]`
- **Variable binding**: `as` for intermediate results (e.g., `@price * @qty as @total; @total * 0.9`)
- **Method call syntax**: `@name.upper()`, `@num.abs()`

Full expr syntax documentation is available at [here](https://wang-q.github.io/tva/expr.html).
