# 从 Rosetta Code 看 HelixExpr 的表达能力

[设计原则](README.md) · [运行示例](../examples/README.md#按主题选示例) · [按应用场景比较语言](comparison.md)

这些题里，最能说明 HelixExpr 特点的是三种看起来相似的操作。统计词频要知道每个词出现了几次，寻找变位词要拿到每组的原词，游程编码还要知道同一个字符在哪些地方重新出现。例如变位词用排序后的字母分组，分好组就可以丢掉键，留下原词。

**先确定结果里要保留什么，再选择函数。** 要计数用 `frequency`，要按字符数组收集原词用 `collect_by`，要保留连续段用 `chunk_by`。配对时也有类似的选择。相邻差可以直接用 `window`，罗马数字解码却还要处理没有右邻的末项。

[现状与下一步](#现状与下一步) · [分组与顺序](#分组时哪些信息不能丢) · [配对与边界](#配对时两端怎样处理) · [递推与规模](#递推时先问要返回多少项) · [语言边界](#这些例子揭示的语言边界) · [截取试验](#截取设计的试验记录) · [实测结果](#数组操作的实测结果) · [解构与分组](#数组解构与分组) · [逐题速查](#逐题速查)

## 怎样比较

以下评估以[本仓库的示例](../examples/README.md#按主题选示例)为准。变位词只用九个单词，括号检查只处理方括号。对照其他语言时，先固定输入范围、输出次序和失败方式，再看代码里哪些步骤来自题目，哪些是为适应接口而写的。

这里可以数出递推次数和中间结果的项数。文末另用相同输入比较几种 HelixExpr 写法的堆峰值。不同语言的例子只比较表达方式，未做跨语言性能测试。

## 现状与下一步

本轮沿用已有的语法和函数。先看脚本能怎样组合现有操作，再用实测判断哪些中间结果可以在求值器内部省去。示例里遇到的精度、步数或输入格式限制在对应题目中说明。

| 问题 | 现行做法 | 还要考虑什么 |
| --- | --- | --- |
| 回调里的多步计算和临时名字 | [复合语句](../spec/evaluation.md#复合语句)有自己的词法作用域，末尾有分号时值为 `null` | 九道题在块内给累计状态或分支中的临时值取名。继续按使用范围选择绑定的位置 |
| 给输入行或累计状态的各项取名 | [`as` 解构和数组形参](#数组解构与分组)共用定长匹配规则。`collect_by` 能用复合键收集原记录 | 解构只检查当前层的行宽。矩阵形状和非文本键的重复查询仍由脚本处理 |
| 达到条件后停止遍历 | [`take_while` 和 `take_until`](#由截取函数启用按需遍历)能停止直接相连的内置 `map`、`filter`、`flat_map`、`scan`。两者直接返回数组 | 输入构造仍会完整检查，`scan` 的轨迹从第一次更新开始 |
| 从初值计算到终点 | [只要终值或保留轨迹](#递推时先问要返回多少项)决定用递归、归约还是扫描 | 递归受深度限制。用有限范围驱动时要区分已到终点和步数用尽 |
| 整数计算的精度 | 小整数的商可用 `/` 和取整，能用余数时直接用 `%` | 对大整数折半时可用[分段计算](#大整数折半)，先做浮点除法可能丢掉低位 |
| 按键取一条原记录 | [四道题已用现有操作改写](#不用新函数怎样改写这四道题)。排序仍完整执行 | [直接查询排序结果](#能否省掉只取首尾的排序)留作原型。若有大量记录直接取首尾的脚本，再衡量实现收益 |
| 映射后求和或均值 | [直接聚合](#点积需要同时保存多少对数)省去整数乘积数组，保留每次回调和原来的数值算法 | 遇到浮点数后仍保留数值，以便在中间和溢出时按比例重算 |
| 重复用键查组员 | [批量查询试验](#重复查组值得先建索引吗)用 `collect_by` 匹配已知的查询和复合键，可以避开重复扫描的工作量 | 真实航班样本仍适合 `lookup`。查询陆续到达且反复使用同一份数据时，再验证内置索引的成本 |
| 增长中的数组 | [只留当前状态](#哪些中间数组可以省去)可释放旧状态，[分块试验](#按块追加能省多少复制)用现有数组生成了 6,144 项 Hamming 数 | 公共示例保留较短的写法。先区分复制开销与算法每步访问前缀的次数 |
| 坏字段 | [逐列核对](#哪些错误能在表达式里处理)已用现有语法区分缺失、有效金额、格式错误和越界 | 字段的格式须事先确定。输入准备已经失败时，脚本也无法继续处理该行 |

### 哪些边界值得优先处理

1. **继续检查已有操作的组合。** 点积已减少聚合前的存储。选一条原记录仍可用现有归约，或在需要完整排名时用排序。[排序查询原型](#能否省掉只取首尾的排序)等待合适的负载。
2. **按输入规模选择查组办法。** 对少量文本查组用 `lookup`，成批请求可与数据一起分组。实际遇到查询无法预先收集、同一数据反复查找的脚本时，再比较预建索引的时间、存储和验证成本。
3. **用现有数组表达结构。** [分块追加](#按块追加能省多少复制)缩小增长中的复制量，[矩阵形状对照](#哪些信息需要随值传下去)用普通数组保留两维。遇到更大输入时，继续比较脚本中的算法和中间数组开销。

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

若输入是无序的日期或交易记录，同一个月可能被切成多段。下面把两个二月的星期五插到三个一月的星期五之间。先看各段末项，再看每月最晚的时刻。

```helixexpr
["2024-01-26 00:00", "2024-02-23 00:00", "2024-02-02 00:00",
 "2024-01-05 00:00", "2024-01-19 00:00"]
  | map(s => strptime(@s, "%F %R")) as @dates;
[
  map(chunk_by(@dates, t => strftime(@t, "%Y-%m")), g => strftime(last(@g), "%F")),
  map(group_by(@dates, t => strftime(@t, "%Y-%m")), [month, group] =>
    [@month, strftime(max(@group), "%F")])
]
```

`chunk_by` 得到三段，末项分别是 1 月 26 日、2 月 2 日和 1 月 19 日。一月分成了两段，二月只有一段，末项却比第一项早。`group_by` 收齐同月记录后，[max](../functions/numbers.md#min-和-max) 直接取最晚时刻，得到 `[["2024-01","2024-01-26"],["2024-02","2024-02-23"]]`。这一步无需排序。

如果要找[最晚一笔交易的整条记录](#只取一条记录需要排序吗)，还需决定同一时刻有多笔交易时选哪一笔。若只给定年份，[Python 示例](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从各月末倒推，省去了生成全年日期的步骤。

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

[冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence)的状态只依赖上一步。示例用有限的整数范围驱动 `scan`，再用 `take_until` 停在 1。调用方可检查末项是否为 1。以 120 步为上限时，起点 129 会停在 2，需再走一步才会到 1。

[最大公约数](../examples/combinatorics-and-functions.md#greatest-common-divisor)只用终值。递归写法直接表达第二项为零时返回第一项，较长的递推仍受[深度限制](../spec/diagnostics.md#深度)。若要处理整个非负整数范围，可以用有限扫描按同一规则更新 `[a,b]`。取余后若剩余量大于原除数的一半，再取一次余会小于一半。因此每两步至少减半一次，64 位值给 128 步足够。`take_until` 可以在第二项为零时停止，初始除数为零时直接返回首项。

### 大整数折半

[罗马数字](../examples/sequences-and-matrices.md#roman-numeralsencode)只处理到 3999，可以用 `floor(left / value)` 取重复次数，直接用 `%` 保留剩余整数。[冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence)的演示值也很小。浮点除法会先舍入不能精确表示的整数，事后的取整无法补回低位。

在需要处理大整数偶数步的脚本里，可以用 `%` 分开高位和低位。非负 64 位整数减去对 1024 的余数后，最多剩 53 位有效二进制数字。这两部分都可精确转为浮点数、除以 2，再分别转回整数相加。

```console
$ hxe -E '18014398509481986 as @n; @n % 1024 as @low; [floor(@n / 2),int((@n - @low) / 2) + int(@low / 2)]'
9007199254740992	9007199254740993
```

这段是针对非负偶数的写法。正整数冰雹递推的奇数步仍可能在 `3*n+1` 时超出整数范围。其他算法应按自己的输入约定选择数值表示。

### 输出很短，过程也可能很长

笛卡尔积从一种空组合 `[[]]` 开始。若三组候选值的数量依次为 2、2、0，每轮产生的组合数依次是 2、4、0。若把空组放到最前面，三轮都是 0。两次最终结果相同，中间工作量不同。这也解释了为何只检查输出行数不足以估计[资源消耗](../spec/diagnostics.md#资源限制)。

括号配对中，`map` 把字符换成步长，`scan` 逐步更新深度，`take_until` 在第一项负值处停止前面的两步。读者能看到 `][` 为什么只得到深度 −1。[示例里的 `reduce` 对照](../examples/stepwise-algorithms.md#balanced-brackets)只保留当前深度和是否曾经为负，省去轨迹，但仍会遍历输入。

## 这些例子揭示的语言边界

用 [`ast::parse`](../../src/ast.rs) 检查[逐题速查](#逐题速查)对应的 53 段在线主程序。每个示例单独计数，包含普通调用和管道调用，不含命令行对照。下面统计的是源码中的写法，运行次数取决于输入。

| 在程序里找什么 | 出现在哪些地方 | 需要判断什么 |
| --- | --- | --- |
| 22 段用了数组形参 | 点积、词频、累计标准差等 | [定长解构](#数组解构能省去哪一步)已经能给输入和状态的各项命名。新算出的值是否也是下一步状态的一部分？ |
| 9 段用了复合语句，共 15 处 | Dijkstra、最长递增子序列、最大连续子段和的两种做法、中位数、Hamming、转置、螺旋矩阵、背包 | [中间值](#函数体里怎样给中间结果取名)要在哪些步骤共用，哪些值只能在通过检查后计算？ |
| 0 段直接从 `sort_by` 取首尾或查长度 | 旧例曾有五处排序后取首项，现已[改写](#不用新函数怎样改写这四道题) | 完整排名仍用排序，只选一项时可以保留当前最佳答案，或按所需顺序生成候选 |
| 15 段用了 `reduce`，11 段用了 `scan`，编辑距离两者都用 | Hamming 数列只要终态，累计标准差要每步的结果，编辑距离内外两层需求不同 | 需要[保留多少状态](#哪些中间数组可以省去)？ |
| 4 段用了条件截取 | 括号配对、冰雹数列、最长公共子串用 `take_until`，素数筛用 `take_while` | [何时停下](#什么时候可以停止递推)？首次触发停止的项要不要保留？ |

命令行对照展示现版行为。供讨论的方案标明为原型。数据表示和失败处理另见 [`list` 的四种用途](collections.md#同一个-list-的四种用途)、[矩阵与分组键](#哪些信息需要随值传下去)和[转换错误](#哪些错误能在表达式里处理)。

### 函数体里怎样给中间结果取名

[累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)里，新计数和新均值本来就要进入结果数组。把 `as @k` 和 `as @next` 写在相应元素后面，下一项就能用它们。这种写法很合适。

[螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix)里，每格先求所在的环 `layer`，再求边长 `side`，最后只返回格子里的数。旧例用 `([layer,side] => …)([…])` 给两个中间值取名。读者先读使用它们的公式，最后才看到定义。实参里又算了一次到边界的最小距离。改用块后，先算一次 `@layer`，再由它算出 `@side` 和边界 `@last`。

`97e2f48` 中有六段程序在函数体内直接调用刚写出的 Lambda，共八处。这六题改用块组织步骤时，[用 249 组输入核对了结果和输出](blocks.md#试验范围)。最大连续子段和的穷举写法和最长递增子序列随后也在归约中引入了块。现行例子没有在函数体内直接调用刚写出的 Lambda。

| 题目 | 哪些值留在块内 | 哪一步用到它们 |
| --- | --- | --- |
| [Kadane](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan) | 当前片段的和与起点 | 比较最佳片段，返回五项状态。最终状态在顶层解构 |
| [Hamming](../examples/stepwise-algorithms.md#hamming-numbers) | 三个候选数和最小值 | 更新所有命中的下标，避免重复生成同一个数 |
| [Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 本轮选中的节点、邻接行、出发距离 | 逐个检查邻居，只为需要更新的边计算候选距离 |
| [背包](../examples/combinatorics-and-functions.md#knapsack-problem0-1) | 不取物品时的方案，取物品时的来源格和新分数 | 先判断容量，放得下才按剩余容量查表 |
| [转置](../examples/sequences-and-matrices.md#matrix-transposition) | 通过首行检查后取得的列数 | 校验每行宽度并生成列号 |
| [螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix) | 环号、边长、右下角位置和起始值 | 加上格子在环内的偏移，直接返回一个数 |

把绑定挪进条件时，还要留意[作用域](../spec/evaluation.md#引入绑定)。下面第一次读到了数组长度。第二次只在条件前加了一道类型检查，结果却变成了 100。

```console
$ hxe -E '100 as @n; map([[2,3]],xs=>if((count(@xs) as @n)>0,@n,0))'
2
$ hxe -E '100 as @n; map([[2,3]],xs=>if(is_list(@xs) and (count(@xs) as @n)>0,@n,0))'
100
$ hxe -E '100 as @n; map([[2,3]],xs=>if(is_list(@xs),{ count(@xs) as @n; if(@n>0,@n,0) },0))'
2
```

`and` 的右侧可能跳过，里面的绑定只在右侧可见。即使本次实际执行了右侧，真分支里的 `@n` 也已在绑定时指向外层。去掉外层的 100 且未提供同名输入，第二条在绑定时就报 `UnknownName`。第三条把取长度和使用 `@n` 的计算写进同一个块，只有通过类型检查才会进入。

**一个表达式里就能连续计算和绑定。** 第一条把绑定写进算式，第二条先构造数组再取末项。第三条在圆括号里写语句，在分号处报错。第四条用花括号把两步合成一个表达式。

```console
$ hxe -E 'map([2],x=>(@x+1 as @y)*@y)'
9
$ hxe -E 'map([2],x=>last([@x+1 as @y,@y*@y]))'
9
$ hxe -E 'map([2],x=>(@x+1 as @y; @y*@y))'
hxe: Syntax at bytes 22..23
$ hxe -E 'map([2],x=>{ @x+1 as @y; @y*@y })'
9
```

这条短公式用第一种写法就够了。需要让多个步骤共用临时值时，可以像[背包题](blocks.md#背包问题里的条件分支)一样把块放在使用这些值的最小范围里。[数组元素和实参的作用域试验](blocks.md#数组元素和实参要不要各开一层)也说明了为什么保留原有规则。累计标准差和编辑距离仍需要在数组元素或实参之后使用刚引入的名字。

块在 hxe 里也可以充当结果表达式。由于自动表头保留最外层花括号，`{ [1,2] }` 的结果仍展开两列，表头只生成一个名字。需要两个明确的列名时，用 `{ [1,2] } as [@a,@b]`。自动表头和 `mutate` 只对结果表达式额外检查[源码树深度](blocks.md#生成表头时的深度检查)，前置语句照常检查和执行。

### 只取一条记录需要排序吗

[最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence)需要一条最长路径，[Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm)需要距离最小的节点。`max` 和 `min` 可以求出长度或距离，调用者还需要知道这个值来自哪条记录。用负号降序取首项和升序取末项，在并列时会选中不同的记录。

```console
$ hxe -E '[["A",5],["B",5]] as @rows; [first(sort_by(@rows,r=>-last(@r))),last(sort_by(@rows,r=>last(@r)))] | str()'
[["A",5],["B",5]]
$ hxe -E '[["A",5],["B",5]] | reduce(null,(b,r)=>if(is_null(@b) or last(@r)>last(@b),@r,@b)) | str()'
["A",5]
$ hxe -E 'first(sort_by([0,-9223372036854775808],x=>-@x))'
hxe: Overflow at bytes 42..43
```

第二条只在分数严格更高时换人。若取键需要计算整条路径的代价，可以把已算出的最佳键跟记录一起保存。

第三条只为排序而取负，重现了[最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum)旧例在单个最小整数上的溢出。日期、文本和数组键也无法用取负实现降序。需要保留这种顺序时，可以配上原下标，按 `[键,-下标]` 升序排序后取末项。并列时下标最小的排在最后，代价是生成下标列和复合键。

**航班对照。** 按[纽约航班样本](../maintenance/test-sources.md#航班样本)的文件顺序，把全月 27,004 个里程放入一次求值。要找里程最远的第一班，返回从 0 开始的行下标和里程。31 班同为 4,983 英里，三种写法都选中 `[162,4983]`，即第一班 JFK 到 HNL 的航班。

| 在同一列里程上选一班 | 堆峰值 | 分配次数 |
| --- | ---: | ---: |
| 配上下标，按里程取负排序，取首项 | 6.02 MB | 108,365 |
| 配上下标，用 `reduce` 保留当前最佳的一对 | 2.78 MB | 108,352 |
| 先用 `max` 取里程，再用 `filter_index` 找出所有并列下标，取首项 | 2.77 MB | 54,342 |

三种写法都包含拆分和整数转换。前两种还要构造下标列，第三种利用了输入只有一个数值列的特点。用 Linux x86_64 上的 release 版 hxe [各复测两次](../maintenance/README.md#跨版本和堆分配复测)，先按独立预期核对结果，再量整进程的堆峰值和分配次数。上表只比较现有写法的内存开销。

### 不用新函数怎样改写这四道题

旧例中的五处 `sort_by(…) | first()` 都在选一项。现行示例按各题已知的候选顺序、距离或片段边界来挑选。

| 题目 | 已知信息 | 用现有操作怎么做 |
| --- | --- | --- |
| [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence) | 加上同一个末项不会改变各条候选路径的长短 | 先归约选前驱，再扩展唯一入选的路径。最终只留当前路径表，并按同样的规则取最长路径 |
| [Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 当前距离已按节点编号保存在 `@dist` | 归约只保留最佳节点编号，访问标记也用编号查询。空图和不可达节点各有明确结果 |
| [最长公共子串](../examples/text-and-groups.md#longest-common-substring) | 生成候选时已经知道长度 | 按长度递减、起点递增枚举。`take_until` 在收到第一个匹配时结束，跳过其余长度 |
| [最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum) | 同一起点的片段每次只向右延长一项 | 用两层归约累加并比较，状态保留总和与边界，只在最后切片。另保留[线性扫描](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan)作对照 |

[复测](../maintenance/test-sources.md#按键操作对照)在旧例的 2,481 组输入之外，为 Dijkstra 加了 68 组空图、单节点、不可达和有向图。最大子段和的两种做法都在单个最小整数上得到 `[0,[]]`，真正的求和溢出仍会报告。在一段重复 400 次 `ab` 的等长相同文本上，旧例超限，最长公共子串的新例在首个候选就完成。

这些改写依赖题目的已知条件。对任意脚本，改变候选顺序可能改变回调输出和首次错误，求值器无法自动做同样的改写。

### 选择极值时需要保存多少数据

**为比较存储开销，在独立副本中试验了 `min_by(xs,key)` 和 `max_by(xs,key)`。** 两者共用一个循环，每次调用都按输入顺序为每项取键一次，立即按 [`sort_by` 的键顺序](../functions/higher-order.md#排序键的顺序)检查。只有严格更优时才换一条记录，遇到非法键或回调错误即停。`[]` 和 `null` 输入都返回 `null`。

试验版对 `[["A",5],["B",5]] | max_by([name,score]=>@score)` 返回 `["A",5]`。两个方向都选并列第一项，分开调用仍会取两遍键。按排序规则，`min_by([null,3],x=>@x)` 选中 `null`，而 [`min([null,3])`](../functions/numbers.md#数值与缺省值) 跳过空值，得到 3。数值键中的 `NaN` 排在其他数值之后。若要[所有并列答案](collections.md#要保留几位并列者)，或像[分组排名](../examples/records-and-statistics.md#top-rank-per-group)一样要前三名，仍需保留更多候选。

用[四道题的旧实现](../../tools/probes/keys/selection-sort.hxe)做对照，把五处排序取首项分别改用[现有语法写出的两个函数](collections.md#能否用一段归约产生两个函数)和内置原型。下表的 2,481 组输入在旧实现、闭包和原型上都得到了独立算法给出的答案。两种改写都核对了普通求值、优化求值和 WASI 执行。输入和复跑方法见[按键操作对照](../maintenance/test-sources.md#按键操作对照)。

| 题目 | 输入 | 怎样独立确定答案 |
| --- | ---: | --- |
| [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence) | 1,094 组 | 原题和所有由 `-1`、`0`、`1` 组成的长度至多为 6 的数组。枚举子序列，长度相同就从末项往前依次选原下标较小的 |
| [最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum) | 1,094 组 | 原题和同一批短数组。先列空段，再按起点和终点列出所有非空段，选和最大的第一段 |
| [最长公共子串](../examples/text-and-groups.md#longest-common-substring) | 228 组 | 由 `a`、`b` 组成的长度至多为 3 的所有字符串配对，另加原题、并列和多字节字符。按长度递减、起点递增逐一查找 |
| [Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 65 组 | 原题和 64 个六节点的连通图，边权非负。用 Floyd–Warshall 核对从起点到各节点的最短距离 |

另给最大连续子段和输入 `[-9223372036854775808]`。旧例对段和取负时报 `Overflow`。换成 `max_by(segment => sum(@segment))` 得到 `[0,[]]`，符合允许空段的约定。这个改写只去掉了排序时多出来的负号，求和本身仍可能溢出。

沿用[上面的航班输入](#只取一条记录需要排序吗)，四种原型都在 `zip(range(count(@miles)),@miles)` 后调用 `max_by([i,d]=>@d)`，都选中 `[162,4983]`。再把两列都换成 `range(27004)`，让每个新键都胜过前一个，四种原型都选中 `[27003,27003]`。下表为两次 heaptrack 整进程复测的结果，保存全部键或键值对的版本都预先分配了相应空间。

| 取一次键后保留什么 | 航班堆峰值 | 航班分配次数 | 递增输入堆峰值 | 递增输入分配次数 |
| --- | ---: | ---: | ---: | ---: |
| 全部键和记录，最后再选 | 4.97 MB | 108,348 | 4.61 MB | 54,281 |
| 全部键，最后按选中的下标取记录 | 2.77 MB | 54,342 | 1.37 MB | 275 |
| 当前最佳键和记录 | 2.77 MB | 54,353 | 940.32 KB | 54,280 |
| 当前最佳键和原下标 | 2.77 MB | 54,341 | 940.21 KB | 274 |

**建议只保存最佳键和原下标。** [`zip` 的数组形参](../spec/functions.md#数组形参)能直接从两列读出分量。记下标后，最后只需把获选的那一行组装为数组，取回记录时不会再次调用取键函数。若回调改成 `r=>last(@r)`，它自己就需要每一整行，递增输入的分配次数又回到 54,279 次。对已经存在的记录数组，记下标也没有这么大的好处。

**工作量也有差别。** 原型沿用 [`sort_by` 的计量办法](../spec/diagnostics.md#工作量和容量)，计入每项访问、回调和完整键。选一条原记录无需构造排序结果，因此省去为每个输出位置计入的 1 单位。`max_by(range(2),x=>@x)` 用 11 单位，`sort_by(range(2),x=>@x)` 用 13 单位。用这两例和空数组、解构、数组键、宿主输出等共 8 例，从 0 到刚好成功逐一调节额度，普通程序和优化程序的首次错误、回调下标、已用额度及输出顺序一致。

### 能否省掉只取首尾的排序

**这是求值器原型，现版仍完整执行 `sort_by`。** 现版已经能对 `zip`、`window` 和 `split` 的结果做[直接查询](../../src/plan.rs)。独立原型探索了用现有写法直接查询 `sort_by` 的结果。类似的处理可见 [.NET 10 的有序序列](https://github.com/dotnet/runtime/blob/v10.0.0/src/libraries/System.Linq/src/System/Linq/OrderedEnumerable.SpeedOpt.cs#L259-L358)。

| 直接接在 `sort_by` 后的查询 | 取键期间要保留什么 |
| --- | --- |
| `first()` | 最小键和原下标。严格更小时替换，取并列第一条 |
| `last()` | 最大键和原下标。更大或相等时替换，取并列最后一条 |
| `len()`、`count()`、`is_empty()` | 输入长度。每项仍然取键和检查 |

稳定排序时，同分者按输入顺序排列。全月最远的 31 班里，`sort_by([i,d]=>-@d) | first()` 选下标 162，`sort_by([i,d]=>@d) | last()` 选下标 26282。不能用后一条替换前一条，也不能把前一条的负号删掉来规避溢出。要选第一条、最后一条还是全部，见[并列者](collections.md#要保留几位并列者)。

把同一份[航班输入](#只取一条记录需要排序吗)交给现版和这个原型，下面三行都取下标 162。两次独立的 [heaptrack 复测](../maintenance/README.md#跨版本和堆分配复测)结果相同，包含读取、拆列和整数转换。

| `zip` 后的操作 | 现版堆峰值和分配次数 | 直接查询原型堆峰值和分配次数 |
| --- | ---: | ---: |
| `sort_by(r=>-last(@r)) \| first()` | 6.02 MB，108,365 次 | 2.77 MB，108,350 次 |
| `sort_by([i,d]=>-@d) \| first()` | 6.02 MB，108,367 次 | 2.77 MB，54,344 次 |
| 用 `reduce` 接收 `[i,d]`，仅在里程更大时构造新的获选行 | 2.78 MB，54,361 次 | 2.78 MB，54,361 次 |

原型中的两种排序查询都省了保存全部键和记录的空间。第二行还省了组装未获选的行。第三行用现版就能达到相近的堆峰值。若把完整排名先绑定为 `@rows`，再取 `first(@rows)`，原型仍保留全部记录。

**只省实际排序和存储，保留原有求值行为。** 后面的回调仍可能输出、出错或耗尽额度。原型逐项保留键检查和排序输出的工作量。缺失输入继续由外层函数处理，`count(sort_by(null,1))` 报 `Type`，`len(sort_by(null,1))` 得到 0。宿主覆盖函数名时不触发这条路径。四道旧例用同一份源码通过了上面的 2,481 组输入，最小整数取负仍报 `Overflow`。

五种查询各配 17 个输入，从零逐级增加额度。同一份源码编译两次，测试在对照组中显式恢复完整排序，并核对切换的调用数。不能靠 `first({sort_by(…)})` 构造对照，[解析器](../../src/parser.rs)会让这里的单表达式块直接沿用内部调用。2,000 组对照在普通和优化求值下的结果、首次错误位置、回调下标、宿主输出和已用额度都相同。

这轮在 338 段在线示例中核对了普通调用与管道中的这五种直接查询，改写后已没有命中。航班里程的对照仍能说明原型在大数组上的收益，现有的归约写法也能达到相近的堆峰值。因此保留现有求值器和函数索引，后续用实际脚本的规模和调用次数衡量这项优化。

### 什么时候可以停止递推

**停止位置由当前项决定时，先用 [take_while](../functions/higher-order.md#take_while-和-partition)。**
它检查到第一项不合格就结束，返回的前缀不含这一项。[素数筛](../examples/combinatorics-and-functions.md#sieve-of-eratosthenes)已用它限制待检查的因子。只对已有数组求真假时用 [any 或 all](../functions/higher-order.md#any-和-all)，无需保存前缀。例如 [凯撒密码](../examples/text-and-groups.md#caesar-cipher)若要找第一个匹配的下标，可数出开头连续不匹配的项数。没有匹配项时，这个数等于数组长度。

```console
$ hxe -E 'take_while([1,2,0,"bad"],x=>int(@x)>0) | reduce(0,(s,x)=>@s+@x)'
3
$ hxe -E 'any([1,"bad"],x=>int(@x)>0)'
true
$ hxe -E 'first(filter_index([1,"bad"],x=>int(@x)>0))'
hxe: Type at bytes 32..35 (Cannot convert the text argument to an integer)
$ hxe -E 'count(take_while([1,"bad"],x=>int(@x)<=0))'
0
```

如果要在**累计值**达到 3 时停止，就把条件放在扫描之后。对于 `[1,2,99]`，先得 1，再得 3。两步都要检查，之后就能停下。

```console
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take_while(s=>print(-@s)>-3) | str()'
1
-1
3
-3
[1]
$ hxe -E 'scan([1,2,"bad"],0,(s,x)=>@s+int(@x)) | take_while(n=>@n<3)'
1
```

| 想取什么 | 写法 | 如何处理停止项 |
| --- | --- | --- |
| 保留累计值小于 3 的连续前缀 | `take_while(n => @n < 3)` | 第一次达到或超过 3 就丢弃当前项并停止 |
| 保留第一次达到或超过 3 的累计值 | `take_until(n => @n >= 3)` | 保留当前项后立即停止 |

输入改成 `[1,9,99]` 时，先得到 1，再直接跳到 10。两种写法分别返回 `[1]` 和 `[1,10]`。`take_while(n=>@n<=3)` 在这一输入下也只返回 `[1]`，因为仍舍弃越过门槛的项。
有限输入没有触发停止时，两者都取到末尾。空数组返回 `[]`，缺失输入返回 `null`。[括号配对](../examples/stepwise-algorithms.md#balanced-brackets)用 `take_until` 保留第一个负深度。[冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence)用有限的步数驱动扫描，`take_until` 保留到达的 1。

### 由截取函数启用按需遍历

现版由 `take_while` 和 `take_until` 决定何时停止直接相连的内置 `map`、`filter`、`flat_map` 和 `scan`。两个截取函数直接返回普通数组，可以继续求和或取末项。

```text
[1, 2, "bad"]
  | map(x => int(@x))
  | filter(x => @x > 0)
  | scan(0, (s, x) => @s + @x)
  | take_until(s => @s >= 3)
```

先准备输入和各阶段的实参，再开始逐项处理。每得到一个累计值就检查一次，例中得到 `[1,3]`。将最后一段改为 `take_while(s => @s < 3)` 得到 `[1]`。两种写法都检查到 3，不再转换第三项。如果输入本身写成 `[1,2,int("bad")]`，仍在构造数组时失败。静态调用检查与绑定也照常执行。

普通调用和管道采用同一规则，包括仅用一次 `_` 直接传入首参的写法。分组的圆括号和没有末尾分号的单表达式块保留直接相连的关系。保存输入数组、排序、按键分组、调用用户函数值或使用宿主覆盖的阶段都会截断向上游的逐项处理。块内有语句或末尾分号时也会截断。重复使用 `_` 时要先取得完整的左值。回调体里的块随回调逐项执行。

下面第一条把临时名字留在映射回调里，输入处的单表达式块也保留了截取关系。第二条在输入块里加入前置语句，先完成整个块，因而第三项仍会尝试转换。

```console
$ hxe -E 'take_until({ map([1,2,"bad"],x=>{ int(@x) as @n; @n*2 }) },x=>@x>=4) | str()'
[2,4]
$ hxe -E 'take_until({ 0; map([1,2,"bad"],x=>int(@x)*2) },x=>@x>=4)'
hxe: Type at bytes 35..38 (Cannot convert the text argument to an integer)
```

`flat_map` 的回调仍完整求值，展开时才逐项送给后面的调用。求值器只维护每个阶段的访问位置、累计值和待展开的数组，截取收集最终结果。输入的构造、回调访问和保留的结果项照常计算工作量。

`take`、`any` 和 `all` 不启用相连调用的逐项处理。需要让上游全部做完，可以先绑定结果再截取。这在回调会打印、检查数据或报错时尤其重要。已知只需更新两次时，可以在扫描前用 `take(2)` 限制输入。把 `take(2)` 放在扫描之后则仍会算完三步。

```console
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take(2) | str()'
1
3
102
[1,3]
$ hxe -E '[1,2,99] | take(2) | scan(0,(s,x)=>print(@s+@x)) | str()'
1
3
[1,3]
```

[对照试验](../../tools/probes/stop/sequence.py)比较内置调用、手写闭包和先绑定数组的写法，核对返回值、尾部错误与回调顺序。公开规则见[逐项处理与截取](../spec/functions.md#逐项处理与截取)，旧脚本的等价写法见[兼容性记录](../maintenance/tva.md#逐项截取相连调用)。

### 哪些中间数组可以省去

| 想省去的内容 | 现版能做什么 | 仍然要付出的代价 |
| --- | --- | --- |
| 前几轮的完整状态 | [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence)用 `reduce` 取得最终路径表，再选最长项 | 每一轮仍要查此前的路径。对合法的二元函数 `@f`，`last(scan([],7,@f))` 得 `null`，`reduce([],7,@f)` 得 7，改写前要检查初值 |
| 只用一次的配对和窗口 | 整数 `range`、`zip`、`window` 直接交给遍历时可以[按项读取](#点积需要同时保存多少对数) | `zip` 的各列已经求值。浮点 `range` 还要检查步进是否停滞，现版会生成整列 |
| 持续增长的前缀 | [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers)用 `reduce` 丢弃旧状态。较大的输入可以[分块追加](#按块追加能省多少复制) | 单数组的 `concat` 每步都写入全部位置。分块也需要复制尾块，填满一块时还需复制外层的块列表 |
| 传给 `sum` 的乘积数组 | [点积](../examples/sequences-and-matrices.md#dot-product)可以逐对取数并直接聚合整数乘积 | 浮点结果要为缩放重算保留必要的数值。改成 `reduce` 里逐项用 `+` 会改变[整数溢出、浮点补偿和空值处理](../functions/numbers.md#sum-和-mean) |

[最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence)改用归约后，只留一份包含各位置最佳路径的表。每轮选完前驱才扩展路径，不再复制每条候选。空输入仍得到 `null`，`[2,2,1,1,3]` 仍得到 `[2,3]`。

[前驱下标试验](../../tools/probes/storage/lis-predecessors.hxe)在每个位置只保存长度和前驱，找到最佳终点后，用 `scan` 沿下标回溯已知长度。原生和 WASI 对照了 1,094 组输入，结果和并列规则都相同。两版均可在现有额度内处理严格递增的 300 项，改成 320 项时，前驱版耗尽额度，路径版仍成功。前驱版少存路径，扫描时却增加了解构和选择的工作，两版都要做平方数量的比较。公共示例保留路径版。更大输入值得先减少比较次数。

```console
$ hxe -E 'count(reduce(range(1500),[],(xs,x)=>concat(@xs,[@x])))'
hxe: Limit at bytes 36..42 (Evaluation work budget exceeded)
$ hxe -E 'count(map(range(1500),x=>@x))'
1500
$ hxe -E '[9223372036854775807,1,-1] | map(x=>@x) | sum()'
9223372036854775807
$ hxe -E '[9223372036854775807,1,-1] | reduce(0,(s,x)=>@s+@x)'
hxe: Overflow at bytes 47..48
```

第一条若要算完，仅拼接就得写入 `1 + … + 1500 = 1,125,750` 个位置。第二条能直接生成每个值，Hamming 数列则需要按下标回读前缀。把 Hamming 示例的 `range(19)` 改成 `range(1499)`，准备求前 1,500 项，现版会在 `concat` 报 `Limit`。只延后生成驱动步数的输入无法省去这些复制。

后两条说明了直接聚合需要保留的行为。`sum` 可以让 1 和 −1 抵消，逐项相加在第二项就溢出。现版在完整执行 `map` 后才报告聚合错误，全程沿用原有的数值算法和工作量计费。

### 按块追加能省多少复制

[Hamming 数列试验](../../tools/probes/storage/chunked-hamming.hxe)保留原来的三个候选下标，把前缀表示成 `[已填满的块,尾块]`。查下标时，以块宽为除数，用商定位块、用余数定位块内的元素。追加时只复制尾块。尾块填满后，把它追加到块列表，下一项从新的尾块开始。返回结果时只展开一层。

| 生成前多少项 | 单数组构造与拼接需要写入的位置 | 每块 64 项时需要写入的位置 | 原生和 WASI 的分块结果末项 |
| ---: | ---: | ---: | ---: |
| 1,500 | 1,125,750，执行超限 | 48,522 | 859,963,392 |
| 1,691 | 1,430,586 | 54,809 | 2,125,764,000 |
| 4,096 | 8,390,656 | 135,200 | 6,025,163,444,928 |
| 6,144 | 18,877,440 | 204,336 | 541,653,102,231,552 |
| 8,192 | 33,558,528 | 274,496，执行超限 | 未完成 |

表里计算的是生成过程中前缀数组的位置数，包含尾块的元素和追加到外层的块引用。最后展开的成本、回调及下标查找另计，数值也不能直接换算成求值额度或运行时间。[独立对照](../maintenance/test-sources.md#增长中的数组对照)枚举 2、3、5 的幂的乘积并排序，逐项检查整列结果。另验证了同一满块可以派生两个不同的尾部，较早的数组及闭包捕获的值保持原样。

分块缩小了复制量，固定块宽下仍要反复复制增长中的块列表。块宽改为 32 也能生成 6,144 项，并在 8,192 项时超限。公共的 20 项示例继续使用单数组。若将来调整底层实现，先区分复制减少与[工作量计费](../spec/diagnostics.md#工作量和容量)变化，并核对 [Rust 的连续切片接口](../../src/shared.rs)在何时需要展平。当前两个表示都只使用公开的数组操作。

### 哪些信息需要随值传下去

**矩阵的列数。** [转置](../examples/sequences-and-matrices.md#matrix-transposition)把 `[[],[]]` 变成 `[]` 后，再转置一次也无法恢复原来的两行。已知各行合法时，用 `[列数,行数组]` 就能保留零行矩阵的形状。行数从行数组读取，无须再存一份。

```console
$ hxe -E '([w,rows]=>[count(@rows),map(range(@w),i=>map(@rows,r=>item(@r,@i)))]) as @t; [@t([0,[[],[]]]),@t(@t([0,[[],[]]]))] | str()'
[[2,[]],[0,[[],[]]]]
```

[多步矩阵试验](../../tools/probes/storage/matrix-shape.hxe)在收到输入时检查列数、每行的宽度和单元格类型。转置和乘法接收通过检查的数组，按运算规则计算结果的列数。接着做下一步时可以直接使用结果，无需重新扫描元素。乘法仍要检查左右维度是否相容。例如 `2 × 0` 和 `0 × 3` 相乘得到 `2 × 3` 的全零矩阵，转置两次后仍保持 `2 × 3`。如果只有两个裸数组 `[[],[]]` 和 `[]`，就无法从后者推断结果需要三列。

[矩阵形状对照](../maintenance/test-sources.md#矩阵形状对照)核对了四个维度各取 0 到 3 的 256 组连乘。原生和 WASI 都与独立的下标算法一致。同一次校验可以在一段脚本内复用，但这个数组约定允许调用者直接构造错误的宽度或行，所以外部输入仍要校验。现有[矩阵乘法示例](../examples/sequences-and-matrices.md#matrix-multiplication)保留非空矩阵的约定。若后续需要在宿主和多段脚本之间传递已验证的值，再评估[让值携带结构保证](collections.md#让值携带结构保证)。

**分组键的相等规则。** [`collect_by`](#非文本键怎样保留组员和顺序)能保留原键和组员，但 `lookup` 要求整张表的键都是文本。手写查询还要小心 `==` 和[集合比较](../spec/operators.md#集合比较)对 `NaN` 的处理。

```console
$ hxe -E 'collect_by([NaN,NaN],x=>@x) as @g; [filter(@g,[k,xs]=>@k==NaN),filter(@g,[k,xs]=>contains([@k],NaN))] | str()'
[[],[[NaN,[NaN,NaN]]]]
```

对可信的分组结果，`contains([@k],NaN)` 能找回这一组。若经常重复查组，再比较[按原键查询与建索引](collections.md#分组和查找分别演进)。一次查找是否应检查命中之后的坏行，与查找速度是两项独立决定。

### 哪些错误能在表达式里处理

[逆波兰计算器](../examples/stepwise-algorithms.md#parsingrpn-calculator-algorithm)可以先检查运算符和栈深度。即使文本全是数字，也可能超出整数范围。`default` 在两个实参都成功求值后才按真假选择，还会把有效的 0 换掉。

```console
$ hxe -E '"9223372036854775808" as @s; if(regex_match(@s,"^-?[0-9]+$"),int(@s),null)'
hxe: Overflow at bytes 61..64 (Integer conversion exceeds the signed 64-bit range)
$ hxe -E 'default(int("bad"),0)'
hxe: Type at bytes 8..11 (Cannot convert the text argument to an integer)
$ hxe -E 'str([int(null),int("0"),default(int("0"),7)])'
[null,0,7]
$ hxe -r 9223372036854775808 -E 'if(false,int(@1),0)'
hxe: <inline>:1: Overflow at bytes 13..15 (Integer in input column 1 is outside the signed 64-bit range)
$ hxe --text-column @1 -r 9223372036854775808 -E 'if(false,int(@1),0)'
0
```

后两条用同一条记录。[字段转换](../spec/rows.md#字段什么时候变成值)发生在 `if` 之前，指定文本列才能把是否转换留给表达式。即使给表达式增加捕获求值错误的能力，也无法恢复已经失败的输入准备。

[五列金额对照](../examples/fields.md#逐列核对整数金额)用一段 Lambda 先识别缺失，再检查十进制整数的格式和边界，同时保留状态与整数值。[hxe 进程测试](../../cli/tests/command/text_columns.rs)用同一份三行 TSV 核对两个入口。默认取列在第二行第五列报 `Overflow`，只写出第一行。把编号和金额指定为文本后，第二行的 0 和 42 都保留下来，空字段、坏格式、越界各有结果，第三行也完成了。在线测试另核对了正负端点、前导零、空白和非 ASCII 数字。

试验采用整数分的输入约定，`1.5` 和 `1e2` 均是格式错误。通用的 [`int`](../functions/numbers.md#int-和-float) 还接受小数、指数和布尔值，遇到浮点数会截断。若实际任务需要用值表示这些转换失败，再对照完整的诊断种类。只把失败转成 `null` 会让 [`sum`](../functions/numbers.md#数值与缺省值) 悄悄跳过坏金额字段。现行失败顺序、资源限制与宿主错误都保持原有规则。

## 截取设计的试验记录

现行用法见[逐项处理与截取](#由截取函数启用按需遍历)。这里保留参考语言的行为和曾验证的写法。本轮保留现有内置函数和调用签名。

### 惰性遍历能解决什么

用 `[1,2,99]` 和同一个累计门槛实测。以下按计算顺序列出步进的新状态。惰性截取依然要先算出 3 才能检查它，得到的前缀仍是 `[1]`。

| 写法 | 实际执行的步进 | 结果 |
| --- | --- | --- |
| HelixExpr 先绑定 `scan` 结果再截取，Elixir [Enum.scan](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/lib/enum.ex#L2890-L2908) 接 `Enum.take_while` | 1、3、102 | `[1]` |
| HelixExpr `scan` 直接接 `take_while` | 1、3 | `[1]` |
| Elixir [Stream.scan](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/lib/stream.ex#L723-L740) 接 `take_while` 后收集结果 | 1、3 | `[1]` |
| Clojure [reductions](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7385-L7400) 跳过初值后接 [take-while](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L2909-L2928) | 1、3 | `[1]` |
| Rust [Iterator::scan](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.scan) 接 `take_while`，Haskell [scanl](https://www.haskell.org/onlinereport/haskell2010/haskellch9.html#x16-1720009.1) 去掉初值后接 `takeWhile` | 1、3 | `[1]` |
| Clojure 步进返回 [reduced](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L2857-L2861)，Elixir 步进向 [Enum.reduce_while](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/lib/enum.ex#L2573-L2601) 返回 `{:halt, state}` | 1、3 | 终值 3。Clojure 的 `reductions` 也识别这个标记，去掉初值后得到 `[1,3]` |

Elixir 由上游明确选择 `Enum.scan` 或 `Stream.scan`，即使用 `Enum.take_while` 消费后者也能停住上游。Clojure 的 `take-while` 还有不带输入的形式。用它和 `map` 组成 [transducer](https://clojure.org/reference/transducers)，将 `[1,3,102]` 交给这段组合时，映射只执行两次。把相同映射写成普通序列上的 `map` 再截取，实验中的向量会先映射完这三项。Clojure 要求谓词没有副作用，日志仅用于观察这份输入的执行。复跑见[遍历终止对照](../maintenance/test-sources.md#遍历终止对照)。

**输入按需生成以后，消费端也要支持短路。** JavaScript 的数组 `reduce` 即使已达到门槛并选择原样返回累计值，也会继续访问 99。把数组换成生成器再用 [Iterator.prototype.reduce](https://tc39.es/ecma262/multipage/control-abstraction-objects.html#sec-iterator.prototype.reduce)，求和仍会读完三项。改用 [Iterator.prototype.some](https://tc39.es/ecma262/multipage/control-abstraction-objects.html#sec-iterator.prototype.some) 并在闭包里更新累计值，读完 2 就触发生成器的清理。HelixExpr 的绑定不能这样改写外层累计值。

Haskell 的 `foldr` 可以在达到门槛时返回 3，并且不求剩余的归约结果。同样用会报错的尾部实测，严格左折叠 `foldl'` 即使只返回旧状态，仍会遍历到有错的尾部。

在 jq 中，[`foreach` 逐项更新并产出状态](https://jqlang.org/manual/v1.8/#foreach)，`limit(2; …)` 取得 `[1,3]` 后会停止求取第三项。这要求调用方已经知道所需项数。由状态决定停止时，提取表达式可用 [`label` 和 `break`](https://jqlang.org/manual/v1.8/#breaking-out-of-control-structures) 结束生成，并由脚本决定是否先输出触发停止的那一项。把同一个 `break` 放在 `reduce` 中会跳过整个终值，实测收集结果为 `[]`。

[闭包试验](../../tools/probes/stop/pull.hxe)用数组保存当前位置和取下一项的函数。收集时才逐项请求，同一个初始位置可以从头再读。用这种输入扫描并截取，实际输出 `1, -1, 3, -3`，得到 `[1]`。收集器会消耗递归深度。现行内置截取把下游何时请求和停下写入[求值规则](../spec/functions.md#逐项处理与截取)，普通与优化求值都遵守该顺序。

现有求值器也能按项取整数、窗口或配对，仍先完成原序列所需的检查和计量。省去中间数组与允许跳过用户回调是两个决定。[当前实现](#由截取函数启用按需遍历)限定了哪些回调可以按需执行。

### 根据状态决定是否继续

只需要终态时，现行 `reduce` 的回调可以用 `if` 在达到门槛后一直返回原状态。这样能跳过不再需要的计算，后续回调仍会执行。对小输入，这是直接的写法。

```console
$ hxe -E 'reduce([1,"bad"],0,(s,x)=>if(@s>=1,@s,@s+int(@x)))'
1
```

也可以用现有的[匿名函数递归](../spec/functions.md#用匿名函数递归)真正停止。最大公约数例子用相邻的斐波那契数时需要 49 次取余，线性递归超过了[求值深度](../spec/diagnostics.md#深度)。[脚本试验](../../tools/probes/stop/fold.hxe)按下标区间二分，递归到单项时检查是否再执行一步，用普通数组传递「是否继续、状态」。它能在第 49 次取余后立即停下，无需给语言增加函数。代价是为每次区间访问执行闭包并传回状态。实测一直继续时，一千项能算完，一万项耗尽[工作量](../spec/diagnostics.md#工作量和容量)，而现有 `reduce` 能算完一万项。

**试验版让 `reduce` 和 `scan` 共用一个可选实参 `keep`。** 它沿用 `take_while` 的真假判断，但检查对象是当前状态。有下一项时才调用 `keep(state)`，为真才读这一项并调用 `step(state, item)`。条件为假时直接返回当前状态或已有轨迹。轨迹保留每次完成的更新，依旧不含初值。下两条是试验写法，分别得到整数 3 和数组 `[1,3]`。现版多传一个实参会报 `Arity`。

```text
[1,2,"bad"] | reduce(0, (s,x) => @s + int(@x), s => @s < 3)
[1,2,"bad"] | scan(0, (s,x) => @s + int(@x), s => @s < 3)
```

同一个条件可以用来避开除数为零的取余。

```text
range(100)
  | reduce([20365011074,12586269025],
      ([a,b],i) => [@b, @a % @b],
      [a,b] => @b != 0)
```

用这个规则试验时，输入、初值、步进函数值和条件函数值仍先按普通实参规则求出。已知的回调形参数量在检查调用时核对。实参求值后，输入是数组才按顺序检查两个回调值。遍历时步骤和条件各自消耗额度并报告出错的位置。

`range(100)` 仍提供有限的输入，给递推设定最多 100 步。输入耗尽就返回已得到的状态或轨迹，调用者可以从状态检查是否到了终点。可选条件只决定何时停止步进，构造输入和准备表格字段的规则保持不变。

| 用例 | 检查动作和结果 |
| --- | --- |
| 空数组、缺失数组 | 无下一项，两个回调体都不执行。返回值沿用[原规则](../functions/higher-order.md#实参和回调何时执行) |
| 初值已为 1 的冰雹数列，输入非空 | 检查初值一次，零次步进。调用方补回起点后得到 `[1]` |
| 从 27 出发，最多 2 步或 120 步 | 分别完成 2 次和 111 次更新。结果末项为 41 或 1。只有输入尚有余项的后者会检查最后一个状态 |
| 上面的最大公约数 | 49 次取余，含初值共检查 50 次，得到 `[1,0]` |
| `[1]` 从 0 开始累加，条件只允许检查初值，检查其他值会报错 | 成功得到终值 1 或轨迹 `[1]`。若在每次步进后检查，输入用尽后会多出一次错误 |
| `[1,2,"bad"]` 达到 3 即停 | 跳过第三项的步进。若第三项本身是 `int("bad")`，构造输入时就报错 |
| `range(200000)` 只累加三步 | 带条件的试验版 `scan` 得 `[1,2,3]`，完整扫描再截取会耗尽额度。现版直接接 `take_until` 也能得到 `[1,2,3]`。范围扩大到 1,000,001 时，准备序列就会耗尽额度 |

在原生和 WASI 上运行试验版，用独立预期验证了 511 组[括号配对](../examples/stepwise-algorithms.md#balanced-brackets)、289 组[最大公约数](../examples/combinatorics-and-functions.md#greatest-common-divisor)和 200 组[冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence)。前两组另外用现行语法的区间递归核对终值和步数。原型也检查了普通与优化求值、直接写出的 Lambda 和函数值、调用顺序以及首次错误范围。这些是可行性证据，工作区还只接受 `reduce` 和 `scan` 的三个实参。

提前停止也意味着主动放弃检查尾部。括号配对在深度第一次为负时已能判错。若题目还要求报告后面每个坏字符，就应完整遍历。

### 停止时是否接纳当前项

“累计达到 3 就停止”和“接纳尽可能多的连续支出，累计不可超过 2”对 `[1,2,99]` 有不同要求。前者要保留 3 和轨迹 `[1,3]`，后者须读到支出 2 才知道超限，并只保留累计值 1 和轨迹 `[1]`。

| 参考实现 | 怎样表达这两个决定 |
| --- | --- |
| Rust [`try_fold`](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.try_fold) | 回调已经拿到当前项，可以用 `Break(3)` 返回达到门槛后的新状态，也可以用 `Break(1)` 保留超限前的状态。两次实测中，停止后迭代器的下一项仍是 99 |
| Racket [`for/fold`](https://docs.racket-lang.org/reference/for.html) | `#:final` 可以执行这一轮并结束，`#:break` 可以在计算候选累计值后跳过本轮提交。检查旧状态的 `#:break` 如果写在输入绑定之后，会先读到 99，再跳过更新 |
| Gleam [`list.fold_until`](https://github.com/gleam-lang/stdlib/blob/v0.61.0/src/gleam/list.gleam#L845-L882) | 用 `Stop(3)` 或 `Stop(1)` 选择终值。标记是这个回调的返回类型。普通 `scan` 仍计算全部状态 |

HelixExpr 的候选 `keep(state)` 决定是否执行**下一步**。直接用它检查已累加的状态，要等到加出 3 才会停止，因此会留下 3。超限时可让步进返回普通数组 `[旧累计值,false]`，其他步骤返回 `[新累计值,true]`。由条件检查第二个位置，终值取第一个位置。需要轨迹时再截去标记为假的最后一项。如果按已有的数组约定用 `null` 或某种数组形状隐式代表停止，会占用本来合法的状态值。

现版可以让 `scan` 产出候选累计值，再按需保留停止项。对 `[1,2,"bad"]` 从 0 累加，`take_while(s=>@s<=2)` 得 `[1]`，`take_until(s=>@s>2)` 得 `[1,3]`，两者都不会转换第三笔。若只要预算内的终值，可在空前缀时返回初值，否则取末项。[复测](../../tools/probes/stop/sequence.py)用 1,705 组输入核对这些前缀，包括零费用、空输入、恰好用完和第一笔就超限。四实参原型及区间归约的复跑方法见[预算前缀对照](../maintenance/test-sources.md#遍历终止对照)。

没有外部输入的状态递推也可单独表达。jq 的 [`until`](https://jqlang.org/manual/v1.8/#until) 在条件满足时返回该状态，`while` 逐项输出仍然满足继续条件的状态。Rust 的 [`successors`](https://doc.rust-lang.org/std/iter/fn.successors.html) 可以用 `None` 结束迭代，但实测只取初值也已经调用了一次步进。同样只取初值，Haskell 的 `iterate` 和 jq 的 `first(while(…))` 都没有调用步进。

**保留 `reduce` 和 `scan` 的三个实参。** 给扫描加停止条件的试验仍需要提供一个数组来驱动步进。若任务有已知的步骤上限，可用现有的扫描配合截取。递归可以直接表达终点，从 13 出发能得到完整冰雹数列，从 27 出发会耗尽求值深度。

有真实输入的数组遍历可用 `take_while` 或 `take_until`。当每次的新累计值足以决定是否继续时，把截取写在扫描后面。预算前缀一类的任务可借此比较保留和舍弃达到门槛的状态。四实参试验保留作「在步进前检查旧状态」的对照。

### 从 Scala 借鉴什么

[Scala 2.13.18 的 `Iterator.takeWhile`](https://github.com/scala/scala/blob/v2.13.18/src/library/scala/collection/Iterator.scala#L641-L653) 为了检查条件会取出第一项不合格的值，最后不保留它。普通 `List`、`Iterator` 和 [`LazyList`](https://github.com/scala/scala/blob/v2.13.18/src/library/scala/collection/immutable/LazyList.scala#L774-L786) 的截取结果相同。用 `[1,2,99]` 做累计扫描并去掉 Scala 自带的初值后，普通 `List` 算出了 1、3、102，另外两种只算到 3，三者都截得 `[1]`。TVA 的 `bc9cf2b` 已按这个前缀规则实现 `take_while`，提交未注明借鉴来源。

Scala 用[不同的构造办法](https://github.com/scala/scala/blob/v2.13.18/src/library/scala/collection/Factory.scala#L105-L124)表达没有输入数组的递推。`List.iterate(start, len)(next)` 生成指定项数，包含初值。`List.unfold(initial)(f)` 每次产生一个输出和下一状态，直到回调返回 `None`。它可以把到达的 1 写进数组，同时决定此后没有下一项。实测从 27 出发得到 112 项，最后一项是 1，只执行了 111 次步进。Scala 的 `Iterator.iterate` 提供无界迭代器，停止求取由消费方决定。

[`Iterator.scanLeft`](https://github.com/scala/scala/blob/v2.13.18/src/library/scala/collection/Iterator.scala#L383-L412) 也能生成这种递推。给它一个不断产生占位值的输入，让步进忽略占位值，便与 [`Iterator.iterate`](https://github.com/scala/scala/blob/v2.13.18/src/library/scala/collection/Iterator.scala#L1104-L1120) 产生相同的状态。实测两种写法接 `take(0)` 和 `take(1)` 都不调用步进，接 `take(3)` 都只步进两次。Scala 的扫描会先产出初值，HelixExpr 现行扫描从第一次更新后的状态开始。条件决定终点时，还要决定是否保留触发停止的一项。Scala 试验用 `span` 分开前缀和剩余输入，接着取剩余的第一项，得到含门槛的 `[1,3]`，仍不计算 102。

曾比较独立的状态生成原型。原型保留初值和第一个满足终止条件的状态，下游截取仍须等待递推结束。只求终值可以省掉保存轨迹的空间。当前保留有限扫描和递归两种写法，状态生成原型未纳入内置函数。

### 用显式按需遍历组合短操作

在确定[现行截取规则](#由截取函数启用按需遍历)之前，曾用闭包原型比较一套显式按需遍历的写法。原型先用 `stream()` 选择按需遍历，再用管道传递各阶段。参考实现对开始读取和何时结束的处理如下。

| 实现 | 值得借鉴的行为 |
| --- | --- |
| Kotlin [`Sequence.scan`](https://github.com/JetBrains/kotlin/blob/v2.1.21/libraries/stdlib/common/src/generated/_Sequences.kt#L2514-L2537) | `asSequence().scan(0, step).take(3).toList()` 把选择按需、扫描、截取和收集分开。实测含初值共取三项，只更新两次。从 `List` 创建的序列可以重读，每次重新执行步进。由 `Iterator` 创建的版本只能读一次。 |
| Java 8 [`Stream.limit`](https://docs.oracle.com/javase/8/docs/api/java/util/stream/Stream.html#limit-long-) | `iterate(0, next).limit(3).collect(toList())` 也只更新两次。`findFirst()` 找到匹配项就停止请求。`reduce()` 即使已经选定终值，仍会遍历全部输入。 |
| Python [`accumulate`](https://docs.python.org/3.11/library/itertools.html#itertools.accumulate) 与 [`takewhile`](https://docs.python.org/3.11/library/itertools.html#itertools.takewhile) | 用 `islice` 截取时可停止扫描。跳过扫描产生的初值，再用 `takewhile` 取小于 3 的项，得到 `[1]`。截取已经读取并丢弃了 3。从同一个迭代器继续读，下一项是 102。 |
| Reactor [`Flux.takeWhile`](https://github.com/reactor/reactor-core/blob/v3.7.6/reactor-core/src/main/java/reactor/core/publisher/Flux.java#L9359-L9374) 与 [`Flux.takeUntil`](https://github.com/reactor/reactor-core/blob/v3.7.6/reactor-core/src/main/java/reactor/core/publisher/Flux.java#L9324-L9342) | `takeWhile` 舍弃首个使条件为假的值，`takeUntil` 保留首个使条件为真的值。 |

[闭包试验](../../tools/probes/stop/sequence.hxe)用 `@stream`、`@scan` 和 `@take_until` 得到前缀 `[1,3]`，换成 `@take_while` 可得到 `[1]`。对只有起点和步进的递推，`@iterate` 先产出初值，由下游截取决定终点。27 出发取到 1 为止得到 112 项，`@take(1)` 只读初值。若一直未到终点，最终仍会报 `Limit`。

这个试验还核对了三处边界。`@take(0)` 跳过所有回调体，输入本身的构造错误仍会报告。同一个按需值可以从头读取，回调每次都会重新执行。用空数组表示读取结束，成功读取则返回 `[值,下一位置]`，因此 `null` 和空数组都可以作为读到的值。参见[复跑命令](../maintenance/test-sources.md#显式按需遍历)。

实际需求集中在从数组中按条件取前缀，现版把这些行为放进已有的调用组合里。公开的按需值还需要约定重复读取、边界错误和跨行保存。试验中的按数量停止也没有进入现版的 `take`。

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

这组旧数据测的是按项生成配对的收益，当时 `map` 仍会保留全部乘积。

| 配对数 | 点积 | 先把 `zip` 结果绑定到变量 | `zip` 直接传给 `map` | `window` 直接传给 `map` |
| ---: | ---: | ---: | ---: | ---: |
| 8,192 | 732,940,640,256 | 1.32 MB | 472 KB | 470 KB |
| 32,768 | 46,911,422,365,696 | 5.06 MB | 1.65 MB | 1.65 MB |

用普通形参 `p => first(@p) * last(@p)` 对照 `42159d7` 和 `4582f11`。前者直接映射和先绑定的堆峰值相同。后者逐对生成后，32,768 对的直接映射少用了约三分之二的峰值空间。分配次数只从 65,828 降到 65,826，因为每对仍要交给回调，两列输入和 `map` 的乘积数组也仍要保存。

**绑定两个输入向量仍能逐对生成。** 仍用普通形参，先给两个向量命名、核对长度，再直接映射 `zip` 的结果。把输入换成 0 到 32,767 的升序列和 32,768 到 1 的降序列，当时的堆峰值从 5.58 MB 降到 1.65 MB。改用下标取数也是 1.65 MB，分配次数只有 296 次，逐对生成用了 65,832 次。

**整数乘积可以直接求和。** 当内置 `sum` 或 `mean` 直接接收内置 `map` 的结果时，求值器保持所有回调的执行顺序和计费，在结束时再检查聚合的结果。先用宽整数精确累加，最后决定整数和是否溢出。遇到浮点数后保留后续数值和舍入所需的信息，以便按原规则缩放重算。整批全是浮点数时仍有一批数值需要暂存。

| 32,768 个映射结果 | 保留 `map` 结果的堆峰值 | 直接聚合的堆峰值 |
| --- | ---: | ---: |
| 先绑定两列、检查长度、解构配对后求整数点积 | 1.65 MB | 1.13 MB |
| 每项都是浮点数 | 600 KB | 338 KB |
| 最后八项是浮点数 | 601 KB | 110 KB |

以相邻两版 release hxe [复测](../maintenance/test-sources.md#直接聚合对照)，计时另测每次进程运行 48 行相同输入，取 17 轮中位数。整数点积约从 70.3 降到 66.5 毫秒，末尾有浮点的情况约从 87.0 降到 82.9 毫秒。全是浮点数的均值约从 47.8 增到 52.9 毫秒，全整数的简单映射约从 20.2 增到 21.6 毫秒。收益首先体现在峰值空间，时间取决于回调和数值的分布。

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

点积沿用上文的升序列和降序列，结果是 5,864,062,009,344。旧版按下标取数分配 297 次，三种写法的堆峰值都是 1.65 MB。加上直接聚合后，同一批输入的普通形参、数组形参和下标取数分别分配 65,818、283 和 282 次，堆峰值都是 1.13 MB。相邻差的两种配对方式都得到 8,191 个 1。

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

### 重复查组值得先建索引吗

沿用前七天的 6,099 条航班，先按航线分出 186 组。每次查询返回该航线的所有原下标，查不到时返回 `null`。由于机场代码固定为三个 ASCII 字母，两个代码用 `/` 相连可以作唯一文本键。这一表示依赖输入约定。

[端到端对照](../maintenance/test-sources.md#反复查航线对照)比较三种写法。内置 `lookup` 每次验证整张关联列表。脚本二分先排序一次，再用 `eq` 和 `lt` 缩小搜索区间。批量写法把查询与数据放进同一次 `collect_by`，组内选第一条数据，最后恢复查询次序。三者都逐字节对照独立预期。

| 数据与查询次数 | 内置 `lookup` | 先排序，再二分查找 | 批量分组 |
| --- | ---: | ---: | ---: |
| 186 个航线键，1 次 | 3.97、4.10 | 4.07、3.97 | 4.23、4.08 |
| 186 个航线键，64 次 | 3.98、3.99 | 4.31、4.19 | 4.23、4.21 |
| 186 个航线键，512 次 | 4.51、4.42 | 5.94、5.86 | 4.72、4.66 |
| 256 个合成键，256 次 | 1.00、1.00 | 1.72、1.73 | 1.33、1.34 |
| 1,024 个合成键，128 次 | 1.25、1.23 | 1.71、1.69 | 2.09、2.09 |
| 4,096 个合成键，48 次 | 1.92、1.89 | 2.54、2.51 | 5.83、5.79 |

每格是两轮整进程计时的中位数，单位为毫秒，包含解析、数据准备和输出。计时范围内，逐次用 `lookup` 通常更快。把 4,096 个合成键的查询增加到 256 次，逐次 `lookup` 超出工作额度，[批量版](../../tools/probes/storage/lookup-batch.hxe)在原生和 WASI 都能返回全部结果。批量测试还覆盖了数值与同名文本、嵌套数组、`NaN` 和 `null` 键，并区分了未匹配与匹配到空值。

这些方案有不同的输入要求。脚本二分依赖键是文本且唯一，批量版按集合规则归组，并接受重复键。通用的索引若进入求值器，还须选择何时验证全部条目，并核对验证与查找如何计量。现有样本支持保留文本 `lookup`，在查询可以提前收集时用脚本解决大批量匹配。

## 逐题速查

| 题目 | 容易表达的部分 | 输入前提或实现代价 |
| --- | --- | --- |
| [词频](../examples/text-and-groups.md#word-frequency) | 一个排序键同时表达频数降序、同频按词升序 | 按空格切分并去掉空串，标点仍保留在词中 |
| [变位词](../examples/text-and-groups.md#anagrams) | 将排序后的字母用作分组键，保留原词和并列组 | 排序时必须保留重复字母，否则 `eat` 和 `teat` 会被误分到一起 |
| [游程编码](../examples/text-and-groups.md#run-length-encoding) | `chunk_by` 切出连续段，`flat_map` 展开每段 | 合并不相邻的同一字符就无法还原原文 |
| [回文](../examples/text-and-groups.md#palindrome-detection) | 用 `==` 直接比较字符数组和反转结果 | 示例只保留英文字母和数字。推广到其他文字时，要先决定怎样处理组合字符 |
| [全字母句](../examples/text-and-groups.md#pangram-checker) | 用 `all` 判断是否齐全，用 `filter` 配合取反列出缺项 | 每个字母都可能重新搜索整句。示例的字母表固定为 26 个字母 |
| [最长公共子串](../examples/text-and-groups.md#longest-common-substring) | 按长度递减生成候选，`take_until` 截到第一个匹配 | 最坏仍有平方数量的候选。同长度的一批候选先完整生成，并列时选首段中起点较早的 |
| [Luhn 校验](../examples/text-and-groups.md#luhn-test-of-credit-card-numbers) | 从右端配上下标，用同一映射处理各位数字 | 整数转文本会丢失前导零。这里只接受题目给出的非负整数格式 |
| [凯撒密码](../examples/text-and-groups.md#caesar-cipher) | 字符位置加偏移后用 `%` 循环回到字母表开头 | 示例只接受大写英文字母和 1 到 25 的偏移 |
| [文本折行](../examples/text-and-groups.md#word-wrap) | 逐词累计当前行宽，超限时提交整行 | 贪心方案不拆分长单词，也不保证全局排版最优 |
| [分组排名](../examples/records-and-statistics.md#top-rank-per-group) | 各组内稳定排序后取前几行，再展开成一张表 | 整组都要排序。并列时按输入顺序截取，名额不会自动增加 |
| [倒排索引](../examples/records-and-statistics.md#inverted-index) | 每份文件内先去重，按词收集文件名，再逐词筛选 | 每查一个词，`lookup` 都要检查整个关联列表。未命中的词和空查询有不同的含义 |
| [每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month) | 筛出星期五，按年月切段，取每段末项 | 依赖日期递增。乱序时同月可能分成多段，末项也未必最晚 |
| [中位数](../examples/records-and-statistics.md#averagesmedian) | 过滤缺失值后排序，奇数项直接取原值 | 偶数项要求均值，结果为浮点数。没有观测值时返回 `null` |
| [最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum) | 用两层归约累加并比较每个片段，只切出获选片段 | 比较次数随长度平方增长。单个最小整数返回空片段，累加越界仍会报错 |
| [Kadane 线性扫描](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan) | 维护当前片段和最佳片段的和与边界，全负时返回 `[0,[]]` | 归约状态固定为五个数，配对时仍会生成下标列。并列时保留先出现的片段，包括零和前缀 |
| [累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation) | 三项状态就能更新均值和离均差平方和 | 每一步同时用到旧均值和新均值。总体方差除以项数，最后才格式化 |
| [向量点积](../examples/sequences-and-matrices.md#dot-product) | 配对、相乘、求和与公式对应 | `zip` 在较短一端结束，必须事先决定维度不同时怎么办 |
| [矩阵转置](../examples/sequences-and-matrices.md#matrix-transposition) | 内层函数捕获列号，逐行提取同一列 | 检查参数和行的类型、行宽一致；空矩阵和零列矩阵都转成 `[]`，结果无法恢复原形状 |
| [螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix) | 从 0 起填数，按格子所在的环和环内偏移直接计算数值 | 方阵边长是输入参数。每格只求一次到边界的最小距离，无需逐步转向和更新坐标 |
| [多边形面积](../examples/sequences-and-matrices.md#shoelace-formula-for-polygonal-area) | 先拆一条边的两个点，再拆每个点的两个坐标 | 顶点须沿边界排列。要计入末点连回起点的边，所有项相加后才取绝对值 |
| [罗马数字解码](../examples/sequences-and-matrices.md#roman-numeralsdecode) | 用关联列表查符号值，再按相邻大小决定正负 | 末项没有右邻，需要单独处理。相邻比较不验证规范写法，调用者须保证输入合法 |
| [罗马数字编码](../examples/sequences-and-matrices.md#roman-numeralsencode) | 按降序取符号值，用 `range` 重复拼接符号 | 按常见的 1 到 3999 范围贪心编码。符号表必须先列出减法组合 |
| [区间压缩](../examples/sequences-and-matrices.md#range-extraction) | 用数值减下标，连续整数就有相同的分段键 | 输入须严格递增，恰好两项的连续段仍要逐项列出 |
| [区间展开](../examples/sequences-and-matrices.md#range-expansion) | 按短横线前是否有数字区分分隔符与负号 | 只接受区间压缩产生的升序整数格式。右端点单独追加，避免最大整数加一溢出；不验证一般输入 |
| [毕达哥拉斯三元组](../examples/sequences-and-matrices.md#pythagorean-triples) | 先由平方和生成候选斜边，再用等式和周长筛选 | 双重枚举适合上限 100。求本原组时，正整数三元组只需检查 `gcd(a,b)` |
| [矩阵乘法](../examples/sequences-and-matrices.md#matrix-multiplication) | 按行列坐标组合两个矩阵中的元素，再对乘积求和 | 检查参数和行的类型、非空、行宽一致及维度相容，不满足时返回 `null`。列表无法表达零行矩阵的列数，因此示例不接受空矩阵和零列矩阵；元素须为数值 |
| [阶乘](../examples/stepwise-algorithms.md#factorial) | 用 `scan` 依次求出整列阶乘 | 初值不在结果里，要补上 0! |
| [斐波那契数列](../examples/stepwise-algorithms.md#fibonacci-sequence) | 用两个相邻值表示递推状态 | 取每步的第一项，要让第一次更新恰好给出第 0 项 |
| [杨辉三角](../examples/stepwise-algorithms.md#pascals-triangle) | 两端补零后配对求和，边缘和内部用同一条规则 | `scan` 不含初值，要单独补回第一行 |
| [一维细胞自动机](../examples/stepwise-algorithms.md#elementary-cellular-automaton) | 用 `window(3)` 取左右邻居与当前细胞，再查询规则表 | 两端补零，示例使用有限宽度。规则表将位模式写成文本键 |
| [括号配对](../examples/stepwise-algorithms.md#balanced-brackets) | `scan` 接 `take_until` 处理到第一个负深度 | 输入仍先拆成字符数组，结果也保存了检查过的深度 |
| [平衡下标](../examples/stepwise-algorithms.md#equilibrium-index) | 前缀和与原值配对，用 `filter_index` 直接取下标 | 前缀和包含当前值，左侧求和要扣除它。还要保存整列前缀和 |
| [编辑距离](../examples/stepwise-algorithms.md#levenshtein-distance) | `zip` 对齐上一行的相邻两项，`scan` 传递当前行的左邻 | `scan` 不输出初值，要补回首列。只保留前后两行可以求距离，无法直接回溯编辑步骤 |
| [逆波兰表达式计算](../examples/stepwise-algorithms.md#parsingrpn-calculator-algorithm) | `scan` 展示每个 token 处理后的栈，另用 `reduce` 检查栈深度 | 前置检查可排除非法 token、栈下溢和最终栈长度错误，仍需处理整数转换和算术溢出 |
| [冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence) | `scan` 接 `take_until`，保留终值 1 并停止步进 | 仍须给定步数上限并另行加回初值。上限不足时只返回前缀，大整数折半要留意浮点精度 |
| [汉诺塔](../examples/stepwise-algorithms.md#towers-of-hanoi) | 递归返回两段子问题的移动，再接上移动最大盘的那一步 | 移动数随盘数指数增长，递归深度也随盘数增加 |
| [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence) | 先选最长前驱再扩展，保留当前最佳路径表 | 并列时优先较早的末项，再比较前驱。候选检查随长度平方增长，路径和路径表仍会复制 |
| [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers) | 维护乘 2、3、5 的三个候选下标，同时推进并列的最小值 | 单数组的复制量随项数平方增长。分块脚本可在同一额度下处理数千项 |
| [Josephus 问题](../examples/stepwise-algorithms.md#josephus-problem) | 用幸存者递推式逐步增加人数，不必模拟淘汰名单 | 示例采用从 0 开始的编号，题目也给出从 1 开始的说法 |
| [Dijkstra 算法](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 归约选出距离最小的未访问节点，再更新邻居和访问标记 | 方阵和非负边权由调用方保证。时间和邻接矩阵空间均为 `O(V²)`，不可达的距离保持 `null` |
| [笛卡尔积](../examples/combinatorics-and-functions.md#cartesian-product-of-two-or-more-lists) | 用初值 `[[]]` 表示一种空组合，每一步扩展已有组合 | 最后一组为空时结果为空，之前各步仍会生成中间组合 |
| [幂集](../examples/combinatorics-and-functions.md#power-set) | 从 `[[]]` 开始，保留已有子集，再逐一添加新元素生成另一组子集 | 先去重。每多一个不同元素，结果的子集数就翻倍 |
| [N 皇后](../examples/combinatorics-and-functions.md#n-queens-problem) | 逐列扩展部分棋盘，只留下不冲突的行号 | 搜索逐层保存合法的部分棋盘，规模随棋盘扩大迅速增长；示例适合小棋盘计数 |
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
