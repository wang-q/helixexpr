# 数组的生成、取值和组合

[函数索引](README.md) · [生成序列](#范围生成) · [按位置取值](#数组操作) · [组合](#修改和组合数组) · [去重](#去重和查找) · [空值](#数组与空值)

一个数组可以保存多种类型的值，以下操作都保留原数组。按要得到的结果选择函数。

| 要得到什么 | 写法 |
| --- | --- |
| 一个元素 | [`first` 和 `last`](#first-和-last) 取首尾，[`item` 和 `nth`](#itemnth-和-replace_nth) 按下标取值 |
| 按键读取的字段 | [`@r:key`、`lookup` 和 `assoc`](../spec/values.md#关联列表) |
| 元素个数或一段子数组 | [`count` 和 `len`](sequences.md#lencount-和-strlen)、[`slice`](sequences.md#slice)、[`take` 和 `drop`](sequences.md#take-和-drop) |
| 新的分组 | [`grouped`](#grouped) 按固定长度分组，[`window`](#window) 取滑动窗口，[`zip`](#zip) 按下标配对，[`flatten`](#flatten-和-reverse) 展开一层 |
| 不同的值或出现次数 | [`unique`](#去重和查找) 去重，[`frequency`](#frequency) 统计频次 |
| 选出的几项或一个总值 | [映射、筛选、排序和归约](higher-order.md)、[统计](numbers.md#数值与缺省值) |

## list

当输入可能缺失、只有一项或已有多项时，用 `list(x)` 把它转为数组，再交给同一条管道。只转换最外层，重复调用不会增加层次。
只想知道转换后有几项，直接用 [`len(x)`](sequences.md#长度和空值)。

| 输入 | `list(x)` | `[x]` |
| --- | --- | --- |
| `null` | `[]` | `[null]` |
| `[null,[1]]` | `[null,[1]]` | `[[null,[1]]]` |
| 其他非数组值，如 `0`、`false`、`""` | 分别为 `[0]`、`[false]`、`[""]` | 同左 |

数组原样返回。函数也能作为一项，包装时不执行函数体。文本整体占一项，逐字处理用 [`str:split`](sequences.md#strsplit)。

```console
$ hxe -E 'str([list("上海"),str:split("上海",""),list(""),list(null)])'
[["上海"],["上","海"],[""],[]]
$ hxe -E 'str(map([null,3,-1,[],[-1,2,3]],d=>@d | list() | filter(x=>@x>0) | map(x=>@x*2) | sum()))'
[0,6,0,0,10]
```

第二条命令将正数翻倍后求和。缺失值和空数组都会得到 0。要区分两者，先用 `is_null` 判断输入。若要把一个坐标对 `[3,4]` 作为点集中的一项，用 `[[3,4]]`，因为 `list([3,4])` 仍是两个数。

[倒排索引示例](../examples/records-and-statistics.md#inverted-index)用 `list` 接受一个或多个查询词，也用它把查不到的词对应到空数组。

## 范围生成

`range` 依次接收起点和终点，结果不含终点。用 `step=` 指定步长，省略时为 1。例如从零开始生成四个整数，写 `range(0,4)`。
下面第三项的步长为负，从 0 开始递减到 −4。[试算](https://wang-q.github.io/helixexpr/#step)

```helixexpr
[range(0,4), range(0,10,step=3), range(0,-5,step=-1)]
```

`range` 只接受数值。全整数参数按精确步长生成整数序列，有浮点参数时全部按浮点计算。
`range(0,4)` 得 `[0,1,2,3]`，`range(4,-1,step=-2)` 得 `[4,2,0]`，`range(0,1,step=0.25)` 得 `[0.0,0.25,0.5,0.75]`。
有非有限输入或步长为零报 `Domain`，即使起点与终点相同也一样。步长有效时，起终点相同或方向相反得空数组。
每生成一项占 1 单位[工作量](../spec/diagnostics.md#工作量和容量)，超过剩余额度时报 `Limit`。对结果再做 `reverse` 还要逐项重排，已知方向时可直接给 `range` 传负步长。

```console
$ hxe -E 'range(6,0,step=-2) | join(", ")'
6, 4, 2
$ hxe -E 'range(0,4) | map(n => fmt("S%(@n:03)")) | join("/")'
S000/S001/S002/S003
```

### 浮点步长

`range(0,0.3,step=0.1)` 生成三项。浮点序列的第 `i` 项按 `start + i × step` 一次舍入，不累加上一次的舍入误差。
令 `q = (end − start) / step`，差溢出时改用 `end / step − start / step`。
若 `q` 与最近正整数 `k` 的距离不超过 `4 × 2⁻⁵² × k`，最多生成 `k` 项，
其余情况最多生成 `max(1,ceil(q))` 项。到达或越过终点立即停止。步长不能推动起点或连续两项相同报 `Domain`。

## 数组操作

数组下标从 0 开始，输入列号从 1 开始。`item(@xs,1)` 取第二个元素，`@1` 读第一列。
下标须符合[整数值规则](sequences.md#位置与数量)，负数从末尾倒数。

### first 和 last

`first` 和 `last` 分别取数组的首尾元素。空数组和 `null` 输入都返回 `null`。
直接传入文本（包括空文本）报 `Type`。取首尾字符可用 [`str:substr`](sequences.md#strsubstr)。

```console
$ hxe -E 'str([first(["中😀"]),str:substr("中😀",0,length=1),str:substr("中😀",-1)])'
["中😀","中","😀"]
```

`first([null,2])` 取到的第一项本来就是空值。需要区分它和空数组时，先[检查元素个数](#数组与空值)。

```console
$ hxe -E 'str([first([]),last([1,2]),first([null,2]),last(null)])'
[null,2,null,null]
```

### item、nth 和 replace_nth

设数组有 `n` 个元素，按[位置规则](sequences.md#位置与数量)换算后下标 `i` 满足 `0 ≤ i < n` 时有效。
要区分缺项和存在但值为 `null` 的项，可以用 `item` 强制检查下标。

| 写法 | 下标有效 | 下标越界 |
| --- | --- | --- |
| `item` | 返回该项 | `Bounds` |
| `nth` | 返回该项 | `null` |
| `replace_nth` | 返回替换该项后的新数组 | `Bounds` |

首参为 `null` 时，`item` 报 `Type`。`nth` 和 `replace_nth` [检查下标后返回 `null`](#数组与空值)。没有数组时不检查越界。
第一条命令中，`nth` 在两个元素的数组中查找下标 2，已经越界。第二条命令的 `-1.0` 表示最后一项，`2/2` 表示第二项。

```console
$ hxe -E 'str([item([1,2],-1),nth([1,2],2),replace_nth([1,2],0,3)])'
[2,null,[3,2]]
$ hxe -E '[item([10,20,30],-1.0),nth([10,20,30],2/2),replace_nth([1,2,3],-1,8)]'
30	20	[1,2,8]
$ hxe -E 'nth([10,20,30],1.7)'
hxe: Domain at bytes 0..3
```

## 修改和组合数组

### flatten 和 reverse

`flatten` 只展开一层，遇到普通值就原样保留。`reverse` 只颠倒数组最外层的顺序。两者收到 `null` 都返回 `null`。

`str:reverse` 只接受文本，按 Unicode 标量反转，空文本仍得空文本。
组合重音和由零宽连接符连接的表情可能含多个标量，反转时这些标量会分别移动。要保留每段文本的内部顺序，把各段放入数组再反转。

```console
$ hxe -E 'str([str:reverse("上海"),reverse(["上海","北京"]),str:reverse("")])'
["海上",["北京","上海"],""]
```

要把多个独立数组接成一个数组用 [`concat`](sequences.md#concat)。要边映射边展开一层用 [`flat_map`](higher-order.md#flat_map)。

```console
$ hxe -E '[reverse([[1,2],null,[3]]),flatten([[1,2],3,[[4]]]),flatten([[1],2,[[3]]])]'
[[3],null,[1,2]]	[1,2,3,[4]]	[1,2,[3]]
```

### zip

`zip` 至少接收两个数组，按相同位置配对。输出长度等于最短数组的长度。
每个实参都须为数组或 `null`。整列为 `null` 时按空数组处理，列内的 `null` 仍占一个位置。即使已有空列，后面的实参也要检查。
把列名和值配成[关联列表](../spec/values.md#关联列表)时，重名项都会保留，较长一边多出的项会被丢弃。

```console
$ hxe -E '[zip(["x","x","y"],[1,2]),zip([1,2],null),zip([1,2],[3])]'
[["x",1],["x",2]]	[]	[[1,3]]
$ hxe -E 'zip([1,2],[3,null],[4,5,6]) | last()'
2		5
```

多列来自同一张表时，[先配对再删空](../examples/flights.md#按列计算时保留原行号)。两列各缺一个值，删空后长度相同，留下的记录也可能不同。下面只有第三行两项都齐全。

```console
$ hxe -E 'zip([1,null,3],[null,2,5]) | flat_map([x,y]=>if(is_null(@x) or is_null(@y),[],@y-@x)) | str()'
[2]
```

直接把 `zip` 传给 `map` 等数组回调函数，或用 `len`、`count`、`is_empty`、`first`、`last` 查询时，可以按需生成每行。只取首行也要先检查[全部配对的工作量](../spec/diagnostics.md#工作量和容量)和结果深度。

### grouped

`grouped` 用第二个参数指定每组的长度，从头开始分组，不足一组的尾部单独保留。
组长须是[整数值](sequences.md#位置与数量)，小于 1 报 `Domain`。首参为 `null` 时[检查组长后返回 `null`](#数组与空值)。
按键的变化切分连续段用 [`chunk_by`](higher-order.md#chunk_by)。收集同一键下的全部记录时，文本键用 [`group_by`](higher-order.md#group_by)，数值、数组等键用 [`collect_by`](higher-order.md#collect_by)。

```console
$ hxe -E '[grouped([1,2,3,4,5],2),grouped([1,2,3],2.0)]'
[[1,2],[3,4],[5]]	[[1,2],[3]]
```

### window

`window` 从第一项起，每次取连续的 `size` 项。相邻窗口的起点相隔 `step` 项，省略步长时每次向右移动一项。
数组和宽度 `size` 依次传入，步长只能写成[命名选项](../spec/functions.md#调用约定) `step=…`。例如 `@xs | window(3,step=2)` 每次向右移动两项。
只保留完整窗口。输入为空数组或长度不足时返回 `[]`。

```console
$ hxe -E '[8,5,9,9] | window(2) | map(p => last(@p) - first(@p))'
-3	4	0
$ hxe -E '[1,2,6,4,5] | window(3) | map(w => mean(@w))'
3	4	5
$ hxe -E '[1,2,3,4,5] | window(3, step=2)'
[1,2,3]	[3,4,5]
```

第一条计算相邻差，第二条计算连续三项的移动平均。`null` 元素占一个位置，是否参与统计由后续操作决定。例如 `window([1,null,null,4],2) | map(w=>mean(@w))` 得 `[1.0,null,4.0]`。要同时给出每个窗口中有多少项参与了平均，见[按航班记录分窗](../examples/flights.md#每个窗口有几条观测)。

步长小于宽度时，相邻窗口重叠。步长等于宽度时，窗口首尾相接，和 [grouped](#grouped) 的区别是末尾不足一组的部分会被丢弃。步长大于宽度时，两个窗口之间会跳过一些项。

```console
$ hxe -E '[1,2,3,4,5,6,7] | window(3,step=2)'
[1,2,3]	[3,4,5]	[5,6,7]
$ hxe -E '[1,2,3,4,5,6,7] as @xs; [window(@xs,3,step=3),grouped(@xs,3)]'
[[1,2,3],[4,5,6]]	[[1,2,3],[4,5,6],[7]]
$ hxe -E '[1,2,3,4,5,6,7] | window(3,step=4)'
[1,2,3]	[5,6,7]
```

宽度和步长都须是大于零的[整数值](sequences.md#位置与数量)，零或负数报 `Domain`。首参为 `null` 时仍依次检查宽度和步长，两者合法才返回 `null`。
每个窗口和其中的每个位置都占用[工作量](../spec/diagnostics.md#工作量和容量)，包括多次出现的同一项。
`window` 会先核算全部完整窗口的工作量。例如 `window(range(0,2000),1000) | take_until(x=>true)` 只想取第一窗，仍要计入 1,001 个窗口中的 1,001,000 个位置，超过默认额度，在 `window` 报 `Limit`。

## 去重和查找

`unique` 按出现顺序保留每个值的第一项，连同它的类型。传入 `null` 返回 `null`。
下面第一组的整数 1 和浮点数 1.0 相等，留下整数。文本 `"1"` 另算一项。

```console
$ hxe -E '[unique([1,1.0,"1",1]),unique([null,NaN,null,NaN]),unique([[NaN],[NaN]])]'
[1,"1"]	[null,NaN]	[[NaN]]
```

要按类别求和，需要保留每一笔记录。可以先[按键分组](../examples/grouping.md#按键分组求和)，再分别求和。

`unique` 和数组上的 [`contains`](sequences.md#contains) 使用相同的[集合比较规则](../spec/operators.md#集合比较)。
`unique([9007199254740992.0,9007199254740992,9007199254740993])` 保留第一个浮点数和最后一个整数。
前两项数值相等，第三项比它们大 1。

### frequency

`frequency` 给每个不同的值配上出现次数，按首次出现顺序返回 `[原值,次数]` 组成的数组。次数是整数。输入为 `[]` 时返回 `[]`，输入为 `null` 时返回 `null`，数组中的 `null` 会计数。

```console
$ hxe -E '["b","a","b","c","a"] | frequency() | str()'
[["b",2],["a",2],["c",1]]
$ hxe -E 'frequency(["中","文","中"]) | lookup("中")'
2
$ hxe -E '[1.0,1,"1",null,null,NaN,NaN] | frequency() | str()'
[[1.0,2],["1",1],[null,2],[NaN,2]]
```

和 [unique](#去重和查找) 一样，按[集合比较规则](../spec/operators.md#集合比较)合并相同的值，保留首次出现的类型。函数和含函数的数组报 `Type`。
若原值全是文本，结果可当作[关联列表](../spec/values.md#关联列表)查找。统计某一列时先用 `map` 提取该列。要按同样的规则保留每组的全部记录，用 [collect_by](higher-order.md#collect_by)。

按次数降序排列用 `sort_by(p=>-last(@p))`，同频时保留首次出现顺序。若要同频时按字母排序，见[词频示例](../examples/text-and-groups.md#word-frequency)。

## 数组与空值

单看 `first(@xs)` 的结果，分不清数组缺失、数组为空、第一项为空这三种情况。
下面依次传入 `null`、`[]` 和 `[null]`。每组结果的前三项分别回答“数组缺失吗”“有几个位置”“第一项是什么”。

```console
$ hxe -E 'map([null,[],[null]],xs=>[is_null(@xs),len(@xs),first(@xs),reverse(@xs)])'
[true,0,null,null]	[false,0,null,[]]	[false,1,null,[null]]
```

最后一项是翻转后的数组，三种输入仍然可辨。要让缺失的数组报错，用 [`count` 计数](sequences.md#lencount-和-strlen)。
需要按键读取时，[`assoc` 和 `lookup`](../spec/values.md#关联列表) 接受空数组，拒绝 `null`。
数组中的空值是否参与计算，见[数值统计](numbers.md#数值与缺省值)和[高阶函数的回调](higher-order.md#实参和回调何时执行)。

`nth`、`replace_nth`、`grouped`、`window`、[`slice`](sequences.md#slice)、[`take` 和 `drop`](sequences.md#take-和-drop) 以及 [`join`](sequences.md#join) 都先[求出全部实参](../spec/evaluation.md#一次求值)。
首参为 `null` 时，仍检查下标、组长、窗口宽度和步长、切分点或分隔符。参数符合要求就返回 `null`，越界等依赖数组内容的检查只对实际数组进行。

```console
$ hxe -E 'str([nth(null,2),replace_nth(null,999,42)])'
[null,null]
$ hxe -E 'nth(null,NaN)'
hxe: Domain at bytes 0..3
$ hxe -E 'nth(null,int("bad"))'
hxe: Type at bytes 9..12 (Cannot convert the text argument to an integer)
```

第二条在 `nth` 处失败，因为 NaN 不能作下标。第三条在 `int` 处就失败了，此时还没有进入 `nth`。
需要跳过整个调用时，写 `if(is_null(@xs),null,nth(@xs,@i))`。
