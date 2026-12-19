# HelixExpr 语言入门

[文档目录](README.md) · [按任务查阅](#按任务查阅) · [函数索引](expr/functions.md) · [单行速查](QUICK.md) · [在线示例](EXAMPLES.md)

一段区间从 180000000 开始。手里有三个位置，想知道它们离起点多远，并只留下距离至少为 3 的结果。
每一步都可以单独运行。点“试算”会在浏览器里打开这一段代码。修改后按 Ctrl+Enter 或 Command+Enter 重新计算。

## 第一条表达式

先算一个位置。用位置减去起点。[试算](https://wang-q.github.io/helixexpr/#offset)

```helixexpr
180000003 - 180000000
```

结果是整数 `3`。最后一个表达式的值就是整个程序的结果，不需要写 `return` 或 `print`。

## 给起点取名

算两个位置时，可以让它们共用一个起点。`as @start` 把刚算出的值取名为 `start`，后面写 `@start` 就能读到它。[试算](https://wang-q.github.io/helixexpr/#named-start)

```helixexpr
180000000 as @start;
[180000003 - @start, 180000010 - @start]
```

方括号把两个结果放进一个数组，得到 `[3, 10]`。分号隔开前后两步，最后不加分号。
把第一行的起点改成 `179999999`，再运行一次，两个距离就都增加了 1。

## 对每个位置做同一件事

现在把起点也放进位置列表。位置再多，也只写一次减法。[试算](https://wang-q.github.io/helixexpr/#map-positions)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

`map` 把数组里的位置依次交给 `p => @p - @start`。这是一段匿名函数，箭头左侧用 `p` 声明参数，右侧用 `@p` 读当前的位置。
第一次 `@p` 等于起点，距离是 0。三次计算共用同一个 `@start`，结果按输入顺序排成 `[0, 3, 10]`。

## 只留下达标的距离

把上一步的数组交给 `filter`。竖线 `|` 把左边的结果传到右边调用的第一个参数位置。
所以 `@positions | map(p => @p - @start)` 和刚才最后一行的意思相同。[试算](https://wang-q.github.io/helixexpr/#keep-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
```

这里 `@d` 已经是距离。`filter` 保留条件为真的项，得到 `[3, 10]`。把 `>=` 改成 `>`，等于 3 的项也会被去掉，剩下 `[10]`。

## 组合成一段文本

要在标签上显示这些距离，可以在末尾再接一步 `join`，指定用什么文本隔开相邻的值。[试算](https://wang-q.github.io/helixexpr/#label-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
  | join(", ")
```

结果是文本 `"3, 10"`。试着把门槛从 3 提到 11。没有一项满足条件，`filter` 产生空数组 `[]`，`join` 把它变成空文本 `""`。
想看中间结果时，删去最后一行再运行即可。

## 每次只读一个位置

如果位置来自文件，每行一个，就让宿主逐行调用表达式。在网页中用首行的 `// rows:` [模拟三行输入](EXAMPLES.md#模拟逐行输入)。
每次运行到 `@value` 时，它只代表当前行的数。[试算](https://wang-q.github.io/helixexpr/#distance-rows)

```helixexpr
// rows: 180000000 180000003 180000010
@value - 180000000 as @distance;
if(@distance >= 3, @distance, null)
```

网页收集了三次求值的结果 `[null, 3, 10]`。第一行不满足条件，`if` 返回空值 `null`，它仍占一个位置。
首行注释由网页解释。在终端里，按 [hxe 入门](CLI.md#运行第一条命令)构建命令，用三个 `-r` 提供同样的数据，用 `-s` 跳过空结果。

```console
$ hxe -n value -r 180000000 -r 180000003 -r 180000010 -sE '@value - 180000000 as @distance; if(@distance >= 3, @distance, null)'
3
10
```

把命令中的 `-sE` 换成 `-E` 就能看到第一行的 `null`。要保留满足条件的原始位置，改用 [filter 模式](CLI.md#filter-保留原行)。

## 按任务查阅

| 接下来想做什么 | 手册 |
| --- | --- |
| 读懂一条表达式 | [值和类型](expr/literals.md)、[名字和列](expr/variables.md)、[运算符与优先级](expr/operators.md) |
| 写多步脚本或自己的函数 | [函数调用、管道和注释](expr/syntax.md)、[匿名函数、闭包与递归](expr/lambda.md) |
| 找一个函数，或确认它接受几个参数 | [函数索引](expr/functions.md)、[按名字查签名](expr/functions.md#内置函数) |
| 转换和汇总数值 | [数值与统计](expr/numbers.md)、[判断类型](expr/literals.md#类型判断)、[选择备用值](expr/operators.md#逻辑和控制) |
| 处理文本和时间 | [文本、正则与编码](expr/text.md)、[日期时间与 UTC](expr/datetime.md)、[字符串格式化](expr/fmt.md) |
| 操作数组和键值对 | [数组与关联列表](expr/collections.md)、[映射、筛选、排序和归约](expr/higher-order.md) |
| 把计算用到真实数据上 | [表格处理实例](cli/recipes.md)、[输出模式](CLI.md#输出模式)、[在 Rust 中传入数据](HOST.md) |

遇到报错可以[按错误名查找](TROUBLESHOOTING.md#按错误名查找)。想练习组合多步计算，可以继续做[九道编程题](expr/rosetta.md)，也可以查[语言规范](SPEC.md)核对边界行为。
[从 TVA 迁移](MIGRATION.md#改写表达式)时请核对参数引用、管道和文本连接。
