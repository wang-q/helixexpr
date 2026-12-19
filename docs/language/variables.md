# 按列取值和跨行计算

[语言入门](README.md) · [取列](#列引用) · [同名变量](#名字和作用域) · [函数参数](#名字查找与函数参数) · [跨行变量](#跨行变量)

同一段脚本里，`@price` 可能指输入列，也可能指前面算出的新价格。
要同时保留原价、折后单价和总额，给每一步取不同的名字会更容易核对。

## 列引用

用 `-n` 给列取名，`-r` 提供一行数据。第一条命令里，`@1` 取到 `John`，`@age` 和 `@2` 都读第二列。
`@0` 包含整行，两个字段之间还有一个制表符，所以总长度为 7。

```console
$ hxe -n name,age -r John,30 -E '[@1,@age,type(@2),len(@0)]'
John	30	int	7
$ hxe -n price,qty,tax -r 10,5,0.1 -E '@price * @qty as @total; @total * (1 + @tax)'
55.00000000000001
```

第二条命令先算总价，再计税。税率 0.1 无法用二进制浮点数精确表示。要在票据上显示两位小数，可以保留计算结果，到最后一步才[格式化金额](../functions/fmt.md#格式说明符)。

```console
$ hxe -n price,qty,tax -r 10,5,0.1 -E '@price * @qty * (1 + @tax) as @total; fmt("%(@total:.2)")'
55.00
```

### 表格输入

列的次序会变时可以按列名读。表头里有两个 `price` 时，`@price` 读最左边那个，另一个可以按位置读。
列名本身是 `01` 时要加引号，`@"01"` 按名字找，`@1` 按位置找。

```console
$ hxe -n price,price,01 -r 10,30,7 -E '[@price,@2,@"01",@1]'
10	30	7	10
```

含空格的列名也可以写成 `@"unit cost"`。位置和名字读到的都是[转换后的值](evaluation.md#字段什么时候变成值)。
文件里怎样指定表头见[表头选项](../cli/input.md#表头和分隔符)，列号写法和查找顺序分别见[名字和引用](../spec/syntax.md#名字和引用)与[名字空间](../spec/evaluation.md#名字空间)。

## 名字和作用域

`as @名字` 保存刚算出的值，此后用 `@名字` 读取。名字可以用中文。这里把[入门教程](README.md#对每个位置做同一件事)中的 `@start` 改成 `@起点`。

```console
$ hxe -E '180000000 as @起点; [180000000,180000003,180000010] | map(p=>@p-@起点)'
0	3	10
```

如果只关心新价格，可以沿用原名。第二行先用 100 算出 200，再把 200 取名为 `price`。最后一行读到 200。
此处新绑定遮蔽了旧绑定。[试算](https://wang-q.github.io/helixexpr/#shadow)

```helixexpr
100 as @price;
@price * 2 as @price;
@price
```

如果在两次绑定之间定义函数，调用时会用哪个值？下面的 `@f` 记住了 10，所以 `@f(1)` 得 11。最后一行单独读 `@x`，已经是 20。[试算](https://wang-q.github.io/helixexpr/#closure)

```helixexpr
10 as @x;
(n => @n + @x) as @f;
20 as @x;
[@f(1), @x]
```

把 `20 as @x` 移到定义 `@f` 的前一行，再运行就会得到 `[21,20]`。要让调用者每次指定新的值，可以[把它改成参数](lambda.md#闭包捕获)。

### 绑定与分号

用分号隔开各步。要反复使用一个结果，先用 `as` 取名。拆一次姓名，就能分别取首尾两段。算出小计后，可以在下一步应用折扣。

```console
$ hxe -n name -r John_Smith -E '@name | split("_") as @parts; concat(first(@parts),".",last(@parts))'
John.Smith
$ hxe -n price,qty,discount -r 100,5,0.1 -E '@price * @qty as @subtotal; @subtotal * (1 - @discount)'
450
$ hxe -E '[1,2,3] as @list | len()'
3
```

第三条命令里，`as @list` 把刚保存的数组继续交给了 `len`。要同时看输入与计算结果，可以把它们放进最后一个数组。
下面返回 `[[1,2,3],6]`。[试算](https://wang-q.github.io/helixexpr/#bind)

```helixexpr
[1,2,3] as @xs; @xs | sum() as @total;
[@xs, @total]
```

### 两个分支共用一个结果

购买两件及以上打九折。把 `as @unit` 写在整个 `if` 后面，后续计算就能用同一个名字读到折后单价。最后并排输出原价、折后单价和总额。

```console
$ hxe -n price,qty -r 100,2 -r 100,1 -E 'if(@qty>=2,@price*0.9,@price) as @unit; [@price,@unit,@unit*@qty]'
100	90	180
100	100	100
```

如果把第一步写成 `if(@qty>=2,@price*0.9 as @unit,@price as @unit)`，两个 `@unit` 各自只在分支内可见。
退出 `if` 后再读 `@unit` 就会报 `UnknownName`。不同位置的绑定能用到哪里，见[引入绑定](../spec/evaluation.md#引入绑定)。

### 名字查找与函数参数

外层的 `@x` 是 100。进入传给 `map` 的匿名函数，`@x` 依次是 1、2、3。离开函数体，`@x` 又是 100。
运行后应看到 `[[11,12,13],100]`。[试算](https://wang-q.github.io/helixexpr/#scope)

```helixexpr
100 as @x;
[map([1,2,3], x => @x + 10), @x]
```

如果函数体内既需要参数又需要同名列，可以先把列值另存为 `@base`。列位置固定时，也能用列号找回原值。

```console
$ hxe -n x -r 100 -E '@x as @base; map([1,2,3],x => @x + @base)'
101	102	103
$ hxe -n price -r 100 -E '@price * 2 as @price; [@price,@1]'
200	100
```

## 跨行变量

普通变量只在当前行生效。要在 hxe 中累计第一列的和，用 `as @__sum` 给累加这一步的完整结果取名。
首行还没有累计值，`default(@__sum,0)` 让它从 0 开始。`@__index` 是从 1 开始的记录序号。

```console
$ hxe -r 10 -r 20 -r 5 -E 'default(@__sum,0) + @1 as @__sum; [@__index,@__sum]'
1	10
2	30
3	35
```

要算相邻两行的差，保存的是上一行的原值。先算差值，再更新 `@__prev`，最后返回本行的 `@diff`。

```console
$ hxe -r 10 -r 0 -r 5 -E 'if(is_null(@__prev),null,@1-@__prev) as @diff; @1 as @__prev; @diff'
null
-10
5
```

第一行没有前一项，返回 `null`。第二行的 0 是有效数据，所以第三行仍能算出 `5 - 0`。
这里用 `is_null` 检查有没有前值，直接用 `if(@__prev,...)` 会把 0 也当作假。

hxe 通过最外层的 `as @__prev` 找到需要跨行保留的名字。删去这一步，单独读取 `@__prev` 会报 `UnknownName`。
换文件后如何继续计数、读取 `@__file`，见[多文件输入](../cli/input.md#顺序执行与多文件)。
要跟踪跳过输出或失败后留下的值，见[返回值和下一行的初值](evaluation.md#返回值和下一行的初值)与[会话规则](../spec/evaluation.md#会话)。Rust 程序可以在[连续求值环境](../host/rows.md#连续求值环境)中设置初值和重置状态。
