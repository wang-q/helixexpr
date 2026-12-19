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

网页默认求值一次。如果数据来自表格，可以在[首行基准](https://wang-q.github.io/helixexpr/#row-baseline)中用 `// rows:` 逐行试算。
在终端运行时，用 hxe 指定[输入文件和表头](cli/input.md#表头和分隔符)，再按希望保留的列选择[输出模式](CLI.md#输出模式)。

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

要把整个数组写进一列，用 `str([1,2])` [转成文本](expr/text.md#把值转成文本)。空数组、嵌套数组和匿名函数的显示方式见 [hxe 输出规则](cli/output.md#输出文本和各模式)。

## 按任务查阅

| 章节 | 从这里开始 |
| --- | --- |
| [字面量与类型](expr/literals.md) | 区分 `null`、空文本、空字段和 `NaN`，构造数组和[关联列表](expr/collections.md#关联列表) |
| [列引用和变量](expr/variables.md) | 用 `@1`、`@price` 取列，用 `as @total` 绑定中间值，用 `@__sum` 跨行累计 |
| [运算符](expr/operators.md) | 比较数字和文本，检查乘方、负号和逻辑非的优先级 |
| [通用函数与数值](expr/functions.md) | 按用途查函数签名，处理数值精度、类型转换、缺省值和标准环境 |
| [文本、正则与日期](expr/text.md) | 截取或替换文本、提取匹配项、编解码、转换时间 |
| [数组与高阶函数](expr/collections.md) | 按下标或键取值，筛选、映射、排序和归约 |
| [字符串格式化](expr/fmt.md) | 用 `fmt` 组合列值，控制对齐、补零和小数位数 |
| [表达式语法](expr/syntax.md) | 组合调用、管道、匿名函数和闭包，了解[递归](expr/syntax.md#用匿名函数递归)和资源限制，定位错误 |
| [Rosetta Code](expr/rosetta.md) | 用完整程序计算词频、生成数列和筛选素数 |

需要判断一种写法是否合法、表达式怎样分组或在哪一步报错时，查[文法](spec/02-grammar.md)和[错误阶段](spec/08-errors.md#失败阶段)。
在 Rust 中提供输入、注册函数或管理会话，见[宿主接入](HOST.md)。
[从 TVA 迁移](MIGRATION.md#改写表达式)时，先核对参数引用、管道和文本连接。还可以用同一张价格表[对照七种语言](COMPARISON.md)。
