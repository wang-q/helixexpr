# 按键分组、排序和汇总

[实例目录](README.md) · [取出所有同名项](#取出所有同名项) · [按键分组求和](#按键分组求和) · [在文件中逐行累计](#在文件中逐行累计) · [按订单金额排序](#关联列表的映射与归约) · [补缺少的数量](#只给缺少数量的订单补一件) · [合计数量和金额](#一次汇总数量和金额) · [批量读取嵌套字段](#按路径批量读取嵌套字段)

[钻石表](../data/diamonds-example.tsv)里有两颗切工为 Premium 的钻石，价格分别为 2880 和 3600，中间还有一颗 Ideal，价格为 2000。
想知道每种切工的总价，应该得到两项结果，Premium 为 6480，Ideal 为 2000。

已经拿到完整数组时，可以一次返回所有组的总价。要从文件逐行读入，且只关心某一组的累计值，可以直接看[逐行累计的命令](#在文件中逐行累计)。

## 取出所有同名项

把每行的切工和价格写成一对，保留输入顺序。用 `lookup(@sales,"Premium")` 只能取到第一个匹配的价格 2880。
要同时取出两笔价格，先按每对的首项筛选，再取末项。[试算](https://wang-q.github.io/helixexpr/#matching-prices)

```helixexpr
[["Premium",2880], ["Ideal",2000], ["Premium",3600]] as @sales;
"Premium" as @cut;
@sales
  | filter(pair => first(@pair) == @cut)
  | map(pair => last(@pair))
```

结果是 `[2880,3600]`。两条记录无需相邻。把第二行的名字改成 `"Good"`，找不到记录时得到空数组。
如果还要知道每项在原数组中的位置，可以用 [filter_index](../functions/higher-order.md#filter-和-filter_index)。

这里已知每项恰好有两列。`first` 和 `last` 只取两端，若误写成 `["Premium"]`，两次都会取到切工名。
要检查行宽，可写 `filter([name,price] => @name == @cut)`。若还要求第一项是文本，把筛选条件换成 `p => assoc([@p],@cut)`。方括号把这一对放进只有一项的[关联列表](../spec/values.md#关联列表)。命中时整对为[真](../spec/operators.md#真假)，即使价格是 `null` 也会保留。格式有误就报错。

```console
$ hxe -E '[["Premium",null],["Premium",3600]] | filter(p=>assoc([@p],"Premium")) | map(p=>last(@p)) | str()'
[null,3600]
$ hxe -E '[["Premium",2880],["Ideal"]] | filter(p=>assoc([@p],"Premium"))'
hxe: Type at bytes 41..46
```

## 按键分组求和

要一次算出每种切工的总价，用 [`group_by`](../functions/higher-order.md#group_by) 把切工相同的记录放在一起。然后取出每组的价格，分别求和。[试算](https://wang-q.github.io/helixexpr/#totals-by-cut)

```helixexpr
[["Premium",2880], ["Ideal",2000], ["Premium",3600]] as @sales;
@sales
  | group_by([cut,price] => @cut)
  | map([cut,rows] => [@cut, map(@rows, [name,price] => @price) | sum()])
```

两个 `map` 各[拆开一层](../spec/evaluation.md#定长数组解构)。外层的 `[cut,rows]` 给组名和组员取名。第一组的 `@cut` 是 `"Premium"`，`@rows` 是 `[["Premium",2880],["Premium",3600]]`。内层的 `[name,price]` 拆开每笔销售，取出 `[2880,3600]`，`sum` 得到 6480。
结果为 `[["Premium",6480],["Ideal",2000]]`，顺序取决于每种切工第一次出现的位置。
现在每种切工只有一项，可以对结果[按键取值](../spec/values.md#关联列表)。

如果两颗 Premium 价格相同，两笔都要计入。把 3600 改成 2880，第一组应得到 5760。
分组只需为每笔订单取一次键，所有组的记录都保留在内存中。若要用多列一起分组，见[按出发和到达机场合计里程](../functions/higher-order.md#collect_by)。

## 在文件中逐行累计

要随时看到 Premium 的累计金额，用 [hxe](../cli/README.md#运行第一条命令) 读原表。遇到 Premium 就加上价格，其他行加 0。

```console
$ hxe -H -E 'default(@__premium,0) + if(str:eq(@cut,q(Premium)),@price,0) as @__premium; [@cut,@__premium as @running]' docs/data/diamonds-example.tsv
cut	running
Premium	2880
Ideal	2880
Premium	6480
```

这里每条输入都产生一行，`running` 始终表示截至本行的 Premium 总价。第二行属于 Ideal，所以累计值仍是 2880。
要让第二行不显示，参照[只累计达标行](totals.md#只累计达标行)。hxe 不会在文件末尾额外执行一次表达式。
需要为大量不同的键各输出一个最终结果时，可由宿主按键累计，读完整个文件后再输出。

## 关联列表的映射与归约

前面的输入中，每一对只保存一种切工和一笔价格。现在一条记录里有单价和数量两个字段，排序时需要让它们一起移动。

把每笔订单写成一个[关联列表](../spec/values.md#关联列表)，再把多笔订单放在数组里，每次传给 `map` 的就是一整笔订单。下例先算两笔订单各自的金额，再把金额相加。

```console
$ hxe -E '[[["price",100],["qty",2]],[["price",50],["qty",3]]] as @orders; map(@orders,r=>@r:price * @r:qty) as @amounts; [@amounts,sum(@amounts)]'
[200,150]	350
```

要按金额从小到大列出订单，把同一个乘法交给 [sort_by](../functions/higher-order.md#稳定排序)。这里用 [`zip`](../functions/collections.md#zip) 给每行配上相同的列名。
金额 150 的订单排在金额 200 的前面，单价和数量仍然配在一起。

```console
$ hxe -E 'map([[100,2],[50,3]],v=>zip(["price","qty"],@v)) as @orders; sort_by(@orders,r=>@r:price*@r:qty)'
[["price",50],["qty",3]]	[["price",100],["qty",2]]
```

hxe 默认[把最外层的每一项写成一列](../cli/output.md#输出文本和各模式)。在上面的排序表达式后加上 `| str()`，两笔订单就会写入同一列。
如果还需要在组内筛出金额最高的几笔，参照 [Rosetta Code 的分组排名](records-and-statistics.md#top-rank-per-group)。

在 Rust 侧按同样的顺序[构造嵌套数组](../host/rows.md#传入关联列表)就能保留重名键。

### 只给缺少数量的订单补一件

假设下单时省略数量表示买一件，填了 `null` 表示数量待确认，填了 0 就保留 0。用 [assoc](../spec/values.md#重名键和缺键) 取出整对字段，只有找不到这一对时才补 1。[试算](https://wang-q.github.io/helixexpr/#order-quantity)

```helixexpr
[
  [["id","A"]],
  [["id","B"], ["qty",null]],
  [["id","C"], ["qty",0]],
  [["qty",5], ["id","D"], ["qty",3]]
] as @orders;
@orders | map(r => [
  @r:id,
  assoc(@r,"qty") | if(is_null(_), 1, last(_))
])
```

结果是 `[["A",1],["B",null],["C",0],["D",5]]`。只有 A 缺少数量。B 的查找结果是 `["qty",null]`，整对字段存在，`last(_)` 取出其中的 `null`。改用 `default(@r:qty,1)`，B 的 `null` 也会[变成 1](../spec/operators.md#选择备用值)，C 仍为 0。

D 有两项数量，按键查到第一项 5。如果需要先找出重名字段，可以统计每个字段名出现的次数，只留下次数大于 1 的项。

```console
$ hxe -E '[["qty",5],["id","D"],["qty",3]] | map(p=>first(@p)) | frequency() | filter(p=>last(@p)>1) | str()'
[["qty",2]]
```

这里的 2 是出现次数。要得到 `[5,3]`，可以像[取出所有同名项](#取出所有同名项)那样按 `"qty"` 筛选。

### 一次汇总数量和金额

要同时算出两笔订单的总数量和总金额，给 [reduce](../functions/higher-order.md#reduce) 的累计值也安排两个字段。每处理一笔订单，回调就用上一份合计和本笔订单算出新的合计。[试算](https://wang-q.github.io/helixexpr/#order-summary)

```helixexpr
map([[100,2],[50,3]], v => zip(["price","qty"], @v)) as @orders;
reduce(@orders, [["qty",0],["amount",0]], (total,order) => [
  ["qty", @total:qty + @order:qty],
  ["amount", @total:amount + @order:price * @order:qty]
])
```

第一笔处理后，累计数量是 2，金额是 200。第二笔再加 3 件、150 元，结果为 `[["qty",5],["amount",350]]`。
把第一行的 `[[100,2],[50,3]]` 换成 `[]`，就能看到没有订单时返回的初值。

## 按路径批量读取嵌套字段

五条地址记录中，有些没写城市，有些明确写了 `null` 或空文本。要保留每行的位置，还要单独收集填过的城市和坐标。仓库里的 [locations.hxe](../../examples/library/locations.hxe) 用同一个[示例库](../../examples/library/field_path.hxe)创建两个查询函数。在仓库根目录运行以下命令。

```sh
hxe --imports examples/library examples/library/locations.hxe
```

```text
[[[],[],[null],["上海"],[""]],[null,"上海",""],[[121,31],[]]]
```

入口的关键几行如下。`@reader` 接收文本键数组，返回一个可以重复调用的函数。路径不同，两个函数各自保存的键也不同。

```text
import("field_path.hxe") as @reader;
@reader(["address", "city"]) as @city;
@reader(["address", "point"]) as @point;
```

| 调用 | 结果怎样对应输入 |
| --- | --- |
| `map(@rows,@city)` | 每行得到一个数组。前两行缺地址或地址为 `null`，都得到 `[]`。第三行明确填写城市为 `null`，得到 `[null]` |
| `flat_map(@rows,@city)` | 只省略缺键的记录，保留 `null`、`"上海"` 和 `""` |
| `flat_map(@rows,@point)` | 每个坐标值占一项，最后一行显式填写的空数组也保留 |

**检查路径和检查记录是两步。** 路径来自外部时，先调用 `@reader(@path)`。路径不是数组或含非文本键时，构造结果为 `null`，用 `is_null` 检查后再传给 `map`。空路径合法，返回的函数把整条记录包成一项。查找过程中，重名键取第一项。中间值为 `null` 时按空记录继续，遇到文本或格式错误的记录会在 `assoc` 报 `Type`。

这套返回值约定由示例库定义。使用时显式指定[导入目录](../cli/options.md#试用静态导入)。只读一个固定字段且无需区分缺键与空值时，直接用[字段访问](../spec/values.md#读取可缺省的嵌套字段)更简单。

### 更新坐标时区分未填写和清空

假设四条记录原来都有坐标 `[1,2]`。更新表中，第一条没写 `point`，沿用旧坐标。第二条明确写了 `null`，要求清空。第三条写了空数组，第四条给了新坐标。

```console
$ hxe --imports examples/library -E 'import("field_path.hxe") as @reader; import("paired.hxe") as @pair; @reader(["point"]) as @get; [[],[["point",null]],[["point",[]]],[["point",[3,4]]]] as @changes; @pair([[1,2],[1,2],[1,2],[1,2]],map(@changes,@get),(old,hit)=>if(is_empty(@hit),@old,first(@hit))) | flatten() | str()'
[[1,2],null,[],[3,4]]
```

先检查 `@hit` 有没有元素，再取值。若写成 `default(first(@hit),@old)`，第一、二条都会沿用旧坐标。若写成 `default(@hit,@old)`，缺键时得到的 `[]` 也不会触发补值。

上例要求旧坐标都有值。[配对库](flights.md#区分缺少输入和计算结果为空)会跳过输入为 `null` 的位置。如果旧表也可能缺键或存着 `null`，两边都用查询函数，保留命中结果的外层数组。以下写法要求两表行序一致且等长。

```text
@pair(map(@old,@get),map(@changes,@get),
    (before,hit)=>if(is_empty(@hit),@before,@hit)) | flatten()
```

这次展开一层只去掉配对库加的包装。两边都缺键时该行仍是 `[]`，明确清空则是 `[null]`。如果旧值只在需要沿用时才应该读取，可以逐行处理。

```text
zip(@old,@changes) | map([before,change]=>{
    @get(@change) as @hit;
    if(is_empty(@hit),@get(@before),@hit)
})
```

逐行写法在更新中已有新值时跳过旧字段，因此不会发现被覆盖的旧记录格式错误。若要求检查所有旧记录，先用 `map` 读完整列。注意 `zip` 会截到较短一列，长度未知时先比较两边的 `count`。

### 从历史记录找最后一次填写

同一个地点有多次更新，按从旧到新排列。先填写坐标，后来明确清空，最后一次只改了城市。当前坐标应当保持清空。

```console
$ hxe --imports examples/library -E 'import("field_path.hxe") as @reader; @reader(["point"]) as @get; [[["point",[1,2]]],[["point",null]],[["city","上海"]]] as @rows; reverse(@rows) | flat_map(@get) | take_until(x=>true) | str()'
[null]
```

从最新记录开始，`flat_map` 跳过缺键产生的 `[]`。第一次遇到填写过的字段就有一项输出，哪怕值是 `null`、`false` 或空数组。`take_until(x=>true)` 留下这一项并停止读取更早的字段。若从未填写，结果为 `[]`。输入已经按从新到旧排列时，省掉 `reverse`。

这里需要[提前截取](../functions/higher-order.md#提前截取管道结果)。换成 `take(1)` 或先把 `flat_map` 的结果绑定到名字，会先查完全部记录。若需要检查每条记录，可以从旧到新逐条更新，也可以先分别汇总各批次，再按原顺序合并。

```console
$ hxe --imports examples/library -E 'import("field_path.hxe") as @reader; @reader(["point"]) as @get; ((old,hit)=>if(is_empty(@hit),@old,@hit)) as @merge; (rows=>reduce(map(@rows,@get),[],@merge)) as @batch; @merge(@batch([[["point",[1,2]]]]),@batch([[["point",null]],[]])) | str()'
[null]
```

每批只需保留最后一次命中的结果。整批都缺键时保留 `[]`，合并时沿用上一批。只有更新先后已经确定时才能这样合并，交换两批会改变谁覆盖谁。

### 把历史查询放进一个库

要反复查同一字段，可以用[历史查询库](../../examples/library/field_history.hxe)先选好路径。它导入上面的路径查询库，只检查一次路径。传入有效路径后得到三个函数，共用同一个字段读取方法。

```console
$ hxe --imports examples/library -E 'import("field_history.hxe") as @history; @history(["point"]) as @point; [[["point",[1,2]]],[],[["point",null]],[["point",[]]]] as @rows; [@rows | @point:values(), @rows | @point:through(x=>is_null(@x)), @rows | @point:latest()] | str()'
[[[1,2],null,[]],[[1,2],null],[[]]]
```

- `values` 按时间先后收集全部填写过的值。
- `through` 每找到一个值就调用一次传入的函数，首次返回真时保留这一项并停止。这里读到明确清空的 `null` 就停。
- `latest` 从末尾往回查，结果 `[[]]` 表示最后一次填了空数组。没有一条填写过时得到 `[]`。

若有多组历史记录，可以把同一字段的查询函数直接交给 `map`。下面第一组最后一次填写主动清空了坐标，第二组没有记录。`@point:latest` 保留创建时选定的路径。

```console
$ hxe --imports examples/library -E 'import("field_history.hxe") as @history; @history(["point"]) as @point; [[["point",[1,2]]],[],[["point",null]]] as @rows; map([@rows,[]],@point:latest) | str()'
[[null],[]]
```

停止的位置会影响错误检查。下面的第一条记录已经清空了坐标，第二条格式错误。把停止条件传给库，只需查第一条。

```console
$ hxe --imports examples/library -E 'import("field_history.hxe") as @history; @history(["point"]) as @point; [[["point",null]],"坏"] | @point:through(x=>is_null(@x)) | str()'
[null]
```

如果每条记录都必须有效，先用 `@rows | @point:values()`，再接 `| take_until(x=>is_null(@x))`。库返回前会检查第二条，在路径查询库的 `assoc` 报 `Type`。这两种写法都遵循[管道的逐项处理规则](../spec/functions.md#逐项处理与截取)。
