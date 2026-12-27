# HelixExpr 实例

[文档目录](../README.md) · [按主题选示例](#按主题选示例) · [在线示例库](https://wang-q.github.io/helixexpr/library.html)

## 按任务选示例

`AAABBA` 里的 `A` 出现了四次，为什么压缩时要分别记成三次和一次？从[游程编码](text-and-groups.md#run-length-encoding)看相邻分段，再对照[词频统计](text-and-groups.md#word-frequency)怎样合计所有同名项。

手里有 TSV 文件，可以按任务主题查找对应的完整示例。遇到不熟悉的写法，查[语言规范](../spec/README.md)、[单行速查](../spec/quick.md)或[函数索引](../functions/README.md)。

## 按主题选示例

以下示例按任务主题编排，既有编程题，也有实际 TSV 处理流程。编程题可在浏览器中运行，表格示例提供数据、命令和结果。

[文本和分组](#文本和分组) · [记录、查询与统计](#记录查询与统计) · [配对、矩阵与区间](#配对矩阵与区间) · [逐步计算](#逐步计算) · [组合、函数与数论](#组合函数与数论) · [条件与输出](#条件与输出) · [文件与会话](#文件与会话)

### 文本和分组

| 任务和解法 | 示例 |
| --- | --- |
| [统计词频并排序](text-and-groups.md#word-frequency) | [Word frequency](https://wang-q.github.io/helixexpr/#words) |
| [找出并列最大的变位词组](text-and-groups.md#anagrams) | [Anagrams](https://wang-q.github.io/helixexpr/#anagrams) |
| [按连续段编码并还原文本](text-and-groups.md#run-length-encoding) | [Run-length encoding](https://wang-q.github.io/helixexpr/#run-length) |
| [判断回文](text-and-groups.md#palindrome-detection) | [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome) |
| [检查英语句子是否包含全部字母](text-and-groups.md#pangram-checker) | [Pangram checker](https://wang-q.github.io/helixexpr/#pangram) |
| [找出最长公共子串](text-and-groups.md#longest-common-substring) | [Longest common substring](https://wang-q.github.io/helixexpr/#longest-common-substring) |
| [检查 Luhn 校验](text-and-groups.md#luhn-test-of-credit-card-numbers) | [Luhn test of credit card numbers](https://wang-q.github.io/helixexpr/#luhn-test) |
| [按字母表偏移加密文本](text-and-groups.md#caesar-cipher) | [Caesar cipher](https://wang-q.github.io/helixexpr/#caesar-cipher) |
| [按指定列宽折行](text-and-groups.md#word-wrap) | [Word wrap](https://wang-q.github.io/helixexpr/#word-wrap) |

还可以看[清理字段、保留编号前导零并区分空值](fields.md#区分缺列空字段和缺失标记)。

### 记录、查询与统计

| 任务和解法 | 示例 |
| --- | --- |
| [列出每个部门薪资最高的前几人](records-and-statistics.md#top-rank-per-group) | [Top rank per group](https://wang-q.github.io/helixexpr/#top-per-group) |
| [用倒排索引查找包含多个词的文件](records-and-statistics.md#inverted-index) | [Inverted index](https://wang-q.github.io/helixexpr/#inverted-index) |
| [找出每月最后一个星期五](records-and-statistics.md#last-friday-of-each-month) | [Last Friday of each month](https://wang-q.github.io/helixexpr/#last-fridays) |
| [求奇数项和偶数项的中位数](records-and-statistics.md#averagesmedian) | [Averages/Median](https://wang-q.github.io/helixexpr/#median) |
| [找出和最大的连续片段](records-and-statistics.md#greatest-subsequential-sum) | [Greatest subsequential sum](https://wang-q.github.io/helixexpr/#greatest-subsequence) |
| [线性扫描找出和最大的连续片段](records-and-statistics.md#greatest-subsequential-sumlinear-scan) | [Greatest subsequential sum/Linear scan](https://wang-q.github.io/helixexpr/#greatest-subsequence-linear) |
| [逐项更新总体标准差](records-and-statistics.md#cumulative-standard-deviation) | [Cumulative standard deviation](https://wang-q.github.io/helixexpr/#cumulative-sd) |

[按路径批量读取嵌套字段](grouping.md#按路径批量读取嵌套字段)演示怎样在 hxe 中导入程序库，用同一个查询函数保留原行或只收集命中项。[把历史查询放进一个库](grouping.md#把历史查询放进一个库)展示怎样从管道调用库返回的多个函数。

相关的 TSV 任务包括[在同一行标出格式错误或越界的金额](fields.md#逐列核对整数金额)、[按切工汇总价格](grouping.md#按键分组求和)、[跨行累计和求差](totals.md#只累计达标行)、[筛选延误航班](flights.md#筛出延误的航班)和[对照当地日期与 UTC 分周](flights.md#航班跨日和跨周)。

### 配对、矩阵与区间

| 任务和解法 | 示例 |
| --- | --- |
| [配对相乘再求和](sequences-and-matrices.md#dot-product) | [Dot product](https://wang-q.github.io/helixexpr/#dot-product) |
| [把矩阵的列变成行](sequences-and-matrices.md#matrix-transposition) | [Matrix transposition](https://wang-q.github.io/helixexpr/#transpose) |
| [生成顺时针螺旋矩阵](sequences-and-matrices.md#spiral-matrix) | [Spiral matrix](https://wang-q.github.io/helixexpr/#spiral-matrix) |
| [用鞋带公式求多边形面积](sequences-and-matrices.md#shoelace-formula-for-polygonal-area) | [Shoelace formula for polygonal area](https://wang-q.github.io/helixexpr/#shoelace) |
| [把罗马数字转成整数](sequences-and-matrices.md#roman-numeralsdecode) | [Roman numerals/Decode](https://wang-q.github.io/helixexpr/#roman-decode) |
| [把整数编码为罗马数字](sequences-and-matrices.md#roman-numeralsencode) | [Roman numerals/Encode](https://wang-q.github.io/helixexpr/#roman-encode) |
| [把连续整数压缩成区间](sequences-and-matrices.md#range-extraction) | [Range extraction](https://wang-q.github.io/helixexpr/#range-extraction) |
| [展开带负号的整数区间](sequences-and-matrices.md#range-expansion) | [Range expansion](https://wang-q.github.io/helixexpr/#range-expansion) |
| [统计周长不超过 100 的毕达哥拉斯三元组](sequences-and-matrices.md#pythagorean-triples) | [Pythagorean triples](https://wang-q.github.io/helixexpr/#pythagorean-triples) |
| [计算两个矩阵的乘积](sequences-and-matrices.md#matrix-multiplication) | [Matrix multiplication](https://wang-q.github.io/helixexpr/#matrix-multiplication) |

实际的位置数据也可参照[计算到起点的距离并保留缺失值](positions.md#给缺失的位置留空)。

### 逐步计算

| 任务和解法 | 示例 |
| --- | --- |
| [计算阶乘](stepwise-algorithms.md#factorial) | [Factorial](https://wang-q.github.io/helixexpr/#factorial) |
| [生成斐波那契数列](stepwise-algorithms.md#fibonacci-sequence) | [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib) |
| [逐行生成杨辉三角](stepwise-algorithms.md#pascals-triangle) | [Pascal's triangle](https://wang-q.github.io/helixexpr/#pascal) |
| [生成一维细胞自动机](stepwise-algorithms.md#elementary-cellular-automaton) | [Elementary cellular automaton](https://wang-q.github.io/helixexpr/#elementary-cellular) |
| [逐步检查方括号配对](stepwise-algorithms.md#balanced-brackets) | [Balanced brackets](https://wang-q.github.io/helixexpr/#balanced-brackets) |
| [找出左右两边之和相等的下标](stepwise-algorithms.md#equilibrium-index) | [Equilibrium index](https://wang-q.github.io/helixexpr/#equilibrium) |
| [计算两段文本之间的编辑距离](stepwise-algorithms.md#levenshtein-distance) | [Levenshtein distance](https://wang-q.github.io/helixexpr/#levenshtein) |
| [按后缀表达式进行计算](stepwise-algorithms.md#parsingrpn-calculator-algorithm) | [Parsing/RPN calculator algorithm](https://wang-q.github.io/helixexpr/#rpn-calculator) |
| [生成冰雹数列](stepwise-algorithms.md#hailstone-sequence) | [Hailstone sequence](https://wang-q.github.io/helixexpr/#collatz) |
| [求解汉诺塔移动步骤](stepwise-algorithms.md#towers-of-hanoi) | [Towers of Hanoi](https://wang-q.github.io/helixexpr/#towers-of-hanoi) |
| [找出最长递增子序列](stepwise-algorithms.md#longest-increasing-subsequence) | [Longest increasing subsequence](https://wang-q.github.io/helixexpr/#lis) |
| [生成 Hamming 数列前 20 项](stepwise-algorithms.md#hamming-numbers) | [Hamming numbers](https://wang-q.github.io/helixexpr/#hamming-numbers) |
| [求 Josephus 问题的幸存编号](stepwise-algorithms.md#josephus-problem) | [Josephus problem](https://wang-q.github.io/helixexpr/#josephus) |
| [求图中各节点的最短距离](stepwise-algorithms.md#dijkstras-algorithm) | [Dijkstra's algorithm](https://wang-q.github.io/helixexpr/#dijkstra) |

### 组合、函数与数论

| 任务和解法 | 示例 |
| --- | --- |
| [列出多组参数的全部组合](combinatorics-and-functions.md#cartesian-product-of-two-or-more-lists) | [Cartesian product of two or more lists](https://wang-q.github.io/helixexpr/#cartesian-product) |
| [列出集合的所有子集](combinatorics-and-functions.md#power-set) | [Power set](https://wang-q.github.io/helixexpr/#power-set) |
| [计算 N 皇后问题的解数](combinatorics-and-functions.md#n-queens-problem) | [N-queens problem](https://wang-q.github.io/helixexpr/#n-queens) |
| [把两个函数合成一个新函数](combinatorics-and-functions.md#function-composition) | [Function composition](https://wang-q.github.io/helixexpr/#compose) |
| [用辗转相除法求最大公约数](combinatorics-and-functions.md#greatest-common-divisor) | [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd) |
| [用埃拉托斯特尼筛法求素数](combinatorics-and-functions.md#sieve-of-eratosthenes) | [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve) |
| [找出 100 扇门中最后打开的门](combinatorics-and-functions.md#100-doors) | [100 doors](https://wang-q.github.io/helixexpr/#one-hundred-doors) |
| [按因子和判断完全数](combinatorics-and-functions.md#perfect-numbers) | [Perfect numbers](https://wang-q.github.io/helixexpr/#perfect-numbers) |
| [求解 0/1 背包问题](combinatorics-and-functions.md#knapsack-problem0-1) | [Knapsack problem/0-1](https://wang-q.github.io/helixexpr/#knapsack) |
| [生成并解码 Gray code](combinatorics-and-functions.md#gray-code) | [Gray code](https://wang-q.github.io/helixexpr/#gray-code) |

### 条件与输出

| 任务和解法 | 示例 |
| --- | --- |
| [输出一行问候语](conditionals-and-output.md#hello-world) | [Hello World](https://wang-q.github.io/helixexpr/#hello) |
| [根据整除条件替换数字](conditionals-and-output.md#fizzbuzz) | [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz) |
| [生成 99 节歌词](conditionals-and-output.md#99-bottles-of-beer) | [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles) |

### 文件与会话

[多文件累计](files.md#接着上一份表累计)展示如何跨文件保留状态，[每份文件独立处理](files.md#每份表从零开始)和[标记记录来源](files.md#在结果中标记来源)展示文件边界对输出的影响。
