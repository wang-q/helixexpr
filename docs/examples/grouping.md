# 按键分组、排序和汇总

[入门与实例](README.md) · [取出所有同名项](#取出所有同名项) · [按键分组求和](#按键分组求和) · [在文件中逐行累计](#在文件中逐行累计) · [按订单金额排序](#关联列表的映射与归约) · [合计数量和金额](#一次汇总数量和金额)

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

## 按键分组求和

要一次算出每种切工的总价，用 [`group_by`](../functions/higher-order.md#group_by) 把切工相同的记录放在一起。然后取出每组的价格，分别求和。[试算](https://wang-q.github.io/helixexpr/#totals-by-cut)

```helixexpr
[["Premium",2880], ["Ideal",2000], ["Premium",3600]] as @sales;
@sales
  | group_by(pair => first(@pair))
  | map(g => [first(@g), last(@g) | map(pair => last(@pair)) | sum()])
```

第一组的 `first(@g)` 是 `"Premium"`，`last(@g)` 是 `[["Premium",2880],["Premium",3600]]`。内层 `map` 取出 `[2880,3600]`，`sum` 得到 6480。
结果为 `[["Premium",6480],["Ideal",2000]]`，顺序取决于每种切工第一次出现的位置。
现在每种切工只有一项，可以对结果[按键取值](../spec/values.md#关联列表)。

如果两颗 Premium 价格相同，两笔都要计入。把 3600 改成 2880，第一组应得到 5760。
分组只需为每笔订单取一次键，所有组的记录都保留在内存中。

## 在文件中逐行累计

要随时看到 Premium 的累计金额，用 [hxe](../cli/README.md#运行第一条命令) 读原表。遇到 Premium 就加上价格，其他行加 0。

```console
$ hxe -H -E 'default(@__premium,0) + if(@cut eq q(Premium),@price,0) as @__premium; [@cut,@__premium as @running]' docs/data/diamonds-example.tsv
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

如果汇总结果本身也要带键，可以用 [`reduce`](../functions/higher-order.md#reduce)。先只加数量，把每笔的数量记作 `x`，合计数记作 `n`。初值是 `[["n",0]]`，依次加 2 和 3。

```console
$ hxe -E 'reduce([[["x",2]],[["x",3]]],[["n",0]],(a,r)=>[["n",@a:n+@r:x]]) | str()'
[["n",5]]
```

写到 TSV 时，hxe 默认[把最外层的每一项写成一列](../cli/output.md#输出文本和各模式)。要写入一列，可以像上一条命令那样用 `str`。
在 Rust 侧按同样的顺序[构造嵌套数组](../host/rows.md#传入关联列表)就能保留重名键。

### 一次汇总数量和金额

要同时算出两笔订单的总数量和总金额，给累计值也安排两个字段。每处理一笔订单，回调就用上一份合计和本笔订单算出新的合计。[试算](https://wang-q.github.io/helixexpr/#order-summary)

```helixexpr
map([[100,2],[50,3]], v => zip(["price","qty"], @v)) as @orders;
reduce(@orders, [["qty",0],["amount",0]], (total,order) => [
  ["qty", @total:qty + @order:qty],
  ["amount", @total:amount + @order:price * @order:qty]
])
```

第一笔处理后，累计数量是 2，金额是 200。第二笔再加 3 件、150 元，结果为 `[["qty",5],["amount",350]]`。
把第一行的 `[[100,2],[50,3]]` 换成 `[]`，就能看到没有订单时返回的初值。
