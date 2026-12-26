# 文本与数组的长度、截取和拼接

[函数索引](README.md) · [取长度](#长度和空值) · [查找](#contains) · [截取](#位置与数量) · [拆分和拼接](#拆分和拼接) · [数组操作](collections.md) · [文本处理](text.md)

从第二项取到第四项，数组写 `slice(@xs,1,end=4)`，文本写 `substr(@s,1,length=3)`。数组用结束位置，文本用长度。
只需要开头或末尾的一段时，两种输入都可以用 [`take` 和 `drop`](#take-和-drop)。
本章的标量指文本、整数、浮点数、布尔值和日期时间。接受隐式文本转换的操作按[文本表示](../spec/values.md#文本表示)处理标量，函数不能隐式转成文本。

## 长度和空值

### len、count 和 char_len

**数有几项用 `len`，数文本有几个字符用 `str:len`。** 一张名单 `["上海","洛杉矶"]` 有两项。取出第一项后，`len("上海")` 得 1，`str:len("上海")` 得 2。

`len(x)` 和 `std:len(x)` 按 [`list(x)`](collections.md#list) 的最外层计数。`null` 表示零项。数组按原有位置计数，包括其中的空值和子数组。其余值各占一项，包括空文本、日期时间和函数。计数不会执行函数体。

| 写法 | 接受的输入 | 示例 |
| --- | --- | --- |
| `len` 或 `std:len` | 任意值 | `len(123)` 得 1，`len(null)` 得 0 |
| `count` | 只接受数组 | `count([1,null])` 得 2，`count(null)` 报 `Type` |
| `str:len` 或 `char_len` | 只接受文本 | `str:len("中文")` 得 2，`str:len(123)` 报 `Type` |

```console
$ hxe -E 'map([null,[],[null],[[1,2]],"","上海",123,false,std:abs],std:len)'
0	0	1	1	1	1	1	1	1
$ hxe -E '[str:len(""),str:len("上海"),char_len("👩‍💻"),str:len(str(123))]'
0	2	3	3
$ hxe -E '[count([]),count([null]),count([1,null]),count([1,null,3])]'
0	1	2	3
```

文本按 Unicode 标量计数。`str:len("👩‍💻")` 得 3，两个图形字符之间的零宽连接符也占一个位置。文本创建时已经记录字符数，反复读取无须重新扫描。
按空白分词计数见 [`wordcount`](text.md#wordcount)。要区分缺失的数组和空数组，见[数组与空值](collections.md#数组与空值)。

### is_empty

只对 `null`、`""` 和 `[]` 返回真。`0`、`false` 和 `[null]` 都返回假，函数值报 `Type`。
空文本的内容为空，所以 `is_empty("")` 为真。作为一项输入时，`len("")` 仍为 1。
只想知道某个值是否为 `null` 时，用 [`is_null`](../spec/values.md#类型判断)。

```console
$ hxe -E '[is_empty([]),is_empty([null]),is_empty(0),is_empty(false)]'
true	false	false	false
```

## contains

首参为数组时，按[集合比较](../spec/operators.md#集合比较)找元素。数值 `1` 和 `1.0` 视为同一个值，文本 `"1"` 不匹配它们。
查找子串时，两个实参都须为标量，按文本表示转换后区分大小写。原文或子串为 `null` 时，求值报 `Type`。
空子串匹配任何有效原文，所以 `contains("","")` 为真。任一实参为函数或内含函数时报 `Type`。

```console
$ hxe -E '[contains("abc","b"),contains("123",1),contains([1],1.0),contains([1],"1")]'
true	true	true	false
$ hxe -E '[contains("null","ul"),contains([null],null)]'
true	true
$ hxe -E 'contains(null,"ul")'
hxe: Type at bytes 0..8
$ hxe -E 'contains("null",null)'
hxe: Type at bytes 0..8
```

数组里的缺失值仍可参与成员查找，`contains([null],null)` 为真，`contains([null],"null")` 为假。
筛选时如果缺失原文应当跳过，写 `not is_null(@name) and contains(@name,"ul")`。
要保留有原文但未匹配的行，把 `not` 加在 `contains` 前。子串来自另一列且也可能缺失时，调用前同时检查那一列。
检测前缀或后缀见 [`starts_with` 和 `ends_with`](text.md#starts_withends_with-和-replace)。

## 位置与数量

位置从 0 开始。设 `n` 为数组元素数或文本的 Unicode 标量数，负位置 `i` 先换成 `n+i`。
起点、终点、切分点、长度、[数组下标](collections.md#itemnth-和-replace_nth)、[组长](collections.md#grouped)和[窗口的宽度与步长](collections.md#window)都要求整数值，例如 `1`、`1.0` 和 `2/2`。
数值有小数部分或非有限时报 `Domain`，超出有符号 64 位整数范围报 `Overflow`，数字文本等非数值报 `Type`。
需要取整时显式调用 [`int`、`floor`、`ceil` 或 `round`](numbers.md#absceilfloorround-和-sqrt)。

把下面前两项的 `end=3` 和 `length=3` 都改为 2，观察各自还剩几项。后两项从同一个位置切开文本。[试算](https://wang-q.github.io/helixexpr/#slice-or-length)

```helixexpr
[slice([1,2,3,4,5],1,end=3), substr("abcde",1,length=3),
 take("abcde",-2), drop("abcde",-2)]
```

| 函数 | 怎样确定区间 | 上例结果 |
| --- | --- | --- |
| [`slice`](#slice) | 从位置 1 到位置 3 之前 | `[2,3]` |
| [`substr`](#substr) | 从位置 1 起取 3 个字符 | `"bcd"` |
| [`take`](#take-和-drop) | 取倒数第二个字符之前的部分 | `"abc"` |
| [`drop`](#take-和-drop) | 从倒数第二个字符取到末尾 | `"de"` |

### slice

`slice` 的选项 `end` 是**不包含在结果里的终点**。例如 `slice([1,2,3,4,5],1,end=3)` 只取下标 1 和 2。省略终点就取到末尾。
两个位置都按[位置规则](#位置与数量)换算，再分别限制到 `[0,n]`。终点不大于起点时得到空数组。首参是 `null` 时[检查给出的起点和终点后返回 `null`](collections.md#数组与空值)。

下面依次用负数指定两端、省略终点、把终点放在起点之前。第一项的起点换成 −8 时仍然从头取起。

```console
$ hxe -E '[slice([10,20,30],-3,end=-1),slice([10,20,30],1),slice([10,20,30],2,end=1)]'
[10,20]	[20,30]	[]
```

只取一项时，[`item` 或 `nth`](collections.md#itemnth-和-replace_nth) 直接返回元素。截取文本时用 [`substr`](#substr)。

### substr

`substr` 的首参须为文本，选项 `length` 表示**长度**。第一项从下标 1 起取两个字符。要在[数组](#slice)中取同样的两个位置，终点应写成 3。

```console
$ hxe -E '[substr("a中😀b",1,length=2),substr("abc",-4,length=2),substr("abcdef",1,length=-2)]'
中😀	a	bcd
```

起点和长度都按[位置规则](#位置与数量)检查。例如 `substr("abc",1.0,length=1.0)` 得 `"b"`，`substr("abc",1,length=1.9)` 报 `Domain`。

- 省略长度时取到末尾。`substr("abcdef",-3)` 得 `"def"`。
- 非负长度从换算后的起点开始算，最后才取与原文重合的区间。第二项的起点为 −1，终点为 1，与原文重合的只有第一个字符。
- 负长度指定终点 `n+长度`。第三项从位置 1 开始，去掉末尾两个字符。长度为零、区间反向或没有重合部分时返回空文本。

### take 和 drop

`take` 取切分点之前的部分，`drop` 取从切分点开始的部分。第二个参数给出切分点，[负位置](#位置与数量)从末尾倒数。
切分点超出序列范围时移到最近的一端。首参为数组时返回数组，标量按文本截取。首参为 `null` 时仍先检查切分点是否为有效的整数值，通过后返回 `null`。

```console
$ hxe -E '[take("abcdef",-2),drop("abcdef",-2),take([1,2],8),drop([1,2],8)]'
abcd	ef	[1,2]	[]
$ hxe -E '[take(null,2),take(null,-1),drop(null,2),take("",2),drop("",2)] | str()'
[null,null,null,"",""]
```

### truncate

原文必须为文本，长度须符合[位置规则](#位置与数量)，负整数长度报 `Bounds`。
只有原文超长时才添加后缀，默认用 `...`，选项 `suffix` 可以指定其他文本。长度包含后缀，后缀放不下时只返回完整后缀，所以 `truncate("abc",2)` 仍得到三个点。

```console
$ hxe -E '[truncate("hello world",5),truncate("中文示例",3,suffix="…"),truncate("abc",2)]'
he...	中文…	...
```

## 拆分和拼接

把文本变成数组用 `split`。把数组变成文本用 `join`。直接拼接多个数组或标量用 `concat`。

### split

把逗号分隔的三项拆开，翻转顺序，再用连字符拼回文本，得到 `"3-2-1"`。[试算](https://wang-q.github.io/helixexpr/#parts)

```helixexpr
split("1,2,3", ",") | reverse() | join("-")
```

| 写法 | 结果 |
| --- | --- |
| `split("a,,b,", ",")` | `["a","","b",""]`，相邻分隔符和末尾的空项都保留 |
| `split("中😀", "")` | `["中","😀"]`，按 Unicode 标量拆开，两端不补空项，`split("","")` 得 `[]` |

`split` 要求原文和分隔符都是文本，从左向右按字面匹配，匹配区间不重叠。`split("aaa","aa")` 得 `["","a"]`，
`split("a.b.",".")` 得 `["a","b",""]`。空文本用非空分隔符拆分得到 `[""]`。

文本中的 NUL（U+0000）参与匹配和计数。匹配时不做 Unicode 规范化。
例如预组字符 é 与字母 e 后接组合重音符 U+0301 无法互相匹配。后者用空分隔符拆分得到两个元素。

```console
$ hxe -E 'split("a,,b,",",") | join("/")'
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

`concat` 的首参为数组时连接各数组，跳过 `null`。首参为标量或 `null` 时按文本拼接，
例如 `concat("count: ",42)` 得 `"count: 42"`。混用数组和非空标量报 `Type`。
`concat([1],null)` 得 `[1]`。`concat(null,[2])` 选定文本拼接后，数组不能隐式转成文本，报 `Type`。

`concat([1],[2])` 得数组 `[1,2]`。要在文本中拼入数组，先[转成文本](../spec/values.md#文本表示)。
文本版 `concat` 遇到 `null` 时写入空文本，`concat("a",null)` 得 `"a"`，`concat("a","null")` 得 `"anull"`。

```console
$ hxe -E 'concat([1,2],null,[3])'
1	2	3
$ hxe -E '[concat("a",null),concat("a","null"),concat([1],null),concat("x=",str([1,2]))]'
a	anull	[1]	x=[1,2]
```
