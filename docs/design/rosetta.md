# 从 Rosetta Code 看 HelixExpr 的表达能力

[设计原则](README.md) · [运行二十道题](../examples/rosetta.md) · [按应用场景比较语言](comparison.md)

这二十道题里，最能说明 HelixExpr 特点的是三种看起来相似的操作。统计词频要知道每个词出现了几次，寻找变位词要拿到每组的原词，游程编码还要知道同一个字符在哪些地方重新出现。例如变位词用排序后的字母分组，分好组就可以丢掉键，留下原词。

**先确定结果里要保留什么，再选择函数。** 要计数用 `frequency`，要保留组员用 `group_by`，要保留连续段用 `chunk_by`。配对时也有类似的选择。相邻差可以直接用 `window`，罗马数字解码却还要处理没有右邻的末项。

[分组与顺序](#分组时哪些信息不能丢) · [配对与边界](#配对时两端怎样处理) · [递推与规模](#递推时先问要返回多少项) · [实测结果](#数组操作的实测结果) · [逐题速查](#二十道题分别说明了什么)

## 怎样比较

以下评估以[本仓库的示例](../examples/rosetta.md)为准。变位词只用九个单词，括号检查只处理方括号。对照其他语言时，先固定输入范围、输出次序和失败方式，再看代码里哪些步骤来自题目，哪些是为适应接口而写的。

这里可以数出递推次数和中间结果的项数。文末另用相同输入比较几种 HelixExpr 写法的堆峰值。不同语言的例子只比较表达方式，未做跨语言性能测试。

## 分组时哪些信息不能丢

| 需求 | 必须保留的信息 | 适合的操作 |
| --- | --- | --- |
| 词频 | 每个词出现多少次 | 用 [frequency](../functions/collections.md#frequency) 计数，再按题目要求排序 |
| 变位词 | 同一键下的所有原词及其顺序 | 用 [group_by](../functions/higher-order.md#group_by) 收集组员 |
| 游程编码 | 相邻元素的分界和各段长度 | 用 [chunk_by](../functions/higher-order.md#chunk_by) 按输入顺序切段，同一个键可以多次开段 |

[Python 的变位词实现](https://rosettacode.org/wiki/Anagrams#Python)以排序后的字符为键，把原词追加到同一个列表。HelixExpr 可以把这个键直接写成管道。
[Haskell 的游程编码](https://rosettacode.org/wiki/Run-length_encoding#Haskell)则用 `group` 切出连续段。这个区别在表格处理中同样重要。
例如设备状态依次为「在线、在线、离线、在线」，按状态汇总会得到三次在线，按连续段统计才能看见两次独立的在线过程。

`AAABBA` 和 `AAAABB` 都含有 4 个 A、2 个 B，按字符汇总会得到相同的结果。按连续段计数，前者的段长是 `[3,2,1]`，后者是 `[4,2]`。[grouped](../functions/collections.md#grouped) 按固定长度切分，无法随字符变化调整段长。

`chunk_by` 只用键来判断相邻记录是否属于同一段，返回值保留各段的原记录。这样可以按布尔状态、数字或多个字段一起切段，无须把键转成文本。[设备状态示例](../functions/higher-order.md#chunk_by)可以从每段首尾的记录中取出采样时间。
若只需要知道每个值出现了几次，`frequency` 沿用 `unique` 的比较规则和首次出现顺序。这样 `1` 和 `1.0` 可以合计，`"1"` 仍是另一个值。同频词的字母顺序由[词频示例](../examples/rosetta.md#word-frequency)的排序键决定。

### 时间顺序是输入的一部分

[每月最后一个星期五](../examples/rosetta.md#last-friday-of-each-month)利用了日期递增的两个性质。同月的星期五一定相邻，因此可以用 `chunk_by` 按 `%Y-%m` 切段。每段的末项又恰好是最晚的日期，可以直接用 `last` 取出。把输入倒过来，仍然每月一段，取到的却成了每月第一个星期五。

若输入是无序的交易记录，同一个月可能被切成多段。要找每月最后一笔交易的时刻，可以用 `group_by` 按 `%Y-%m` 分组后取组内最大时刻。若要返回整条记录，还需决定同一时刻有多笔交易时选哪一笔。若只给定年份，[Python 示例](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从各月末倒推，省去了生成全年日期的步骤。选择哪种写法取决于手头已有的数据。

## 配对时两端怎样处理

[Python 的点积](https://rosettacode.org/wiki/Dot_product#Python)在生成器表达式里把每一对直接拆成两个变量。
[Haskell 的点积](https://rosettacode.org/wiki/Dot_product#Haskell)用 `zipWith` 指定两个元素相遇时做乘法。
[Perl 的示例](https://rosettacode.org/wiki/Dot_product#Perl)遍历下标，同时访问两个数组。
HelixExpr 的 `zip` 先生成二元数组，再由 `map` 用 `first` 和 `last` 取出两个数。读者还需要记住这里的每组恰好有两项。

三个参考实现都检查向量长度。HelixExpr 示例在长度不同时返回 `null`，调用者要能区分它和点积恰好为 0 的情况。
只比较最短的乘法求和写法，会漏掉这条输入约定。

再看[矩阵转置的 Python 写法](https://rosettacode.org/wiki/Matrix_transposition#Python)。它把各行展开为 `zip` 的实参。HelixExpr 的示例通过遍历列号处理数量不定的行。
Python 的 `zip` 遇到短行就停止。若直接按首行宽度遍历，`[[1,2],[3]]` 会在第二列报 `Bounds`，而 `[[1],[2,3]]` 会忽略多出的 3。交换两行就改变失败方式，很容易漏掉坏数据。

[转置示例](../examples/rosetta.md#matrix-transposition)先核对行宽，两种不规则输入都返回 `null`。空矩阵和零列矩阵都得到 `[]`。此时结果已经丢失原矩阵有几行的信息，若要从转置结果还原维度，调用者还需另存形状。

### 哪些题真的需要滑动窗口

[window](../functions/collections.md#window) 取宽度为 2、步长为 1 的窗口时，只保留输入中完整的相邻对。长度为 n 的非空输入能得到 n−1 对。对照下面三个任务，看看这个数量是否符合题意。

| 任务 | 输入 | 需要的结果 | 完整窗口还差什么 |
| --- | --- | --- | --- |
| 相邻差，作为对照 | `[1,5]` | `[4]` | 一对恰好产生一个差值 |
| 罗马数字 `IV` | `[1,5]` | 两项贡献 `[-1,5]` | 末项 5 没有右邻，仍要加上 |
| 杨辉三角的下一行 | `[1,2,1]` | `[1,3,3,1]` | 首尾都要补零，才能得到四对 |

[罗马数字的 Python 解法](https://rosettacode.org/wiki/Roman_numerals/Decode#Python)单独加上末项，[杨辉三角的 Python 解法](https://rosettacode.org/wiki/Pascal%27s_triangle#Python)采用错位配对。HelixExpr 的两道示例都用 `window(2)`。区别在取窗口之前，[罗马数字](../examples/rosetta.md#roman-numeralsdecode)只在右边补零，[杨辉三角](../examples/rosetta.md#pascals-triangle)在两边各补一个零。这样，窗口只负责取相邻项，边界规则仍由题目决定。

## 递推时先问要返回多少项

求第 n 项，使用 [reduce](../functions/higher-order.md#reduce) 只取最终状态很合适。求前 n 项，使用 [scan](../functions/higher-order.md#scan) 可以把每一步的新状态保留下来。

以从第 0 项开始的 20 项斐波那契数列为例，若为每个位置各做一次归约，递推回调总共执行 0 + 1 + … + 19 = 190 次。
[数列示例](../examples/rosetta.md#fibonacci-sequence)从状态 `[1,0]` 开始，每步把 `[a,b]` 变为 `[b,a+b]`。前三步得到 `[0,1]`、`[1,1]`、`[1,2]`，取每步第一项就是 0、1、1。
这样只做 20 次递推，另做 20 次取值。初值看起来有些反常，因为 `scan` 的结果不含初值。

同理，[阶乘示例](../examples/rosetta.md#factorial)求 0! 到 10! 时从 1 开始依次乘上 1 到 10，再把 0! 补在结果开头。乘法次数从 55 降为 10。
这些数字是按示例计算的回调或乘法次数，不能直接换算成运行时间。还要考虑数组构造、结果提取和[求值额度](../spec/diagnostics.md#资源限制)。

### 输出很短，过程也可能很长

笛卡尔积从一种空组合 `[[]]` 开始。若三组候选值的数量依次为 2、2、0，每轮产生的组合数依次是 2、4、0。若把空组放到最前面，三轮都是 0。两次最终结果相同，中间工作量不同。这也解释了为何只检查输出行数不足以估计[资源消耗](../spec/diagnostics.md#资源限制)。

括号配对中，`scan` 生成每一步的深度，读者能看到 `][` 的第一步已经走到 −1。后续的 `all` 可以在发现负数时停止，但这时深度数组已经算完。若只需判断是否合法，可以在归约状态中同时保留当前深度和是否曾经为负，省去完整轨迹。归约本身仍会遍历输入。

## 中位数为什么要先约定空值和精度

[中位数示例](../examples/rosetta.md#averagesmedian)先去掉缺失项再排序。有效项为奇数时取中间的原值，为偶数时取中间两项的均值。这两个决定分别影响排名和精度。

| 输入数组 | 示例结果 | 原因 |
| --- | --- | --- |
| `[]` 或 `[null]` | `null` | 没有有效观测值，空切片的均值为 `null` |
| `[1,null,3]` | `2.0` | 如果让空值也参与[排序](../functions/higher-order.md#稳定排序)，得到 `[null,1,3]`，中间项就成了 1 |
| `[0,null,0]` | `0.0` | 过滤条件只排除空值，零也参与统计 |
| `[9007199254740993]` | `9007199254740993` | 直接取原值保留整数精度，交给 [mean](../functions/numbers.md#sum-和-mean) 会舍入到 `9007199254740992.0` |

## 数组操作的实测结果

[命令行测试](../../cli/tests/command/flights.rs)从[纽约航班样本](../data/nyc-flights-2013-01.tsv)取出 2013 年 1 月的 27,004 条记录，把日期列按原顺序放到一个数组中。`chunk_by` 分出 31 天。这里每天的记录都连续，每段长度恰好等于 `frequency` 得到的当日航班数。打乱记录后，按日期计数仍然可用，连续段就可能超过 31 个。

前七天的航班数为 `[842,943,914,915,720,832,933]`。对全月每日航班数取宽度为 2 的窗口，共得到 30 个相邻差，前两个是 101 和 −29。

同样看七天，宽度决定每次取几天，步长决定隔几天重新计算。用 `window(7) | map(w=>mean(@w))` 逐日计算，得到 25 个移动平均，第一个是 6099 除以 7。
用 `window(7,7) | map(w=>sum(@w))` 从 1 月 1 日起每七天汇总一次，得到 4 个总数，第一组是 6099。若还要保留 29 日到 31 日的航班数，改用 `grouped(7)`。数据若缺一天，七个位置就未必覆盖连续七天，需先补齐日期。

### 直接计数能省多少空间

每组输入共有 12,000 个词，每个词占 6 个 ASCII 字节，各词出现次数相同。词按降序循环出现，两个程序都按首次出现顺序输出相同的值和次数。

| 不同的词 | 每词出现次数 | `group_by` 后逐组计数 | `frequency` |
| ---: | ---: | ---: | ---: |
| 8 | 1,500 | 1.47 MB | 1.20 MB |
| 1,200 | 10 | 1.74 MB | 1.35 MB |
| 12,000 | 1 | 5.52 MB | 2.64 MB |

两种写法都要分词，最后也都要输出每个不同的词。直接计数只保存每个不同值的首次出现次序、原值和计数。即使所有词都不同，它也省下了每个词对应的单项组员数组。

### 何时需要保留所有窗口

对 8,192 个连续整数计算移动平均。比较三种写法，每个窗口的均值和结果顺序都相同。

| 宽度 | 完整窗口数 | 每次用 `slice` 取一段 | 把 `window` 结果绑定到变量再映射 | `window` 直接传给 `map` |
| ---: | ---: | ---: | ---: | ---: |
| 3 | 8,190 | 339 KB | 1.45 MB | 339 KB |
| 49 | 8,144 | 340 KB | 7.44 MB | 340 KB |

宽度为 49 时，先保存窗口要同时保留 399,056 个元素位置。直接映射只需依次取出当前窗口，适合计算一次就丢弃的中间结果。若回调把每个窗口都返回，结果仍需容纳全部窗口。两种 `window` 写法的[工作量](../spec/diagnostics.md#工作量和容量)都包含重叠的位置，逐窗求均值也会重复访问相同的数。

以上是 Linux x86_64 上 release 版 hxe 的整进程堆峰值，包含启动、求值和输出。用 [heaptrack 复测](../maintenance/README.md#跨版本和堆分配复测)时先逐字节核对预期，再比较同一环境里的结果。堆峰值随构建环境变化，不能据此推断运行时间。

### 适用范围

这些函数都处理一次求值里的数组。跨 TSV 记录分段还要考虑文件切换、失败重试和状态何时提交，见 [Session](../host/rows.md) 和 [hxe 的表格示例](../examples/README.md#表格处理实例)。

点积仍需从二元数组中取数。引入解构语法前，还要检查更多嵌套数据任务，明确缺项、越界和空值的含义，并核对[宿主兼容性](hosts.md#符号设计与宿主语言兼容性)。

## 二十道题分别说明了什么

| 题目 | 容易表达的部分 | 需要留意的地方 |
| --- | --- | --- |
| [Hello World](../examples/rosetta.md#hello-world) | 直接返回文本 | 末尾加分号会丢弃结果。宿主决定怎样展示返回值 |
| [99 Bottles of Beer](../examples/rosetta.md#99-bottles-of-beer) | 用 `fmt` 在一节中重复引用当前瓶数，再用空行连接各节 | 示例统一使用复数。若要求歌词中的单复数正确，还需处理 1 |
| [FizzBuzz](../examples/rosetta.md#fizzbuzz) | 独立判断两个条件，拼出 `FizzBuzz`，空串时用 `default` 取原数 | 改用嵌套的 `if` 时，需先判断 15 的倍数 |
| [阶乘](../examples/rosetta.md#factorial) | 用 `scan` 依次求出整列阶乘 | 初值不在结果里，要补上 0! |
| [斐波那契数列](../examples/rosetta.md#fibonacci-sequence) | 用两个相邻值表示递推状态 | 取每步的第一项，要让第一次更新恰好给出第 0 项 |
| [回文](../examples/rosetta.md#palindrome-detection) | 用 `==` 直接比较字符数组和反转结果 | 示例只保留英文字母和数字。推广到其他文字时，要先决定怎样处理组合字符 |
| [词频](../examples/rosetta.md#word-frequency) | 一个排序键同时表达频数降序、同频按词升序 | 按空格切分并去掉空串，标点仍保留在词中 |
| [素数筛](../examples/rosetta.md#sieve-of-eratosthenes) | `take_while` 限定需要检查的因子，`contains` 跳过已筛掉的数 | 每轮筛除倍数都要扫描并生成新的候选数组 |
| [最大公约数](../examples/rosetta.md#greatest-common-divisor) | 用取余和递归表达辗转相除法，遇到零就停止 | 匿名函数需显式传递自身，递归层数受[求值深度](../spec/diagnostics.md#深度)限制 |
| [向量点积](../examples/rosetta.md#dot-product) | 配对、相乘、求和与公式对应 | `zip` 在较短一端结束，必须事先决定维度不同时怎么办 |
| [矩阵转置](../examples/rosetta.md#matrix-transposition) | 内层函数捕获列号，逐行提取同一列 | 先检查各行等长。零列矩阵转置后只剩空数组 |
| [全字母句](../examples/rosetta.md#pangram-checker) | 用 `all` 判断是否齐全，用 `filter` 配合取反列出缺项 | 每个字母都可能重新搜索整句。示例的字母表固定为 26 个字母 |
| [括号配对](../examples/rosetta.md#balanced-brackets) | `scan` 展示每一步的深度，便于解释 `][` 为何不合法 | 只要布尔结果时，先生成全部深度会做额外的工作 |
| [变位词](../examples/rosetta.md#anagrams) | 将排序后的字母用作分组键，保留原词和并列组 | 排序时必须保留重复字母，否则 `eat` 和 `teat` 会被误分到一起 |
| [游程编码](../examples/rosetta.md#run-length-encoding) | `chunk_by` 切出连续段，`flat_map` 展开每段 | 合并不相邻的同一字符就无法还原原文 |
| [罗马数字解码](../examples/rosetta.md#roman-numeralsdecode) | 用关联列表查符号值，再按相邻大小决定正负 | 末项没有右邻，需要单独处理。示例假定输入已经合法 |
| [中位数](../examples/rosetta.md#averagesmedian) | 过滤缺失值后排序，奇数项直接取原值 | 偶数项要求均值，结果为浮点数。没有观测值时返回 `null` |
| [笛卡尔积](../examples/rosetta.md#cartesian-product-of-two-or-more-lists) | 用初值 `[[]]` 表示一种空组合，每一步扩展已有组合 | 最后一组为空时结果为空，之前各步仍会生成中间组合 |
| [杨辉三角](../examples/rosetta.md#pascals-triangle) | 两端补零后配对求和，边缘和内部用同一条规则 | `scan` 不含初值，要单独补回第一行 |
| [每月最后一个星期五](../examples/rosetta.md#last-friday-of-each-month) | 筛出星期五，按年月切段，取每段末项 | 依赖日期递增。乱序时同月可能分成多段，末项也未必最晚 |
