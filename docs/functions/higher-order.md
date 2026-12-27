# 映射、筛选、排序和归约

[函数索引](README.md) · [数组操作](collections.md) · [匿名函数](../spec/functions.md#lambda-参数) · [排序](#稳定排序) · [空值和回调](#实参和回调何时执行)

## 高阶函数

下面的函数按输入顺序遍历数组。`reduce` 和 `scan` 接受二元函数，其余接受一元函数。
输入为空或类型不符时，见[实参和回调何时执行](#实参和回调何时执行)。需要在 hxe 中筛选整个文件的记录时，请用 [`-f`](../cli/README.md#filter-保留原行)。

| 希望得到 | 用法 |
| --- | --- |
| 每项对应的结果，或把结果展开一层 | [map](#map)、[flat_map](#flat_map) |
| 符合条件的原值，或它们在原数组中的位置 | [filter 和 filter_index](#filter-和-filter_index) |
| 是否有一项或所有项满足条件 | [any 和 all](#any-和-all) |
| 按条件取开头的一段 | [take_while](#take_while-和-partition)、[take_until](#take_until) |
| 按条件分成两组 | [partition](#take_while-和-partition) |
| 相邻且键相同的连续记录 | [chunk_by](#chunk_by) |
| 每个文本键对应的全部记录 | [group_by](#group_by) |
| 按数值、数组等键收集全部记录 | [collect_by](#collect_by) |
| 最终累计值，或每一步的累计值 | [reduce](#reduce)、[scan](#scan) |
| 按指定键排列的原值 | [sort_by](#稳定排序) |

### map

`map` 把每个元素交给一元函数，按原顺序收集结果。将五个整数逐项平方，得到 `[1, 4, 9, 16, 25]`。[试算](https://wang-q.github.io/helixexpr/#squares)

```helixexpr
map([1,2,3,4,5], x => @x * @x)
```

即使函数返回数组，每次调用也只产生一个元素。`map([1,null],x=>[@x])` 得 `[[1],[null]]`。
传入单项数组仍得到单项数组。
需要按条件取开头的一段时，可以[让后面的截取控制映射到哪里](#提前截取管道结果)。

### flat_map

需要把每项返回的数组展开一层时，改用 `flat_map`。空数组贡献零项，非数组结果按一项保留。
例如 `flat_map([1,2,3],x=>if(@x==2,[],@x))` 得 `[1,3]`。

```console
$ hxe -E 'map([1,2],x=>[@x,@x]) | str()'
[[1,1],[2,2]]
$ hxe -E 'flat_map([1,2],x=>[@x,@x]) | str()'
[1,1,2,2]
```

从一批记录里提取坐标 `pt`，只跳过缺键的记录。已填写的 `null`、空数组和坐标对都要各占一项。

```console
$ hxe -E 'str(flat_map([[],[["pt",null]],[["pt",[]]],[["pt",[1,2]]]],r=>assoc(@r,"pt") | list() | drop(1)))'
[null,[],[1,2]]
```

[assoc](../spec/values.md#重名键和缺键) 查不到键时返回 `null`，[list](collections.md#list) 把它转成 `[]`，[drop(1)](sequences.md#take-和-drop) 后仍是 `[]`。查到键时，`list` 保留整对字段，去掉键就剩一项。例如 `["pt",[1,2]]` 变成 `[[1,2]]`，`flat_map` 展开外层后，坐标仍是一个数组。

### filter 和 filter_index

`filter` 保留满足条件的原元素，包括重复项。`filter_index` 返回相应的原下标，从 0 开始计。
两者按[真假规则](../spec/operators.md#真假)判断条件。例如 `filter([0,1,null,2],x=>@x)` 得 `[1,2]`。`filter([0,"0","",null],x=>@x)` 得 `["0"]`，因为文本 `"0"` 非空。

```console
$ hxe -E '[1,2,3,2] as @xs; [filter(@xs,x=>@x>1),filter_index(@xs,x=>@x>1)]'
[2,3,2]	[1,2,3]
```

筛选带列名的记录时，可先保留整条记录再取列，见[按价格筛选](../examples/totals.md#按记录的字段筛选)。

### any 和 all

二者从左到右把元素交给谓词，按和 [filter](#filter-和-filter_index) 相同的[真假规则](../spec/operators.md#真假)判断，返回布尔值。只要结论确定，后面的元素就不会再传给谓词。

| 函数 | 何时提前停止 | 遍历结束时的结果（含空数组） |
| --- | --- | --- |
| `any` | 遇到第一个真值就返回 `true` | `false` |
| `all` | 遇到第一个假值就返回 `false` | `true` |

下面前两次调用都只转换第一项。第三次调用在结论确定前遇到错误，立即报错。第四次在构造数组时已经失败，谓词一次也没执行。

```console
$ hxe -E 'any([1,"bad"],x=>int(@x)>0)'
true
$ hxe -E 'all([0,"bad"],x=>int(@x)>0)'
false
$ hxe -E 'any(["bad",1],x=>int(@x)>0)'
hxe: Type at bytes 17..20 (Cannot convert the text argument to an integer)
$ hxe -E 'any([1,int("bad")],x=>@x)'
hxe: Type at bytes 7..10 (Cannot convert the text argument to an integer)
```

输入为 `null` 时两者都返回 `null`。若数组里的一项是 `null`，仍把这一项交给谓词。例如 `any([0,null],x=>is_null(@x))` 得 `true`。

### take_while 和 partition

`take_while` 从数组开头逐项调用谓词，保留连续得到[真值](../spec/operators.md#真假)的项。谓词第一次返回假值时，舍弃当前项，后面的项不再检查。

`partition` 遍历整个数组，对每项调用一次谓词。返回真值的项进入第一组，返回假值的项进入第二组。两组都保留原顺序和重复项。
对同一个数组和同一个纯谓词，`partition` 的第一组与 [`filter`](#filter-和-filter_index) 保留的项相同。例如 `str:len` 返回字符数，空文本的长度是零，进入第二组。

```console
$ hxe -E '[take_while([1,2,1],x=>@x<2),partition([1,2,1],x=>@x<2)]'
[1]	[[1,1],[2]]
$ hxe -E '[filter([true,1,false],x=>@x),partition([true,1,false],x=>@x)]'
[true,1]	[[true,1],[false]]
$ hxe -E 'partition(["","上海","a"],str:len)'
["上海","a"]	[""]
```

要单独挑出布尔值 `true`，写 `partition(@xs,x=>is_bool(@x) and @x)`。

### take_until

`take_until` 从开头逐项调用谓词，第一次得到[真值](../spec/operators.md#真假)时保留当前项并停止。此前的项都保留，后面的项不再检查。

| 函数 | 谓词表达的条件 | 何时停止 | 保留停止项 |
| --- | --- | --- | --- |
| `take_while` | 保留条件 | 第一次为假 | 否 |
| `take_until` | 停止条件 | 第一次为真 | 是 |

没有遇到停止项时，返回全部元素。输入为 `[]` 时返回 `[]`，为 `null` 时返回 `null`。数组中的 `null` 仍会交给谓词。

```console
$ hxe -E '[take_while([1,3,2],x=>@x<3),take_until([1,3,2],x=>@x>=3)]'
[1]	[1,3]
```

### 提前截取管道结果

`take_while` 和 `take_until` 可以直接停止前面相连的内置 `map`、`filter`、`flat_map` 和 `scan`。例如先把文本转成整数，筛去零，再累加到 7。累计值到达 7 后，最后的文本不会交给 `int`。

```console
$ hxe -E '["3","0","4","bad"] | map(x=>int(@x)) | filter(x=>@x>0) | scan(0,(s,x)=>@s+@x) | take_until(s=>@s>=7) | str()'
[3,7]
```

每项按管道顺序处理。同一次 `flat_map` 回调产生多项时，截取可以停在其中一项。回调仍会先求出整个返回值。
如果要让某一步先完整执行，可以用 `as` 保存其结果，再从绑定的数组开始管道。排序和分组照常处理完整输入。
截取返回普通数组，可以继续求和、排序或再次截取。普通调用、占位符和实参的规则见[逐项处理与截取](../spec/functions.md#逐项处理与截取)。

### 提前停止扫描

依照[提前截取管道结果](#提前截取管道结果)的规则，`take_while` 和 `take_until` 直接接在内置 [scan](#scan) 后面时，每得到一个新的累计值就检查一次。遇到停止项后，剩余的步进和谓词都不再执行。
初值仍不占一项。下面两条命令都只打印 1 和 3，截取后即可把数组交给 `str` 或其他函数。

```console
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take_while(s=>@s<3) | str()'
1
3
[1]
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take_until(s=>@s>=3) | str()'
1
3
[1,3]
```

先用 `as` 保存扫描结果时，`scan` 会算完最后一项，打印 102。此时再用 `take_while` 截取，得到的数组仍然是 `[1]`。

```console
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) as @states; @states | take_while(s=>@s<3) | str()'
1
3
102
[1]
```

### chunk_by

`chunk_by` 按输入顺序为每一项计算一次键。第一项开启一段，之后只要键与前一项不同就开新段。结果中每一段都是非空数组，保留原记录及其顺序。键只用于确定分界。输入为 `[]` 时返回 `[]`，输入为 `null` 时返回 `null`。

下面每条记录包含采样时刻和设备状态。设备在时刻 4 离线过，时刻 9 的在线记录就要单独成段。改用 [group_by](#group_by) 会把三条在线记录放到一起。

```console
$ hxe -E '[[1,"在线"],[3,"在线"],[4,"离线"],[9,"在线"]] | chunk_by(r=>last(@r)) | str()'
[[[1,"在线"],[3,"在线"]],[[4,"离线"]],[[9,"在线"]]]
$ hxe -E 'chunk_by([1,1.0,"1",null,null],x=>@x) | str()'
[[1,1.0],["1"],[null,null]]
```

按[排序键的顺序](#排序键的顺序)并列的键属于同一段。相邻的 `1` 和 `1.0` 可以合并，文本 `"1"` 另开一段。相邻的 `null` 互相匹配，`NaN` 也一样。若键是函数或包含函数的数组，即使只有一项，也在 `chunk_by` 处报 `Type`，后面的记录不再取键。

统计段长见[游程编码](../examples/text-and-groups.md#run-length-encoding)。每段长度固定时用 [grouped](collections.md#grouped)。

### group_by

`group_by` 按输入顺序为每一项调用一次取键函数。结果是[关联列表](../spec/values.md#关联列表)，每对的第一项是键，第二项是该键对应的原记录数组。组按键首次出现的顺序排列，组内保留输入顺序和重复项。只有一条记录的组仍是数组。

```console
$ hxe -E '["B","A","B"] | group_by(x=>@x) | str()'
[["B",["B","B"]],["A",["A"]]]
$ hxe -E 'group_by([["B",1],["A",2],["B",3]],p=>first(@p)) as @g; lookup(@g,"B") | str()'
[["B",1],["B",3]]
$ hxe -E 'group_by(["01",1],x=>@x)'
hxe: Type at bytes 0..8
```

键必须是文本，可以是空串。遇到其他类型的键（包括 `null`）在 `group_by` 处报 `Type`，后面的记录不再取键。需要合并数字 1 和文本 `"1"` 时可显式使用 `x=>str(@x)`，注意这也会把 `null` 和空串分到同一组。
输入为 `[]` 时结果是 `[]`，输入为 `null` 时结果是 `null`。按组内字段求和见[按切工汇总](../examples/grouping.md#按键分组求和)。按固定长度切块用 [`grouped`](collections.md#grouped)。

### collect_by

`collect_by` 按输入顺序为每项取一次键，把键相同的记录放到一起，即使它们并不相邻。结果是由 `[键,记录数组]` 组成的数组。组按键首次出现的顺序排列，保留第一次取得的键。组内记录保持原顺序，重复项也保留。

每班航班记录了出发机场、到达机场和里程。按前两列分组，再分别合计里程。[试算](https://wang-q.github.io/helixexpr/#route-miles)

```helixexpr
[["EWR","IAH",1400],["LGA","IAH",1416],["EWR","IAH",1400]]
  | collect_by(r => take(@r,2))
  | map([route,flights] => [@route, map(@flights, r => last(@r)) | sum()])
```

用[数组形参](../spec/functions.md#数组形参)给键和记录数组分别取名。第一组的 `@route` 是航线 `["EWR","IAH"]`，`@flights` 包含第一班和第三班。两班都计入总里程，得到 `[[["EWR","IAH"],2800],[["LGA","IAH"],1416]]`。

键按[集合比较](../spec/operators.md#集合比较)归组。`1` 和 `1.0` 同组，文本 `"1"` 单独一组。`null` 和空串分开，所有 `NaN` 同组。数组逐项比较，嵌套时规则相同。

```console
$ hxe -E 'collect_by([1,"1",1.0,null,"",null],x=>@x) | str()'
[[1,[1,1.0]],["1",["1"]],[null,[null,null]],["",[""]]]
$ hxe -E 'lookup(collect_by(["a",1],x=>@x),"a")'
hxe: Type at bytes 0..6
```

只有键全是文本，结果才是可按名查找的[关联列表](../spec/values.md#关联列表)。需要在分组时就检查这一点，用 [group_by](#group_by)。只统计每个键出现几次，可用 `map` 取键后交给 [frequency](collections.md#frequency)。

记录可以包含函数。键本身是函数或数组里含有函数时，在 `collect_by` 处报 `Type`，后续记录不再取键。回调体内的错误保留原位置。输入为 `[]` 或 `null` 时分别返回 `[]` 或 `null`，回调实参仍按[高阶函数的规则](#实参和回调何时执行)求值。

### reduce

`reduce` 从初值开始，从左到右依次把累计值和当前项传给二元函数。下例先算 `18 / 3`，再算 `6 / 2`。
需要连续处理多行输入时可改用[跨行变量](../spec/rows.md#跨行变量)。

```console
$ hxe -E 'reduce([3,2],18,(a,b) => @a / @b)'
3
```

计算平方和时，把初值设为 0。下面三步的累计值依次是 1、5、14。把初值改成 10，结果也会增加 10。[试算](https://wang-q.github.io/helixexpr/#sum-of-squares)

```helixexpr
[1, 2, 3] as @xs;

@xs | reduce(0, (sum, x) => @sum + pow(@x, 2))
```

`reduce` 只返回最后的累计值。累计值可以包含多个字段，例如[订单的数量和金额](../examples/grouping.md#一次汇总数量和金额)。
要保留每一个中间结果，见 [scan](#scan)。

### scan

`scan(xs, initial, f)` 和 [reduce](#reduce) 按相同顺序把累计值和当前项交给二元函数。每一步返回的新值都进入结果数组，初值不单独占一项。输入非空、初值和纯回调相同且两次都成功时，最后一项与 `reduce` 的结果相同。
需要在达到条件时停下，可以直接接上 [take_while 或 take_until](#提前停止扫描)。

```console
$ hxe -E 'scan([3,2],18,(a,b)=>@a/@b) | str()'
[6.0,3.0]
$ hxe -E 'str([scan([],7,(a,b)=>@a+@b),scan(null,7,(a,b)=>@a+@b)])'
[[],null]
```

累计值可以是数组或函数。`scan` 每步为结果数组增加一个位置，保存同一值时共享原有内容。若每步用 `concat` 给数组多添一项，构造新数组的[总工作量](../spec/diagnostics.md#工作量和容量)仍随输入长度的平方增长。

使用普通加法时，每一步按[算术规则](../spec/operators.md)计算。它会在 `null` 处报 `Type`，而 [sum](numbers.md#sum-和-mean) 会跳过空值并补偿浮点误差。需要保留 `sum` 的行为时，见[按前缀求和](../examples/totals.md#查看每一步的结果)。

```console
$ hxe -E '[1e16,1,-1e16] as @xs; [sum(@xs),last(scan(@xs,0,(a,x)=>@a+@x))]'
1	0
$ hxe -E 'scan([1,null],0,(a,x)=>@a+@x)'
hxe: Type at bytes 25..26
```

## 稳定排序

`sort` 直接比较元素。`sort_by` 按输入顺序对每个元素计算一次键，再按键排列原值。两者都保留键相同的元素之间的原有顺序。传入 `null` 返回 `null`，传入空数组返回空数组。

用绝对值作键时，结果 `[-1, 3, 4, -5]` 仍保留原来的符号。[试算](https://wang-q.github.io/helixexpr/#abs)

```helixexpr
sort_by([-5,3,-1,4], std:abs)
```

用 `str:len` 作为取键函数，按单词的 Unicode 标量数排序。[试算](https://wang-q.github.io/helixexpr/#length)

```helixexpr
sort_by(["apple","cherry","pear"], str:len)
```

```console
$ hxe -E '["pear","apple","fig"] | sort_by(str:len)'
fig	pear	apple
```

要保留编号开头的零，又要按数值大小排序，可以只把排序键转成整数。直接排文本时 `"10"` 在 `"2"` 前面。按整数排时，`"02"` 和 `"2"` 的键相同，保留输入顺序。

```console
$ hxe -E '["10","02","2"] as @xs; [sort(@xs),sort_by(@xs,x=>int(@x))]'
["02","10","2"]	["02","2","10"]
```

### 复用已经计算的键

只排序一次时，用 `sort_by` 直接计算键。若排序和计数都需要把同一列文本转成整数，可以先用 `map` 保存键列。用原下标把排序结果对应回记录。把 `[键,原记录]` 直接交给 `sort` 会在键相同时继续比较记录。

```console
$ hxe -E '[["B","05"],["A","5"]] | map(r=>[int(last(@r)),@r]) | sort() | map([k,r]=>@r) | str()'
[["A","5"],["B","05"]]
$ hxe -E '[["B","05"],["A","5"]] | sort_by([id,s]=>int(@s)) | str()'
[["B","05"],["A","5"]]
```

只需要按数字键选一条原记录时，可以用 `reduce` 保存最佳键和记录，通过严格比较保留首个并列项。要保留全部并列者，可以先按键分组，再选出所需的组。对复合键，排序与集合比较的顺序见下一节。

### 排序键的顺序

`sort(@xs)` 和 `sort_by(@xs,x=>@x)` 按相同的顺序排列。可以把数值和文本放在一起排序，直接写 `1 < "2"` 却会报 [`Type`](../spec/operators.md#比较)。

- 不同类型的键依次为空值、布尔、数值、文本、数组、日期时间。
- 布尔假在前。数值从负无穷到正无穷排列，精度和 NaN 的处理见[集合比较](../spec/operators.md#集合比较)。文本按 Unicode 标量序，时间按 UTC 先后。
- 数组从第一项开始逐项比较，遇到第一对不相等的项就能决定顺序。公共前缀相同时较短的在前。
- 函数及包含函数的数组不能作键，否则报 `Type`。用 `sort_by` 时，只要[回调](#实参和回调何时执行)返回可比较的键，原记录就可以包含函数。

下面分别按奇偶、按类型和按数组内容排序。第一项中两个偶数的键都是 0，仍然是 2 在 4 前。

```console
$ hxe -E '[sort_by([3,2,1,4],x=>@x%2),sort(["a",2,null,true]),sort([[1,10],[],[1,2],[1]])]'
[2,4,3,1]	[null,true,2,"a"]	[[],[1],[1,2],[1,10]]
```

### 同一个键对应多条记录

把三行按 `x` 排序，再读出编号。第二行和第三行的排序键都是 1。交换这两行的位置，再观察结果。[试算](https://wang-q.github.io/helixexpr/#sort-rows)

```helixexpr
[
  [["id", "003"], ["x", 2]],
  [["id", "002"], ["x", 1]],
  [["id", "001"], ["x", 1]]
] as @rows;

@rows | sort_by(r => @r:x) | map(r => @r:id)
```

原来的结果为 `["002","001","003"]`。两行互换后，`"001"` 会排到 `"002"` 前面。

如果同一个 `x` 对应的记录还要按编号排序，把回调改成 `r=>[@r:x,@r:id]`，让编号决定先后。
这时不论这两行在输入中谁先出现，`"001"` 都排在 `"002"` 之前。
给更多列指定顺序也用同样的写法，例如 `sort_by(@rows,r=>[@r:chr,@r:start,@r:end])`。

要保留每项的多个字段并按计算结果排序，见[按订单金额排序和汇总](../examples/grouping.md#关联列表的映射与归约)。

## 实参和回调何时执行

能确定高阶函数和回调的位置形参数量时，[检查调用](../spec/functions.md#调用约定)就会核对两者，即使输入为 `null` 或调用处在未选分支。
例如 `map` 每次只传一个参数，`std:pow` 需要两个。把 `std:map` 绑定到局部名字或把 `std:pow` 通过 `_` 传入，都会在执行前报 `Arity`。要计算平方，可以用一元函数固定指数。

```console
$ hxe -E 'std:map as @m; @m(print([1]),std:pow)'
hxe: Arity at bytes 15..17
$ hxe -E 'std:pow | map(null,_)'
hxe: Arity at bytes 10..13
$ hxe -E 'map([2,3],x=>pow(@x,2))'
4	9
```

[数组形参](../spec/functions.md#数组形参)只占一个位置，`map(null,[x,y]=>@x)` 返回 `null`。实际访问一项时才检查它能否拆开。
回调的[命名选项](../spec/functions.md#声明命名选项)不计入位置参数数量。每次实际调用才计算省略的选项。例如 `map([2,3],(x,k=@x+1)=>@x*@k)` 得 `[6,12]`。

运行时按[实参顺序](../spec/evaluation.md#一次求值)依次求出输入、初值（仅 `reduce` 和 `scan`）和回调实参。
任一实参失败就停在该处。全部成功后，先检查输入类型。对于运行时才确定的回调，只有输入是数组时，才检查它是否为函数、形参数量是否匹配。
[提前截取管道结果](#提前截取管道结果)时，先准备相连调用的实参，再逐项执行回调。

| 输入 | 回调函数体 | 结果 |
| --- | --- | --- |
| `null` | 不执行 | `reduce` 返回已求出的初值，其余返回 `null` |
| `[]` | 不执行 | `reduce` 返回初值，`any` 返回 `false`，`all` 返回 `true`，`partition` 返回 `[[],[]]`，其余返回 `[]` |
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

如果只在输入为数组时才需要计算初值，可以用 `if` 包住整个调用。下例只显示返回值的类型 `null`，用来确认 `print(0)` 没有执行。

```console
$ hxe -E '1 as @xs; type(if(is_list(@xs),reduce(@xs,print(0),(s,x)=>@s+@x),null))'
null
```

更多输入与预期见[求值用例](../spec/cases.md#05-求值)和[函数用例](../spec/cases.md#07-函数)。
