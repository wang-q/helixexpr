# 正则匹配、提取和替换

[函数索引](README.md) · [文本处理](text.md) · [捕获组和空结果](#捕获组和空结果) · [替换模板](#替换模板)

只判断有没有匹配用 `str:regex_match`，要取出匹配的那段文本用 `str:regex_extract`，要改写全部匹配项用 `str:regex_replace`。
原文、模式和替换模板都须为文本。下例用 `[.]` 匹配文件扩展名前的点。

## 正则表达式

要保留编号前面的零，提取捕获组的文本。三个文件名分别得到 `"003"`、`null` 和 `"012"`。[试算](https://wang-q.github.io/helixexpr/#sample-ids)

```helixexpr
["sample-003.tsv", "readme", "sample-012.tsv"] |
map(path => str:regex_extract(@path, "^sample-([0-9]+)[.]tsv$", group=1))
```

三个正则函数都使用 Rust `regex` 的 Unicode 文本模式。只查找或替换固定文本时，也可以直接用 [str:contains](sequences.md#contains) 和 [replace](text.md#strstarts_withstrends_with-和-strreplace)。

| 目的 | 表达式 | 结果 |
| --- | --- | --- |
| 判断是否匹配 | `str:regex_match("id42","^id[0-9]+$")` | `true` |
| 取首次匹配的全文 | `str:regex_extract("id42","id([0-9]+)")` | `"id42"` |
| 只取第一个捕获组 | `str:regex_extract("id42","id([0-9]+)",group=1)` | `"42"` |
| [替换全部匹配](#替换模板) | `str:regex_replace("id42","([0-9]+)","<$1>")` | `"id<42>"` |

```console
$ hxe -E '[str:regex_match("id42","^id[0-9]+$"),str:regex_extract("id42","id([0-9]+)",group=1),str:regex_replace("r12","([0-9]+)","<$1>")]'
true	42	r<12>
```

### 如何写出反斜杠

模式 `\d+` 匹配连续的十进制数字。用 [q 文本](../spec/syntax.md#文本)可以直接保留反斜杠。若还需要捕获组，可以用双引号包围模式，在文本中写 `\\` 得到一个反斜杠。

```console
$ hxe -E '[str:regex_extract("id42",q(\d+)),str:regex_extract("id42","id(\\d+)",group=1)]'
42	42
```

## 捕获组和空结果

用 `group=` 指定组号。省略该选项或写 `group=0` 时取首次匹配的全文。同一位置优先采用第一个匹配的分支，`str:regex_extract("abc","a|ab")` 得 `"a"`。
组号必须是整数值。`1`、`1.0` 和 `2/2` 都可取第 1 组。有小数部分或非有限值时报 `Domain`，非数值报 `Type`，超出有符号 64 位整数范围报 `Overflow`，范围内的负整数值报 `Bounds`。

即使原文没有匹配，也会检查组号。以下第三条命令取第 3 组，模式只有两个捕获组，所以返回 `null`。

```console
$ hxe -E 'str:regex_extract("ab","(a)(b)",group=1.0)'
a
$ hxe -E 'str:regex_extract("ab","(a)(b)",group=1.7)'
hxe: Domain at bytes 0..17
$ hxe -E 'is_null(str:regex_extract("ab","(a)(b)",group=3))'
true
```

组号合法时，没有匹配、没有对应的捕获组或捕获组未参与匹配都返回 `null`。分组参与了匹配却没有消耗字符时，结果是空文本。
下面两个模式都匹配 `"b"`。第一个模式让组内的 `a` 重复零次，第二个模式允许跳过整组。用 `str` 可以看清区别。

```console
$ hxe -E '[str:regex_extract("b","(a*)b",group=1),str:regex_extract("b","(a)?b",group=1)] | str()'
["",null]
```

无效模式报 `Domain`，例如正则不支持环视，`str:regex_match("a","(?=a)")` 会报错。
编译或展开超过限制报 `Limit`。同一份脚本的各次绑定可以复用同一调用处的字面量模式。
在 `filter(str:split(@1,","),x=>str:regex_match(@x,@2))` 中，`@2` 直接来自输入。一次多项遍历可以复用最近编译的输入模式，复用前核对实际文本。遍历结束或出错后就释放，下一行重新编译。
每次匹配照常计入模式和被匹配文本的字节数。

普通求值在需要匹配时才编译模式。Rust 的[常量折叠](../host/README.md#预先计算常量)可能提前尝试编译，但只有实际执行该调用才会报告模式错误。

```console
$ hxe -E 'if(true,1,str:regex_match("x","["))'
1
$ hxe -E 'if(false,1,str:regex_match("x","["))'
hxe: Domain at bytes 11..26
```

## 替换模板

`str:regex_replace` 替换全部不重叠的匹配。模板中的 `$1` 和 `$name` 指捕获组，`$$` 输出一个美元符号。
不加花括号时连续读取 ASCII 字母、数字和下划线。不存在或未参与匹配的组替换为空文本。要在组号后紧跟字母，可用花括号标明引用范围。

```console
$ hxe -E '[str:regex_replace("ab","(a)","${1}x"),str:regex_replace("ab","(a)","$1x")]'
axb	b
```

第一项在第 1 组后追加 `x`，第二项查找名为 `1x` 的组。空模式在每个 Unicode 标量之间和两端匹配，
`str:regex_replace("中🙂","","-")` 得 `"-中-🙂-"`。

模式和输入按 UTF-8 字节计量。替换时先扫描一次模板以统计美元符号，每次匹配还要读取一次模板。
每次匹配后，求值器先检查[剩余额度](../spec/diagnostics.md#工作量和容量)能否容纳替换文本的上界，再按实际写入的字节数扣减。
上界为模板的字节数加上每个 `$` 对应的一份完整匹配的字节数。例如用 `$0` 替换一个 ASCII 字符时，
读完本次模板后检查需要 3 单位，写出替换结果只扣 1 单位。接近上限时，即使结果很短，也可能在展开前报 `Limit`。
