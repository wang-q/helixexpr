# 文本处理与编码

[函数索引](README.md) · [参数类型](#文本参数的类型) · [转成文本](../spec/values.md#文本表示) · [正则表达式](regex.md#正则表达式) · [编码和摘要](#编码和摘要) · [日期时间](datetime.md#日期时间) · [格式化](fmt.md)

`substr` 只接受文本。要同时处理文本和数组，可以用[文本和数组共用的函数](collections.md#通用函数)里的 `len`、`take`、`drop`、`contains` 和 `concat`。
将数组拼成一段文本用 `join`，见[用分隔符拼接](collections.md#用分隔符拼接)。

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

### char_len 和 wordcount

`char_len` 按 Unicode 标量计数，`char_len("中文")` 和 `len("中文")` 都得 2。两者允许的[输入类型](#文本参数的类型)不同。

`wordcount` 按连续的 Unicode 空白分词。
`char_len("👩‍💻")` 得 3，两个图形字符之间的零宽连接符也占一个 Unicode 标量。

```console
$ hxe -E '[char_len("中😀"),wordcount("中文　English")]'
2	2
```

### starts_with、ends_with 和 replace

[`contains`](collections.md#lenis_empty-和-contains)、`starts_with` 和 `ends_with` 分别检查子串、前缀和后缀，区分大小写，空文本也能匹配。
`replace("aaa","aa","x")` 从左到右替换不重叠的匹配，得到 `"xa"`。空模式在首尾
和相邻字符之间插入替换文本。结果超过求值预算时报 `Limit`。

```console
$ hxe -E '[starts_with("sample.tsv","sam"),ends_with("sample.tsv",".tsv"),replace("aaa","aa","x")]'
true	true	xa
```

### split

把逗号分隔的三项拆开，翻转顺序，再用连字符拼回文本，得到 `"3-2-1"`。[试算](https://wang-q.github.io/helixexpr/#parts)

```helixexpr
split("1,2,3", ",") | reverse() | join("-")
```

| 写法 | 结果 |
| --- | --- |
| `split("a,,b,", ",")` | `["a","","b",""]`，相邻分隔符和末尾的空项都保留 |
| `split("中😀", "")` | `["中","😀"]`，按 Unicode 标量拆开，两端不补空项，`split("","")` 得 `[]` |

`split` 从左向右按字面匹配，匹配区间不重叠。`split("aaa","aa")` 得 `["","a"]`，
`split("a.b.",".")` 得 `["a","b",""]`。空文本用非空分隔符拆分得到 `[""]`。

文本中的 NUL（U+0000）参与匹配和计数。`contains("","")` 为真。匹配时不做 Unicode 规范化。
例如预组字符 é 与字母 e 后接组合重音符 U+0301 无法互相匹配。后者用空分隔符拆分得到两个元素。

### substr

`substr("a中😀b",1,2)` 从下标 1 起取两个字符，得 `"中😀"`。起点从 0 开始，起点和长度都按 Unicode 标量计数。
省略长度时取到末尾。负起点从末尾倒数，负长度表示从末尾排除相应数量的字符。
例如 `substr("abcdef",-3)` 得 `"def"`，`substr("abcdef",1,-2)` 得 `"bcd"`。
先算截取区间，再取与原文重合的部分。比如 `substr("abc",-4,2)` 得 `"a"`。
长度为零、区间反向或没有重合部分时返回空文本。

起点和长度按[位置规则](collections.md#位置与数量)向零截断。例如 `substr("abc",1.9,1.9)` 得 `"b"`。

### truncate

`truncate("hello world",5)` 得 `"he..."`。原文超长时才添加后缀，第三个参数可以指定后缀。
长度包含后缀，后缀放不下时只返回完整后缀。`truncate` 按 Unicode 标量计数，长度允许浮点数，向零截断后为负时报 `Bounds`。

```console
$ hxe -E '[char_len("👩‍💻"),substr("a中😀b",1,2),truncate("hello world",5)]'
3	中😀	he...
$ hxe -E 'split("a,,b,",",") | join("/")'
a//b/
```

## 文本参数的类型

下面的函数对数字列有不同要求。需要先转换时，`str` 按[文本表示规则](../spec/values.md#文本表示)处理任意值。
若想保留编号开头的零，可直接从[原行](../cli/recipes.md#保留编号开头的零)取回文本。

| 函数 | 可接受的文本参数 |
| --- | --- |
| `trim`、`upper`、`lower` | 接受[标量](../spec/values.md#文本表示)并转成文本。传入 `null` 返回 `null` |
| `char_len`、`wordcount`、`substr`、`truncate` | 原文须为文本，`truncate` 的可选后缀也须为文本 |
| `starts_with`、`ends_with`、`split`、`replace` | 所有参数都须为文本 |

要求文本的位置收到其他类型，包括 `null`，报 `Type`。例如 `char_len(123)`、`substr(123,1,1)` 和 `starts_with("123",1)`。
对照[文本与数组通用函数](collections.md#通用函数)，同一个整数可以直接交给 `len`、`take` 或 `contains`。

```console
$ hxe -E '[take(123,1),len(123),contains("123",1),substr(str(123),1,1)]'
1	3	true	2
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
$ hxe -E '[base64("中文"),unbase64("YWJj"),md5("abc"),len(sha256("abc"))]'
5Lit5paH	abc	900150983cd24fb0d6963f7d28e17f72	64
```
