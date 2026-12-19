# 按切工汇总价格

[示例索引](README.md) · [取出所有同名项](#取出所有同名项) · [按键分组求和](#按键分组求和) · [在文件中逐行累计](#在文件中逐行累计)

[钻石表](../data/diamonds.tsv)里有两颗切工为 Premium 的钻石，价格分别为 2880 和 3600，中间还有一颗 Ideal，价格为 2000。
想知道每种切工的总价，应该得到两项结果，Premium 为 6480，Ideal 为 2000。

已经拿到完整数组时，可以一次返回所有组的总价。要从文件逐行读入，且只关心某一组的累计值，可以直接看[最后一条命令](#在文件中逐行累计)。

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

把刚才的筛选写成接收切工名的函数，末尾加上 `sum()`。对每个不同的名字调用一次，就能得到一张汇总表。[试算](https://wang-q.github.io/helixexpr/#totals-by-cut)

```helixexpr
[["Premium",2880], ["Ideal",2000], ["Premium",3600]] as @sales;
@sales | map(pair => first(@pair)) | unique() as @cuts;
(cut => @sales
  | filter(pair => first(@pair) == @cut)
  | map(pair => last(@pair))
  | sum()) as @total;
map(@cuts, cut => [@cut, @total(@cut)])
```

[去重](../functions/collections.md#去重和查找)只作用于切工名，得到 `["Premium","Ideal"]`。函数仍从原来的三笔记录中取数。
结果为 `[["Premium",6480],["Ideal",2000]]`，顺序取决于每种切工第一次出现的位置。
现在每种切工只有一项，可以对结果[按键取值](../language/associations.md#关联列表)。

如果两颗 Premium 价格相同，两笔都要计入。把 3600 改成 2880，第一组应得到 5760。
这段写法每组都会扫描一遍原数组，适合已经放在内存里的小数组。

## 在文件中逐行累计

要随时看到 Premium 的累计金额，用 [hxe](../cli/README.md#运行第一条命令) 读原表。遇到 Premium 就加上价格，其他行加 0。

```console
$ hxe -H -E 'default(@__premium,0) + if(@cut eq q(Premium),@price,0) as @__premium; [@cut,@__premium as @running]' docs/data/diamonds.tsv
cut	running
Premium	2880
Ideal	2880
Premium	6480
```

这里每条输入都产生一行，`running` 始终表示截至本行的 Premium 总价。第二行属于 Ideal，所以累计值仍是 2880。
要让第二行不显示，参照[只累计达标行](../cli/recipes.md#只累计达标行)。hxe 不会在文件末尾额外执行一次表达式。
需要为大量不同的键各输出一个最终结果时，可由宿主按键累计，读完整个文件后再输出。
