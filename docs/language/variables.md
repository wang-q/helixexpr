# 列引用和变量

[语言入门](README.md) · [取名与调用速查](../examples/quick.md#名字和函数) · [列引用](#列引用) · [表格输入](#表格输入) · [跨行变量](#跨行变量)

## 名字和作用域

用 `表达式 as @名字` 给结果命名，用 `@名字` 读值。分号隔开依次求值的表达式，最后一项给出结果。
`10 as @x; @x * 2 as @x; @x + 3 as @x; @x` 得 23。每次先计算左边的表达式，再引入新绑定。
同名绑定遮蔽旧绑定，可以改变类型。先前的引用和闭包仍读原值。旧脚本里的 `let x = 3` 改写为 `3 as @x`。

普通名字区分大小写，首字符为 Unicode 字母或下划线，后续还允许数字。
`@价格2`、`@true` 和 `@null` 都引用名字。关键字按完整单词识别，`true_value` 和 `notable` 可以作为 Lambda 参数名。
未绑定的名字报 `UnknownName`。下例用中文名字保存[入门教程](README.md#对每个位置做同一件事)中的起点。

```console
$ hxe -E '180000000 as @起点; [180000000,180000003,180000010] | map(p=>@p-@起点)'
0	3	10
```

下例先读旧价格，再把翻倍后的结果绑定到同一个名字，得到 200。[试算](https://wang-q.github.io/helixexpr/#shadow)

```helixexpr
100 as @price;
@price * 2 as @price;
@price
```

如果在两次绑定之间定义一个函数，它还会记得第一次的值。[试算](https://wang-q.github.io/helixexpr/#closure)

```helixexpr
10 as @x;
(n => @n + @x) as @f;
20 as @x;
[@f(1), @x]
```

结果为 `[11,20]`。箭头右侧是函数体，把匿名函数绑定到变量时把整个 Lambda 括起来。
哪些名字对后续表达式可见，由[绑定规则](../spec/04-bindings.md#引入绑定)决定。

### 绑定与分号

`as` 返回刚绑定的值，后面可以接管道。分号分隔的各项依次计算，最终只返回最后一项。长表达式里，给多次使用的结果起一个名字可以避免反复拆分同一字段。

```console
$ hxe -n name -r John_Smith -E '@name | split("_") as @parts; concat(first(@parts),".",last(@parts))'
John.Smith
$ hxe -n price,qty,discount -r 100,5,0.1 -E '@price * @qty as @subtotal; @subtotal * (1 - @discount)'
450
$ hxe -E '[1,2,3] as @list | len()'
3
```

这里既要保留数组，又要在后面使用总和。把管道的结果命名为 `@total`，最后一起返回，得到 `[[1,2,3],6]`。[试算](https://wang-q.github.io/helixexpr/#bind)

```helixexpr
[1,2,3] as @xs; @xs | sum() as @total;
[@xs, @total]
```

### 名字查找与函数参数

普通名字先查当前可见的最近绑定，再向外查找，最后读取输入。Lambda 的参数会遮蔽外层同名绑定。保留原列时可用列号或事先另取一个名字。

```console
$ hxe -n x -r 100 -E '@x as @base; map([1,2,3],x => @x + @base)'
101	102	103
$ hxe -n price -r 100 -E '@price * 2 as @price; [@price,@1]'
200	100
```

外面的 `@x` 是 100。`map` 内部读到的 `@x` 依次是 1、2、3。最后一个 `@x` 仍然是 100。[试算](https://wang-q.github.io/helixexpr/#scope)

```helixexpr
100 as @x;
[map([1,2,3], x => @x + 10), @x]
```

普通绑定只在本次求值中生效。`if` 分支、`and` 和 `or` 的右侧、Lambda 函数体中的局部绑定不会泄漏到外层。函数如何捕获外层值见[闭包捕获](lambda.md#闭包捕获)。

## 列引用

`@` 引出列、参数和绑定名。命令行中常用单引号包围整条表达式，`@price` 不触发 Shell 的美元符号变量展开。

| 引用 | 含义 |
| --- | --- |
| `@0` | 用制表符连接当前记录的所有字段 |
| `@1`、`@2` | 从 1 开始按当前记录的实际位置取列 |
| `@price` | 按列名查找，重名时取第一列 |
| `@"unit cost"`、`@'unit cost'` | 引号内是名字，可含空格或数字 |
| `@__index`、`@__file` | 当前记录的序号和输入来源 |

```console
$ hxe -n name,age -r John,30 -E '[@1,@age,type(@2),len(@0)]'
John	30	int	7
$ hxe -n price,qty,tax -r 10,5,0.1 -E '@price * @qty as @total; @total * (1 + @tax)'
55.00000000000001
```

税率 0.1 不能用二进制浮点数精确表示。保留计算精度，到显示金额时再用 [fmt 指定两位小数](../functions/fmt.md#格式说明符)。

```console
$ hxe -n price,qty,tax -r 10,5,0.1 -E '@price * @qty * (1 + @tax) as @total; fmt("%(@total:.2)")'
55.00
```

### 表格输入

文件通过 `-H` 或 `--header-hash1` 提供列名，内联输入通过 `-n` 提供。列号和列名读取[转换后的值](evaluation.md#字段什么时候变成值)。要[保留编号开头的零](../cli/recipes.md#保留编号开头的零)，可以从 `@0` 取字段原文。

表头中明确给出的空名字可用 `@""` 或 `@''` 读取。无表头和超出表头的字段只有位置，按空名字查找这些字段报 `UnknownName`。

例如表头为 `price` 和 `unit cost`，原始行是 `010` 和 `3`，中间隔一个制表符。
`@0` 保留原文。宿主把两列解析成整数后，`@1` 得 10，`@"unit cost"` 和
`@'unit cost'` 都得 3。带引号的名字按名字查找，`@'1'` 读名为 `1` 的列。
`@price*2 as @price; @price + @1` 得 30。局部名字遮蔽同名输入，列号始终读取原列。

列号使用十进制数字，只有整行引用 `@0` 可以从 0 开始。`@00`、`@01`、`@001` 和 `fmt("%(@01)")` 均报 `Syntax`。
列号不能紧接名字或单词运算符，`@1abc`、`@1_abc` 和 `@1and true` 都报 `Syntax`。逻辑运算写成 `@1 and true`。
列号超出列数报 `Bounds`，附加值不占列号。表头为 `001` 或 `1abc` 时写 `@"001"` 或 `@"1abc"`。

无表头时可以按列号取值，例如 `@2 * 10 as @total`。`as` 的目标只能是普通名字，写 `as @2` 报 `Syntax`。宿主提供原始行与额外输入的方式见[表格绑定](../host/rows.md#表格输入)。

## 跨行变量

`@__index` 和 `@__file` 是宿主提供的只读名字。hxe 的[逐行输入](../cli/input.md#顺序执行与多文件)从 1 开始编号，换文件继续累计。若表头也有这些名字，用 `@"__file"` 等引号形式明确取列。

每个顶层表达式末尾的 `as @__名字` 都声明一个跨行目标。hxe 创建会话时将这些目标初始化为 `null`。没有声明的 `@__missing` 报 `UnknownName`，即便放在 `default` 的第一个参数里也是如此。

```console
$ hxe -r 10 -r 20 -r 5 -E 'default(@__sum,0) + @1 as @__sum; [@__index,@__sum]'
1	10
2	30
3	35
```

同样可以用 `default(@__n,0)+1 as @__n` 计数，或用 `concat(@__files,@__file,",") as @__files` 逐行记录来源。后者每条记录都追加一次，同一文件名会重复出现。只需要当前位置时直接取 `@__file`。

一次求值可以返回一个值，同时给下一行留下另一个值。参见[逐行累计的过程](evaluation.md#返回值和下一行的初值)和[会话规则](../spec/10-extensions.md#会话)。怎样只对部分记录累计，见[按条件累计](../cli/recipes.md#只累计达标行)。[多文件示例](../cli/input.md#顺序执行与多文件)演示换文件后继续累计，[首行基准](lambda.md#跨行保存闭包)演示跨行保存闭包。Rust 调用方式见[连续求值环境](../host/rows.md#连续求值环境)。
