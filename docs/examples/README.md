# HelixExpr 在线示例

[文档目录](../README.md) · [语言入门](../language/README.md) · [单行速查](quick.md) · [快速示例](playground.md#快速示例) · [模拟逐行输入](playground.md#模拟逐行输入)

左栏打开讲解和完整源码，右栏在浏览器里运行同一段程序。第一次使用可以从[六个入门练习](#入门练习)开始。想看几个函数怎样配合，试试[按切工汇总价格](grouping.md)或[九道编程题](rosetta.md)。

[入门练习](#入门练习) · [值和类型](#值和类型) · [名字和函数](#名字和函数) · [运算符和条件](#运算符和条件) · [调用和管道](#调用和管道)

[数值与统计](#数值与统计) · [文本与时间](#文本与时间) · [格式化](#格式化) · [数组和排序](#数组和排序) · [表格与环境](#表格与环境) · [Rosetta Code](#rosetta-code)

## 按任务选示例

要核对一条表达式的类型和结果，查[单行速查](quick.md)。也可以打开[在线示例库](https://wang-q.github.io/helixexpr/library.html)搜索函数名或表达式。

### 入门练习

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [用一个位置减去起点](../language/README.md#第一条表达式) | [Single offset](https://wang-q.github.io/helixexpr/#offset) |
| [给起点取名，计算两个距离](../language/README.md#给起点取名) | [Name the start](https://wang-q.github.io/helixexpr/#named-start) |
| [对每个位置做同一件事](../language/README.md#对每个位置做同一件事) | [Map positions](https://wang-q.github.io/helixexpr/#map-positions) |
| [筛出距离至少为 3 的项](../language/README.md#只留下达标的距离) | [Keep distances](https://wang-q.github.io/helixexpr/#keep-distances) |
| [把结果拼成标签](../language/README.md#组合成一段文本) | [Label distances](https://wang-q.github.io/helixexpr/#label-distances) |
| [换成每次读一个位置](../language/README.md#每次只读一个位置) | [One position per row](https://wang-q.github.io/helixexpr/#distance-rows) |

### 值和类型

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [把不同类型的值放在一起](../language/values.md#字面量写法) | [Mixed values](https://wang-q.github.io/helixexpr/#types) |
| [保留原文里的双引号](../language/values.md#文本和转义) | [Raw strings](https://wang-q.github.io/helixexpr/#quotes) |
| [区分空文本、空数组和空值](../language/values.md#空值和空字段) | [Empty fields](https://wang-q.github.io/helixexpr/#empty) |
| [按键读取单价和数量](../language/associations.md#按固定键读取字段) | [Order total](https://wang-q.github.io/helixexpr/#order) |
| [区分没有这个键和键的值为空](../language/associations.md#关联列表) | [Find a key](https://wang-q.github.io/helixexpr/#association-list) |

### 名字和函数

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [再次绑定同一个名字](../language/variables.md#名字和作用域) | [Shadow a name](https://wang-q.github.io/helixexpr/#shadow) |
| [在函数内外使用同名变量](../language/variables.md#名字查找与函数参数) | [Parameter scope](https://wang-q.github.io/helixexpr/#scope) |
| [从函数体读取外面的偏移量](../language/lambda.md#闭包捕获) | [Capture a variable](https://wang-q.github.io/helixexpr/#capture) |
| [先定义函数，再改变同名绑定](../language/variables.md#名字和作用域) | [Capture before shadowing](https://wang-q.github.io/helixexpr/#closure) |
| [给匿名函数取名并调用两次](../language/lambda.md#lambda-参数) | [Call a bound lambda](https://wang-q.github.io/helixexpr/#lambda) |
| [从一个函数返回不同的闭包](../language/lambda.md#闭包捕获) | [Return a closure](https://wang-q.github.io/helixexpr/#return-closure) |
| [用递归倒数到零，观察深度上限](../language/lambda.md#用匿名函数递归) | [Recursive countdown](https://wang-q.github.io/helixexpr/#countdown) |

### 运算符和条件

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [检查负号和乘方怎样分组](../language/operators.md#算术运算) | [Power and signs](https://wang-q.github.io/helixexpr/#power) |
| [按文本和按数值比较 10 和 2](../language/operators.md#比较运算) | [Text and numbers](https://wang-q.github.io/helixexpr/#compare) |
| [用短路跳过除法](../language/operators.md#逻辑运算) | [Short circuit](https://wang-q.github.io/helixexpr/#short) |
| [根据分数标注是否及格](../language/operators.md#逻辑和控制) | [Pass or fail](https://wang-q.github.io/helixexpr/#grades) |

### 调用和管道

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [用三种方式调用同一个函数](../language/calls.md#函数调用) | [Three call styles](https://wang-q.github.io/helixexpr/#calls) |
| [保留管道的中间结果](../language/variables.md#绑定与分号) | [Bind in a pipeline](https://wang-q.github.io/helixexpr/#bind) |
| [筛选、翻倍，再用逗号拼接](../language/calls.md#表达式组合) | [Filter and map](https://wang-q.github.io/helixexpr/#pipeline) |

### 数值与统计

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [指定角度或弧度](../functions/numbers.md#三角函数) | [Angles and roots](https://wang-q.github.io/helixexpr/#roots) |
| [一次计算个数、总和、均值和极值](../functions/numbers.md#数值与缺省值) | [Numeric summary](https://wang-q.github.io/helixexpr/#stats) |

### 文本与时间

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [清理首尾空白并统一大小写](../functions/text.md#trimupper-和-lower) | [Clean a name](https://wang-q.github.io/helixexpr/#tidy) |
| [拆开文本、倒序、重新拼接](../functions/text.md#split) | [Split and join](https://wang-q.github.io/helixexpr/#parts) |
| [从文件名提取带前导零的编号](../functions/regex.md#正则表达式) | [Extract sample identifiers](https://wang-q.github.io/helixexpr/#sample-ids) |
| [解码、核对编码并计算摘要](../functions/text.md#编码和摘要) | [Decode and check text](https://wang-q.github.io/helixexpr/#decode) |
| [把带不同偏移量的时间换算到 UTC](../functions/datetime.md#日期时间) | [Normalize timestamps](https://wang-q.github.io/helixexpr/#utc) |

### 格式化

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [给编号补零、给测量值保留两位小数](../functions/fmt.md#格式化) | [Label samples](https://wang-q.github.io/helixexpr/#sample-labels) |
| [按指定顺序重复使用参数](../functions/fmt.md#占位符) | [Reorder values](https://wang-q.github.io/helixexpr/#fmt) |
| [逐行生成姓名和数量标签](../functions/fmt.md#列lambda-参数和变量) | [Format each row](https://wang-q.github.io/helixexpr/#labels) |

### 数组和排序

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [生成升序和降序数组](../functions/collections.md#范围生成) | [Range steps](https://wang-q.github.io/helixexpr/#step) |
| [逐项平方](../functions/higher-order.md#map) | [Squares](https://wang-q.github.io/helixexpr/#squares) |
| [按价格筛选一组记录](../functions/higher-order.md#filter-和-filter_index) | [Filter prices](https://wang-q.github.io/helixexpr/#price-filter) |
| [按绝对值排序，保留正负号](../functions/higher-order.md#稳定排序) | [Sort by magnitude](https://wang-q.github.io/helixexpr/#abs) |
| [按文本长度排序](../functions/higher-order.md#稳定排序) | [Sort by length](https://wang-q.github.io/helixexpr/#length) |
| [用数组的前缀计算每一步累计值](../functions/higher-order.md#reduce) | [Running total](https://wang-q.github.io/helixexpr/#total) |
| [取出同一切工的所有价格](grouping.md#取出所有同名项) | [Collect matching prices](https://wang-q.github.io/helixexpr/#matching-prices) |
| [按切工分组求和](grouping.md#按键分组求和) | [Totals by cut](https://wang-q.github.io/helixexpr/#totals-by-cut) |

### 表格与环境

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [查看原行、字段值和行号](playground.md#模拟逐行输入) | [Inspect demo rows](https://wang-q.github.io/helixexpr/#demo-rows) |
| [在浏览器里试算 hxe 的筛选条件](../cli/README.md#filter-保留原行) | [Filter diamonds](https://wang-q.github.io/helixexpr/#diamonds) |
| [比较保留空位、筛掉元素和求和](../language/evaluation.md#一次处理一个数组) | [Mark, filter and sum](https://wang-q.github.io/helixexpr/#price-stages) |
| [观察未显示的记录怎样参与累计](../cli/recipes.md#只累计达标行) | [Running prices](https://wang-q.github.io/helixexpr/#running-prices) |
| [用第一行保存的闭包计算后续偏移量](../language/lambda.md#跨行保存闭包) | [Row baseline](https://wang-q.github.io/helixexpr/#row-baseline) |
| [确认浏览器中可以读到哪些信息](../functions/environment.md#时钟版本和进程信息) | [Environment](https://wang-q.github.io/helixexpr/#environment) |
| [区分标准输出、标准错误和表达式结果](../functions/environment.md#输出和返回值) | [Output channels](https://wang-q.github.io/helixexpr/#output-channels) |

### Rosetta Code

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [输出一行问候语](rosetta.md#hello-world) | [Hello World](https://wang-q.github.io/helixexpr/#hello) |
| [生成 99 节歌词](rosetta.md#99-bottles-of-beer) | [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles) |
| [根据整除条件替换数字](rosetta.md#fizzbuzz) | [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz) |
| [计算阶乘](rosetta.md#factorial) | [Factorial](https://wang-q.github.io/helixexpr/#factorial) |
| [生成斐波那契数列](rosetta.md#fibonacci-sequence) | [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib) |
| [判断回文](rosetta.md#palindrome-detection) | [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome) |
| [统计词频并排序](rosetta.md#word-frequency) | [Word frequency](https://wang-q.github.io/helixexpr/#words) |
| [用埃拉托斯特尼筛法求素数](rosetta.md#sieve-of-eratosthenes) | [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve) |
| [求最大公约数](rosetta.md#greatest-common-divisor) | [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd) |
