# 用关联列表表示一行数据

[语言入门](README.md) · [固定键](#按固定键读取字段) · [缺键和重名键](#关联列表) · [汇总多行](#关联列表的映射与归约) · [数组操作](../functions/collections.md)

直接处理当前行的列时，写 `@price * @qty` 就够了。要把整行传给函数，或者给一组订单排序，可以把同一行的字段放进一个值里。这样移动订单时，单价和数量会一起移动。

## 按固定键读取字段

把每个字段写成 `[键,值]`，再把这些数组按原序放进一个数组，称为关联列表。
`[]` 表示没有字段。键写成文本，值可以是空串、`null`、另一个数组或函数。

一条订单的单价是 100、数量是 2。读出这两个键的值，乘积是 200。[试算](https://wang-q.github.io/helixexpr/#order)

```helixexpr
[["price",100], ["qty",2]] as @row;
@row:price * @row:qty
```

`@row:price` 在 `@row` 这个值里查键，`@price` 则按[作用域](variables.md#名字和作用域)查找名字。关联列表的类型仍是 `list`，键里有空格时加引号。

```console
$ hxe -E '[["id","001"],["unit price",3]] as @r; [type(@r),@r:id,@r:"unit price"]'
list	001	3
```

冒号后是固定键，带空格、以数字开头或与保留字同名的键要加引号。按键读取第一个匹配的值。
缺键和键对应的值为 `null` 时都会读到 `null`。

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
如果要取出重名键对应的全部值，参见[取出所有同名项](../examples/grouping.md#取出所有同名项)。

空数组中找不到任何键。键区分大小写，空文本也是有效键。数字键不会自动转成文本。

每次查找都会检查所有项是否均为两个元素的数组，且首元素为文本。
`[["x",1],[2,3]]` 可以照常按下标读取，按键查找则报 `Type`，即使查的是 `"x"`。
对 `null` 取键也报 `Type`。例如 `@r:address:city` 要求第一步得到另一个关联列表。
完整规则见[函数规范](../spec/07-functions.md#关联列表)。

## 关联列表的映射与归约

把订单放在数组里，每次传给 `map` 的就是一整行。下例先算两笔订单各自的金额，再把金额相加。

```console
$ hxe -E '[[["price",100],["qty",2]],[["price",50],["qty",3]]] as @orders; map(@orders,r=>@r:price * @r:qty) as @amounts; [@amounts,sum(@amounts)]'
[200,150]	350
```

`map` 保留每个输入元素的位置。`map([[["x",null]],[]],r=>@r:x)` 得 `[null,null]`。
若元素是数值，按键访问时在键名处报 `Type`。

归约的初值可以是关联列表。下例每一步用累计值构造一个新数组，结果为 `[["n",5]]`。

```console
$ hxe -E 'reduce([[["x",2]],[["x",3]]],[["n",0]],(a,r)=>[["n",@a:n+@r:x]]) | str()'
[["n",5]]
```

若输入为空数组，结果为初值 `[["n",0]]`。

按订单的字段排列原行时，用 [sort_by](../functions/higher-order.md#稳定排序)。
写到 TSV 时，hxe 默认[把每对键值写成一列](../cli/output.md#输出文本和各模式)。要写入一列，可以先用 `str` 转为文本。
在 Rust 侧按同样的顺序[构造嵌套数组](../host/README.md#传入关联列表)就能保留重名键。
