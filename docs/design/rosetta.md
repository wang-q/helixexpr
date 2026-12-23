# 从 Rosetta Code 看 HelixExpr 的表达能力

[设计原则](README.md) · [运行示例](../examples/README.md#按主题选示例) · [按应用场景比较语言](comparison.md)

这些题里，最能说明 HelixExpr 特点的是三种看起来相似的操作。统计词频要知道每个词出现了几次，寻找变位词要拿到每组的原词，游程编码还要知道同一个字符在哪些地方重新出现。例如变位词用排序后的字母分组，分好组就可以丢掉键，留下原词。

**先确定结果里要保留什么，再选择函数。** 要计数用 `frequency`，要按字符数组收集原词用 `collect_by`，要保留连续段用 `chunk_by`。配对时也有类似的选择。相邻差可以直接用 `window`，罗马数字解码却还要处理没有右邻的末项。

[分组与顺序](#分组时哪些信息不能丢) · [配对与边界](#配对时两端怎样处理) · [递推与规模](#递推时先问要返回多少项) · [语言边界](#这些例子揭示的语言边界) · [改进顺序](#哪些边界值得优先处理) · [实测结果](#数组操作的实测结果) · [解构与分组](#数组解构与分组) · [逐题速查](#逐题速查)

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

### 输出很短，过程也可能很长

笛卡尔积从一种空组合 `[[]]` 开始。若三组候选值的数量依次为 2、2、0，每轮产生的组合数依次是 2、4、0。若把空组放到最前面，三轮都是 0。两次最终结果相同，中间工作量不同。这也解释了为何只检查输出行数不足以估计[资源消耗](../spec/diagnostics.md#资源限制)。

括号配对中，`scan` 生成每一步的深度，读者能看到 `][` 的第一步已经走到 −1。后续的 `all` 可以在发现负数时停止，但这时深度数组已经算完。[示例里的 `reduce` 对照](../examples/stepwise-algorithms.md#balanced-brackets)只保留当前深度和是否曾经为负，省去完整轨迹；归约本身仍会遍历输入。

## 这些例子揭示的语言边界

**回调能否像顶层程序一样，先写几条语句，再用一个表达式给出结果？** 另外两个需求是按键选出一条记录，以及让带状态的遍历在得出答案时停止。三件事都可以沿用现有的 `list`、闭包和按值调用。

用 [`ast::parse`](../../src/ast.rs) 检查[逐题速查](#逐题速查)对应的 53 段主程序。同一题的两种在线解法各算一段，普通调用和管道写法合计，不含命令行对照。下面统计的是源码中的写法，运行次数取决于输入。

| 在程序里找什么 | 出现在哪些地方 | 需要判断什么 |
| --- | --- | --- |
| 21 段用了数组形参 | 点积、词频、累计标准差等 | [定长解构](#数组解构能省去哪一步)已经能给输入和状态的各项命名。计算中途产生的临时值怎么办？ |
| 6 段在函数体内直接调用刚写出的 Lambda，共 8 处 | Kadane 和 Hamming 各两处，转置、螺旋矩阵、Dijkstra、背包各一处 | 有几处只是为了[给中间结果取名](#函数体里怎样给中间结果取名)？ |
| 4 段对 `sort_by` 的结果直接取 `first`，共 5 处 | 最长公共子串、最大连续子段和、最长递增子序列两处、Dijkstra | 要排出名次，还是只要[并列第一的某一条](#只取一条记录需要排序吗)？ |
| 13 段用了 `reduce`，12 段用了 `scan`，编辑距离两者都用 | 括号配对、冰雹数列、Hamming 数列等 | 何时可以[停止更新](#什么时候可以停止递推)？需要[保留多少状态](#哪些中间数组可以省去)？ |

下文的候选方案供设计讨论，命令行对照展示现版行为。数据表示和失败处理另见 [`list` 的四种用途](collections.md#同一个-list-的四种用途)、[矩阵与分组键](#哪些信息需要随值传下去)和[转换错误](#哪些错误能在表达式里处理)。

### 函数体里怎样给中间结果取名

[累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)里，新计数和新均值本来就要进入结果数组。把 `as @k` 和 `as @next` 写在相应元素后面，下一项就能用它们。这种写法很合适。

[螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix)里，每格先求所在的环 `layer`，再求边长 `side`，最后只返回格子里的数。示例用 `([layer,side] => …)([…])` 给两个中间值取名。读者先读使用它们的公式，最后才看到定义。实参里又算了一次到边界的最小距离。

把六段程序里的八处立即调用分别改写，用原题输入对照，都能得到相同结果。各自付出的代价不同。

| 回调 | 现版可以怎样组织 | 取舍 |
| --- | --- | --- |
| [Kadane](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan)、[Hamming](../examples/stepwise-algorithms.md#hamming-numbers) | 在新状态的前几项绑定中间值。Kadane 还可以在顶层直接解构最终状态 | Kadane 的新和与新起点正好是前两项。Hamming 要在 `min` 的三个实参里分别绑定候选，再绑定最小值，四个名字都挤在第一项 |
| [Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm)、[背包](../examples/combinatorics-and-functions.md#knapsack-problem0-1) | 在 `if` 条件中保存候选节点，或在比较两种方案时保存当前格、来源格和新分数 | Dijkstra 可以顺便处理没有候选节点的情况。背包则把三个定义放进了一次比较 |
| [转置](../examples/sequences-and-matrices.md#matrix-transposition)、螺旋矩阵 | 转置可以先检查各行类型，再重复读取首行宽度。螺旋矩阵可以把环号、边长和格子的值依次放进数组，用 `last` 取末项 | 前者多遍历一次，后者为每个格子构造了临时数组 |

把绑定挪进条件时，还要留意[作用域](../spec/evaluation.md#引入绑定)。下面第一次读到了数组长度。第二次只在条件前加了一道类型检查，结果却变成了 100。

```console
$ hxe -E '100 as @n; map([[2,3]],xs=>if((count(@xs) as @n)>0,@n,0))'
2
$ hxe -E '100 as @n; map([[2,3]],xs=>if(is_list(@xs) and (count(@xs) as @n)>0,@n,0))'
100
$ hxe -E '100 as @n; map([[2,3]],xs=>if(is_list(@xs),if((count(@xs) as @n)>0,@n,0),0))'
2
```

`and` 的右侧可能跳过，里面的绑定只在右侧可见。即使本次实际执行了右侧，真分支里的 `@n` 也已在绑定时指向外层。去掉外层的 100 且未提供同名输入，第二条在绑定时就报 `UnknownName`。第三条把取长度放到通过检查的分支里，保留了原来的作用域。

**一个表达式里就能连续计算和绑定。** 第一条把绑定写进算式，第二条先构造数组再取末项。第三条尝试在圆括号里独立写一条绑定语句，现版在分号处报错。

```console
$ hxe -E 'map([2],x=>(@x+1 as @y)*@y)'
9
$ hxe -E 'map([2],x=>last([@x+1 as @y,@y*@y]))'
9
$ hxe -E 'map([2],x=>(@x+1 as @y; @y*@y))'
hxe: Syntax at bytes 22..23
```

这条短公式用第一种写法就够了。[复合语句试验](blocks.md)保留圆括号的分组规则，把第三条改成 `map([2],x=>{ @x+1 as @y; @y*@y })` 后也得到 `[9]`。更适合分行的是螺旋矩阵。下面的草案按计算顺序写出环号、边长和环的起始值，只求一次最小距离。实际填格时还要加上格内偏移。

```text
c => {
  min([@r, @c, @n - 1 - @r, @n - 1 - @c]) as @layer;
  @n - 2 * @layer as @side;
  @n * @n - @side * @side
}
```

[六道题的试验](blocks.md#试验范围)都能把临时定义留在使用它们的块内。[背包题](blocks.md#背包问题里的条件分支)同时用到两层块。外层是每次更新的函数体，内层只在物品放得下时才查表、计算新分数。两处都按顺序执行，取末尾没有分号的表达式作为结果。[数组元素和实参的作用域试验](blocks.md#数组元素和实参要不要各开一层)表明，累计标准差和编辑距离仍需要在数组元素或实参之后使用刚引入的名字。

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

第二条只在分数严格更高时换人。把四道题的五处排序取首项都换成这种归约，原题结果一致。若取键需要计算整条路径的代价，还要把已算出的最佳键跟记录一起保存。

第三条只为排序而取负，就可能使[最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum)的穷举写法在单个最小整数上失败。日期、文本和数组键也无法用取负实现降序。现版可以配上原下标，按 `[键,-下标]` 升序排序后取末项。并列时下标最小的排在最后，代价是生成下标列和复合键。

**航班对照。** 按[纽约航班样本](../maintenance/test-sources.md#航班样本)的文件顺序，把全月 27,004 个里程放入一次求值。要找里程最远的第一班，返回从 0 开始的行下标和里程。31 班同为 4,983 英里，三种写法都选中 `[162,4983]`，即第一班 JFK 到 HNL 的航班。

| 在同一列里程上选一班 | 堆峰值 | 分配次数 |
| --- | ---: | ---: |
| 配上下标，按里程取负排序，取首项 | 6.02 MB | 108,365 |
| 配上下标，用 `reduce` 保留当前最佳的一对 | 2.78 MB | 108,352 |
| 先用 `max` 取里程，再用 `filter_index` 找出所有并列下标，取首项 | 2.77 MB | 54,342 |

三种写法都包含拆分和整数转换。前两种还要构造下标列，第三种利用了输入只有一个数值列的特点。用 Linux x86_64 上的 release 版 hxe [各复测两次](../maintenance/README.md#跨版本和堆分配复测)，先按独立预期核对结果，再量整进程的堆峰值和分配次数。表中没有测量候选函数，也没有比较用时。

**候选函数 `min_by(xs,key)` 和 `max_by(xs,key)` 返回原元素。** 建议按输入顺序为每项取键一次，立即按 [`sort_by` 的键顺序](../functions/higher-order.md#排序键的顺序)检查，只有严格更优时才替换当前的键和元素。并列保留第一项，遇到非法键或回调错误即停。`[]` 返回 `null`，`null` 输入沿用高阶函数的[空值规则](../functions/higher-order.md#实参和回调何时执行)。

按这个约定，`[["A",5],["B",5]] | max_by([name,score]=>@score)` 应选中 `["A",5]`。取键只读分数，姓名跟着原记录一起返回。即使第一条已经达到最高分，后面各条仍须取键和检查。

这里需要明确决定空键的地位。按排序规则，`min_by([null,3],x=>@x)` 会选中 `null`，而 [`min([null,3])`](../functions/numbers.md#数值与缺省值) 会跳过空值，得到 3。数值键中的 `NaN` 排在其他数值之后。Dijkstra 应先筛掉不可达节点。若要所有并列答案，或像[分组排名](../examples/records-and-statistics.md#top-rank-per-group)一样要前三名，仍需保留更多候选。

### 什么时候可以停止递推

先看无需记住上一步的情况。[凯撒密码](../examples/text-and-groups.md#caesar-cipher)用 `first(filter_index(…))` 找字母位置。若只要第一个匹配位置，也可以数一数开头有几项未匹配。

```console
$ hxe -E 'any([1,"bad"],x=>int(@x)>0)'
true
$ hxe -E 'first(filter_index([1,"bad"],x=>int(@x)>0))'
hxe: Type at bytes 32..35 (Cannot convert the text argument to an integer)
$ hxe -E 'count(take_while([1,"bad"],x=>int(@x)<=0))'
0
```

第一项已经满足条件，`any` 只告诉我们找到了。`filter_index` 要找全所有下标，所以仍会检查第二项。第三条得到下标 0，省掉后续检查，但要保存未命中的前缀。没有匹配项时得到数组长度，调用者要另行判断。

[括号配对](../examples/stepwise-algorithms.md#balanced-brackets)要在深度第一次变成负数时判错。[冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence)要把第一次得到的 1 也收进轨迹。两者都要根据**已经更新的状态**决定还要不要读下一项。`any` 和 `all` 可以提前停止，但谓词只收到当前项。`reduce` 和 `scan` 能传递状态，却会处理全部输入，除非求值失败。

```console
$ hxe -E 'scan([1,2,3],0,(s,x)=>print(@s+@x)) | take_while(n=>@n<3) | str()'
1
3
6
[1]
$ hxe -E 'scan([1,"bad"],0,(s,x)=>@s+int(@x)) | take(1)'
hxe: Type at bytes 27..30 (Cannot convert the text argument to an integer)
$ hxe -E 'reduce([1,"bad"],0,(s,x)=>if(@s>=1,@s,@s+int(@x)))'
1
$ hxe -E 'scan(range(200000),0,(s,x)=>@s+1) | take(1)'
hxe: Limit at bytes 0..4 (Evaluation work budget exceeded)
```

第一条在检查前缀前已经打印了 6。第二条用不到第二项，转换仍会报错。第三条在回调内用 `if` 跳过转换，回调依然执行两次。最后一条只要求一个数，仍用尽了[工作量额度](../spec/diagnostics.md#工作量和容量)。若预先知道只需一步，可以把 `range(200000)` 缩成 `range(1)`。若停止位置取决于计算结果，就没有这个前提。把现有管道自动改成按需求值会改变输出、首次错误和额度检查，违反[优化约束](../spec/evaluation.md#优化约束)。

**递归也能按条件停止，但要消耗调用深度。** [最大公约数](../examples/combinatorics-and-functions.md#greatest-common-divisor)的两个输入换成相邻的斐波那契数，49 次取余后得到 `[1,0]`。每次递归还要进入条件和参数表达式，超过了[运行时深度](../spec/diagnostics.md#深度)。改用 100 步的归约能算完，最后 51 次只把结果传下去。

```console
$ hxe -E '((self,a,b)=>if(@b==0,@a,@self(@self,@b,@a%@b))) as @g; @g(@g,20365011074,12586269025)'
hxe: Limit at bytes 16..18 (Nesting depth exceeds 96)
$ hxe -E 'reduce(range(100),[20365011074,12586269025],([a,b],i)=>if(@b==0,[@a,@b],[@b,@a%@b])) | str()'
[1,0]
```

**候选方案是让有限遍历显式检查终止条件。** 可先用 `reduce_until(xs,initial,step,done)` 讨论只返回终态的情况。需要轨迹时再对照 `scan_until`。初值、步进函数和判断函数仍是普通实参。对非空输入，先用 `done` 检查初值。之后每次用 `step` 把当前状态和一项输入变成新状态，随即用 `done` 检查它，得到[真值](../spec/operators.md#真假)就停。轨迹保留命中的新状态，和 `scan` 一样不含初值。输入用尽时返回实际算出的结果，调用者可以检查终态。

下面是最大公约数的候选写法。把取余和终止条件分开后，步进函数只在除数非零时执行。

```text
range(100)
  | reduce_until([20365011074,12586269025],
      ([a,b],i) => [@b, @a % @b],
      [a,b] => @b == 0)
```

| 检查点 | 要求 |
| --- | --- |
| 空数组、缺失数组 | 沿用 [`reduce` 和 `scan` 的规则](../functions/higher-order.md#实参和回调何时执行)，两个回调体都不执行 |
| 初值已是 1 的冰雹数列 | 不执行步进，调用方加上起点后只得到 `[1]` |
| 从 27 出发，最多 2 步或 120 步 | 分别执行 2 次和 111 次步进。加回起点后分别以 41 和 1 结束 |
| 上面的最大公约数 | 49 次步进，含初值共检查 50 次，不再对 0 取余 |
| 输入为 `[1,"bad"]`，累计值达到 1 即停 | 跳过第二项的 `int`。若改成 `[1,int("bad")]`，构造输入时就应失败 |

这里仍需要有限的输入和[完整的序列构造额度](../spec/diagnostics.md#工作量和容量)。[现有高阶调用](../../src/higher_order.rs)只登记一个回调。试验两个回调时还要确定检查两个函数值的先后、错误所指的调用和下标。

递归的写法另有取舍。`100 as @n; (x=>@n) as @n; @n(0)` 得到 100，[闭包](../spec/functions.md#闭包)捕获的是之前的同名值。若让 `as` 自动引入递归名字，这个脚本的含义就会改变。即使用独立的方式简化 `@self(@self,…)`，上面的深度问题仍在。[汉诺塔](../examples/stepwise-algorithms.md#towers-of-hanoi)每层还要合并两次递归的结果，提前停止一次遍历也省不掉题目要求的移动记录。

### 哪些中间数组可以省去

| 想省去的内容 | 现版能做什么 | 仍然要付出的代价 |
| --- | --- | --- |
| 前几轮的完整状态 | [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence)最后只读 `last(@states)`，可以改用 `reduce`，直接在最终路径表中选最长项 | 每一轮仍要查此前的路径。对合法的二元函数 `@f`，`last(scan([],7,@f))` 得 `null`，`reduce([],7,@f)` 得 7，改写前要检查初值 |
| 只用一次的配对和窗口 | 整数 `range`、`zip`、`window` 直接交给遍历时可以[按项读取](#点积需要同时保存多少对数) | `zip` 的各列已经求值。浮点 `range` 还要检查步进是否停滞，现版会生成整列 |
| 持续增长的前缀 | [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers)已经用 `reduce` 丢弃旧状态 | `concat` 每步都写入新数组的全部位置。即使上一轮随即释放，累计复制量仍按平方增长 |
| 传给 `sum` 的乘积数组 | [点积](../examples/sequences-and-matrices.md#dot-product)可以逐对取数 | `reduce` 里逐项用 `+` 会改变整数溢出、浮点补偿和空值处理，见 [`sum` 的规则](../functions/numbers.md#sum-和-mean) |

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

第一条若要算完，仅拼接就得写入 `1 + … + 1500 = 1,125,750` 个位置。第二条能直接生成每个值，Hamming 数列却需要按下标回读前缀。要改善它，应研究怎样在保留[旧值和闭包快照](../spec/functions.md#闭包)的前提下追加元素，并单独考虑工作量计费。只延后生成输入无法省去这些复制。

后两条说明了另一种限制。`sum` 可以让 1 和 −1 抵消，逐项相加在第二项就溢出。若优化 `map` 后接 `sum`，须保留原有的数值算法、回调顺序和报错时机。

### 哪些信息需要随值传下去

**矩阵的列数。** [转置](../examples/sequences-and-matrices.md#matrix-transposition)把 `[[],[]]` 变成 `[]` 后，再转置一次也无法恢复原来的两行。已知各行合法时，用 `[列数,行数组]` 就能保留零行矩阵的形状。行数从行数组读取，无须再存一份。

```console
$ hxe -E '([w,rows]=>[count(@rows),map(range(@w),i=>map(@rows,r=>item(@r,@i)))]) as @t; [@t([0,[[],[]]]),@t(@t([0,[[],[]]]))] | str()'
[[2,[]],[0,[[],[]]]]
```

这个约定可以在脚本里传递。若多步计算都要信任同一次行宽和类型检查，再评估[让值携带结构保证](collections.md#让值携带结构保证)的收益。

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

如果一行有五个金额，只想标出其中一个坏字段并保留其余四个，跳过整行会丢数据。值得先试验**显式报告转换结果**的函数，分别验证缺失、合法的 0、格式错误和越界。直接把失败变成 `null` 会让 [`sum`](../functions/numbers.md#数值与缺省值) 悄悄跳过这笔金额。保留 `int` 的现有诊断，资源超限和宿主失败仍应向外报告。

### 哪些边界值得优先处理

1. **先验证按键选一条记录。** 用航班、最长递增子序列和 Dijkstra 对照 `min_by`、`max_by` 与[现有写法](#只取一条记录需要排序吗)，核对并列、空键、`NaN`、最小整数和首次错误。若只优化 `first(sort_by(…))`，仍需处理降序取负和并列次序的问题。
2. **验证带状态的遍历能否按条件停止。** 先看括号配对和最大公约数，再看冰雹数列是否值得另设保留轨迹的形式。对照[终止条件](#什么时候可以停止递推)核对步进次数、输出和首次错误，保留现有 `scan`、`reduce` 的行为。
3. **让表达式位置也能容纳多条语句。** [复合语句草案](blocks.md)让回调和条件分支都能按计算顺序给[中间值](#函数体里怎样给中间结果取名)取名。每个块都建立[新的词法作用域](blocks.md#块的词法作用域)。六题已经试写，正式实现时要核对同名遮蔽、闭包捕获、末尾分号、静态调用检查和宿主输出。
4. **分别收集其余需求。** 字段级转换失败要看保留同一行其他字段的任务。矩阵形状、非文本键和增长中的数组要分别看跨步校验、重复查询和追加开销。现有证据还不足以要求通用惰性序列、独立矩阵或字典类型、通用异常捕获和递归语法。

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

| 题目 | 容易表达的部分 | 输入前提或实现代价 |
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
| [最大连续子段和](../examples/records-and-statistics.md#greatest-subsequential-sum) | 枚举所有片段，允许空片段 | 片段数量随长度平方增长，复制的元素总量随长度立方增长。若片段和恰好是最小整数，排序键取负会溢出 |
| [Kadane 线性扫描](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan) | 维护当前片段和最佳片段的和与边界，全负时返回 `[0,[]]` | 归约状态固定为五个数，配对时仍会生成下标列。并列时保留先出现的片段，包括零和前缀 |
| [累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation) | 三项状态就能更新均值和离均差平方和 | 每一步同时用到旧均值和新均值。总体方差除以项数，最后才格式化 |
| [向量点积](../examples/sequences-and-matrices.md#dot-product) | 配对、相乘、求和与公式对应 | `zip` 在较短一端结束，必须事先决定维度不同时怎么办 |
| [矩阵转置](../examples/sequences-and-matrices.md#matrix-transposition) | 内层函数捕获列号，逐行提取同一列 | 检查参数和行的类型、行宽一致；空矩阵和零列矩阵都转成 `[]`，结果无法恢复原形状 |
| [螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix) | 从 0 起填数，按格子所在的环和环内偏移直接计算数值 | 方阵边长是输入参数。内层重复计算到边界的距离，换来无需逐步转向和更新坐标 |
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
| [括号配对](../examples/stepwise-algorithms.md#balanced-brackets) | `scan` 展示每一步的深度，便于解释 `][` 为何不合法 | 只要布尔结果时，先生成全部深度会做额外的工作 |
| [平衡下标](../examples/stepwise-algorithms.md#equilibrium-index) | 前缀和与原值配对，用 `filter_index` 直接取下标 | 前缀和包含当前值，左侧求和要扣除它。还要保存整列前缀和 |
| [编辑距离](../examples/stepwise-algorithms.md#levenshtein-distance) | `zip` 对齐上一行的相邻两项，`scan` 传递当前行的左邻 | `scan` 不输出初值，要补回首列。只保留前后两行可以求距离，无法直接回溯编辑步骤 |
| [逆波兰表达式计算](../examples/stepwise-algorithms.md#parsingrpn-calculator-algorithm) | `scan` 展示每个 token 处理后的栈，另用 `reduce` 检查栈深度 | 前置检查可排除非法 token、栈下溢和最终栈长度错误，仍需处理整数转换和算术溢出 |
| [冰雹数列](../examples/stepwise-algorithms.md#hailstone-sequence) | `scan` 记录每步状态，到达 1 后返回 `null`，`take_while` 截取有效项 | 上限不足时只返回已算出的前缀，到达 1 后仍要执行剩余的回调 |
| [汉诺塔](../examples/stepwise-algorithms.md#towers-of-hanoi) | 递归返回两段子问题的移动，再接上移动最大盘的那一步 | 移动数随盘数指数增长，递归深度也随盘数增加 |
| [最长递增子序列](../examples/stepwise-algorithms.md#longest-increasing-subsequence) | 每个位置只保存一条以当前位置结束的最佳序列 | 并列时按候选生成顺序取一条；候选检查约为平方量级，排序、路径复制和 `scan` 保留历史状态还会增加开销 |
| [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers) | 维护乘 2、3、5 的三个候选下标，同时推进并列的最小值 | `reduce` 只保留当前状态，但 `concat` 每步复制增长中的序列，累计复制量随项数平方增长 |
| [Josephus 问题](../examples/stepwise-algorithms.md#josephus-problem) | 用幸存者递推式逐步增加人数，不必模拟淘汰名单 | 示例采用从 0 开始的编号，题目也给出从 1 开始的说法 |
| [Dijkstra 算法](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 每轮选出距离最小的未访问节点，再更新邻居 | 固定六节点的连通图，要求边权非负。邻接矩阵占平方空间；每轮对每个候选线性检查 `@visited`，总工作量可达 `O(V³)`，排序另增加 `O(V² log V)`；无可达候选时当前示例不能继续 |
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
