# 映射、筛选、排序和归约

[函数索引](functions.md) · [数组操作](collections.md) · [匿名函数](lambda.md) · [空值和回调](#实参和回调何时执行)

## 高阶函数

下面的函数都接收另一个函数作为参数。先看你希望返回什么。需要在 hxe 中筛选整个文件的记录时，请用 [`-f`](../CLI.md#filter-保留原行)。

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
传入单项数组仍得到单项数组。空数组得到 `[]`，`null` 得到 `null`。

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
两者按[真假规则](operators.md#逻辑运算)判断条件。例如 `filter([0,1,null,2],x=>@x)` 得 `[1,2]`。`filter([0,"0","",null],x=>@x)` 得 `["0"]`，因为文本 `"0"` 非空。

```console
$ hxe -E '[1,2,3,2] as @xs; [filter(@xs,x=>@x>1),filter_index(@xs,x=>@x>1)]'
[2,3,2]	[1,2,3]
```

把一组价格放在关联列表里，先筛行，再提取每行的价格。门槛设为 2500 时得到 `[2880, 3600]`，改为 4000 会得到空数组。[试算](https://wang-q.github.io/helixexpr/#price-filter)

```helixexpr
[
  [["price",2880]],
  [["price",2000]],
  [["price",3600]]
] as @rows;
@rows | filter(r => @r:price >= 2500) | map(r => @r:price)
```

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
空数组和 `null` 都返回初值。需要连续处理多行输入时可改用[跨行变量](variables.md#跨行变量)。

```console
$ hxe -E 'reduce([3,2],18,(a,b) => @a / @b)'
3
```

手里已经有整个数组，想一次看到所有中间结果时，可以分别对长度为 1、2、3 的前缀求和，得到 `[10,30,60]`。这种写法会重复计算较短的前缀。[试算](https://wang-q.github.io/helixexpr/#total)

```helixexpr
[10,20,30] as @xs;
map(range(1,len(@xs)+1), n => sum(slice(@xs,0,@n)))
```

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
`sort(@xs)` 和 `sort_by(@xs,x=>@x)` 使用相同的稳定排序规则。
键相等时保留输入顺序，整数 1 和浮点数 1.0 作为键时也相等。
例如 `sort_by([3,2,1,4],x=>@x%2)` 得 `[2,4,3,1]`，两组内的先后次序都保持不变。
键按空值、布尔值、数值、文本、数组、日期时间的顺序排列。布尔值中 `false` 在前。
整数和浮点数按数值比较，NaN 排在正无穷之后。文本按 Unicode 码点顺序排列，日期时间按时间先后排列。
数组逐项递归比较，前缀相同时较短的排在前面。
例如 `sort(["a",2,null,true])` 得 `[null,true,2,"a"]`，
`sort([[1,10],[],[1,2],[1]])` 得 `[[],[1],[1,2],[1,10]]`。

直接对关联列表排序时逐对比较。若要按每行中的几个指定字段排序，可写
`sort_by(@rows,r=>[@r:chr,@r:start,@r:end])`。
类型顺序只用于排序，`1 < "2"` 仍报 `Type`。

## 关联列表的映射与归约

`map` 保留每个输入元素的位置。`map([[["x",null]],[]],r=>@r:x)` 得 `[null,null]`。
若元素是数值，按键访问时在键名处报 `Type`。

归约的初值可以是关联列表。下例每一步用累计值构造一个新数组，结果为 `[["n",5]]`。

```console
$ hxe -E 'reduce([[["x",2]],[["x",3]]],[["n",0]],(a,r)=>[["n",@a:n+@r:x]]) | str()'
[["n",5]]
```

若输入为空数组，结果为初值 `[["n",0]]`。

## 实参和回调何时执行

本节讨论接收回调的八个函数，即 `map`、`flat_map`、`filter`、`filter_index`、`take_while`、`partition`、`reduce` 和 `sort_by`。
它们从左到右各求一次实参，全部成功后才检查输入类型。
`map(1,print(2))` 先打印 2，随后 `map` 报 `Type`。`map(1,int("bad"))` 在 `int` 报错。
若首参本身求值失败，如 `map(int("bad"),print(2))`，后面的 `print` 不执行。

输入为 `null` 或 `[]` 时，回调函数体一次也不执行。
`reduce` 在这两种情况下都返回初值。其余七个函数遇到 `null` 返回 `null`。
输入为 `[]` 时，`partition` 返回 `[[],[]]`，其他六个函数返回 `[]`。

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
只有输入为数组时才检查动态取得的值能否作回调，因此 `map(null,1)` 得 `null`，`map([],1)` 报 `Type`。
直接写出的 `map(null,(x,y)=>@x)` 在执行前就因形参数量不合报 `Arity`。
要让输入为 `null` 时连回调实参也不计算，可写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。

如果只在输入为数组时才需要计算初值，可以用 `if` 包住整个调用。下例只输出结果 `null`。

```console
$ hxe -E '1 as @xs; if(is_list(@xs),reduce(@xs,print(0),(s,x)=>@s+@x),null)'
null
```

[函数规范](../spec/07-functions.md#高阶函数)给出了不同输入下的检查顺序和结果。只想看写法时，回到[选用高阶函数](#高阶函数)。
