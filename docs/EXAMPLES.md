# HelixExpr 在线示例

[文档目录](README.md) · [语言入门](LANGUAGE.md) · [单行速查](QUICK.md) · [快速示例](#快速示例) · [模拟逐行输入](#模拟逐行输入)

下面的链接直达[示例索引](#按任务选示例)。左栏打开讲解和完整源码，右栏在浏览器中运行同一段程序。

[入门练习](#入门练习) · [值和类型](#值和类型) · [名字和函数](#名字和函数) · [运算符和条件](#运算符和条件) · [调用和管道](#调用和管道)

[数值与统计](#数值与统计) · [文本与时间](#文本与时间) · [格式化](#格式化) · [数组和排序](#数组和排序) · [表格与环境](#表格与环境) · [Rosetta Code](#rosetta-code)

## 快速示例

在[网页](https://wang-q.github.io/helixexpr/)里只输入单引号中的表达式，点击 Run 或按 Ctrl+Enter、Command+Enter。Reset 恢复选中的示例。
地址栏中的链接会打开原例。要保留自己的改动，请另存代码。

下面依次试算一个数、一段文本和一个数组。网页的 Result 区显示类型和值，例如第二个结果为 `Text` 和 `"HELLO"`。
在终端运行时，先[构建 hxe](CLI.md#运行第一条命令)。下面的 `$` 是 Shell 提示符。

```console
$ hxe -E '42 + 3.14'
45.14
$ hxe -E '"hello" | upper()'
HELLO
$ hxe -E 'map([1,2,3,4,5], x => @x * @x)'
1	4	9	16	25
```

最后一条命令产生一个数组。网页中[逐项平方](https://wang-q.github.io/helixexpr/#squares)可以看到完整数组，hxe 把最外层的每一项写到单独一列。
需要一列时可以用 [`str`](expr/text.md#把值转成文本) 保留括号，或用 [`join`](expr/collections.md#用分隔符拼接) 自选分隔符。

`print` 和 `eprint` 写出的内容在网页的 Output 区按顺序显示，Result 区仍显示表达式的返回值。可以[同时试两个通道](https://wang-q.github.io/helixexpr/#output-channels)。
遇到错误，点击行列号选中出错的源码，再[按错误名查找](TROUBLESHOOTING.md#按错误名查找)。

## 模拟逐行输入

普通表达式在网页中只执行一次。要逐行试算，把 `// rows:` 写在源码开头，后面每个值代表一条单列记录。
试着把第一项 `001` 改成 `A01`，观察前两列怎样变化。[试算](https://wang-q.github.io/helixexpr/#demo-rows)

```helixexpr
// rows: 001 10
[@0,@1,@value,@__index,@__file]
```

第一行返回 `["001", 1, 1, 1, "demo"]`。`@0` 保留原文，`@1` 和 `@value` 都读取推断类型后的值。
`@__index` 从 1 开始，`@__file` 固定为 `"demo"`。网页把每行的结果收进一个数组，包含返回 `null` 的行。
[跨行变量](expr/variables.md#跨行变量)在同一次运行中保留，重新运行时从头开始。

- 首行按空白拆分，连续空白不会产生空字段。最多提供 1000 条记录。需要多个字段、空字段或自定义表头时，用 [hxe 的 `-r` 和 `-n`](cli/input.md#选择数据源)。
- `// rows:` 由演示器读取。在 hxe 和普通 Rust 程序中它只是一行注释。[入门教程的最后一步](LANGUAGE.md#每次只读一个位置)展示同一段计算怎样从网页搬到终端。
- 网页在本机运行 WebAssembly，无法读取本机文件和进程变量。[标准环境](expr/functions.md#时钟版本和进程信息)中的 `env`、`cwd` 返回 `null`。
  除了求值器的[资源限制](spec/09-limits.md)，网页还会停止运行超过 3 秒的计算。

## 按任务选示例

初次使用时，按顺序试前六个练习。想直接核对一条表达式的类型和结果，查[单行速查](QUICK.md)。

### 入门练习

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [用一个位置减去起点](LANGUAGE.md#第一条表达式) | [Single offset](https://wang-q.github.io/helixexpr/#offset) |
| [给起点取名，计算两个距离](LANGUAGE.md#给起点取名) | [Name the start](https://wang-q.github.io/helixexpr/#named-start) |
| [对每个位置做同一件事](LANGUAGE.md#对每个位置做同一件事) | [Map positions](https://wang-q.github.io/helixexpr/#map-positions) |
| [筛出距离至少为 3 的项](LANGUAGE.md#只留下达标的距离) | [Keep distances](https://wang-q.github.io/helixexpr/#keep-distances) |
| [把结果拼成标签](LANGUAGE.md#组合成一段文本) | [Label distances](https://wang-q.github.io/helixexpr/#label-distances) |
| [换成每次读一个位置](LANGUAGE.md#每次只读一个位置) | [One position per row](https://wang-q.github.io/helixexpr/#distance-rows) |

### 值和类型

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [把不同类型的值放在一起](expr/literals.md#字面量写法) | [Mixed values](https://wang-q.github.io/helixexpr/#types) |
| [保留原文里的双引号](expr/literals.md#文本和转义) | [Raw strings](https://wang-q.github.io/helixexpr/#quotes) |
| [区分空文本、空数组和空值](expr/literals.md#空值和空字段) | [Empty fields](https://wang-q.github.io/helixexpr/#empty) |
| [按键读取单价和数量](expr/literals.md#值和字段) | [Order total](https://wang-q.github.io/helixexpr/#order) |
| [区分没有这个键和键的值为空](expr/collections.md#关联列表) | [Find a key](https://wang-q.github.io/helixexpr/#association-list) |

### 名字和函数

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [再次绑定同一个名字](expr/variables.md#名字和作用域) | [Shadow a name](https://wang-q.github.io/helixexpr/#shadow) |
| [在函数内外使用同名变量](expr/variables.md#名字查找与函数参数) | [Parameter scope](https://wang-q.github.io/helixexpr/#scope) |
| [从函数体读取外面的偏移量](expr/lambda.md#闭包捕获) | [Capture a variable](https://wang-q.github.io/helixexpr/#capture) |
| [先定义函数，再改变同名绑定](expr/variables.md#名字和作用域) | [Capture before shadowing](https://wang-q.github.io/helixexpr/#closure) |
| [给匿名函数取名并调用两次](expr/lambda.md#lambda-参数) | [Call a bound lambda](https://wang-q.github.io/helixexpr/#lambda) |
| [从一个函数返回不同的闭包](expr/lambda.md#闭包捕获) | [Return a closure](https://wang-q.github.io/helixexpr/#return-closure) |
| [用递归倒数到零，观察深度上限](expr/lambda.md#用匿名函数递归) | [Recursive countdown](https://wang-q.github.io/helixexpr/#countdown) |

### 运算符和条件

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [检查负号和乘方怎样分组](expr/operators.md#算术运算) | [Power and signs](https://wang-q.github.io/helixexpr/#power) |
| [按文本和按数值比较 10 和 2](expr/operators.md#比较运算) | [Text and numbers](https://wang-q.github.io/helixexpr/#compare) |
| [用短路跳过除法](expr/operators.md#逻辑运算) | [Short circuit](https://wang-q.github.io/helixexpr/#short) |
| [根据分数标注是否及格](expr/operators.md#逻辑和控制) | [Pass or fail](https://wang-q.github.io/helixexpr/#grades) |

### 调用和管道

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [用三种方式调用同一个函数](expr/syntax.md#函数调用) | [Three call styles](https://wang-q.github.io/helixexpr/#calls) |
| [保留管道的中间结果](expr/variables.md#绑定与分号) | [Bind in a pipeline](https://wang-q.github.io/helixexpr/#bind) |
| [筛选、翻倍，再用逗号拼接](expr/syntax.md#表达式组合) | [Filter and map](https://wang-q.github.io/helixexpr/#pipeline) |

### 数值与统计

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [指定角度或弧度](expr/numbers.md#三角函数) | [Angles and roots](https://wang-q.github.io/helixexpr/#roots) |
| [一次计算个数、总和、均值和极值](expr/numbers.md#数值与缺省值) | [Numeric summary](https://wang-q.github.io/helixexpr/#stats) |

### 文本与时间

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [清理首尾空白并统一大小写](expr/text.md#trimupper-和-lower) | [Clean a name](https://wang-q.github.io/helixexpr/#tidy) |
| [拆开文本、倒序、重新拼接](expr/text.md#split) | [Split and join](https://wang-q.github.io/helixexpr/#parts) |
| [从文件名提取带前导零的编号](expr/text.md#正则表达式) | [Extract sample identifiers](https://wang-q.github.io/helixexpr/#sample-ids) |
| [解码、核对编码并计算摘要](expr/text.md#编码和摘要) | [Decode and check text](https://wang-q.github.io/helixexpr/#decode) |
| [把带不同偏移量的时间换算到 UTC](expr/datetime.md#日期时间) | [Normalize timestamps](https://wang-q.github.io/helixexpr/#utc) |

### 格式化

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [给编号补零、给测量值保留两位小数](expr/fmt.md#格式化) | [Label samples](https://wang-q.github.io/helixexpr/#sample-labels) |
| [按指定顺序重复使用参数](expr/fmt.md#占位符) | [Reorder values](https://wang-q.github.io/helixexpr/#fmt) |
| [逐行生成姓名和数量标签](expr/fmt.md#列lambda-参数和变量) | [Format each row](https://wang-q.github.io/helixexpr/#labels) |

### 数组和排序

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [生成升序和降序数组](expr/collections.md#范围生成) | [Range steps](https://wang-q.github.io/helixexpr/#step) |
| [逐项平方](expr/higher-order.md#map) | [Squares](https://wang-q.github.io/helixexpr/#squares) |
| [按价格筛选一组记录](expr/higher-order.md#filter-和-filter_index) | [Filter prices](https://wang-q.github.io/helixexpr/#price-filter) |
| [按绝对值排序，保留正负号](expr/higher-order.md#稳定排序) | [Sort by magnitude](https://wang-q.github.io/helixexpr/#abs) |
| [按文本长度排序](expr/higher-order.md#稳定排序) | [Sort by length](https://wang-q.github.io/helixexpr/#length) |
| [用数组的前缀计算每一步累计值](expr/higher-order.md#reduce) | [Running total](https://wang-q.github.io/helixexpr/#total) |

### 表格与环境

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [查看原行、字段值和行号](#模拟逐行输入) | [Inspect demo rows](https://wang-q.github.io/helixexpr/#demo-rows) |
| [在浏览器里试算 hxe 的筛选条件](CLI.md#filter-保留原行) | [Filter diamonds](https://wang-q.github.io/helixexpr/#diamonds) |
| [观察未显示的记录怎样参与累计](cli/recipes.md#只累计达标行) | [Running prices](https://wang-q.github.io/helixexpr/#running-prices) |
| [用第一行保存的闭包计算后续偏移量](expr/lambda.md#跨行保存闭包) | [Row baseline](https://wang-q.github.io/helixexpr/#row-baseline) |
| [确认浏览器中可以读到哪些信息](expr/functions.md#时钟版本和进程信息) | [Environment](https://wang-q.github.io/helixexpr/#environment) |
| [区分标准输出、标准错误和表达式结果](expr/functions.md#输出和返回值) | [Output channels](https://wang-q.github.io/helixexpr/#output-channels) |

### Rosetta Code

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [输出一行问候语](expr/rosetta.md#hello-world) | [Hello World](https://wang-q.github.io/helixexpr/#hello) |
| [生成 99 节歌词](expr/rosetta.md#99-bottles-of-beer) | [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles) |
| [根据整除条件替换数字](expr/rosetta.md#fizzbuzz) | [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz) |
| [计算阶乘](expr/rosetta.md#factorial) | [Factorial](https://wang-q.github.io/helixexpr/#factorial) |
| [生成斐波那契数列](expr/rosetta.md#fibonacci-sequence) | [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib) |
| [判断回文](expr/rosetta.md#palindrome-detection) | [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome) |
| [统计词频并排序](expr/rosetta.md#word-frequency) | [Word frequency](https://wang-q.github.io/helixexpr/#words) |
| [用埃拉托斯特尼筛法求素数](expr/rosetta.md#sieve-of-eratosthenes) | [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve) |
| [求最大公约数](expr/rosetta.md#greatest-common-divisor) | [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd) |
