# 文本处理与编码

[函数索引](README.md) · [大小写](#strtrimstrupper-和-strlower) · [文本比较](#文本比较) · [取极值](#strmin-和-strmax) · [UTF-8 字节数](#strbyte_len) · [词数](#strwordcount) · [匹配与替换](#strstarts_withstrends_with-和-strreplace) · [参数类型](#文本参数的类型) · [编码和摘要](#编码和摘要)

清理首尾空白、统一大小写、检查前后缀或替换固定子串时，直接使用本章的函数。
按位置操作见[计算长度和截取](sequences.md#位置与数量)，将一段文本拆成数组或拼回文本见[拆分和拼接](sequences.md#拆分和拼接)。
根据模式提取一部分内容时用[正则表达式](regex.md)，把多项值排成标签时用[格式化](fmt.md)。

## 文本处理

### str:trim、str:upper 和 str:lower

去掉首尾的 Unicode 空白后转为大写，结果为 `"HELIX"`。[试算](https://wang-q.github.io/helixexpr/#tidy)

```helixexpr
"  Helix  " | str:trim() | str:upper()
```

| 写法 | 结果 |
| --- | --- |
| `str:trim("  a b  ")` | `"a b"`，保留中间的空白 |
| `str:upper("Straße")`、`str:lower("ABC")` | `"STRASSE"`、`"abc"`，按 Unicode 规则转换大小写 |

大小写转换可能改变字符数。`str:upper("ﬃ")` 得 `"FFI"`，`str:lower("İ")` 得字母 i 和组合点 U+0307。
希腊字母 Σ 的小写取决于位置，`str:lower("ΟΣ")` 得 `"ος"`，`str:lower("ΟΣΑ")` 得 `"οσα"`。

### 文本比较

比较编号时，`str:lt("10","2")` 得 `true`，因为第一个字符 `1` 排在 `2` 前面。按[数值大小](../spec/operators.md#比较)比较，`10 < 2` 得 `false`。

| 文本顺序 | 返回 `true` 的函数 | 示例 |
| --- | --- | --- |
| 第一段在前 | `str:lt`、`str:le`、`str:ne` | `"中"` 和 `"中文"` |
| 两段相等 | `str:eq`、`str:le`、`str:ge` | `"甲"` 和 `"甲"` |
| 第一段在后 | `str:gt`、`str:ge`、`str:ne` | `"a"` 和 `"A"` |

按 Unicode 标量逐个比较，以第一个不同的标量决定先后。公共前缀相同时较短者在前，空文本排在所有非空文本之前。
比较区分大小写，不做 Unicode 规范化，也不按地区或拼音排序。单个字符 `é` 与 `e` 后接组合重音符的文本不同。

六个函数都要求两个文本，返回布尔值。任一参数是数字、布尔值、日期时间、数组、函数或 `null` 都报 `Type`。
只想知道两个值是否相等时可以用 [`==`](../spec/operators.md#比较)。例如 `10 == "10"` 得 `false`。要比较数字的十进制写法，先用 [`str`](../spec/values.md#文本表示) 转换。编号中的前导零要在[读表时保留](../cli/input.md#字段转换)。

```console
$ hxe -E '[str:lt("10","2"),str:le("甲","甲"),str:ne("A","a"),str:eq(str(10),"10")]'
true	true	true	true
$ hxe -E 'str:eq(10,"10")'
hxe: Type at bytes 0..6
```

管道默认传入第一个参数，`_` 可以指定第二个参数。下面两种写法都判断 `"10"` 是否排在 `"2"` 前面。

```console
$ hxe -E '["10" | str:lt("2"),"2" | str:lt("10",_)]'
true	true
```

给 `@pick` 传入不同的比较函数，分别选出排在 `"S02"` 之前和之后的编号。

```console
$ hxe -E '["S01","S03","S02"] as @xs; (cmp => filter(@xs, x => @cmp(@x,"S02"))) as @pick; [@pick(str:lt),@pick(str:gt)] | str()'
[["S01"],["S03"]]
```

### str:min 和 str:max

`str:min` 返回两段文本中按字典序排在前面的原文，`str:max` 返回排在后面的原文。顺序与 [`str:lt` 和 `str:gt`](#文本比较) 一致。

两个参数都必须是文本。传入数字、布尔值、数组或 `null` 都报 `Type`。要按数值大小比较，使用[数值极值](numbers.md#min-和-max)。

```console
$ hxe -E 'str([min(10,2),str:min("10","2"),max(10,2),str:max("10","2")])'
[2,"10",10,"2"]
$ hxe -E 'str:max("abc",null)'
hxe: Type at bytes 0..7
```

对一组编号，用 [`reduce`](higher-order.md#reduce) 选出字典序最小或最大的编号。取首项作初值时，第一步将它和自身比较。空数组的初值为 `null`，没有比较，结果也是 `null`。数组中有缺失项时，比较会报 `Type`。

```console
$ hxe -E '["S03","S01","S04"] as @xs; [reduce(@xs,first(@xs),str:min),reduce(@xs,first(@xs),str:max)]'
S01	S04
```

用 [`scan`](higher-order.md#scan) 可以从上一批的最小编号 `"S05"` 开始，查看每次读入新编号后的最小值。

```console
$ hxe -E 'scan(["S03","S01","S04"],"S05",str:min) | str()'
["S03","S01","S01"]
```

### str:byte_len

检查字段是否超过字节上限时，用 `str:byte_len` 读取文本的 UTF-8 字节数。空文本得 0，传入 `null` 或其他非文本值报 `Type`。
例如 `"上海"` 整体算一项，含两个 Unicode 标量，每个汉字占 3 字节。

```console
$ hxe -E '[len("上海"),str:len("上海"),str:byte_len("上海")]'
1	2	6
$ hxe -E 'map(["","abc","中😀","👩‍💻"],str:byte_len)'
0	3	7	11
```

按字符[截取文本](sequences.md#strsubstr)时用 [`str:len`](sequences.md#lencount-和-strlen) 计算长度，和 `str:take`、`str:drop`、`str:substr` 一样按 Unicode 标量计数。

### str:wordcount

`str:wordcount` 要求输入为文本，把连续的 Unicode 空白当作一个分隔符，不计入开头或末尾的空项。
`str:wordcount("中文　English")` 得 2。每次调用都要[扫描输入](../spec/diagnostics.md#工作量和容量)。只需字符数时用 [`str:len`](sequences.md#lencount-和-strlen)。

```console
$ hxe -E '[str:len("中😀"),str:wordcount("中文　English")]'
2	2
```

### str:starts_with、str:ends_with 和 str:replace

[`str:contains`](sequences.md#contains)、`str:starts_with` 和 `str:ends_with` 分别检查子串、前缀和后缀，区分大小写，空文本也能匹配。
查找时原文或模式为 `null` 都报 `Type`。
`str:replace("aaa","aa","x")` 从左到右替换不重叠的匹配，得到 `"xa"`。空模式在首尾
和相邻字符之间插入替换文本。结果超过求值预算时报 `Limit`。

```console
$ hxe -E '[str:starts_with("sample.tsv","sam"),str:ends_with("sample.tsv",".tsv"),str:replace("aaa","aa","x")]'
true	true	xa
```

## 文本参数的类型

`str:` 函数要求原文是文本。`str:upper(true)`、`str:trim(123)` 和 `str:lower(null)` 都报 `Type`。
模式、分隔符、替换文本和 `str:truncate` 的后缀也必须是文本。例如 `str:starts_with("123",1)` 报 `Type`。
位置、长度和捕获组编号按各函数的数值规则处理，见[位置与数量](sequences.md#位置与数量)和[捕获组](regex.md#捕获组和空结果)。

如果确实需要文本表示，先用默认名字空间的 [`str`](../spec/values.md#文本表示) 显式转换。
`str(null)` 得空文本。要保留缺失值，可以写 `if(is_null(@s),null,str:lower(@s))`。
若想保留编号开头的零，可直接从[原行](../examples/fields.md#保留编号开头的零)取回文本。

```console
$ hxe -E 'str:upper(str(true))'
TRUE
$ hxe -E '[str:take(str(123),1),len(123),str:len(str(123)),str:contains("123",str(1)),str:substr(str(123),1,length=1)]'
1	1	3	true	2
```

处理多项值时，按分隔符连接数组用 [`join`](sequences.md#join)，按模板排版用 [`fmt`](fmt.md)。
两者都属于默认名字空间。直接拼接多段文本用 [`str:concat`](sequences.md#concat)。

## 编码和摘要

解码后重新编码，检查结果是否与原文相同，再对解出的文本计算摘要。[试算](https://wang-q.github.io/helixexpr/#decode)

```helixexpr
"YWJj" as @encoded;
str:unbase64(@encoded) as @plain;
[@plain, str:base64(@plain) == @encoded, str:md5(@plain)]
```

`str:base64` 和 `str:unbase64` 使用标准字母表和必要的填充。`str:base64("中文")` 将 UTF-8 字节编码为 `"5Lit5paH"`。`str:unbase64` 反向解码，
无效编码或解码结果不是 UTF-8 时报 `Domain`。`str:md5` 和 `str:sha256` 对文本的 UTF-8 字节
计算摘要，返回小写十六进制文本。

`str:unbase64("Zg==")` 得 `"f"`。省略必要的填充、插入空格或解码出非法 UTF-8 都报 `Domain`。

```console
$ hxe -E '[str:base64("中文"),str:unbase64("YWJj"),str:md5("abc"),str:len(str:sha256("abc"))]'
5Lit5paH	abc	900150983cd24fb0d6963f7d28e17f72	64
```
