# tva 单行示例对照

每行给出可以在 helixexpr 中运行的表达式、返回类型和结果。管道中的竖线按 Markdown 表格规则转义。类型和结果由构建脚本逐字核对。

## Overview

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `42 + 3.14` | Float | `45.14` |
| `"hello" \| upper()` | Text | `"HELLO"` |
| `10 + 20` | Int | `30` |

## Formatting

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `fmt("Hello, %()!", "world")` | Text | `"Hello, world!"` |
| `fmt("%() + %() = %()", 1, 2, 3)` | Text | `"1 + 2 = 3"` |
| `fmt("%(2) %(1)", "world", "Hello")` | Text | `"Hello world"` |
| `fmt(q(The "value" is %[1]), 42)` | Text | `"The \"value\" is 42"` |
| `fmt("100%% complete")` | Text | `"100% complete"` |

## Functions

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `take([1,2,3],2)` | List | `[1, 2]` |
| `drop([1,2,3],1)` | List | `[2, 3]` |
| `nth([1],2)` | Null | `null` |
| `replace_nth([1],0,4)` | List | `[4]` |
| `is_empty([])` | Bool | `true` |
| `concat([1],[2])` | List | `[1, 2]` |
| `flatten([[1],2])` | List | `[1, 2]` |
| `zip([1,2],[3])` | List | `[[1, 3]]` |
| `grouped([1,2,3],2)` | List | `[[1, 2], [3]]` |
| `partition([1,2,3],x=>@x>1)` | List | `[[2, 3], [1]]` |
| `flat_map([1,2],x=>[@x,@x])` | List | `[1, 1, 2, 2]` |
| `take_while([1,2,1],x=>@x<2)` | List | `[1]` |
| `filter_index([1,2,3],x=>@x>1)` | List | `[1, 2]` |
| `unique([1,1.0,"1",1])` | List | `[1, "1"]` |
| `contains([1,2],2)` | Bool | `true` |
| `contains("中文","文")` | Bool | `true` |
| `starts_with("sample.tsv","sample")` | Bool | `true` |
| `ends_with("sample.tsv",".tsv")` | Bool | `true` |
| `replace("a,b,c",",","/")` | Text | `"a/b/c"` |
| `wordcount("中文　English")` | Int | `2` |
| `char_len("中😀")` | Int | `2` |
| `substr("a中😀b",1,2)` | Text | `"中😀"` |
| `truncate("中文示例",3,"…")` | Text | `"中文…"` |
| `type({x:1})` | Text | `"record"` |
| `is_null(nth([],0))` | Bool | `true` |
| `is_int(1.0)` | Bool | `false` |
| `is_float(1.0)` | Bool | `true` |
| `is_numeric("001")` | Bool | `false` |
| `is_bool(false)` | Bool | `true` |
| `is_string("001")` | Bool | `true` |
| `is_list([])` | Bool | `true` |
| `abs(-42)` | Int | `42` |
| `sqrt(16)` | Float | `4.0` |
| `trim("  hello  ")` | Text | `"hello"` |
| `upper("hello")` | Text | `"HELLO"` |
| `lower("WORLD")` | Text | `"world"` |
| `len("hello")` | Int | `5` |
| `split("1,2,3", ",")` | List | `["1", "2", "3"]` |
| `split("1,2,3", ",") \| join("-")` | Text | `"1-2-3"` |
| `fmt("Hello %()!", "World")` | Text | `"Hello World!"` |
| `fmt("%(1) has %(2) points", "Alice", 100)` | Text | `"Alice has 100 points"` |
| `range(4) \| join(", ")` | Text | `"0, 1, 2, 3"` |
| `range(2, 5) \| join(", ")` | Text | `"2, 3, 4"` |
| `range(0, 10, 3) \| join(", ")` | Text | `"0, 3, 6, 9"` |
| `range(0, -5, -1) \| join(", ")` | Text | `"0, -1, -2, -3, -4"` |
| `first([1, 2, 3])` | Int | `1` |
| `last([1, 2, 3])` | Int | `3` |
| `item([1, 2, 3], 1)` | Int | `2` |
| `len([1, 2, 3, 4, 5])` | Int | `5` |
| `len(split("a,b,c", ","))` | Int | `3` |
| `if(true, "yes", "no")` | Text | `"yes"` |
| `if(false, "yes", "no")` | Text | `"no"` |
| `map([1, 2, 3], x => @x * 2) \| join(", ")` | Text | `"2, 4, 6"` |
| `filter([1, 2, 3, 4], x => @x > 2) \| join(", ")` | Text | `"3, 4"` |
| `sort_by([[3, "c"], [1, "a"], [2, "b"]], r => @r.first())` | List | `[[1, "a"], [2, "b"], [3, "c"]]` |
| `sort_by(["Banana", "apple", "Cherry"], s => lower(@s))` | List | `["apple", "Banana", "Cherry"]` |

## Literals

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `0` | Int | `0` |
| `42` | Int | `42` |
| `1e6` | Float | `1000000.0` |
| `"hello" ++ " " ++ "world"` | Text | `"hello world"` |
| `true and false` | Bool | `false` |
| `[1, 2, 3]` | List | `[1, 2, 3]` |
| `map([1, 2, 3], x => @x * 2)` | List | `[2, 4, 6]` |
| `10 / 4` | Float | `2.5` |
| `"hello"` | Text | `"hello"` |
| `'hello'` | Text | `"hello"` |
| `q(He said "It is ok!")` | Text | `"He said \"It is ok!\""` |
| `q(it's a 'test')` | Text | `"it's a 'test'"` |
| `q(say "hello")` | Text | `"say \"hello\""` |
| `q(it's ok)` | Text | `"it's ok"` |
| `["a", "b", "c"]` | List | `["a", "b", "c"]` |
| `[1, "two", true, null]` | List | `[1, "two", true, null]` |
| `[[1, 2], [3, 4]]` | List | `[[1, 2], [3, 4]]` |
| `[]` | List | `[]` |
| `item([10, 20, 30], 1)` | Int | `20` |
| `len([1, 2, 3])` | Int | `3` |
| `filter([1, 2, 3, 4], x => @x > 2)` | List | `[3, 4]` |
| `join(["a", "b", "c"], "-")` | Text | `"a-b-c"` |
| `-10` | Int | `-10` |
| `3.14` | Float | `3.14` |
| `-0.5` | Float | `-0.5` |
| `10.0` | Float | `10.0` |
| `1e10` | Float | `10000000000.0` |
| `2.5e-3` | Float | `0.0025` |
| `-1.5E+6` | Float | `-1500000.0` |
| `true` | Bool | `true` |
| `false` | Bool | `false` |
| `true or false` | Bool | `true` |
| `not true` | Bool | `false` |
| `map([1, 2, 3], x => @x + 1)` | List | `[2, 3, 4]` |

## Operators

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `10 + 5` | Int | `15` |
| `10 - 5` | Int | `5` |
| `10 * 5` | Int | `50` |
| `10 / 3` | Float | `3.3333333333333335` |
| `10 % 3` | Int | `1` |
| `2 ** 10` | Int | `1024` |
| `3 ** 2` | Int | `9` |
| `2 ** 3 + 1` | Int | `9` |
| `2 ** (3 + 1)` | Int | `16` |
| `3 + -5` | Int | `-2` |
| `-5 + 3` | Int | `-2` |
| `"count: " ++ 42` | Text | `"count: 42"` |
| `1 ++ 2 ++ 3` | Text | `"123"` |
| `5 == 5` | Bool | `true` |
| `10 > 5` | Bool | `true` |
| `5 == 5.0` | Bool | `true` |
| `"apple" lt "banana"` | Bool | `true` |
| `"hello" eq "hello"` | Bool | `true` |
| `"10" lt "2"` | Bool | `true` |
| `not false` | Bool | `true` |
| `true and true` | Bool | `true` |
| `5 > 3 and 10 < 20` | Bool | `true` |
| `false or false` | Bool | `false` |
| `5 > 10 or 3 < 5` | Bool | `true` |
| `[1, 2, 3] \| reverse()` | List | `[3, 2, 1]` |
| `2 + 3 * 4` | Int | `14` |
| `(2 + 3) * 4` | Int | `20` |

## Syntax

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `"  hello  " \| trim() \| upper()` | Text | `"HELLO"` |
