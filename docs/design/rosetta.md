# 从 Rosetta Code 看 HelixExpr 的表达能力

[设计原则](README.md) · [运行示例](../examples/README.md#按主题选示例) · [按应用场景比较语言](comparison.md)

这些题里，最能说明 HelixExpr 特点的是三种看起来相似的操作。统计词频要知道每个词出现了几次，寻找变位词要拿到每组的原词，游程编码还要知道同一个字符在哪些地方重新出现。例如变位词用排序后的字母分组，分好组就可以丢掉键，留下原词。

**先确定结果里要保留什么，再选择函数。** 要计数用 `frequency`，要按字符数组收集原词用 `collect_by`，要保留连续段用 `chunk_by`。配对时也有类似的选择。相邻差可以直接用 `window`，罗马数字解码却还要处理没有右邻的末项。

[分组与顺序](#分组时哪些信息不能丢) · [配对与边界](#配对时两端怎样处理) · [递推与规模](#递推时先问要返回多少项) · [实测结果](#数组操作的实测结果) · [解构与分组](#数组解构与分组) · [逐题速查](#逐题速查)

## 怎样比较

以下评估以[本仓库的示例](../examples/README.md#按主题选示例)为准。变位词只用九个单词，括号检查只处理方括号。对照其他语言时，先固定输入范围、输出次序和失败方式，再看代码里哪些步骤来自题目，哪些是为适应接口而写的。

这里可以数出递推次数和中间结果的项数。文末另用相同输入比较几种 HelixExpr 写法的堆峰值。不同语言的例子只比较表达方式，未做跨语言性能测试。

## 分组时哪些信息不能丢

| 需求 | 必须保留的信息 | 适合的操作 |
| --- | --- | --- |
| 词频 | 每个词出现多少次 | 用 [frequency](../functions/collections.md#frequency) 计数，再按题目要求排序 |
| 变位词 | 同一键下的所有原词及其顺序 | 用 [collect_by](../functions/higher-order.md#collect_by) 按排序后的字符数组收集原词 |
| 游程编码 | 相邻元素的分界和各段长度 | 用 [chunk_by](../functions/higher-order.md#chunk_by) 按输入顺序切段，同一个键可以多次开段 |

[Python 的变位词实现](https://rosettacode.org/wiki/Anagrams#Python)以排序后的字符为键，把原词追加到同一个列表。HelixExpr 也能直接用排序后的字符数组作键，无须把字母拼回字符串。
[Haskell 的游程编码](https://rosettacode.org/wiki/Run-length_encoding#Haskell)则用 `group` 切出连续段。这个区别在表格处理中同样重要。
例如设备状态依次为「在线、在线、离线、在线」，按状态汇总会得到三次在线，按连续段统计才能看见两次独立的在线过程。

`AAABBA` 和 `AAAABB` 都含有 4 个 A、2 个 B，按字符汇总会得到相同的结果。按连续段计数，前者的段长是 `[3,2,1]`，后者是 `[4,2]`。[grouped](../functions/collections.md#grouped) 按固定长度切分，无法随字符变化调整段长。

`chunk_by` 只用键来判断相邻记录是否属于同一段，返回值保留各段的原记录。这样可以按布尔状态、数字或多个字段一起切段，无须把键转成文本。[设备状态示例](../functions/higher-order.md#chunk_by)可以从每段首尾的记录中取出采样时间。
若只需要知道每个值出现了几次，`frequency` 沿用 `unique` 的比较规则和首次出现顺序。这样 `1` 和 `1.0` 可以合计，`"1"` 仍是另一个值。同频词的字母顺序由[词频示例](../examples/text-and-groups.md#word-frequency)的排序键决定。

[倒排索引](../examples/records-and-statistics.md#inverted-index)还要决定在哪一步去重。`red` 在 `a.txt` 里出现两次，在 `c.txt` 里出现一次。按词频统计得到 3，按文件内的词去重后再分组，得到两个文件名。若先把所有文件拼起来再按词去重，就丢掉了词和文件的对应关系。

### 时间顺序是输入的一部分

[每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)利用了日期递增的两个性质。同月的星期五一定相邻，因此可以用 `chunk_by` 按 `%Y-%m` 切段。每段的末项又恰好是最晚的日期，可以直接用 `last` 取出。把输入倒过来，仍然每月一段，取到的却成了每月第一个星期五。

若输入是无序的交易记录，同一个月可能被切成多段。要找每月最后一笔交易的时刻，可以用 `group_by` 按 `%Y-%m` 分组后取组内最大时刻。若要返回整条记录，还需决定同一时刻有多笔交易时选哪一笔。若只给定年份，[Python 示例](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从各月末倒推，省去了生成全年日期的步骤。选择哪种写法取决于手头已有的数据。

## 配对时两端怎样处理

[Python 的点积](https://rosettacode.org/wiki/Dot_product#Python)在生成器表达式里把每一对直接拆成两个变量。
[Haskell 的点积](https://rosettacode.org/wiki/Dot_product#Haskell)用 `zipWith` 指定两个元素相遇时做乘法。
[Perl 的示例](https://rosettacode.org/wiki/Dot_product#Perl)遍历下标，同时访问两个数组。
HelixExpr 的 `zip` 把同一位置的两个数交给 `map`。直接映射时可以[逐对生成](#点积需要同时保存多少对数)，回调 `[x,y] => @x * @y` 同时写明了每组有两项，以及如何计算乘积。

三个参考实现都检查向量长度。HelixExpr 示例在长度不同时返回 `null`，调用者要能区分它和点积恰好为 0 的情况。
只比较最短的乘法求和写法，会漏掉这条输入约定。

再看[矩阵转置的 Python 写法](https://rosettacode.org/wiki/Matrix_transposition#Python)。它把各行展开为 `zip` 的实参。HelixExpr 的示例通过遍历列号处理数量不定的行。
Python 的 `zip` 遇到短行就停止。若直接按首行宽度遍历，`[[1,2],[3]]` 会在第二列报 `Bounds`，而 `[[1],[2,3]]` 会忽略多出的 3。交换两行就改变失败方式，很容易漏掉坏数据。

[转置示例](../examples/sequences-and-matrices.md#matrix-transposition)先核对行宽，两种不规则输入都返回 `null`。空矩阵和零列矩阵都得到 `[]`。此时结果已经丢失原矩阵有几行的信息，若要从转置结果还原维度，调用者还需另存形状。

### 哪些题真的需要滑动窗口

[window](../functions/collections.md#window) 取宽度为 2、步长为 1 的窗口时，只保留输入中完整的相邻对。长度为 n 的非空输入能得到 n−1 对。需要的对数取决于怎样处理首尾。

| 任务 | 输入 | 需要的结果 | 完整窗口还差什么 |
| --- | --- | --- | --- |
| 相邻差，作为对照 | `[1,5]` | `[4]` | 一对恰好产生一个差值 |
| 罗马数字 `IV` | `[1,5]` | 两项贡献 `[-1,5]` | 末项 5 没有右邻，仍要加上 |
| 杨辉三角的下一行 | `[1,2,1]` | `[1,3,3,1]` | 首尾都要补零，才能得到四对 |
| [多边形面积](../examples/sequences-and-matrices.md#shoelace-formula-for-polygonal-area) | 五个顶点 | 五条有方向的边 | 末点还要与首点配成一对 |

[罗马数字的 Python 解法](https://rosettacode.org/wiki/Roman_numerals/Decode#Python)单独加上末项，[杨辉三角的 Python 解法](https://rosettacode.org/wiki/Pascal%27s_triangle#Python)采用错位配对。HelixExpr 的做法是先处理边界，再用 `window(2)` 取相邻项。[罗马数字](../examples/sequences-and-matrices.md#roman-numeralsdecode)只在右边补零，[杨辉三角](../examples/stepwise-algorithms.md#pascals-triangle)在两边各补一个零。多边形需要在右边补回起点。若补上坐标原点 `[0,0]`，最后一条边的贡献就从 2 变成了 0，算出的面积会从 30 变成 31。

## 递推时先问要返回多少项

求第 n 项，使用 [reduce](../functions/higher-order.md#reduce) 只取最终状态很合适。求前 n 项，使用 [scan](../functions/higher-order.md#scan) 可以把每一步的新状态保留下来。

以从第 0 项开始的 20 项斐波那契数列为例，若为每个位置各做一次归约，递推回调总共执行 0 + 1 + … + 19 = 190 次。
[数列示例](../examples/stepwise-algorithms.md#fibonacci-sequence)从状态 `[1,0]` 开始，每步把 `[a,b]` 变为 `[b,a+b]`。前三步得到 `[0,1]`、`[1,1]`、`[1,2]`，取每步第一项就是 0、1、1。
这样只做 20 次递推，另做 20 次取值。初值看起来有些反常，因为 `scan` 的结果不含初值。

同理，[阶乘示例](../examples/stepwise-algorithms.md#factorial)求 0! 到 10! 时从 1 开始依次乘上 1 到 10，再把 0! 补在结果开头。乘法次数从 55 降为 10。
这些数字是按示例计算的回调或乘法次数，不能直接换算成运行时间。还要考虑数组构造、结果提取和[求值额度](../spec/diagnostics.md#资源限制)。

[编辑距离](../examples/stepwise-algorithms.md#levenshtein-distance)把两种需求放在一起。从 `kitten` 到 `sitting`，每个源字符对应一行，行内有 7 格需要更新。外层只要最终距离，用 `reduce` 做 6 次更新。内层要把一整行交给下一轮，用 `scan` 算出 7 个值，再补回首列。即使不保存整张表，仍需要算完 6 × 7 个格子。

[累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)的状态固定为三个数。要看每次更新后的标准差，`scan` 会保留每一步的状态。只要最后一个值时，用同一个初值和回调做 `reduce` 即可。空输入时初值的计数为 0，此时还没有可报告的标准差。

### 输出很短，过程也可能很长

笛卡尔积从一种空组合 `[[]]` 开始。若三组候选值的数量依次为 2、2、0，每轮产生的组合数依次是 2、4、0。若把空组放到最前面，三轮都是 0。两次最终结果相同，中间工作量不同。这也解释了为何只检查输出行数不足以估计[资源消耗](../spec/diagnostics.md#资源限制)。

括号配对中，`scan` 生成每一步的深度，读者能看到 `][` 的第一步已经走到 −1。后续的 `all` 可以在发现负数时停止，但这时深度数组已经算完。若只需判断是否合法，可以在归约状态中同时保留当前深度和是否曾经为负，省去完整轨迹。归约本身仍会遍历输入。

## 中位数为什么要先约定空值和精度

[中位数示例](../examples/records-and-statistics.md#averagesmedian)先去掉缺失项再排序。有效项为奇数时取中间的原值，为偶数时取中间两项的均值。这两个决定分别影响排名和精度。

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

### 点积需要同时保存多少对数

用偶数列和奇数列做点积，两列从 0 和 1 开始，每次各加 2。作为对照，把两列交错排成连续整数，用 `window(2,2)` 得到同样的 `[0,1]`、`[2,3]` 等配对。三种写法都逐对相乘再求和。

| 配对数 | 点积 | 先把 `zip` 结果绑定到变量 | `zip` 直接传给 `map` | `window` 直接传给 `map` |
| ---: | ---: | ---: | ---: | ---: |
| 8,192 | 732,940,640,256 | 1.32 MB | 472 KB | 470 KB |
| 32,768 | 46,911,422,365,696 | 5.06 MB | 1.65 MB | 1.65 MB |

用普通形参 `p => first(@p) * last(@p)` 对照 `42159d7` 和 `4582f11`。前者直接映射和先绑定的堆峰值相同。后者逐对生成后，32,768 对的直接映射少用了约三分之二的峰值空间。分配次数只从 65,828 降到 65,826，因为每对仍要交给回调，两列输入和 `map` 的乘积数组也仍要保存。

**绑定两个输入向量仍能逐对生成。** 仍用普通形参，先给两个向量命名、核对长度，再直接映射 `zip` 的结果。把输入换成 0 到 32,767 的升序列和 32,768 到 1 的降序列，堆峰值从 5.58 MB 降到 1.65 MB。改用下标取数也是 1.65 MB，分配次数却只有 296 次，逐对生成用了 65,832 次。

只取末行时，同样规模的 `zip` 只需构造一行，分配次数从 65,803 降到 267。若 `any` 在第一行命中，分配次数从 65,808 降到 272。两种情况仍要先求出全部实参，检查[所有完整行的工作量](../spec/diagnostics.md#工作量和容量)和深度。
另一项对照把 200,000 项的临时列和单项列配对，回调再生成 200,000 项的数组。先释放临时列多出的尾部，堆峰值保持在 3.28 MB。

以上是 Linux x86_64 上 release 版 hxe 的整进程堆峰值和分配次数，包含启动、求值和输出。用 [heaptrack 复测](../maintenance/README.md#跨版本和堆分配复测)时先逐字节核对预期，再比较同一环境里的结果。堆峰值随构建环境变化，不能据此推断运行时间。

### 适用范围

这些函数都处理一次求值里的数组。跨 TSV 记录分段还要考虑文件切换、失败重试和状态何时提交，见 [Session](../host/rows.md) 和 [hxe 的表格示例](../examples/README.md#按主题选示例)。

## 数组解构与分组

同一个 `list` 可以表示一行里的多个字段，也可以表示由这些字段组成的键。给各位置命名用[定长数组解构](collections.md#定长数组解构)。按原值保留键和组员用 [collect_by](../functions/higher-order.md#collect_by)。

### 数组解构能省去哪一步

以下五道题都在回调中用到一对值。它们分别来自递推的状态、配对、计数、编码和滑动窗口。为 `zip` 增加双参数映射只能覆盖其中一道。[数组形参](../spec/functions.md#数组形参)可以在五道题里沿用同一套写法。

| 题目 | 一行的含义 | 示例使用的回调 |
| --- | --- | --- |
| [斐波那契数列](../examples/stepwise-algorithms.md#fibonacci-sequence) | 前后相邻的两项 | `([a,b],i) => [@b,@a+@b]` |
| [向量点积](../examples/sequences-and-matrices.md#dot-product) | 两个向量的同一位置 | `[x,y] => @x * @y` |
| [词频排序](../examples/text-and-groups.md#word-frequency) | 单词和次数 | `[word,n] => [-@n,@word]` |
| [游程解码](../examples/text-and-groups.md#run-length-encoding) | 字符和连续次数 | `[ch,n] => map(range(@n), i => @ch)` |
| [罗马数字解码](../examples/sequences-and-matrices.md#roman-numeralsdecode) | 当前值和右邻值 | `[v,next] => if(@v < @next,-@v,@v)` |

[按切工汇总](../examples/grouping.md#按键分组求和)还有两层结构。外层是 `[cut,rows]`，内层每笔销售是 `[cut,price]`。两个回调各拆一层就够了。杨辉三角直接对整对求和，变位词只取组员，这些地方保留 `sum(@pair)` 和 `last(@pair)` 更直接。

斐波那契数列用 `scan` 把 `[1,0]` 依次更新为 `[0,1]`、`[1,1]`、`[1,2]`。把累积状态写成 `[a,b]` 可以直接读出递推式。回调仍接收两个实参，第二个是 `range` 给出的整数 `i`。更新后只取第一项，保留现有的 `first` 就够了。

点积中，`[x,y]` 只能检查已经配好的每一行。若两个向量不等长，`zip` 会在较短一端结束，仍需事先检查维度。

**数组形参还可以省去临时数组。** 把 `zip` 或 `window` 直接交给带数组形参的本地回调时，求值器从原来的列或窗口中取出元素，直接绑定到对应名字。若 `filter` 选中一行，或 `sort_by` 需要返回整行，才为结果组装这一行。生成整个序列的工作量和深度仍在第一次调用前检查。解构只对实际调用的行计费。

用同一个 release 版 hxe [复测](../maintenance/README.md#跨版本和堆分配复测)两种形参，各测两次。下表统计整进程的堆分配调用次数，每一组先逐字节核对结果。

| 输入与操作 | 普通形参取首尾两项 | 数组形参 |
| --- | ---: | ---: |
| [点积](../examples/sequences-and-matrices.md#dot-product)，先绑定两个向量并检查长度，共 32,768 对 | 65,833 | 298 |
| 8,192 个连续整数，`zip` 错开一项求相邻差 | 16,680 | 298 |
| 同一批整数，`window(2)` 求相邻差 | 16,675 | 294 |

点积沿用上文的升序列和降序列，结果是 5,864,062,009,344。按下标取数分配 297 次。三种写法的堆峰值都是 1.65 MB，因为两个输入向量和乘积数组仍需保留。相邻差的两种配对方式都得到 8,191 个 1。

在回调外，`partition` 等函数还会把多个结果放进一个数组。如何用 `as` 一次给它们取名，以及行宽不合时如何报错，见[按数量把订单分成两组](collections.md#一次拆一行也可以拆整个结果)。

### 非文本键怎样保留组员和顺序

把 `[[1,20],["1",10],[1.0,30],[null,40],["",50]]` 的每一行看作键和金额。按 [frequency 的键规则](../functions/collections.md#frequency)合并、按首次出现排列，目标是 `[[1,50],["1",10],[null,40],["",50]]`。要对同一组再做其他统计，还需要组内的原始记录。

| 分组写法 | 对这五行的结果 |
| --- | --- |
| `collect_by(r=>first(@r))` | 得到 4 组。保留最先出现的整数键 `1`，组内两笔金额依次为 20 和 30 |
| `group_by(r=>first(@r))` | 第一行的键是整数，在 `group_by` 报 `Type` |
| `group_by(r=>str(first(@r)))` | 得到 2 组。数值和同名文本合并，`null` 和空串也合并 |
| `group_by(r=>str(take(@r,1)))` | 得到 5 组。数组显示保留 `[1]` 和 `[1.0]` 的区别 |
| 先按首项 `sort_by`，再用同一个键 `chunk_by` | 得到 4 组，组内次序正确，组间顺序变成 `null`、`1`、`""`、`"1"` |
| [先去重，再逐键筛选](collections.md#先转换或排序的代价) | 得到 4 组，组间和组内顺序都符合要求，需要对原记录筛选四次 |
| 先保存键、下标和原记录，按键切段后按下标恢复顺序 | 得到 4 组，两层顺序正确。每条只取一次键，先算完全部键再检查它们能否用于排序 |

[航班测试](../../cli/tests/command/flights.rs)把 2013 年 1 月前七天的出发机场、到达机场、距离和原下标交给 `zip`，按前两项汇总 6,099 条记录。机场代码都是文本，用 `str(take(@r,2))` 分组可得到 186 条航线，前两条是 EWR 到 IAH 的 100,800 英里和 LGA 到 IAH 的 80,712 英里。
用数组键排序后切段，186 个总数都相同，前两条变成 EWR 到 ALB 和 EWR 到 ATL。切段后按每段首条的下标再排一次，就能恢复首次出现顺序。保留每组的全部下标还能检查组内顺序。

**保留 `group_by` 的文本键约定。** 它返回可供 `lookup` 和 `assoc` 使用的[关联列表](../spec/values.md#关联列表)。直接放宽会让 `group_by([1],x=>null)` 从报 `Type` 变成成功，也可能让原本遇错就停止的取键函数继续执行。
[collect_by](collections.md#一次取键并保留组员) 在每次取键后就检查该键。[变位词](../examples/text-and-groups.md#anagrams)省去了 `join("")`，两组并列最多的词和原来相同。[按航线汇总](collections.md#航线验证)也省去了两次排序，直接得到首次出现顺序。

## 逐题速查

| 题目 | 容易表达的部分 | 需要留意的地方 |
| --- | --- | --- |
| [词频](../examples/text-and-groups.md#word-frequency) | 一个排序键同时表达频数降序、同频按词升序 | 按空格切分并去掉空串，标点仍保留在词中 |
| [变位词](../examples/text-and-groups.md#anagrams) | 将排序后的字母用作分组键，保留原词和并列组 | 排序时必须保留重复字母，否则 `eat` 和 `teat` 会被误分到一起 |
| [游程编码](../examples/text-and-groups.md#run-length-encoding) | `chunk_by` 切出连续段，`flat_map` 展开每段 | 合并不相邻的同一字符就无法还原原文 |
| [回文](../examples/text-and-groups.md#palindrome-detection) | 用 `==` 直接比较字符数组和反转结果 | 示例只保留英文字母和数字。推广到其他文字时，要先决定怎样处理组合字符 |
| [全字母句](../examples/text-and-groups.md#pangram-checker) | 用 `all` 判断是否齐全，用 `filter` 配合取反列出缺项 | 每个字母都可能重新搜索整句。示例的字母表固定为 26 个字母 |
| [最长公共子串](../examples/text-and-groups.md#longest-common-substring) | 枚举非空片段，用 `contains` 找另一段文本中的连续匹配 | 候选数量随首段长度平方增长。并列答案按首段中的出现顺序取一个 |
| [Luhn 校验](../examples/text-and-groups.md#luhn-test-of-credit-card-numbers) | 从右端配上下标，用同一映射处理各位数字 | 整数转文本会丢失前导零。这里只接受题目给出的非负整数格式 |
| [凯撒密码](../examples/text-and-groups.md#caesar-cipher) | 字符位置加偏移后用 `%` 循环回到字母表开头 | 示例只接受大写英文字母和 1 到 25 的偏移 |
| [文本折行](../examples/text-and-groups.md#word-wrap) | 逐词累计当前行宽，超限时提交整行 | 贪心方案不拆分长单词，也不保证全局排版最优 |
| [分组排名](../examples/records-and-statistics.md#top-rank-per-group) | 各组内稳定排序后取前几行，再展开成一张表 | 整组都要排序。并列时按输入顺序截取，名额不会自动增加 |
| [倒排索引](../examples/records-and-statistics.md#inverted-index) | 每份文件内先去重，按词收集文件名，再逐词筛选 | 每查一个词，`lookup` 都要检查整个关联列表。未命中的词和空查询有不同的含义 |
| [每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month) | 筛出星期五，按年月切段，取每段末项 | 依赖日期递增。乱序时同月可能分成多段，末项也未必最晚 |
| [中位数](../examples/records-and-statistics.md#averagesmedian) | 过滤缺失值后排序，奇数项直接取原值 | 偶数项要求均值，结果为浮点数。没有观测值时返回 `null` |
| [最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum) | 枚举起点与终点，直接比较每个连续片段的总和 | 生成二次方数量的片段，复制的元素总量可达三次方量级，再对片段排序。空片段也参与比较，所以全负输入返回 0 和空数组。适合小输入。更大输入可用 Kadane 算法只维护当前和与已知最大和 |
| [累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation) | 三项状态就能更新均值和离均差平方和 | 每一步同时用到旧均值和新均值。总体方差除以项数，最后才格式化 |
| [向量点积](../examples/sequences-and-matrices.md#dot-product) | 配对、相乘、求和与公式对应 | `zip` 在较短一端结束，必须事先决定维度不同时怎么办 |
| [矩阵转置](../examples/sequences-and-matrices.md#matrix-transposition) | 内层函数捕获列号，逐行提取同一列 | 先检查各行等长。零列矩阵转置后只剩空数组 |
| [螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix) | 从 0 起填数，按格子所在的环和环内偏移直接计算数值 | 方阵边长是输入参数。内层重复计算到边界的距离，换来无需逐步转向和更新坐标 |
| [多边形面积](../examples/sequences-and-matrices.md#shoelace-formula-for-polygonal-area) | 先拆一条边的两个点，再拆每个点的两个坐标 | 顶点须沿边界排列。要计入末点连回起点的边，所有项相加后才取绝对值 |
| [罗马数字解码](../examples/sequences-and-matrices.md#roman-numeralsdecode) | 用关联列表查符号值，再按相邻大小决定正负 | 末项没有右邻，需要单独处理。示例假定输入已经合法 |
| [罗马数字编码](../examples/sequences-and-matrices.md#roman-numeralsencode) | 按降序取符号值，用 `range` 重复拼接符号 | 按常见的 1 到 3999 范围贪心编码。符号表必须先列出减法组合 |
| [区间压缩](../examples/sequences-and-matrices.md#range-extraction) | 用数值减下标，连续整数就有相同的分段键 | 输入须严格递增，恰好两项的连续段仍要逐项列出 |
| [区间展开](../examples/sequences-and-matrices.md#range-expansion) | 按短横线前是否有数字区分分隔符与负号 | 输入须符合区间格式。右端点单独追加，避免最大整数加一溢出 |
| [毕达哥拉斯三元组](../examples/sequences-and-matrices.md#pythagorean-triples) | 先由平方和生成候选斜边，再用等式和周长筛选 | 双重枚举适合上限 100。求本原组时，正整数三元组只需检查 `gcd(a,b)` |
| [矩阵乘法](../examples/sequences-and-matrices.md#matrix-multiplication) | 按行列坐标组合两个矩阵中的元素，再对乘积求和 | 先约定维度相容，示例不做形状校验 |
| [阶乘](../examples/stepwise-algorithms.md#factorial) | 用 `scan` 依次求出整列阶乘 | 初值不在结果里，要补上 0! |
| [斐波那契数列](../examples/stepwise-algorithms.md#fibonacci-sequence) | 用两个相邻值表示递推状态 | 取每步的第一项，要让第一次更新恰好给出第 0 项 |
| [杨辉三角](../examples/stepwise-algorithms.md#pascals-triangle) | 两端补零后配对求和，边缘和内部用同一条规则 | `scan` 不含初值，要单独补回第一行 |
| [一维细胞自动机](../examples/stepwise-algorithms.md#elementary-cellular-automaton) | 用 `window(3)` 取左右邻居与当前细胞，再查询规则表 | 两端补零，示例使用有限宽度。规则表将位模式写成文本键 |
| [括号配对](../examples/stepwise-algorithms.md#balanced-brackets) | `scan` 展示每一步的深度，便于解释 `][` 为何不合法 | 只要布尔结果时，先生成全部深度会做额外的工作 |
| [平衡下标](../examples/stepwise-algorithms.md#equilibrium-index) | 前缀和与原值配对，用 `filter_index` 直接取下标 | 前缀和包含当前值，左侧求和要扣除它。还要保存整列前缀和 |
| [编辑距离](../examples/stepwise-algorithms.md#levenshtein-distance) | `zip` 对齐上一行的相邻两项，`scan` 传递当前行的左邻 | `scan` 不输出初值，要补回首列。只保留前后两行可以求距离，无法直接回溯编辑步骤 |
| [逆波兰表达式计算](../examples/stepwise-algorithms.md#parsingrpn-calculator-algorithm) | `reduce` 用数组保存操作数，遇到运算符就弹出右操作数和左操作数 | 示例假定表达式合法。运算符分支越多，嵌套判断越长 |
| [冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence) | `scan` 保存每一步的当前值，`take_while` 截出到达 1 的前缀 | 必须先给扫描设有限上限；数组操作会算完上限内的所有步数 |
| [汉诺塔](../examples/stepwise-algorithms.md#towers-of-hanoi) | 递归返回两段子问题的移动，再接上移动最大盘的那一步 | 移动数随盘数指数增长，递归深度也随盘数增加 |
| [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence) | 每个位置只保存一条以当前位置结束的最佳序列 | 并列时按候选生成顺序取一条，候选排序使工作量约为平方乘对数 |
| [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers) | 维护乘 2、3、5 的三个候选下标，同时推进并列的最小值 | 示例只生成前 20 项，序列数组每步都扩展一项 |
| [Josephus 问题](../examples/stepwise-algorithms.md#josephus-problem) | 用幸存者递推式逐步增加人数，不必模拟淘汰名单 | 示例采用从 0 开始的编号，题目也给出从 1 开始的说法 |
| [Dijkstra 算法](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 每轮选出距离最小的未访问节点，再更新其邻居 | 要求边权非负；邻接矩阵里的 `null` 表示无直接边 |
| [笛卡尔积](../examples/combinatorics-and-functions.md#cartesian-product-of-two-or-more-lists) | 用初值 `[[]]` 表示一种空组合，每一步扩展已有组合 | 最后一组为空时结果为空，之前各步仍会生成中间组合 |
| [幂集](../examples/combinatorics-and-functions.md#power-set) | 从 `[[]]` 开始，保留已有子集，再逐一添加新元素生成另一组子集 | 先去重。每多一个不同元素，结果的子集数就翻倍 |
| [N 皇后](../examples/combinatorics-and-functions.md#n-queens-problem) | 逐列扩展部分棋盘，只留下不冲突的行号 | 逐个比较已有皇后，搜索量随棋盘大小增长很快 |
| [函数组合](../examples/combinatorics-and-functions.md#function-composition) | 用返回的闭包记住两个函数，放进数组后仍能作为回调 | `@compose(@f,@g)` 先执行右边的 `@g`，管道按书写顺序从左向右执行 |
| [最大公约数](../examples/combinatorics-and-functions.md#greatest-common-divisor) | 用取余和递归表达辗转相除法，遇到零就停止 | 匿名函数需显式传递自身，递归层数受[求值深度](../spec/diagnostics.md#深度)限制 |
| [素数筛](../examples/combinatorics-and-functions.md#sieve-of-eratosthenes) | `take_while` 限定需要检查的因子，`contains` 跳过已筛掉的数 | 每轮筛除倍数都要扫描并生成新的候选数组 |
| [100 扇门](../examples/combinatorics-and-functions.md#100-doors) | 因子数为奇数的门号恰好是完全平方数 | 采用原题列出的计数优化，代码没有模拟每一轮切换 |
| [完全数](../examples/combinatorics-and-functions.md#perfect-numbers) | 直接按定义累加小于自身的因子 | 对单个候选数逐项枚举因子，适合小范围检查 |
| [0/1 背包](../examples/combinatorics-and-functions.md#knapsack-problem0-1) | 每个容量格比较选与不选当前物品，并保留对应名称 | 状态行随容量增长，示例保留每个格子的已选物品以便恢复答案 |
| [Gray code](../examples/combinatorics-and-functions.md#gray-code) | 正序加 0 前缀、逆序加 1 前缀，再用前缀异或解码 | 示例生成三位编码，位数增加时列表规模按二倍增长 |
| [Hello World](../examples/conditionals-and-output.md#hello-world) | 直接返回文本 | 末尾加分号会丢弃结果。宿主决定怎样展示返回值 |
| [FizzBuzz](../examples/conditionals-and-output.md#fizzbuzz) | 独立判断两个条件，拼出 `FizzBuzz`，空串时用 `default` 取原数 | 改用嵌套的 `if` 时，需先判断 15 的倍数 |
| [99 Bottles of Beer](../examples/conditionals-and-output.md#99-bottles-of-beer) | 用 `fmt` 在一节中重复引用当前瓶数，再用空行连接各节 | 示例统一使用复数。若要求歌词中的单复数正确，还需处理 1 |
