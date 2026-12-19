# HelixExpr 语言入门

[文档目录](../README.md) · [按任务查阅](#按任务查阅) · [求值过程](evaluation.md) · [函数索引](../functions/README.md) · [单行速查](../examples/quick.md) · [在线示例](../examples/README.md)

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

如果位置来自文件，每行一个，就让宿主逐行调用表达式。在网页中用首行的 `// rows:` [模拟三行输入](../examples/playground.md#模拟逐行输入)。
每次运行到 `@value` 时，它只代表当前行的数。[试算](https://wang-q.github.io/helixexpr/#distance-rows)

```helixexpr
// rows: 180000000 180000003 180000010
@value - 180000000 as @distance;
if(@distance >= 3, @distance, null)
```

网页收集了三次求值的结果 `[null, 3, 10]`。第一行不满足条件，`if` 返回空值 `null`，它仍占一个位置。
首行注释由网页解释。在终端里，按 [hxe 入门](../cli/README.md#运行第一条命令)构建命令，用三个 `-r` 提供同样的数据，用 `-s` 跳过空结果。

```console
$ hxe -n value -r 180000000 -r 180000003 -r 180000010 -sE '@value - 180000000 as @distance; if(@distance >= 3, @distance, null)'
3
10
```

把命令中的 `-sE` 换成 `-E` 就能看到第一行的 `null`。要保留满足条件的原始位置，改用 [filter 模式](../cli/README.md#filter-保留原行)。

## 按任务查阅

第 4 步得到两个距离，第 6 步却得到三个值。要弄清其中的差别，可以接着读[一条表达式怎样处理一组数据](evaluation.md)。

| 想完成的事 | 从哪里开始 |
| --- | --- |
| 保留编号 `001`，计算金额 | [判断类型](values.md)与[转换数字](values.md#类型转换) |
| 读取同名列，算相邻两行的差 | [列引用和变量](variables.md)与[跨行计算](variables.md#跨行变量) |
| 按成绩筛选，跳过无效数据 | [运算符和条件](operators.md)与[备用值](operators.md#逻辑和控制) |
| 拆分文本，同时输出总和和明细 | [函数调用与管道](calls.md)，[复用中间结果](calls.md#表达式组合) |
| 算每行相对第一行的变化 | [匿名函数与闭包](lambda.md)，[保存基准](lambda.md#跨行保存闭包) |
| 按键取值，给订单排序 | [关联列表](associations.md)与[多行汇总](associations.md#关联列表的映射与归约) |

查函数的参数和用法，见[函数索引](../functions/README.md#按用途查函数)。查完整规则，可以直接看[类型表](../spec/values.md#值的集合)、[优先级表](../spec/syntax.md#分组规则)、[名字查找顺序](../spec/evaluation.md#名字空间)或[规范目录](../spec/README.md#规范目录)。
要在文件上试一试，查[表格处理实例](../cli/recipes.md)。运行失败时可以[按错误名查找](../TROUBLESHOOTING.md#按错误名查找)。旧脚本的改写见[迁移指南](../MIGRATION.md#改写表达式)。
