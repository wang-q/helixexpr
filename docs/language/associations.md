# 用关联列表表示一行数据

[语言入门](README.md) · [固定键](#按固定键读取字段) · [缺键和重名键](#关联列表) · [嵌套字段](#读取可缺省的嵌套字段) · [汇总多行](#关联列表的映射与归约) · [数组操作](../functions/collections.md)

只计算当前订单的金额，写 `@price * @qty` 就够了。要把多笔订单放进数组，按金额排序后还能取回每笔的原价和数量，可以把同一笔订单的字段放在一起。

## 按固定键读取字段

把每个字段写成 `[键,值]`，用文本做键，再把这些字段按顺序放进一个数组，称为关联列表。
一笔订单的单价是 100、数量是 2。读出这两个键的值，乘积是 200。[试算](https://wang-q.github.io/helixexpr/#order)

```helixexpr
[["price",100], ["qty",2]] as @row;
@row:price * @row:qty
```

把两个字段交换位置，金额仍是 200。`@row:price` 在 `@row` 里找键 `"price"`，`@price` 则按[作用域](variables.md#名字和作用域)查找名字。
键里有空格时，用引号把完整的键括起来。

```console
$ hxe -E '[["id","001"],["unit price",3]] as @r; [type(@r),@r:id,@r:"unit price"]'
list	001	3
```

如果输出顺序由另一个数组指定，键名要到运行时才知道。把每个键交给 `lookup`，就能按指定顺序取回数量和单价。

```console
$ hxe -E '[["price",100],["qty",2]] as @row; ["qty","price"] | map(k=>lookup(@row,@k))'
2	100
```

## 关联列表

`lookup` 取到 `null`，怎样知道表里有没有这个键？用 `assoc` 取整对。下面的 `"x"` 出现两次，第一对的值恰好为 `null`。键 `"y"` 则完全缺失。[试算](https://wang-q.github.io/helixexpr/#association-list)

```helixexpr
[["id","001"], ["x",null], ["x",2]] as @r;
"x" as @key;
[@r:id, lookup(@r,@key), assoc(@r,@key), assoc(@r,"y")]
```

结果是 `["001",null,["x",null],null]`。第三项里仍能看到键 `"x"`，第四项没有对应的一对。
如果只有缺键时才需要填入 `"missing"`，就检查 `assoc` 的结果。

```console
$ hxe -E 'map([[["x",null]],[]],r=>if(is_null(assoc(@r,"x")),"missing",@r:x))'
null	missing
```

用 `zip` 把列名和值配成对时，重名项仍在原位置。第一条命令里按键只能取到第一个 `"x"` 的值，用 `item(@r,1)` 能取出第二对。第二条命令把查值和查整对的结果放在一起。

```console
$ hxe -E 'zip(["x","x","y"],[1,2,null]) as @r; "x" as @key; [@r:x,lookup(@r,@key),item(@r,1)]'
1	1	["x",2]
$ hxe -E '[["y",null]] as @r; [@r:y,@r:z,assoc(@r,"y"),assoc(@r,"z")]'
null	null	["y",null]	null
```

要拿到所有重名项，可以[按键筛选整个数组](../examples/grouping.md#取出所有同名项)。如果明明有 `"x"` 却报 `Type`，也要检查其他项。
比如 `[["x",1],[2,3]]:x` 的第二对用了数字键。哪些数组可以按键读取，见[关联列表的查找规则](../spec/values.md#关联列表)。

### 读取可缺省的嵌套字段

如果订单有送货地址，可以写 `@r:address:city`。没有地址的订单在第一步得到 `null`，继续查 `city` 就会报 `Type`。
先把地址保存为 `@addr`，只在有地址时查找城市。

```console
$ hxe -E 'map([[["address",[["city","Paris"]]]],[]],r=>if(is_null(@r:address as @addr),null,@addr:city))'
Paris	null
```

这里把 `as @addr` 写在条件里，所以后面的分支可以读它。把绑定写进[分支内部](variables.md#两个分支共用一个结果)，作用范围就会不同。如果还要区分缺键与空地址，沿用上面的 `assoc` 写法。

## 关联列表的映射与归约

把订单放在数组里，每次传给 `map` 的就是一整笔订单。下例先算两笔订单各自的金额，再把金额相加。

```console
$ hxe -E '[[["price",100],["qty",2]],[["price",50],["qty",3]]] as @orders; map(@orders,r=>@r:price * @r:qty) as @amounts; [@amounts,sum(@amounts)]'
[200,150]	350
```

要按金额从小到大列出订单，把同一个乘法交给 [sort_by](../functions/higher-order.md#稳定排序)。这里用 `zip` 给每行配上相同的列名。
金额 150 的订单排在金额 200 的前面，单价和数量仍然配在一起。

```console
$ hxe -E 'map([[100,2],[50,3]],v=>zip(["price","qty"],@v)) as @orders; sort_by(@orders,r=>@r:price*@r:qty)'
[["price",50],["qty",3]]	[["price",100],["qty",2]]
```

如果汇总结果本身也要带键，可以用 [reduce](../functions/higher-order.md#reduce)。以下从 `[["n",0]]` 开始，先加 2，再加 3。输入为空数组时，直接得到初值。

```console
$ hxe -E 'reduce([[["x",2]],[["x",3]]],[["n",0]],(a,r)=>[["n",@a:n+@r:x]]) | str()'
[["n",5]]
```

写到 TSV 时，hxe 默认[把最外层的每一项写成一列](../cli/output.md#输出文本和各模式)。要写入一列，可以像最后一条命令那样用 `str`。
在 Rust 侧按同样的顺序[构造嵌套数组](../host/README.md#传入关联列表)就能保留重名键。
