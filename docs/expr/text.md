# 文本、正则与编码

[函数索引](functions.md) · [参数类型](#文本参数的类型) · [转成文本](#把值转成文本) · [正则表达式](#正则表达式) · [编码和摘要](#编码和摘要) · [日期时间](datetime.md#日期时间) · [格式化](fmt.md)

`substr` 只接受文本。要同时处理文本和数组，可以用[文本和数组共用的函数](collections.md#通用函数)里的 `len`、`take`、`drop`、`contains` 和 `concat`。
将数组拼成一段文本用 `join`，见[用分隔符拼接](collections.md#用分隔符拼接)。

## 文本处理

### trim、upper 和 lower

去掉首尾空白后转为大写，结果为 `"HELIX"`。[试算](https://wang-q.github.io/helixexpr/#tidy)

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

`wordcount` 按连续空白分词。
`char_len("👩‍💻")` 得 3，两个图形字符之间的零宽连接符也占一个 Unicode 标量。

```console
$ hxe -E '[char_len("中😀"),wordcount("中文　English")]'
2	2
```

### starts_with、ends_with 和 replace

`contains`、`starts_with` 和 `ends_with` 分别检查子串、前缀和后缀，区分大小写。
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
`split("a.b.",".")` 得 `["a","b",""]`。空文本用非空分隔符拆分得到 `[""]`，用空分隔符拆分得到 `[]`。

文本中的 NUL（U+0000）参与匹配和计数。`contains("","")` 为真。匹配时不做 Unicode 规范化。
例如预组字符 é 与字母 e 后接组合重音符 U+0301 无法互相匹配。后者用空分隔符拆分得到两个元素。

### substr

`substr("a中😀b",1,2)` 从下标 1 起取两个字符，得 `"中😀"`。起点从 0 开始，起点和长度都按 Unicode 标量计数。
省略长度时取到末尾。负起点从末尾倒数，负长度表示从末尾排除相应数量的字符。
例如 `substr("abcdef",-3)` 得 `"def"`，`substr("abcdef",1,-2)` 得 `"bcd"`。
先算截取区间，再取与原文重合的部分。比如 `substr("abc",-4,2)` 得 `"a"`。
长度为零、区间反向或没有重合部分时返回空文本。

起点和长度允许浮点数，向零截断。例如 `substr("abc",1.9,1.9)` 得 `"b"`。
非有限数报 `Domain`，超出整数范围报 `Overflow`，数字文本等非数值参数报 `Type`。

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

hxe 读入表格时会把 `123` 识别为整数。为让已有的清理和筛选脚本继续适用于这类列，部分函数沿用标量转文本的规则。若[字段转换](../cli/input.md#字段转换)已把 `001` 读成整数 1，调用 `str` 只能得到 `"1"`。要保留原始拼写可用 `@0` 读取整行。

| 调用 | 接受的值 |
| --- | --- |
| `len`、`trim`、`upper`、`lower` | 数字、布尔值和日期时间可转为文本。`len(null)` 得 0，后三者保留 `null` |
| `take`、`drop`、`contains` | 首参为数组时按数组处理。文本用法中，原文和查找的子串都可由标量转换，`null` 按四个字符 `null` 处理 |
| `char_len`、`wordcount`、`substr`、`truncate` | 原文必须是文本。`truncate` 的可选后缀也必须是文本 |
| `starts_with`、`ends_with`、`split`、`replace` | 所有参数都必须是文本 |
| `join` | 拼接数组时分隔符必须是文本。首参为 `null` 时返回 `null` |

`char_len(123)`、`substr(123,1,1)` 和 `starts_with("123",1)` 都报 `Type`。可用 `str` 明确指定转换。

```console
$ hxe -E '[take(123,1),len(123),contains("123",1),substr(str(123),1,1)]'
1	3	true	2
```

## 把值转成文本

`str(值)` 返回文本。顶层文本保持原样，`str(null)` 得空字符串，数字、布尔值和日期时间沿用标量拼接的写法。
数组按原序递归写成紧凑文本。
例如 `str([["z",null],["a",[1,1.0,"1"]]])` 返回的文本内容为 `[["z",null],["a",[1,1.0,"1"]]]`。
集合中的空值写成 `null`，文本和 RFC 3339 日期时间用双引号包围，
双引号、反斜杠和控制字符使用转义。浮点数保留小数点或指数，非有限值写成 `Inf`、`-Inf`、`NaN`。
函数写成 `<lambda>`，不执行函数体，也不显示捕获的值。集合内的同名文本保留引号。
这种表示允许函数和非有限数，不保证是合法 JSON。

```console
$ hxe -E 'str([x=>1,"<lambda>"])'
[<lambda>,"<lambda>"]
$ hxe -E 'str([["f",x=>1]])'
[["f",<lambda>]]
```

文本版 `concat`、`join` 的元素和普通 `fmt` 占位符都要求显式转换集合。
例如 `concat("x=",str([1,2]))` 得 `"x=[1,2]"`。
把函数用作文本也要显式转换。`fmt("%()",x=>1)` 报 `Type`，`fmt("%()",str(x=>1))` 得 `"<lambda>"`。
普通占位符遇到 `null` 时插入空文本，`fmt("[%(:>3)]",null)` 得 `"[   ]"`。填充和对齐见[格式说明符](fmt.md#格式说明符)。

## 正则表达式

要保留编号前面的零，提取捕获组的文本。三个文件名分别得到 `"003"`、`null` 和 `"012"`。[试算](https://wang-q.github.io/helixexpr/#sample-ids)

```helixexpr
["sample-003.tsv", "readme", "sample-012.tsv"] |
map(path => regex_extract(@path, "^sample-([0-9]+)[.]tsv$", 1))
```

三个正则函数都使用 Rust 的 `regex` 语法。只查找或替换固定文本时，也可以直接用 [contains 和 replace](#starts_withends_with-和-replace)。

| 目的 | 表达式 | 结果 |
| --- | --- | --- |
| 判断是否匹配 | `regex_match("id42","^id[0-9]+$")` | `true` |
| 取首次匹配的全文 | `regex_extract("id42","id([0-9]+)")` | `"id42"` |
| 只取第一个捕获组 | `regex_extract("id42","id([0-9]+)",1)` | `"42"` |
| [替换全部匹配](#替换模板) | `regex_replace("id42","([0-9]+)","<$1>")` | `"id<42>"` |

```console
$ hxe -E '[regex_match("id42","^id[0-9]+$"),regex_extract("id42","id([0-9]+)",1),regex_replace("r12","([0-9]+)","<$1>")]'
true	42	r<12>
```

### 捕获组和空结果

省略组号或传入 0 时取首次匹配的全文。同一位置优先采用第一个匹配的分支，`regex_extract("abc","a|ab")` 得 `"a"`。
组号接受整数或浮点数，浮点数按最近整数取整，正好居中时远离零。取整后为负报 `Bounds`。

未匹配、分组未参与匹配或组号超出范围时返回 `null`。分组参与了匹配却没有消耗字符时，结果是空文本。
下面两个模式都匹配 `"b"`。第一个模式让组内的 `a` 重复零次，第二个模式允许跳过整组。用 `str` 可以看清区别。

```console
$ hxe -E '[regex_extract("b","(a*)b",1),regex_extract("b","(a)?b",1)] | str()'
["",null]
```

无效模式报 `Domain`，例如正则不支持环视，`regex_match("a","(?=a)")` 会报错。
编译或展开超过限制报 `Limit`。字面模式在第一次执行到调用处时编译，后续各行复用。

### 替换模板

`regex_replace` 替换全部匹配。模板中的 `$1` 和 `$name` 指捕获组，`$$` 输出一个美元符号。
未加花括号时，组名会连续读取字母、数字和下划线。不存在或未参与匹配的组替换为空文本。

```console
$ hxe -E '[regex_replace("ab","(a)","${1}x"),regex_replace("ab","(a)","$1x")]'
axb	b
```

第一项在第 1 组后追加 `x`，第二项查找名为 `1x` 的组。空模式在每个 Unicode 标量之间和两端匹配，
`regex_replace("中🙂","","-")` 得 `"-中-🙂-"`。

## 编码和摘要

解码后重新编码，检查结果是否与原文相同，再对解出的文本计算摘要。[试算](https://wang-q.github.io/helixexpr/#decode)

```helixexpr
"YWJj" as @encoded;
unbase64(@encoded) as @plain;
[@plain, base64(@plain) == @encoded, md5(@plain)]
```

`base64("中文")` 将 UTF-8 字节编码为 `"5Lit5paH"`。`unbase64` 反向解码，
无效编码或解码结果不是 UTF-8 时报 `Domain`。`md5` 和 `sha256` 对文本的 UTF-8 字节
计算摘要，返回小写十六进制文本。

`unbase64("Zg==")` 得 `"f"`。省略必要的填充、插入空格或解码出非法 UTF-8 都报 `Domain`。

```console
$ hxe -E '[base64("中文"),unbase64("YWJj"),md5("abc"),len(sha256("abc"))]'
5Lit5paH	abc	900150983cd24fb0d6963f7d28e17f72	64
```
