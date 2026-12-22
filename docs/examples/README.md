# HelixExpr 入门与实例

[文档目录](../README.md) · [入门教程](tutorial.md) · [排查错误](troubleshooting.md) · [表格处理实例](#表格处理实例) · [按任务选示例](#按任务选示例)

跟着教程[在浏览器里算距离](tutorial.md#在浏览器里算距离)，再[处理缺失值](tutorial.md#给缺失的位置留空)，把同一段程序[用于 TSV 文件](tutorial.md#保存脚本并处理-tsv)。
遇到问题时，可以[按错误名查找](troubleshooting.md#按错误名查找)或[对照结果排查](troubleshooting.md#能运行但结果不对)。

## 表格处理实例

每篇都有样例数据和结果。以 `$ hxe` 开头的命令可以在[终端](../cli/README.md#运行第一条命令)执行。只想试算其中的表达式，可以[复制到网页](troubleshooting.md#在网页上重现终端命令)。单列数据还可以[模拟逐行输入](troubleshooting.md#模拟逐行输入)。

| 要做什么 | 直接看例子 |
| --- | --- |
| [处理一整月的航班记录](flights.md) | [挑选结果列](flights.md#先查看几列)、[筛出延误航班](flights.md#筛出延误的航班)、[追加一列并保留空值](flights.md#计算延误的变化) |
| [清理字段并计算比例](fields.md) | [保留前导零](fields.md#保留编号开头的零)、[填空时保留零](fields.md#只填空字段保留零)、[处理缺列和 NA](fields.md#区分缺列空字段和缺失标记)、[保留同名列](fields.md#保留同名列)、[算得分率](fields.md#计算比例和筛选原行) |
| [筛选、累计和相邻行差值](totals.md) | [数组和逐行输入](totals.md#一次处理一个数组)、[只累计达标行](totals.md#只累计达标行)、[看每一步的累计值](totals.md#查看每一步的结果)、[求相邻行的差](totals.md#计算相邻两行的差) |
| [按键分组、排序和汇总](grouping.md) | [收集同名项](grouping.md#取出所有同名项)、[分组求和](grouping.md#按键分组求和)、[累计某一组](grouping.md#在文件中逐行累计)、[按订单金额排序](grouping.md#关联列表的映射与归约)、[同时合计数量和金额](grouping.md#一次汇总数量和金额) |
| [连续处理多个文件或按文件分别计算](files.md) | [跨文件累计](files.md#接着上一份表累计)、[每份表从零开始](files.md#每份表从零开始)、[标记来源](files.md#在结果中标记来源)、[与 GNU Parallel 一起使用](files.md#与-gnu-parallel-一起使用) |

## 按任务选示例

查看单个表达式的写法、结果和类型，用[单行速查](quick.md)。想练习递归、筛法、区间转换或分组排名，见 [Rosetta Code 编程题](rosetta.md)。

下表左栏打开讲解和完整源码，右栏在浏览器里运行同一段程序。也可以在[在线示例库](https://wang-q.github.io/helixexpr/library.html)搜索函数名或表达式。

[入门练习](#入门练习) · [值和类型](#值和类型) · [名字和函数](#名字和函数) · [运算符和条件](#运算符和条件) · [调用和管道](#调用和管道)

[数值与统计](#数值与统计) · [文本与时间](#文本与时间) · [格式化](#格式化) · [数组和排序](#数组和排序) · [表格与环境](#表格与环境) · [Rosetta Code](#rosetta-code)

### 入门练习

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [用一个位置减去起点](tutorial.md#第一条表达式) | [Single offset](https://wang-q.github.io/helixexpr/#offset) |
| [给起点取名，计算两个距离](tutorial.md#给起点取名) | [Name the start](https://wang-q.github.io/helixexpr/#named-start) |
| [对每个位置做同一件事](tutorial.md#对每个位置做同一件事) | [Map positions](https://wang-q.github.io/helixexpr/#map-positions) |
| [筛出距离至少为 3 的项](tutorial.md#只留下达标的距离) | [Keep distances](https://wang-q.github.io/helixexpr/#keep-distances) |
| [把结果拼成标签](tutorial.md#组合成一段文本) | [Label distances](https://wang-q.github.io/helixexpr/#label-distances) |
| [换成每次读一个位置](tutorial.md#每次只读一个位置) | [One position per row](https://wang-q.github.io/helixexpr/#distance-rows) |
| [遇到 NA 就给距离留空](tutorial.md#给缺失的位置留空) | [Skip missing positions](https://wang-q.github.io/helixexpr/#distance-script) |

### 值和类型

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [把不同类型的值放在一起](../spec/values.md#类型判断) | [Mixed values](https://wang-q.github.io/helixexpr/#types) |
| [保留原文里的双引号](../spec/syntax.md#文本) | [Raw strings](https://wang-q.github.io/helixexpr/#quotes) |
| [区分空文本、空数组和空值](../spec/values.md#空值空文本和空数组) | [Empty fields](https://wang-q.github.io/helixexpr/#empty) |
| [按键读取单价和数量](../spec/values.md#固定键和动态键) | [Order total](https://wang-q.github.io/helixexpr/#order) |
| [区分没有这个键和键的值为空](../spec/values.md#重名键和缺键) | [Find a key](https://wang-q.github.io/helixexpr/#association-list) |

### 名字和函数

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [再次绑定同一个名字](../spec/evaluation.md#引入绑定) | [Shadow a name](https://wang-q.github.io/helixexpr/#shadow) |
| [按位置拆开订单和分组结果](../spec/evaluation.md#定长数组解构) | [Unpack orders](https://wang-q.github.io/helixexpr/#unpack-orders) |
| [在函数内外使用同名变量](../spec/evaluation.md#名字查找与函数参数) | [Parameter scope](https://wang-q.github.io/helixexpr/#scope) |
| [从函数体读取外面的偏移量](../spec/functions.md#闭包) | [Capture a variable](https://wang-q.github.io/helixexpr/#capture) |
| [先定义函数，再改变同名绑定](../spec/functions.md#闭包) | [Capture before shadowing](https://wang-q.github.io/helixexpr/#closure) |
| [给匿名函数取名并调用两次](../spec/functions.md#lambda-参数) | [Call a bound lambda](https://wang-q.github.io/helixexpr/#lambda) |
| [从一个函数返回不同的闭包](../spec/functions.md#从函数返回闭包) | [Return a closure](https://wang-q.github.io/helixexpr/#return-closure) |
| [从数组和关联列表取出函数再调用](../spec/functions.md#匿名函数值) | [Call stored functions](https://wang-q.github.io/helixexpr/#stored-functions) |
| [用递归倒数到零，观察深度上限](../spec/diagnostics.md#深度) | [Recursive countdown](https://wang-q.github.io/helixexpr/#countdown) |

### 运算符和条件

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [检查负号和乘方怎样分组](../spec/operators.md#乘方和前缀) | [Power and signs](https://wang-q.github.io/helixexpr/#power) |
| [按文本和按数值比较 10 和 2](../spec/operators.md#比较) | [Text and numbers](https://wang-q.github.io/helixexpr/#compare) |
| [用短路跳过除法](../spec/operators.md#条件选择与短路) | [Short circuit](https://wang-q.github.io/helixexpr/#short) |
| [根据分数标注是否及格](../spec/operators.md#选择备用值) | [Pass or fail](https://wang-q.github.io/helixexpr/#grades) |

### 调用和管道

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [普通调用和管道传参](../spec/functions.md#调用约定) | [Function calls and pipes](https://wang-q.github.io/helixexpr/#calls) |
| [保留管道的中间结果](../spec/evaluation.md#绑定与分号) | [Bind in a pipeline](https://wang-q.github.io/helixexpr/#bind) |
| [筛选、翻倍，再用逗号拼接](../spec/functions.md#表达式组合) | [Filter and map](https://wang-q.github.io/helixexpr/#pipeline) |

### 数值与统计

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [指定角度或弧度](../functions/numbers.md#三角函数) | [Angles and roots](https://wang-q.github.io/helixexpr/#roots) |
| [一次计算个数、总和、均值和极值](../functions/numbers.md#数值与缺省值) | [Numeric summary](https://wang-q.github.io/helixexpr/#stats) |
| [计算两个大整数的均值](../functions/numbers.md#sum-和-mean) | [Mean of large integers](https://wang-q.github.io/helixexpr/#integer-mean) |

### 文本与时间

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [清理首尾空白并统一大小写](../functions/text.md#trimupper-和-lower) | [Clean a name](https://wang-q.github.io/helixexpr/#tidy) |
| [对照数组的终点和文本的长度](../functions/sequences.md#位置与数量) | [Slice or length](https://wang-q.github.io/helixexpr/#slice-or-length) |
| [拆开文本、倒序、重新拼接](../functions/sequences.md#split) | [Split and join](https://wang-q.github.io/helixexpr/#parts) |
| [从文件名提取带前导零的编号](../functions/regex.md#正则表达式) | [Extract sample identifiers](https://wang-q.github.io/helixexpr/#sample-ids) |
| [解码、核对编码并计算摘要](../functions/text.md#编码和摘要) | [Decode and check text](https://wang-q.github.io/helixexpr/#decode) |
| [把带不同偏移量的时间换算到 UTC](../functions/datetime.md#日期时间) | [Normalize timestamps](https://wang-q.github.io/helixexpr/#utc) |

### 格式化

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [给编号补零、给测量值保留两位小数](../functions/fmt.md#格式化) | [Label samples](https://wang-q.github.io/helixexpr/#sample-labels) |
| [按指定顺序重复使用参数](../functions/fmt.md#占位符) | [Reorder values](https://wang-q.github.io/helixexpr/#fmt) |
| [按位置或名字引用编号](../functions/fmt.md#模板引用) | [Format an identifier](https://wang-q.github.io/helixexpr/#format-id) |
| [逐行生成姓名和数量标签](../functions/fmt.md#列lambda-参数和变量) | [Format each row](https://wang-q.github.io/helixexpr/#labels) |

### 数组和排序

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [生成升序和降序数组](../functions/collections.md#范围生成) | [Range steps](https://wang-q.github.io/helixexpr/#step) |
| [逐项平方](../functions/higher-order.md#map) | [Squares](https://wang-q.github.io/helixexpr/#squares) |
| [用归约计算平方和](../functions/higher-order.md#reduce) | [Sum of squares](https://wang-q.github.io/helixexpr/#sum-of-squares) |
| [按价格筛选一组记录](totals.md#按记录的字段筛选) | [Filter prices](https://wang-q.github.io/helixexpr/#price-filter) |
| [按绝对值排序，保留正负号](../functions/higher-order.md#稳定排序) | [Sort by magnitude](https://wang-q.github.io/helixexpr/#abs) |
| [按文本长度排序](../functions/higher-order.md#稳定排序) | [Sort by length](https://wang-q.github.io/helixexpr/#length) |
| [同一个键的记录保持输入顺序](../functions/higher-order.md#同一个键对应多条记录) | [Stable row order](https://wang-q.github.io/helixexpr/#sort-rows) |
| [用 scan 查看每一步累计值](totals.md#查看每一步的结果) | [Running total](https://wang-q.github.io/helixexpr/#total) |
| [取出同一切工的所有价格](grouping.md#取出所有同名项) | [Collect matching prices](https://wang-q.github.io/helixexpr/#matching-prices) |
| [按切工分组求和](grouping.md#按键分组求和) | [Totals by cut](https://wang-q.github.io/helixexpr/#totals-by-cut) |
| [按出发和到达机场合计里程](../functions/higher-order.md#collect_by) | [Miles by route](https://wang-q.github.io/helixexpr/#route-miles) |
| [只给缺少数量的订单补一件](grouping.md#只给缺少数量的订单补一件) | [Fill in a missing quantity](https://wang-q.github.io/helixexpr/#order-quantity) |
| [一次汇总订单数量和金额](grouping.md#一次汇总数量和金额) | [Summarize orders](https://wang-q.github.io/helixexpr/#order-summary) |

### 表格与环境

| 任务和写法 | 在浏览器中运行 |
| --- | --- |
| [查看原行、字段值和行号](troubleshooting.md#模拟逐行输入) | [Inspect demo rows](https://wang-q.github.io/helixexpr/#demo-rows) |
| [清理缺列、空字段和 NA，保留编号](fields.md#区分缺列空字段和缺失标记) | [Clean fields](https://wang-q.github.io/helixexpr/#clean-fields) |
| [在浏览器里试算 hxe 的筛选条件](../cli/README.md#filter-保留原行) | [Filter diamonds](https://wang-q.github.io/helixexpr/#diamonds) |
| [比较保留空位、筛掉元素和求和](totals.md#一次处理一个数组) | [Mark, filter and sum](https://wang-q.github.io/helixexpr/#price-stages) |
| [观察未显示的记录怎样参与累计](totals.md#返回值和下一行的初值) | [Running prices](https://wang-q.github.io/helixexpr/#running-prices) |
| [用第一行保存的闭包计算后续偏移量](../spec/rows.md#跨行保存闭包) | [Row baseline](https://wang-q.github.io/helixexpr/#row-baseline) |
| [确认浏览器中可以读到哪些信息](../functions/environment.md#时钟版本和进程信息) | [Environment](https://wang-q.github.io/helixexpr/#environment) |
| [区分标准输出、标准错误和表达式结果](../functions/environment.md#输出和返回值) | [Output channels](https://wang-q.github.io/helixexpr/#output-channels) |
| [在求和前查看中间结果](../functions/environment.md#输出和返回值) | [Trace a calculation](https://wang-q.github.io/helixexpr/#trace-values) |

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
| [用辗转相除法求最大公约数](rosetta.md#greatest-common-divisor) | [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd) |
| [配对相乘再求和](rosetta.md#dot-product) | [Dot product](https://wang-q.github.io/helixexpr/#dot-product) |
| [把矩阵的列变成行](rosetta.md#matrix-transposition) | [Matrix transposition](https://wang-q.github.io/helixexpr/#transpose) |
| [检查英语句子是否包含全部字母](rosetta.md#pangram-checker) | [Pangram checker](https://wang-q.github.io/helixexpr/#pangram) |
| [逐步检查方括号配对](rosetta.md#balanced-brackets) | [Balanced brackets](https://wang-q.github.io/helixexpr/#balanced-brackets) |
| [找出并列最大的变位词组](rosetta.md#anagrams) | [Anagrams](https://wang-q.github.io/helixexpr/#anagrams) |
| [按连续段编码并还原文本](rosetta.md#run-length-encoding) | [Run-length encoding](https://wang-q.github.io/helixexpr/#run-length) |
| [把罗马数字转成整数](rosetta.md#roman-numeralsdecode) | [Roman numerals/Decode](https://wang-q.github.io/helixexpr/#roman-decode) |
| [求奇数项和偶数项的中位数](rosetta.md#averagesmedian) | [Averages/Median](https://wang-q.github.io/helixexpr/#median) |
| [列出多组参数的全部组合](rosetta.md#cartesian-product-of-two-or-more-lists) | [Cartesian product of two or more lists](https://wang-q.github.io/helixexpr/#cartesian-product) |
| [逐行生成杨辉三角](rosetta.md#pascals-triangle) | [Pascal's triangle](https://wang-q.github.io/helixexpr/#pascal) |
| [找出每月最后一个星期五](rosetta.md#last-friday-of-each-month) | [Last Friday of each month](https://wang-q.github.io/helixexpr/#last-fridays) |
| [把两个函数合成一个新函数](rosetta.md#function-composition) | [Function composition](https://wang-q.github.io/helixexpr/#compose) |
| [列出集合的所有子集](rosetta.md#power-set) | [Power set](https://wang-q.github.io/helixexpr/#power-set) |
| [找出左右两边之和相等的下标](rosetta.md#equilibrium-index) | [Equilibrium index](https://wang-q.github.io/helixexpr/#equilibrium) |
| [用鞋带公式求多边形面积](rosetta.md#shoelace-formula-for-polygonal-area) | [Shoelace formula for polygonal area](https://wang-q.github.io/helixexpr/#shoelace) |
| [把连续整数压缩成区间](rosetta.md#range-extraction) | [Range extraction](https://wang-q.github.io/helixexpr/#range-extraction) |
| [展开带负号的整数区间](rosetta.md#range-expansion) | [Range expansion](https://wang-q.github.io/helixexpr/#range-expansion) |
| [列出每个部门薪资最高的前几人](rosetta.md#top-rank-per-group) | [Top rank per group](https://wang-q.github.io/helixexpr/#top-per-group) |
| [用倒排索引查找包含多个词的文件](rosetta.md#inverted-index) | [Inverted index](https://wang-q.github.io/helixexpr/#inverted-index) |
| [逐项更新总体标准差](rosetta.md#cumulative-standard-deviation) | [Cumulative standard deviation](https://wang-q.github.io/helixexpr/#cumulative-sd) |
| [计算两段文本之间的编辑距离](rosetta.md#levenshtein-distance) | [Levenshtein distance](https://wang-q.github.io/helixexpr/#levenshtein) |
