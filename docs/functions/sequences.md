# 文本与数组的长度、截取和拼接

[函数索引](README.md) · [取长度](#长度和空值) · [查找](#contains) · [截取](#位置与数量) · [拆分和拼接](#拆分和拼接) · [数组操作](collections.md) · [文本处理](text.md)

从第二项取到第四项，数组写 `slice(@xs,1,end=4)`，文本写 `str:substr(@s,1,length=3)`。数组用结束位置，文本用长度。
只需要开头或末尾的一段时，用 [`take` 和 `drop`](#take-和-drop) 截取数组，用 `str:take` 和 `str:drop` 截取文本。
`str:` 函数要求文本参数是实际的文本。需要把数值等转成文本时，显式调用 [`str`](../spec/values.md#文本表示)。

## 长度和空值

### len、count 和 str:len

**数有几项用 `len`，数文本有几个字符用 `str:len`。** 一张名单 `["上海","洛杉矶"]` 有两项。取出第一项后，`len("上海")` 得 1，`str:len("上海")` 得 2。

`len(x)` 和 `std:len(x)` 按 [`list(x)`](collections.md#list) 的最外层计数。`null` 表示零项。数组按原有位置计数，包括其中的空值和子数组。其余值各占一项，包括空文本、日期时间和函数。计数不会执行函数体。

| 写法 | 接受的输入 | 示例 |
| --- | --- | --- |
| `len` 或 `std:len` | 任意值 | `len(123)` 得 1，`len(null)` 得 0 |
| `count` | 只接受数组 | `count([1,null])` 得 2，`count(null)` 报 `Type` |
| `str:len` | 只接受文本 | `str:len("中文")` 得 2，`str:len(123)` 报 `Type` |

```console
$ hxe -E 'map([null,[],[null],[[1,2]],"","上海",123,false,std:abs],std:len)'
0	0	1	1	1	1	1	1	1
$ hxe -E '[str:len(""),str:len("上海"),str:len("👩‍💻"),str:len(str(123))]'
0	2	3	3
$ hxe -E '[count([]),count([null]),count([1,null]),count([1,null,3])]'
0	1	2	3
```

`str:len` 按 Unicode 标量计数。`str:len("👩‍💻")` 得 3，两个图形字符之间的零宽连接符也占一个位置。计算 UTF-8 字节数用 [`str:byte_len`](text.md#strbyte_len)，同一段文本得 11。两种长度都能直接读取，无须重新扫描。
按空白分词计数见 [`str:wordcount`](text.md#strwordcount)。要区分缺失的数组和空数组，见[数组与空值](collections.md#数组与空值)。

### is_empty

`is_empty(x)` 与 `len(x) == 0` 的结果相同。只有 `null` 和 `[]` 为真。`[null]`、`""`、`0`、`false` 和函数各有一项，都为假。
只想知道某个值是否为 `null` 时，用 [`is_null`](../spec/values.md#类型判断)。

`str:is_empty(s)` 判断文本是否有零个字符。空文本为真，只含空格的文本为假。传入 `null` 报 `Type`。
[缺列和空字段](../examples/fields.md#区分缺列空字段和缺失标记)都算空时，先用 `default` 给缺列补上空文本。

```console
$ hxe -E 'map([null,[],[null],"",0,false,std:abs],std:is_empty)'
true	true	false	false	false	false	false
$ hxe -E '[str:is_empty(""),str:is_empty(" "),str:is_empty(default(null,""))]'
true	false	true
```

## contains

`contains(xs,value)` 按[集合比较](../spec/operators.md#集合比较)查找数组中的完整元素。数值 `1` 和 `1.0` 视为同一个值，文本 `"1"` 不匹配它们。
数组可以含 `null`，查找的值也可以是 `null`。首参必须是数组。任一实参为函数或内含函数时报 `Type`。

`str:contains(s,part)` 在文本中按字面查找子串，区分大小写。两个实参都须为文本。空子串匹配任何文本，`str:contains("","")` 也为真。

```console
$ hxe -E '[contains(["上海"],"上"),str:contains("上海","上")]'
false	true
$ hxe -E '[contains([1],1.0),contains([1],"1"),contains([null],null),str:contains("123",str(1))]'
true	false	true	true
$ hxe -E 'contains(null,"ul")'
hxe: Type at bytes 0..8
$ hxe -E 'str:contains("null",null)'
hxe: Type at bytes 0..12
```

筛选时如果缺失原文应当跳过，写 `not is_null(@name) and str:contains(@name,"ul")`。
要保留有原文但未匹配的行，把 `not` 加在 `str:contains` 前。子串来自另一列且也可能缺失时，调用前同时检查那一列。
检测前缀或后缀见 [`str:starts_with` 和 `str:ends_with`](text.md#strstarts_withstrends_with-和-strreplace)。

## 位置与数量

位置从 0 开始。设 `n` 为数组元素数或文本的 Unicode 标量数，负位置 `i` 先换成 `n+i`。
起点、终点、切分点、长度、[数组下标](collections.md#itemnth-和-replace_nth)、[组长](collections.md#grouped)和[窗口的宽度与步长](collections.md#window)都要求整数值，例如 `1`、`1.0` 和 `2/2`。
数值有小数部分或非有限时报 `Domain`，超出有符号 64 位整数范围报 `Overflow`，数字文本等非数值报 `Type`。
需要取整时显式调用 [`int`、`floor`、`ceil` 或 `round`](numbers.md#absceilfloorround-和-sqrt)。

把下面前两项的 `end=3` 和 `length=3` 都改为 2，观察各自还剩几项。后两项从同一个位置切开文本。[试算](https://wang-q.github.io/helixexpr/#slice-or-length)

```helixexpr
[slice([1,2,3,4,5],1,end=3), str:substr("abcde",1,length=3),
 str:take("abcde",-2), str:drop("abcde",-2)]
```

| 函数 | 怎样确定区间 | 上例结果 |
| --- | --- | --- |
| [`slice`](#slice) | 从位置 1 到位置 3 之前 | `[2,3]` |
| [`str:substr`](#strsubstr) | 从位置 1 起取 3 个字符 | `"bcd"` |
| [`str:take`](#take-和-drop) | 取倒数第二个字符之前的部分 | `"abc"` |
| [`str:drop`](#take-和-drop) | 从倒数第二个字符取到末尾 | `"de"` |

### slice

`slice` 的选项 `end` 是**不包含在结果里的终点**。例如 `slice([1,2,3,4,5],1,end=3)` 只取下标 1 和 2。省略终点就取到末尾。
两个位置都按[位置规则](#位置与数量)换算，再分别限制到 `[0,n]`。终点不大于起点时得到空数组。首参是 `null` 时[检查给出的起点和终点后返回 `null`](collections.md#数组与空值)。

下面依次用负数指定两端、省略终点、把终点放在起点之前。第一项的起点换成 −8 时仍然从头取起。

```console
$ hxe -E '[slice([10,20,30],-3,end=-1),slice([10,20,30],1),slice([10,20,30],2,end=1)]'
[10,20]	[20,30]	[]
```

只取一项时，[`item` 或 `nth`](collections.md#itemnth-和-replace_nth) 直接返回元素。截取文本时用 [`str:substr`](#strsubstr)。

### str:substr

`str:substr` 的首参须为文本，选项 `length` 表示**长度**。第一项从下标 1 起取两个字符。要在[数组](#slice)中取同样的两个位置，终点应写成 3。

```console
$ hxe -E '[str:substr("a中😀b",1,length=2),str:substr("abc",-4,length=2),str:substr("abcdef",1,length=-2)]'
中😀	a	bcd
```

起点和长度都按[位置规则](#位置与数量)检查。例如 `str:substr("abc",1.0,length=1.0)` 得 `"b"`，`str:substr("abc",1,length=1.9)` 报 `Domain`。

- 省略长度时取到末尾。`str:substr("abcdef",-3)` 得 `"def"`。
- 非负长度从换算后的起点开始算，最后才取与原文重合的区间。第二项的起点为 −1，终点为 1，与原文重合的只有第一个字符。
- 负长度指定终点 `n+长度`。第三项从位置 1 开始，去掉末尾两个字符。长度为零、区间反向或没有重合部分时返回空文本。

### take 和 drop

`take` 取数组切分点之前的部分，`drop` 取从切分点开始的部分。第二个参数给出切分点，[负位置](#位置与数量)从末尾倒数。
切分点超出范围时移到最近的一端。首参为 `null` 时仍先检查切分点是否为有效的整数值，通过后返回 `null`。

`str:take` 和 `str:drop` 按相同的位置规则切分文本，单位是 Unicode 标量。
`str:take(@s,@n)` 等价于 `str:substr(@s,0,length=@n)`，`str:drop(@s,@n)` 等价于 `str:substr(@s,@n)`。两者的首参都须为文本。

```console
$ hxe -E '[str:take("abcdef",-2),str:drop("abcdef",-2),take([1,2],8),drop([1,2],8)]'
abcd	ef	[1,2]	[]
$ hxe -E '[take(null,2),take(null,-1),drop(null,2),str:take("",2),str:drop("",2)] | str()'
[null,null,null,"",""]
```

### str:truncate

原文必须为文本，长度须符合[位置规则](#位置与数量)，负整数长度报 `Bounds`。先检查原文类型，再把长度读成整数，然后检查后缀类型，最后检查长度非负；因此 `str:truncate("a",2,suffix=1)` 即使无需截断也报 `Type`，`str:truncate("a",-1,suffix=1)` 先报后缀的 `Type`，`str:truncate("a",1.5,suffix=1)` 先报 `Domain`。
每次成功调用都保证 `str:len(result) <= @n`。原文未超长时直接返回原文；超长时才添加后缀，默认用 `...`，选项 `suffix` 可以指定其他文本。后缀最多保留与长度相同数量的 Unicode 标量，放不下时取后缀前缀，剩余位置取原文开头。原长为 2、长度 0 得空文本，长度 1 得 `"."`，后缀 `"甲乙"` 且长度 1 得 `"甲"`。`str:truncate("abc",2)` 得 `".."`。

```console
$ hxe -E '[str:truncate("hello world",5),str:truncate("中文示例",3,suffix="…"),str:truncate("abc",2)]'
he...	中文…	..
```

未截断时只计求值节点；实际截断时另计原文全部 UTF-8 字节的读取，以及实际写出的原文前缀和后缀字节数。空后缀等同于只取原文前缀。

## 拆分和拼接

把文本变成数组用 `str:split`。把数组变成文本用 `join`。连接数组用 `concat`，拼接文本用 `str:concat`。

### str:split

把逗号分隔的三项拆开，翻转顺序，再用连字符拼回文本，得到 `"3-2-1"`。[试算](https://wang-q.github.io/helixexpr/#parts)

```helixexpr
str:split("1,2,3", ",") | reverse() | join("-")
```

| 写法 | 结果 |
| --- | --- |
| `str:split("a,,b,", ",")` | `["a","","b",""]`，相邻分隔符和末尾的空项都保留 |
| `str:split("中😀", "")` | `["中","😀"]`，按 Unicode 标量拆开，两端不补空项，`str:split("","")` 得 `[]` |

`str:split` 要求原文和分隔符都是文本，从左向右按字面匹配，匹配区间不重叠。`str:split("aaa","aa")` 得 `["","a"]`，
`str:split("a.b.",".")` 得 `["a","b",""]`。空文本用非空分隔符拆分得到 `[""]`。

文本中的 NUL（U+0000）参与匹配和计数。匹配时不做 Unicode 规范化。
例如预组字符 é 与字母 e 后接组合重音符 U+0301 无法互相匹配。后者用空分隔符拆分得到两个元素。

```console
$ hxe -E 'str:split("a,,b,",",") | join("/")'
a//b/
```

### join

`join` 把数组中的标量转成文本，用文本分隔符连接。`join([1,true,"x"],"-")` 得 `"1-true-x"`。空数组没有元素，`join([],",")` 得空文本。
`null` 元素写成空文本，分隔符保留空字段的位置。整个数组为 `null` 时[检查分隔符为文本后返回 `null`](collections.md#数组与空值)。把结果放进数组再用 `str` 显示，就能区分后两项。

```console
$ hxe -E '[join([1,null,3],","),join([null,null],"-"),join([],","),join(null,",")] | str()'
["1,,3","-","",null]
```

拼接嵌套数组时，先把每项[转成文本](../spec/values.md#文本表示)。
`[[1,2],[3]] | map(x=>str(@x)) | join(";")` 得 `"[1,2];[3]"`。

### concat

`concat` 按顺序连接一个或多个数组，只合并最外层。任何位置的 `null` 实参都跳过，全部为 `null` 时得到 `[]`。数组中的 `null` 元素保留。传入文本或其他非空标量报 `Type`。

`str:concat` 按顺序拼接一个或多个文本。传入 `null`、数字或数组等都报 `Type`。要拼入其他类型的值，先用 [`str`](../spec/values.md#文本表示) 转成文本，例如 `str(null)` 得空文本。
手里已有一组标量时也可以用 [`join`](#join) 指定分隔符。

```console
$ hxe -E 'concat([1,2],null,[3])'
1	2	3
$ hxe -E '[concat(null,[1]),concat([1],null),concat(null,null),concat([null],[2])]'
[1]	[1]	[]	[null,2]
$ hxe -E '[str:concat("a","b"),str:concat("count: ",str(42)),str:concat("x=",str([1,2])),join(["a",null,"b"],"")]'
ab	count: 42	x=[1,2]	ab
```
