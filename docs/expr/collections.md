# 数组与关联列表

[函数索引](functions.md) · [通用函数](#通用函数) · [范围](#范围生成) · [取值](#取值和组合) · [按键查找](#关联列表) · [高阶函数](higher-order.md)

## 通用函数

长度、查找、切分和连接都可以作用于文本或数组。

### len、is_empty 和 contains

`len` 对数组计算元素个数，对文本计算 Unicode 标量个数。`len([1,null])` 和 `len("中文")` 都得 2，`len(null)` 得 0。
`is_empty` 对空数组、空文本及 `null` 返回真，对数字、布尔值和日期时间返回假。传入函数值时，`len` 和 `is_empty` 都报 `Type`。
`contains` 在文本中查找子串，在数组中按[值比较](#去重和查找)查找元素。

### take 和 drop

`take` 和 `drop` 的数量向零截断。
`take` 取前若干项，`drop` 去掉前若干项。负数从末尾倒数确定切分位置，位置限制在两端之间。
例如 `take("abcdef",-2)` 得 `"abcd"`，`drop("abcdef",-2)` 得 `"ef"`。
`take`、`drop`、`contains` 的首参为数组时按数组处理，其他标量按文本处理。
文本截取按 Unicode 标量计数。`take(null,2)` 得 `"nu"`，`drop(null,2)` 得 `"ll"`。
其他标量能否用作文本，见[文本参数的类型](text.md#文本参数的类型)。

### concat

`concat` 的首参为数组时连接各数组，跳过 `null`。首参为标量时按文本拼接各标量，
例如 `concat("count: ",42)` 得 `"count: 42"`。混用数组和非空标量报 `Type`。

`concat([1],[2])` 得数组 `[1,2]`。要在文本中拼入数组，先[转成文本](text.md#把值转成文本)。
文本版 `concat` 遇到 `null` 时写入空文本，`concat("a",null)` 得 `"a"`，`concat("a","null")` 得 `"anull"`。
直接求值 `null` 仍显示为空值，`type(null)` 返回类型名 `"null"`，`null == ""` 仍为假。

```console
$ hxe -E '[len("中文"),is_empty([]),contains([1],1.0),take("abcdef",-2),drop("abcdef",-2)]'
2	true	true	abcd	ef
$ hxe -E 'concat([1,2],null,[3])'
1	2	3
```

## 范围生成

`range` 不包含终点。最后一项的步长为负，从 0 开始递减到 −4。[试算](https://wang-q.github.io/helixexpr/#step)

```helixexpr
[range(4), range(0,10,3), range(0,-5,-1)]
```

`range(4)` 生成 `[0,1,2,3]`。`range(2,5)` 从 2 开始，`range(4,-1,-2)`
每次减 2，得到 `[4,2,0]`。终点不计入结果。步长默认为 1。全整数参数生成整数序列，有浮点参数时生成浮点序列。
例如 `range(0,1,0.25)` 得 `[0.0,0.25,0.5,0.75]`。浮点序列按起点加序号乘步长计算。
步数与最近正整数的相对偏差不超过四倍双精度机器精度时按该整数计，否则向上取整。
非有限参数或步长小到无法使相邻输出值前进时报 `Domain`。
即使起点与终点相同，步长为 0 也报 `Domain`，例如 `range(2,2,0)`。方向与区间相反时返回空数组，例如 `range(0,5,-1)`。生成的元素数超过剩余求值预算时报 `Limit`。

```console
$ hxe -E 'range(6,0,-2) | join(", ")'
6, 4, 2
$ hxe -E 'range(4) | map(n => fmt("S%(@n:03)")) | join("/")'
S000/S001/S002/S003
```

## 数组操作

这些函数处理一次求值得到的数组。例如 `sum([@1,@2])` 将当前行的两列相加。跨行求和见[跨行变量](variables.md#跨行变量)。

### 取值和组合

`count` 统计数组长度，包括值为 `null` 的项。`first` 和 `last` 取首尾，空数组时返回 `null`。

```console
$ hxe -E '[count([1,null]),first([]),last([1,2]),slice([10,20,30],-3,-1)]'
2	null	2	[10,20]
```

`item`、`nth`、`replace_nth` 的下标和 `slice` 的两个端点都从 0 开始。
浮点下标向零截断，再从末尾换算负下标。`item([10,20,30],-1.9)` 得 30，
`nth([10,20,30],1.9)` 得 20。`slice([10,20,30],-3,-1)` 得 `[10,20]`。
切片端点限制在 0 到数组长度之间，终点不大于起点时返回空数组。
数字文本报 `Type`，非有限数报 `Domain`，截断后超过整数范围报 `Overflow`。
`nth` 越界返回 `null`，`item` 和 `replace_nth` 越界报 `Bounds`。`replace_nth([1,2],0,3)` 返回新数组
`[3,2]`，原数组不变。

`slice([10,20,30],-8,2)` 得 `[10,20]`，`slice([10,20,30],1)` 得 `[20,30]`。数组下标从 0 开始，与从 1 开始的输入列号不同。

### 修改和组合数组

`replace_nth` 返回替换后的数组，`flatten` 展开一层，`zip` 按位置把多个数组的项配成一组，长度取最短。
`grouped` 按给定的组长切分，最后一组可以少几项。

```console
$ hxe -E '[item([1,2],-1),nth([1,2],2),count([1,null,3])]'
2	null	3
$ hxe -E '[replace_nth([1,2],0,3),flatten([[1],2,[[3]]]),zip([1,2],[3]),grouped([1,2,3],2)]'
[3,2]	[1,2,[3]]	[[1,3]]	[[1,2],[3]]
```

`reverse([[1,2],null,[3]])` 得 `[[3],null,[1,2]]`，原数组保持不变。直接传入文本报 `Type`。
`grouped` 的组长向零截断，截断后小于 1 报 `Domain`。`count(null)` 和 `item(null,0)` 报 `Type`。

`first`、`last`、`nth`、`replace_nth`、`slice`、`sort`、`reverse`、`unique`、`flatten`、
`join`、`grouped` 的首参为 `null` 时返回 `null`。`zip` 至少接受两个数组，把 `null` 当成空数组。
`map`、`reduce` 等函数对空值和空数组的处理见[高阶函数](higher-order.md#实参和回调何时执行)。

按元素值排序用 `sort`，按每项的属性排序用 `sort_by`，两者共用[稳定排序](higher-order.md#稳定排序)规则。

### 用分隔符拼接

`join([1,true,"x"],"-")` 得 `"1-true-x"`。分隔符必须是文本。空数组没有元素，`join([],",")` 得空文本。
`null` 元素写成空文本，分隔符保留空字段的位置。`join([1,null,3],",")` 得 `"1,,3"`，
`join([null,null],"-")` 得 `"-"`。整个数组为 `null` 时，`join(null,",")` 返回空值。

拼接嵌套数组时，先把每项[转成文本](text.md#把值转成文本)。
`[[1,2],[3]] | map(x=>str(@x)) | join(";")` 得 `"[1,2];[3]"`。

### 去重和查找

`unique([1,1.0,"1",1])` 得 `[1,"1"]`，按出现顺序保留每个值的第一项。
`contains([1],1.0)` 得 `true`，`contains([1],"1")` 得 `false`。
混合比较保留整数的低位。例如 `9223372036854775807 < 9223372036854775808.0` 为真。
`unique([9007199254740992.0,9007199254740992,9007199254740993])` 保留第一个浮点数和最后一个整数。
前两项数值相等，第三项比它们大 1。
`unique` 和 `contains` 都按数值比较整数和浮点数，其余类型分别比较。数组逐项比较，关联列表中键值对的顺序也参与比较。
`unique([1.0,1])` 保留浮点数 `1.0`。空值、空字符串、文本 `"null"` 各自独立。
查找和去重时所有 NaN 视作同一值，嵌套数组也遵循这条规则。
例如 `contains([NaN],NaN)` 得 `true`，`unique([null,NaN,null,NaN])` 得 `[null,NaN]`。

## 关联列表

用 `lookup` 取值，用 `assoc` 取整对。下面的 `"x"` 出现两次，第一对的值恰好为 `null`。键 `"y"` 则完全缺失。[试算](https://wang-q.github.io/helixexpr/#association-list)

```helixexpr
[["id","001"], ["x",null], ["x",2]] as @r;
"x" as @key;
[@r:id, lookup(@r,@key), assoc(@r,@key), assoc(@r,"y")]
```

`@r:x` 按固定键 `"x"` 查找。键保存在 `@key` 中时用 `lookup(@r,@key)`。
用 `zip` 按列组合表头和值时，两个数组只有配得上的部分会进入结果。重名列仍可按下标取出。

```console
$ hxe -E 'zip(["x","x","y"],[1,2,null]) as @r; "x" as @key; [@r:x,lookup(@r,@key),item(@r,1)]'
1	1	["x",2]
$ hxe -E '[["y",null]] as @r; [@r:y,@r:z,assoc(@r,"y"),assoc(@r,"z")]'
null	null	["y",null]	null
```

第二例中，`is_null(assoc(@r,"y"))` 为假，`is_null(assoc(@r,"z"))` 为真。
空数组中找不到任何键。键区分大小写，空文本也是有效键。数字键不会自动转成文本。

每次查找都会检查所有项是否均为两个元素的数组，且首元素为文本。
`[["x",1],[2,3]]` 可以照常按下标读取，按键查找则报 `Type`，即使查的是 `"x"`。
对 `null` 取键也报 `Type`。例如 `@r:address:city` 要求第一步得到另一个关联列表。
完整规则见[函数规范](../spec/07-functions.md#关联列表)。

把多行装入一个数组后，可以[按键排序](higher-order.md#稳定排序)，或[逐行提取字段并汇总](higher-order.md#关联列表的映射与归约)。
