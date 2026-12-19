# HelixExpr 表达式速查

[文档目录](README.md) · [基础运算](#overview) · [格式化](#formatting) · [函数](#functions) · [字面量](#literals) · [运算符](#operators) · [语法](#syntax)

初次使用可从[第一条表达式](LANGUAGE.md#第一条表达式)开始。需要多步计算时查阅[示例手册](EXAMPLES.md)。

每行给出可以在 HelixExpr 中运行的表达式、返回类型和结果。类型列使用浏览器显示的名称。`type(null)` 的结果为文本 `"null"`，所以类型列写 `Text`。在终端运行同一条表达式会看到不带引号的 `null`。详见[类型判断](expr/functions.md#类型判断)和 [hxe 的输出规则](cli/output.md#输出文本和各模式)。

管道中的竖线按 Markdown 表格规则转义。构建脚本逐条核对类型和结果。

## Overview

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `42 + 3.14` | Float | `45.14` |
| `"hello" \| upper()` | Text | `"HELLO"` |
| `1++2` | Int | `3` |
| `10 + 20` | Int | `30` |
| `"abc" \| first([_.upper()])` | Text | `"ABC"` |
| `10 \| max(2 \| pow(_,_))` | Int | `10` |
| `if(true,1,int("bad"))` | Int | `1` |

## Formatting

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `fmt("Hello, %()!", "world")` | Text | `"Hello, world!"` |
| `fmt("%() + %() = %()", 1, 2, 3)` | Text | `"1 + 2 = 3"` |
| `fmt("%(2) %(1)", "world", "Hello")` | Text | `"Hello world"` |
| `fmt(q(The "value" is %[1]), 42)` | Text | `"The \"value\" is 42"` |
| `12.345 as @price; fmt("%(@price:.2)")` | Text | `"12.35"` |
| `map([1,2],x=>fmt("N%(@x:03)"))` | List | `["N001", "N002"]` |
| `fmt("[%(:5)] [%(:05)]",42,-42)` | Text | `"[   42] [-0042]"` |
| `fmt("100%% complete")` | Text | `"100% complete"` |
| `fmt("%(1:08b)",42)` | Text | `"00101010"` |
| `fmt("%(:.2)",3.14159)` | Text | `"3.14"` |
| `fmt("%(:*^6.2)","中文文本")` | Text | `"**中文**"` |
| `fmt("%(:#x)",255)` | Text | `"0xff"` |
| `str(null)` | Text | `""` |
| `str([1,1.0,"1",null,NaN])` | Text | `"[1,1.0,\"1\",null,NaN]"` |
| `str([["y",2],["x",1]])` | Text | `"[[\"y\",2],[\"x\",1]]"` |
| `[[1,2],[3]] \| map(x=>str(@x)) \| join(";")` | Text | `"[1,2];[3]"` |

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
| `contains([NaN],NaN)` | Bool | `true` |
| `unique([1,"1",1.0,true,null,"null",NaN,NaN])` | List | `[1, "1", true, null, "null", NaN]` |
| `[1] == [1.0]` | Bool | `true` |
| `contains("中文","文")` | Bool | `true` |
| `starts_with("sample.tsv","sample")` | Bool | `true` |
| `ends_with("sample.tsv",".tsv")` | Bool | `true` |
| `replace("a,b,c",",","/")` | Text | `"a/b/c"` |
| `wordcount("中文　English")` | Int | `2` |
| `char_len("中😀")` | Int | `2` |
| `concat("a",null)` | Text | `"a"` |
| `concat("a",null,"b")` | Text | `"ab"` |
| `join([1,null,3],",")` | Text | `"1,,3"` |
| `fmt("[%()]",null)` | Text | `"[]"` |
| `type(null)` | Text | `"null"` |
| `substr("a中😀b",1,2)` | Text | `"中😀"` |
| `substr("abcdef",-3)` | Text | `"def"` |
| `substr("a中😀b",-3.9,-1.9)` | Text | `"中😀"` |
| `item([10,20,30],-1)` | Int | `30` |
| `nth([10,20,30],1.7)` | Int | `20` |
| `replace_nth([1,2,3],-2,9)` | List | `[1, 9, 3]` |
| `slice([10,20,30],-3,-1)` | List | `[10, 20]` |
| `truncate("中文示例",3,"…")` | Text | `"中文…"` |
| `type([["x",1]])` | Text | `"list"` |
| `[["x",1],["x",2]]:x` | Int | `1` |
| `assoc([["x",null]],"x")` | List | `["x", null]` |
| `assoc([["x",null]],"y")` | Null | `null` |
| `lookup([["x",2]],lower("X"))` | Int | `2` |
| `is_null(nth([],0))` | Bool | `true` |
| `is_int(1.0)` | Bool | `false` |
| `is_float(1.0)` | Bool | `true` |
| `is_numeric("001")` | Bool | `false` |
| `is_bool(false)` | Bool | `true` |
| `is_string("001")` | Bool | `true` |
| `is_list([])` | Bool | `true` |
| `int("-3.8")` | Int | `-3` |
| `float("1e3")` | Float | `1000.0` |
| `ceil(-2.7)` | Int | `-2` |
| `floor(-2.7)` | Int | `-3` |
| `round(-2.5)` | Int | `-3` |
| `sin(0)` | Float | `0.0` |
| `cos(0)` | Float | `1.0` |
| `tan(0)` | Float | `0.0` |
| `pow(2,3)` | Float | `8.0` |
| `ln(1)` | Float | `0.0` |
| `log10(100)` | Float | `2.0` |
| `exp(0)` | Float | `1.0` |
| `default(0,9)` | Int | `9` |
| `min(5,1,3)` | Int | `1` |
| `max(5,1,3)` | Int | `5` |
| `base64("中文")` | Text | `"5Lit5paH"` |
| `unbase64("5Lit5paH")` | Text | `"中文"` |
| `md5("abc")` | Text | `"900150983cd24fb0d6963f7d28e17f72"` |
| `sha256("abc")` | Text | `"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"` |
| `regex_match("id42","^id[0-9]+$")` | Bool | `true` |
| `regex_extract("id42","id([0-9]+)",1)` | Text | `"42"` |
| `regex_extract("id","[0-9]+")` | Null | `null` |
| `regex_replace("r12","([0-9]+)","<$1>")` | Text | `"r<12>"` |
| `strptime("2024-02-29T01:02:03","%FT%T")` | DateTime | `"2024-02-29T01:02:03+00:00"` |
| `strftime(strptime("2024-01-01 00:30:00 +08:00","%F %T %z"),"%F %T %z")` | Text | `"2023-12-31 16:30:00 +0000"` |
| `strftime("2020-01-01T00:01:00+02:00","%F")` | Text | `"2019-12-31"` |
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
| `range(0,1,0.25)` | List | `[0.0, 0.25, 0.5, 0.75]` |
| `len("中文")` | Int | `2` |
| `take([1,2,3],1.9)` | List | `[1]` |
| `drop("中😀文",-2)` | Text | `"😀文"` |
| `min([1,2],5)` | Int | `1` |
| `mean([1,null,3])` | Float | `2.0` |
| `first([1, 2, 3])` | Int | `1` |
| `last([1, 2, 3])` | Int | `3` |
| `item([1, 2, 3], 1)` | Int | `2` |
| `len([1, 2, 3, 4, 5])` | Int | `5` |
| `len(split("a,b,c", ","))` | Int | `3` |
| `if(true, "yes", "no")` | Text | `"yes"` |
| `if(false, "yes", "no")` | Text | `"no"` |
| `map([1, 2, 3], x => @x * 2) \| join(", ")` | Text | `"2, 4, 6"` |
| `filter([1, 2, 3, 4], x => @x > 2) \| join(", ")` | Text | `"3, 4"` |
| `sort(["10",2,"1",null,true])` | List | `[null, true, 2, "1", "10"]` |
| `sort([[1,10],[],[1,2],[1]])` | List | `[[], [1], [1, 2], [1, 10]]` |
| `sort_by([[3, "c"], [1, "a"], [2, "b"]], r => @r.first())` | List | `[[1, "a"], [2, "b"], [3, "c"]]` |
| `sort_by(["Banana", "apple", "Cherry"], s => lower(@s))` | List | `["apple", "Banana", "Cherry"]` |

## Literals

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `0` | Int | `0` |
| `42` | Int | `42` |
| `1e6` | Float | `1000000.0` |
| `concat("hello"," ","world")` | Text | `"hello world"` |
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
| `concat("count: ",42)` | Text | `"count: 42"` |
| `concat(1,2,3)` | Text | `"123"` |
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
| `2 \| pow(3,_)` | Float | `9.0` |
| `2 \| max(_+1,_*3)` | Int | `6` |
