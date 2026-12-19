# HelixExpr 语言手册

[文档目录](README.md) · [按任务查阅](#按任务查阅) · [在线示例](EXAMPLES.md) · [单行速查](QUICK.md) · [语言规范](SPEC.md)

HelixExpr 用一条表达式把输入数据转换成一个值。

## 第一条表达式

一段区间从 180000000 开始。要算出三个位置离起点有多远，可以从每个位置减去起点。打开[在线演示](https://wang-q.github.io/helixexpr/)，输入下面的表达式。

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions | map(p => @p - @start)
```

按 Ctrl+Enter 或 Command+Enter 运行，得到 `[0, 3, 10]`。前两行用 `as` 给值命名，分号隔开各步。
最后一行用 `|` 把数组交给 `map`。箭头左侧的 `p` 声明参数，右侧的 `@p` 依次读取每个位置。
`@start` 在函数外定义，三个位置共用这个起点。

只保留距离至少为 3 的位置时，把最后一行换成下面这一行。结果为 `[3, 10]`。

```text
@positions | map(p => @p - @start) | filter(d => @d >= 3)
```

## 快速示例

在[浏览器](https://wang-q.github.io/helixexpr/)中只输入表达式。要从终端运行，先按 [hxe 手册](CLI.md#运行第一条命令)构建命令。下文的 `$` 表示 Shell 提示符，制表符分隔输出列。

```console
$ hxe -E '42 + 3.14'
45.14
$ hxe -E '"hello" | upper()'
HELLO
$ hxe -E 'map([1,2,3,4,5], x => @x * @x)'
1	4	9	16	25
```

最后一条命令产生一个数组。浏览器中可以[逐项平方](https://wang-q.github.io/helixexpr/#squares)，看到完整数组。hxe 把顶层数组的每一项写到单独一列。

要把整个数组写进一列，用 `str([1,2])`。`str`、`print` 和 hxe 都把[匿名函数](expr/syntax.md#匿名函数值)显示为 `<lambda>`，即使函数保存在数组里也不会调用它。要把函数写进一段文本，先用 `str` 显式转换。

## 按任务查阅

| 章节 | 从这里开始 |
| --- | --- |
| [字面量与类型](expr/literals.md) | 区分 `null`、空文本、空字段和 `NaN`，构造数组和[关联列表](expr/functions.md#关联列表) |
| [列引用和变量](expr/variables.md) | 用 `@1`、`@price` 取列，用 `as @total` 绑定中间值，用 `@__sum` 跨行累计 |
| [运算符](expr/operators.md) | 比较数字和文本，检查乘方、负号和逻辑非的优先级 |
| [函数](expr/functions.md) | 查参数、返回值、下标、数值精度、正则和时间处理 |
| [字符串格式化](expr/fmt.md) | 用 `fmt` 组合列值，控制对齐、补零和小数位数 |
| [表达式语法](expr/syntax.md) | 组合调用、管道、匿名函数和闭包，了解[递归](expr/syntax.md#用匿名函数递归)和资源限制，定位错误 |
| [Rosetta Code](expr/rosetta.md) | 用完整程序计算词频、生成数列和筛选素数 |

需要判断一种写法是否合法、表达式怎样分组或在哪一步报错时，查[文法](spec/02-grammar.md)和[错误阶段](spec/08-errors.md#失败阶段)。
在 Rust 中提供输入、注册函数或管理会话，见[宿主接入](HOST.md)。还可以用同一张价格表[对照七种语言](COMPARISON.md)。

## 输出模式

内联输入 `-n price,qty -r 12,3` 声明两列，给出一行。下表的输入相同，输出列之间用制表符分隔。

| 模式 | 命令 | 输出 |
| --- | --- | --- |
| eval | `hxe -n price,qty -r 12,3 -E '@price * @qty'` | 金额 36 |
| extend | `hxe -n price,qty -r 12,3 -aE '@price * @qty as @total'` | 单价、数量、金额三列 |
| mutate | `hxe -n price,qty -r 12,3 -uE '@price * 2 as @price'` | 新单价 24 和原数量 3 |
| skip-null | `hxe -n price,qty -r 12,3 -sE 'if(@qty > 5,@price,null)'` | 结果为 `null`，跳过此行 |
| filter | `hxe -n price,qty -r 12,3 -fE '@qty > 2'` | 保留原行 |

使用文件时，`-H` 从每个文件读列名，按名字取列时会跟随列的位置变化。读取管道要写 `stdin`。不提供数据源时只计算一次。完整表格、各模式输出和多文件处理见 [hxe 命令行手册](CLI.md#用同一张表比较五种模式)。
原生选列、过滤和表连接也可交给 TVA，见[项目分工](PROJECTS.md)。

## 从 tva 迁移

| tva | helixexpr |
| --- | --- |
| `@price * @qty as @total; @total` | 宿主提供输入时写法相同 |
| `map([1,2], x => x * 2)` | `map([1,2], x => @x * 2)` |
| `1 ++ 2 + 3` | `concat(1,2 + 3)` 保留文本结果 `"15"` |
| `nth([10,20],1)` | 写法相同，越界返回 `null` |
| `range(4) \| join(_, ", ")` | `range(4) \| join(", ")`，管道把左值放在首位 |
| `fmt("%(@name)")` | 字面量模板写法相同，也可写 `fmt("%()",@name)` |
| `@1`、`@0`、`@__file` | 宿主用 `bind_row` 提供列、整行和文件名，网页里用 `as` 或关联列表提供样例值 |

网页默认求值一次。逐行演示可用[首行基准](https://wang-q.github.io/helixexpr/#row-baseline)中的 `// rows:` 指令。文件处理、表头和输出模式由 hxe 提供，命令外侧的 Shell 引号不属于表达式。旧命令的写法见[命令迁移表](MIGRATION.md#tva-的迁移范围)，其余语义变化见[已确认的迁移决定](MIGRATION.md#已确认)。
