# 映射、筛选、排序和归约

[函数索引](README.md) · [数组操作](collections.md) · [匿名函数](../spec/functions.md#lambda-参数) · [空值和回调](#实参和回调何时执行)

## 高阶函数

下面八个函数按输入顺序遍历数组。`reduce` 接受二元函数，其余七个接受一元函数。
输入为空或类型不符时，见[实参和回调何时执行](#实参和回调何时执行)。需要在 hxe 中筛选整个文件的记录时，请用 [`-f`](../cli/README.md#filter-保留原行)。

| 希望得到 | 用法 |
| --- | --- |
| 每项对应的结果，或把结果展开一层 | [map](#map)、[flat_map](#flat_map) |
| 符合条件的原值，或它们在原数组中的位置 | [filter 和 filter_index](#filter-和-filter_index) |
| 开头连续达标的原值，或分成两组的原值 | [take_while 和 partition](#take_while-和-partition) |
| 一个累计值 | [reduce](#reduce) |
| 按指定键排列的原值 | [sort_by](#稳定排序) |

### map

`map` 把每个元素交给一元函数，按原顺序收集结果。将五个整数逐项平方，得到 `[1, 4, 9, 16, 25]`。[试算](https://wang-q.github.io/helixexpr/#squares)

```helixexpr
map([1,2,3,4,5], x => @x * @x)
```

即使函数返回数组，每次调用也只产生一个元素。`map([1,null],x=>[@x])` 得 `[[1],[null]]`。
传入单项数组仍得到单项数组。

### flat_map

需要把每项返回的数组展开一层时，改用 `flat_map`。空数组贡献零项，非数组结果按一项保留。
例如 `flat_map([1,2,3],x=>if(@x==2,[],@x))` 得 `[1,3]`。

```console
$ hxe -E 'map([1,2],x=>[@x,@x]) | str()'
[[1,1],[2,2]]
$ hxe -E 'flat_map([1,2],x=>[@x,@x]) | str()'
[1,1,2,2]
```

### filter 和 filter_index

`filter` 保留满足条件的原元素，包括重复项。`filter_index` 返回相应的原下标，从 0 开始计。
两者按[真假规则](../spec/values.md#真假)判断条件。例如 `filter([0,1,null,2],x=>@x)` 得 `[1,2]`。`filter([0,"0","",null],x=>@x)` 得 `["0"]`，因为文本 `"0"` 非空。

```console
$ hxe -E '[1,2,3,2] as @xs; [filter(@xs,x=>@x>1),filter_index(@xs,x=>@x>1)]'
[2,3,2]	[1,2,3]
```

筛选带列名的记录时，可先保留整条记录再取列，见[按价格筛选](../examples/totals.md#按记录的字段筛选)。

### take_while 和 partition

`take_while` 只取连续满足条件的前缀，按真假判断，碰到第一个假值就停止。
`partition` 遍历整个数组，只有谓词返回布尔值 `true` 才放入第一组，其余放入第二组。各组保留原顺序。例如 `partition([1,2,3],x=>@x>1)` 得 `[[2,3],[1]]`。

```console
$ hxe -E '[take_while([1,2,1],x=>@x<2),partition([1,2,1],x=>@x<2)]'
[1]	[[1,1],[2]]
$ hxe -E '[filter([true,1,false],x=>@x),partition([true,1,false],x=>@x)]'
[true,1]	[[true],[1,false]]
```

### reduce

`reduce` 从初值开始，从左到右依次把累计值和当前项传给二元函数。下例先算 `18 / 3`，再算 `6 / 2`。
需要连续处理多行输入时可改用[跨行变量](../spec/rows.md#跨行变量)。

```console
$ hxe -E 'reduce([3,2],18,(a,b) => @a / @b)'
3
```

`reduce` 只返回最后的累计值。累计值可以包含多个字段，例如[订单的数量和金额](../examples/grouping.md#一次汇总数量和金额)。
要保留每一个中间结果，见[计算各段的前缀和](../examples/totals.md#查看每一步的结果)。

## 稳定排序

`sort` 直接比较元素。`sort_by` 先对每个元素计算一次键，再按键排列原值。用绝对值作键时，结果 `[-1, 3, 4, -5]` 仍保留原来的符号。[试算](https://wang-q.github.io/helixexpr/#abs)

```helixexpr
sort_by([-5,3,-1,4], x => abs(@x))
```

把键换成 `len` 就能按 Unicode 标量数排序。[试算](https://wang-q.github.io/helixexpr/#length)

```helixexpr
sort_by(["apple","cherry","pear"], s => len(@s))
```

```console
$ hxe -E '["pear","apple","fig"] | sort_by(s => len(@s))'
fig	pear	apple
```

按 `x` 排序时，第二行和第三行的排序键都为 1。结果中 `"002"` 仍排在 `"001"` 前面。

```text
[[["id","003"],["x",2]], [["id","002"],["x",1]], [["id","001"],["x",1]]] as @rows;
@rows | sort_by(r=>@r:x) | map(r=>@r:id)
```

结果为 `["002","001","003"]`。
`sort(@xs)` 和 `sort_by(@xs,x=>@x)` 使用相同的[集合比较规则](../spec/values.md#集合比较)。
按奇偶性分组时，`sort_by([3,2,1,4],x=>@x%2)` 得 `[2,4,3,1]`，两组内的先后次序都保持不变。
排序能比较不同类型的键，如 `sort(["a",2,null,true])` 得 `[null,true,2,"a"]`，直接用 `1 < "2"` 仍报 `Type`。
要按多列排序，可用数组作键，如 `sort_by(@rows,r=>[@r:chr,@r:start,@r:end])`。
数组逐项比较，`sort([[1,10],[],[1,2],[1]])` 得 `[[],[1],[1,2],[1,10]]`。

要保留每项的多个字段并按计算结果排序，见[按订单金额排序和汇总](../examples/grouping.md#关联列表的映射与归约)。

## 实参和回调何时执行

回调的形参数量若静态可知，[检查调用](../spec/functions.md#调用约定)时就核对，即使调用处在未选分支。
例如 `map(null,(x,y)=>@x)` 在执行前就报 `Arity`。

运行时按[实参顺序](../spec/evaluation.md#一次求值)依次求出输入、`reduce` 的初值和回调实参。
任一实参失败就停在该处。全部成功后，先检查输入类型。只有输入是数组时，才检查回调值是否为函数、形参数量是否匹配。

| 输入 | 回调函数体 | 结果 |
| --- | --- | --- |
| `null` | 不执行 | `reduce` 返回已求出的初值，其余返回 `null` |
| `[]` | 不执行 | `reduce` 返回初值，`partition` 返回 `[[],[]]`，其余返回 `[]` |
| 非空数组 | 按顺序对每个访问到的元素执行一次 | 依[各函数](#高阶函数)的规则确定 |
| 其他类型 | 不执行 | 在高阶函数名处报 `Type` |

- `map(null,1)` 得 `null`，`map([],1)` 报 `Type`。从数组中取得二元函数交给 `map` 时，输入为 `null` 仍得 `null`，输入为空数组则在遍历前报 `Arity`。
- `map(1,print(2))` 先打印 2，随后在 `map` 报 `Type`，不检查回调。`map(1,int("bad"))` 在 `int` 报错。若首参求值失败，如 `map(int("bad"),print(2))`，后面的 `print` 不执行。

`map(null,int("bad"))` 在计算第二个实参时就报 `Type`。改成 `map(null,x=>int("bad"))`，
转换在函数体内，无元素可处理，结果为 `null`。实参里的输出和绑定在遍历前就生效。

```console
$ hxe -E 'map(null,print(8) as @x); @x'
8
8
$ hxe -E 'map(null,first([x=>@x+1]) as @f); @f(3)'
4
$ hxe -E 'reduce(null,print(2),print(3))'
2
3
2
```

第一条命令先由 `print` 输出 8，随后 hxe 输出 `@x` 的值。最后一条先打印初值和回调实参，再返回初值。
要让输入为 `null` 时连回调实参也不计算，可写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。

如果只在输入为数组时才需要计算初值，可以用 `if` 包住整个调用。下例只输出结果 `null`。

```console
$ hxe -E '1 as @xs; if(is_list(@xs),reduce(@xs,print(0),(s,x)=>@s+@x),null)'
null
```

更多输入与预期见[求值用例](../spec/cases.md#05-求值)和[函数用例](../spec/cases.md#07-函数)。
