# HelixExpr 实例

[文档目录](../README.md) · [Rosetta Code](rosetta/README.md) · [表格处理实例](#表格处理实例) · [在线示例库](https://wang-q.github.io/helixexpr/library.html)

## 按任务选示例

`AAABBA` 里的 `A` 出现了四次，为什么压缩时要分别记成三次和一次？从[游程编码](rosetta/text-and-groups.md#run-length-encoding)看相邻分段，再对照[词频统计](rosetta/text-and-groups.md#word-frequency)怎样合计所有同名项。

手里有 TSV 文件，可以直接跳到[表格处理实例](#表格处理实例)。遇到不熟悉的写法，查[语言规范](../spec/README.md)、[单行速查](../spec/quick.md)或[函数索引](../functions/README.md)。

## Rosetta Code

左栏看题目、源码和解法，右栏在浏览器中运行同一段程序。试着改动输入，再观察结果。

[文本和分组](#文本和分组) · [记录、查询与统计](#记录查询与统计) · [配对、矩阵与区间](#配对矩阵与区间) · [逐步计算](#逐步计算) · [组合、函数与数论](#组合函数与数论) · [条件与输出](#条件与输出)

### 文本和分组

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [统计词频并排序](rosetta/text-and-groups.md#word-frequency) | [Word frequency](https://wang-q.github.io/helixexpr/#words) |
| [找出并列最大的变位词组](rosetta/text-and-groups.md#anagrams) | [Anagrams](https://wang-q.github.io/helixexpr/#anagrams) |
| [按连续段编码并还原文本](rosetta/text-and-groups.md#run-length-encoding) | [Run-length encoding](https://wang-q.github.io/helixexpr/#run-length) |
| [判断回文](rosetta/text-and-groups.md#palindrome-detection) | [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome) |
| [检查英语句子是否包含全部字母](rosetta/text-and-groups.md#pangram-checker) | [Pangram checker](https://wang-q.github.io/helixexpr/#pangram) |
| [找出最长公共子串](rosetta/text-and-groups.md#longest-common-substring) | [Longest common substring](https://wang-q.github.io/helixexpr/#longest-common-substring) |
| [检查 Luhn 校验](rosetta/text-and-groups.md#luhn-test-of-credit-card-numbers) | [Luhn test of credit card numbers](https://wang-q.github.io/helixexpr/#luhn-test) |

### 记录、查询与统计

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [列出每个部门薪资最高的前几人](rosetta/records-and-statistics.md#top-rank-per-group) | [Top rank per group](https://wang-q.github.io/helixexpr/#top-per-group) |
| [用倒排索引查找包含多个词的文件](rosetta/records-and-statistics.md#inverted-index) | [Inverted index](https://wang-q.github.io/helixexpr/#inverted-index) |
| [找出每月最后一个星期五](rosetta/records-and-statistics.md#last-friday-of-each-month) | [Last Friday of each month](https://wang-q.github.io/helixexpr/#last-fridays) |
| [求奇数项和偶数项的中位数](rosetta/records-and-statistics.md#averagesmedian) | [Averages/Median](https://wang-q.github.io/helixexpr/#median) |
| [找出和最大的连续片段](rosetta/records-and-statistics.md#greatest-subsequential-sum) | [Greatest subsequential sum](https://wang-q.github.io/helixexpr/#greatest-subsequence) |
| [逐项更新总体标准差](rosetta/records-and-statistics.md#cumulative-standard-deviation) | [Cumulative standard deviation](https://wang-q.github.io/helixexpr/#cumulative-sd) |

### 配对、矩阵与区间

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [配对相乘再求和](rosetta/sequences-and-matrices.md#dot-product) | [Dot product](https://wang-q.github.io/helixexpr/#dot-product) |
| [把矩阵的列变成行](rosetta/sequences-and-matrices.md#matrix-transposition) | [Matrix transposition](https://wang-q.github.io/helixexpr/#transpose) |
| [生成顺时针螺旋矩阵](rosetta/sequences-and-matrices.md#spiral-matrix) | [Spiral matrix](https://wang-q.github.io/helixexpr/#spiral-matrix) |
| [用鞋带公式求多边形面积](rosetta/sequences-and-matrices.md#shoelace-formula-for-polygonal-area) | [Shoelace formula for polygonal area](https://wang-q.github.io/helixexpr/#shoelace) |
| [把罗马数字转成整数](rosetta/sequences-and-matrices.md#roman-numeralsdecode) | [Roman numerals/Decode](https://wang-q.github.io/helixexpr/#roman-decode) |
| [把整数编码为罗马数字](rosetta/sequences-and-matrices.md#roman-numeralsencode) | [Roman numerals/Encode](https://wang-q.github.io/helixexpr/#roman-encode) |
| [把连续整数压缩成区间](rosetta/sequences-and-matrices.md#range-extraction) | [Range extraction](https://wang-q.github.io/helixexpr/#range-extraction) |
| [展开带负号的整数区间](rosetta/sequences-and-matrices.md#range-expansion) | [Range expansion](https://wang-q.github.io/helixexpr/#range-expansion) |
| [统计周长不超过 100 的毕达哥拉斯三元组](rosetta/sequences-and-matrices.md#pythagorean-triples) | [Pythagorean triples](https://wang-q.github.io/helixexpr/#pythagorean-triples) |

### 逐步计算

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [计算阶乘](rosetta/stepwise-algorithms.md#factorial) | [Factorial](https://wang-q.github.io/helixexpr/#factorial) |
| [生成斐波那契数列](rosetta/stepwise-algorithms.md#fibonacci-sequence) | [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib) |
| [逐行生成杨辉三角](rosetta/stepwise-algorithms.md#pascals-triangle) | [Pascal's triangle](https://wang-q.github.io/helixexpr/#pascal) |
| [生成一维细胞自动机](rosetta/stepwise-algorithms.md#elementary-cellular-automaton) | [Elementary cellular automaton](https://wang-q.github.io/helixexpr/#elementary-cellular) |
| [逐步检查方括号配对](rosetta/stepwise-algorithms.md#balanced-brackets) | [Balanced brackets](https://wang-q.github.io/helixexpr/#balanced-brackets) |
| [找出左右两边之和相等的下标](rosetta/stepwise-algorithms.md#equilibrium-index) | [Equilibrium index](https://wang-q.github.io/helixexpr/#equilibrium) |
| [计算两段文本之间的编辑距离](rosetta/stepwise-algorithms.md#levenshtein-distance) | [Levenshtein distance](https://wang-q.github.io/helixexpr/#levenshtein) |
| [按后缀表达式进行计算](rosetta/stepwise-algorithms.md#parsingrpn-calculator-algorithm) | [Parsing/RPN calculator algorithm](https://wang-q.github.io/helixexpr/#rpn-calculator) |

### 组合、函数与数论

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [列出多组参数的全部组合](rosetta/combinatorics-and-functions.md#cartesian-product-of-two-or-more-lists) | [Cartesian product of two or more lists](https://wang-q.github.io/helixexpr/#cartesian-product) |
| [列出集合的所有子集](rosetta/combinatorics-and-functions.md#power-set) | [Power set](https://wang-q.github.io/helixexpr/#power-set) |
| [计算 N 皇后问题的解数](rosetta/combinatorics-and-functions.md#n-queens-problem) | [N-queens problem](https://wang-q.github.io/helixexpr/#n-queens) |
| [把两个函数合成一个新函数](rosetta/combinatorics-and-functions.md#function-composition) | [Function composition](https://wang-q.github.io/helixexpr/#compose) |
| [用辗转相除法求最大公约数](rosetta/combinatorics-and-functions.md#greatest-common-divisor) | [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd) |
| [用埃拉托斯特尼筛法求素数](rosetta/combinatorics-and-functions.md#sieve-of-eratosthenes) | [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve) |
| [找出 100 扇门中最后打开的门](rosetta/combinatorics-and-functions.md#100-doors) | [100 doors](https://wang-q.github.io/helixexpr/#one-hundred-doors) |

### 条件与输出

| 任务和解法 | 在浏览器中运行 |
| --- | --- |
| [输出一行问候语](rosetta/conditionals-and-output.md#hello-world) | [Hello World](https://wang-q.github.io/helixexpr/#hello) |
| [根据整除条件替换数字](rosetta/conditionals-and-output.md#fizzbuzz) | [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz) |
| [生成 99 节歌词](rosetta/conditionals-and-output.md#99-bottles-of-beer) | [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles) |

## 表格处理实例

每篇都给出输入、命令和结果。按 [hxe 入门](../cli/README.md#运行第一条命令)准备命令行工具，在仓库根目录运行这些命令。样例文件放在 `docs/data/`。

| 手里的数据 | 要解决的问题 |
| --- | --- |
| [含有缺失值的位置表](positions.md) | [给原表追加距离列](positions.md#保存脚本并处理-tsv)，交换两列后仍能按名字取值 |
| [带编号的记录](fields.md) | [保留前导零](fields.md#保留编号开头的零)，[区分缺列、空字段和 NA](fields.md#区分缺列空字段和缺失标记) |
| [连续到来的报价](totals.md) | [只累计达标行](totals.md#只累计达标行)，或[求相邻两行的差](totals.md#计算相邻两行的差) |
| [钻石价格和订单](grouping.md) | [按切工汇总价格](grouping.md#按键分组求和)，[同时统计订单数量和金额](grouping.md#一次汇总数量和金额) |
| [一整月的航班记录](flights.md) | [筛选延误航班](flights.md#筛出延误的航班)，[计算延误的变化](flights.md#计算延误的变化)时保留空值 |
| [同一批数据分在多个文件里](files.md) | [接着上一份表累计](files.md#接着上一份表累计)或[每份表从零开始](files.md#每份表从零开始)，[标记记录来源](files.md#在结果中标记来源) |
