# 文本处理与编码

[函数索引](README.md) · [大小写](#trimupper-和-lower) · [词数](#wordcount) · [匹配与替换](#starts_withends_with-和-replace) · [参数类型](#文本参数的类型) · [编码和摘要](#编码和摘要)

清理首尾空白、统一大小写、检查前后缀或替换固定子串时，直接使用本章的函数。
按位置操作见[计算长度和截取](sequences.md#位置与数量)，将一段文本拆成数组或拼回文本见[拆分和拼接](sequences.md#拆分和拼接)。
根据模式提取一部分内容时用[正则表达式](regex.md)，把多项值排成标签时用[格式化](fmt.md)。

## 文本处理

### trim、upper 和 lower

去掉首尾的 Unicode 空白后转为大写，结果为 `"HELIX"`。[试算](https://wang-q.github.io/helixexpr/#tidy)

```helixexpr
"  Helix  " | trim() | upper()
```

| 写法 | 结果 |
| --- | --- |
| `trim("  a b  ")` | `"a b"`，保留中间的空白 |
| `upper("Straße")`、`lower("ABC")` | `"STRASSE"`、`"abc"`，按 Unicode 规则转换大小写 |

大小写转换可能改变字符数。`upper("ﬃ")` 得 `"FFI"`，`lower("İ")` 得字母 i 和组合点 U+0307。
希腊字母 Σ 的小写取决于位置，`lower("ΟΣ")` 得 `"ος"`，`lower("ΟΣΑ")` 得 `"οσα"`。

### wordcount

`wordcount` 要求输入为文本，把连续的 Unicode 空白当作一个分隔符，不计入开头或末尾的空项。
`wordcount("中文　English")` 得 2。每次调用都要[扫描输入](../spec/diagnostics.md#工作量和容量)。只需字符数时用 [`char_len`](sequences.md#lencount-和-char_len)。

```console
$ hxe -E '[char_len("中😀"),wordcount("中文　English")]'
2	2
```

### starts_with、ends_with 和 replace

[`str:contains`](sequences.md#contains)、`starts_with` 和 `ends_with` 分别检查子串、前缀和后缀，区分大小写，空文本也能匹配。
查找时原文或模式为 `null` 都报 `Type`。
`replace("aaa","aa","x")` 从左到右替换不重叠的匹配，得到 `"xa"`。空模式在首尾
和相邻字符之间插入替换文本。结果超过求值预算时报 `Limit`。

```console
$ hxe -E '[starts_with("sample.tsv","sam"),ends_with("sample.tsv",".tsv"),replace("aaa","aa","x")]'
true	true	xa
```

## 文本参数的类型

下面的函数对数字列有不同要求。需要先转换时，`str` 按[文本表示规则](../spec/values.md#文本表示)处理任意值。
若想保留编号开头的零，可直接从[原行](../examples/fields.md#保留编号开头的零)取回文本。

| 函数 | 可接受的文本参数 |
| --- | --- |
| `trim`、`upper`、`lower` | 接受[标量](../spec/values.md#文本表示)并转成文本。传入 `null` 返回 `null` |
| [`str:len`](sequences.md#lencount-和-char_len)、[`str:is_empty`](sequences.md#is_empty)、[`str:reverse`](collections.md#flatten-和-reverse)、[`str:take` 和 `str:drop`](sequences.md#take-和-drop) | 原文须为文本 |
| [`char_len`](sequences.md#lencount-和-char_len)、`wordcount`、[`substr`](sequences.md#substr)、[`truncate`](sequences.md#truncate) | 原文须为文本，`truncate` 的可选后缀也须为文本 |
| [`str:contains`](sequences.md#contains)、[`str:concat`](sequences.md#concat)、`starts_with`、`ends_with`、[`split`](sequences.md#split)、`replace` | 所有参数都须为文本 |

要求文本的位置收到其他类型，包括 `null`，报 `Type`。例如 `char_len(123)`、`substr(123,1,length=1)` 和 `starts_with("123",1)`。
对照[文本与数组的长度和截取](sequences.md)，`len(123)` 把整数算作一项。要数十进制位数，先用 `str` 转成文本。

```console
$ hxe -E '[str:take(str(123),1),len(123),str:len(str(123)),str:contains("123",str(1)),substr(str(123),1,length=1)]'
1	1	3	true	2
```

## 编码和摘要

解码后重新编码，检查结果是否与原文相同，再对解出的文本计算摘要。[试算](https://wang-q.github.io/helixexpr/#decode)

```helixexpr
"YWJj" as @encoded;
unbase64(@encoded) as @plain;
[@plain, base64(@plain) == @encoded, md5(@plain)]
```

`base64` 和 `unbase64` 使用标准字母表和必要的填充。`base64("中文")` 将 UTF-8 字节编码为 `"5Lit5paH"`。`unbase64` 反向解码，
无效编码或解码结果不是 UTF-8 时报 `Domain`。`md5` 和 `sha256` 对文本的 UTF-8 字节
计算摘要，返回小写十六进制文本。

`unbase64("Zg==")` 得 `"f"`。省略必要的填充、插入空格或解码出非法 UTF-8 都报 `Domain`。

```console
$ hxe -E '[base64("中文"),unbase64("YWJj"),md5("abc"),str:len(sha256("abc"))]'
5Lit5paH	abc	900150983cd24fb0d6963f7d28e17f72	64
```
