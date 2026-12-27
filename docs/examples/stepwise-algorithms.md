# 逐步计算

[示例索引](README.md#按主题选示例) · [全部示例](README.md#按主题选示例)


算下一步要记住多少东西？[阶乘](stepwise-algorithms.md#factorial)只要上一个乘积，[斐波那契数列](stepwise-algorithms.md#fibonacci-sequence)要记住两个数，[编辑距离](stepwise-algorithms.md#levenshtein-distance)要保留上一整行。[细胞自动机](stepwise-algorithms.md#elementary-cellular-automaton)用三项窗口生成下一代，[逆波兰计算](stepwise-algorithms.md#parsingrpn-calculator-algorithm)展示每个 token 处理后的栈。可以对照[累计标准差](records-and-statistics.md#cumulative-standard-deviation)怎样用三个数概括此前的全部观测。

### [Factorial](https://wang-q.github.io/helixexpr/#factorial)

从 0! 算到 10!。有了前一项的阶乘，只要再乘一次就能得到下一项。

```helixexpr
range(1, 11)
  | scan(1, (p, n) => @p * @n)
  | concat([1], _)
```

[scan](../functions/higher-order.md#scan) 从 1 开始，依次乘上 1 到 10，记录每一步的乘积。初值不在结果中，所以用 `concat` 在开头补上 0!。结果为 `[1,1,2,6,24,120,720,5040,40320,362880,3628800]`。

只求 5! 时用 `reduce` 取最终乘积。求 0! 时 `range(1,1)` 为空，归约直接返回初值 1。最后一条命令把 0! 到 5! 拼成一行。

```console
$ hxe -E 'reduce(range(1,6),1,(acc,n) => @acc * @n)'
120
$ hxe -E 'reduce(range(1,1),1,(acc,n) => @acc * @n)'
1
$ hxe -E 'range(1,6) | scan(1,(p,n) => @p * @n) | concat([1],_) | join(", ")'
1, 1, 2, 6, 24, 120
```

### [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib)

用相邻两项组成状态，每一步向前移动一项。取从第 0 项开始的 20 项。

```helixexpr
range(0,20)
  | scan([1, 0], ([a,b], i) => [@b, @a + @b])
  | map(pair => first(@pair))
```

回调用[数组形参](../spec/functions.md#数组形参)拆开上一步的状态 `[a,b]`，返回 `[b,a+b]`。`range(0,20)` 控制步数。第二个形参 `i` 接收当前步的序号，递推式用不到它。`scan` 从第一次更新开始记录，所以把初值设为 `[1,0]`。前三步依次得到 `[0,1]`、`[1,1]`、`[1,2]`，取各对的第一项就得到 0、1、1。做 20 次更新，得到 `[0,1,1,2,3,5,8,13,21,34,55,89,144,233,377,610,987,1597,2584,4181]`。

只求第 n 项时，可以用 `reduce` 取得终态。若对第 0 至 19 项分别做一次归约，共需步进 190 次。用一次 `scan` 计算整段只需步进 20 次，再从每个状态读出一项。

### [Pascal's triangle](https://wang-q.github.io/helixexpr/#pascal)

杨辉三角中，下一行的每个数都是上一行相邻两数之和。[Python 示例](https://rosettacode.org/wiki/Pascal%27s_triangle#Python)将上一行错开一位再相加。这里给上一行两端补零，再取相邻两项。

```helixexpr
range(0,5)
  | scan([1], (row, i) =>
      concat([0], @row, [0])
        | window(2)
        | map(pair => sum(@pair)))
  | concat([[1]], _)
```

例如从 `[1,2,1]` 出发，补零后得到 `[0,1,2,1,0]`。四个窗口依次为 `[0,1]`、`[1,2]`、`[2,1]`、`[1,0]`，分别求和得到 `[1,3,3,1]`。[scan](../functions/higher-order.md#scan) 保留每次计算出的新行，最后用管道占位符把这五行接到初始行后面。

```text
[[1],[1,1],[1,2,1],[1,3,3,1],[1,4,6,4,1],[1,5,10,10,5,1]]
```

### [Elementary cellular automaton](https://wang-q.github.io/helixexpr/#elementary-cellular)

从中央一个活细胞开始，按 Rule 30 逐行生成下一代。[Haskell 实现](https://rosettacode.org/wiki/Elementary_cellular_automaton#Haskell)检查每个细胞及左右邻居。这里用长度为三的窗口查规则表。

```helixexpr
[0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0] as @seed;
[["111",0],["110",0],["101",0],["100",1],
 ["011",1],["010",1],["001",1],["000",0]] as @rule;
range(0,12)
  | scan(@seed, (row, step) =>
      concat([0], @row, [0])
        | window(3)
        | map(pattern => lookup(@rule,
            join(map(@pattern, bit => str(@bit)), "")))) as @rows;
concat([@seed], @rows)
  | map(line =>
      map(@line, bit => if(@bit == 1, "#", " ")) | join(""))
  | join("\n")
```

规则表把三个相邻细胞组成的三位文本映射到下一行的中央细胞。每行两端以 0 作为边界，因此显示宽度保持为 21。scan 保存每一代，concat 再补回初始行。把 range(0,12) 改成 range(0,3)，就能只看最初几代。

### [Balanced brackets](https://wang-q.github.io/helixexpr/#balanced-brackets)

只考虑由 `[` 和 `]` 组成的文本。取 [Python 示例](https://rosettacode.org/wiki/Balanced_brackets#Python)中的深度计数方法，用四个固定输入检查配对规则。

```helixexpr
["", "[[]][]", "][", "[[]"]
  | map(s => str:split(@s, "")
      | map(ch => if(@ch == "[", 1, -1))
      | scan(0, (n, step) => @n + @step)
      | take_until(n => @n < 0))
  | map(depth => is_empty(@depth) or last(@depth) == 0)
```

结果是 `[true,true,false,false]`。空串没有待配对的括号。非空串要满足两个条件，最后的深度为 0，途中深度从未小于 0。`[[]][]` 的深度依次是 `[1,2,1,0,1,0]`。后两项各违反一条规则。

- `][` 只得到深度 `[-1]`。第一个右括号出现时还没有左括号，[take_until](../functions/higher-order.md#提前截取管道结果) 保留这个负值，让映射和扫描都停下。输入已经拆成字符，剩余字符无需换算步长。
- `[[]` 的深度是 `[1,2,1]`。中途没有负数，但最后还有一个左括号没有配对。

若只需要最终判断，可以用 `reduce` 只保留当前深度和是否曾经越过左边界，不保存每一步的深度数组。这仍会检查全部字符，适合省去轨迹，不会在第一个错误字符处停止。

```console
$ hxe -E '["", "[[]][]", "][", "[[]"] | map(s => ((state) => first(@state) == 0 and last(@state))(reduce(str:split(@s, ""), [0, true], ([depth, valid], ch) => ((next) => [@next, @valid and @next >= 0])(@depth + if(@ch == "[", 1, -1)))) | str())'
true	true	false	false
```

### [Equilibrium index](https://wang-q.github.io/helixexpr/#equilibrium)

找出左右两边之和相等的所有下标，两边都不计当前位置。[Python 的两遍扫描](https://rosettacode.org/wiki/Equilibrium_index#Python)先算总和，再逐项更新。这里用 [scan](../functions/higher-order.md#scan) 一次算出所有前缀和，最后一项就是总和。

```helixexpr
(xs => (scan(@xs, 0, (s, x) => @s + @x) as @prefix)
  | zip(@xs)
  | filter_index([p,x] => @p - @x == last(@prefix) - @p)) as @equilibrium;

@equilibrium([-7, 1, 5, 2, -4, 3, 0])
```

`zip` 把每个前缀和 `@p` 与原数组中同一位置的值 `@x` 配成一对。从 0 开始计数，下标 3 处是 `[1,2]`。左边的和为 1 − 2 = −1，右边的和为 0 − 1 = −1。下标 6 的右边没有元素，和为 0，恰好也等于左边的和。因此 [filter_index](../functions/higher-order.md#filter-和-filter_index) 返回 `[3,6]`。`@equilibrium([])` 返回 `[]`。

### [Levenshtein distance](https://wang-q.github.io/helixexpr/#levenshtein)

把 `kitten` 改成 `sitting`，每次可以插入、删除或替换一个字符，最少需要几步？参考 [Haskell 的第一种解法](https://rosettacode.org/wiki/Levenshtein_distance#Haskell)，用一行距离算出下一行。外层 `reduce` 只留下最后一行，内层 `scan` 保留这一行的每一格。

```helixexpr
((xs, ys) => reduce(@xs, range(0,count(@ys) + 1), (prev, x) =>
    zip(@ys, @prev, drop(@prev, 1))
      | scan(first(@prev) + 1 as @start, (left, [y,diag,up]) =>
          min(@left + 1, @up + 1, @diag + if(str:eq(@x, @y), 0, 1)))
      | concat([@start], _))
  | last()) as @distance;

["kitten", "sitting"] | map(s => str:split(@s, "")) as [@xs,@ys];
@distance(@xs, @ys)
```

把两段文本各自拆成字符数组，再用[定长数组解构](../spec/evaluation.md#定长数组解构)一次绑定 `@xs` 和 `@ys`。每一格记录两个前缀之间的距离。第一行是把空串变成 `sitting` 的各个前缀所需的步数，从 0 到 7。往下每读一个字符，第一格就多一次删除。`scan` 不输出初值，要用 `concat` 把 `@start` 补回行首。

先看表的左上角，行对应源文本的前缀，列对应目标文本的前缀。

| 源前缀 | 空串 | `s` | `si` |
| --- | ---: | ---: | ---: |
| 空串 | 0 | 1 | 2 |
| `k` | 1 | 1 | 2 |
| `ki` | 2 | 2 | 1 |

[zip](../functions/collections.md#zip) 把目标字符、左上格和正上格排在一起。左边一格来自 `scan` 的上一步。以 `k` 和 `s` 为例，从左边插入和从上面删除都要 2 步，从左上角替换只要 1 步，因此这一格填 1。下一对字符都是 `i`，直接沿用左上格的 1，`ki` 到 `si` 仍只需一步。

算到完整表格的右下角，`kitten` 到 `sitting` 的距离是 3。把 `k` 换成 `s`，把 `e` 换成 `i`，末尾再加 `g` 即可。这里按 [Unicode 标量](../functions/sequences.md#strsplit)比较，`"中😀"` 到 `"中😄"` 只要替换一次。

### [Parsing/RPN calculator algorithm](https://wang-q.github.io/helixexpr/#rpn-calculator)

计算题目给出的后缀表达式 `3 4 2 * 1 5 - 2 3 ^ ^ / +`。[JavaScript 实现](https://rosettacode.org/wiki/Parsing/RPN_calculator_algorithm#JavaScript)用栈求值。这里把每个 token 和处理后的栈配对输出。输入约定为以空格分隔的整数和二元运算符，且每一步都有足够操作数、结束时栈里恰好有一个值。示例没有做这些校验，非法 token、栈下溢或整数运算溢出会报错；浮点运算可能得到无穷或 NaN，示例不会把它们转成计算器级错误。

```helixexpr
"3 4 2 * 1 5 - 2 3 ^ ^ / +" | str:split(" ") as @tokens;
@tokens
  | scan([], (stack, token) =>
      if(contains(["+", "-", "*", "/", "^"], @token),
        concat(take(@stack, len(@stack) - 2),
          [if(@token == "+", item(@stack, len(@stack) - 2) + last(@stack),
            if(@token == "-", item(@stack, len(@stack) - 2) - last(@stack),
              if(@token == "*", item(@stack, len(@stack) - 2) * last(@stack),
                if(@token == "/", float(item(@stack, len(@stack) - 2)) / last(@stack),
                  pow(item(@stack, len(@stack) - 2), last(@stack))))))]),
        concat(@stack, [int(@token)]))) as @states;
zip(@tokens, @states)
```

处理 `*` 后栈是 `[3,8]`。处理 `-` 后是 `[3,8,-4]`，这让后面的两个 `^` 清楚展示右操作数和左操作数的顺序。每行保留当前 token 和新栈，最后一行的栈为 `[3.0001220703125]`。这里重点展示合法输入的栈变化；完整计算器还需在每一步检查 token、操作数数量和最终栈长度，并决定怎样报告非法输入及无穷、NaN 等结果。

下面先检查 token 是否为十进制整数文本或受支持的运算符，再追踪栈深度。每个运算符消费两个值并放回一个值，所以深度减一。它能拒绝非法 token、栈下溢和最终留有多个值的输入。

```console
$ hxe -E '["+", "-", "*", "/", "^"] as @ops; map(["3 4 +", "3 +", "1 2", "x 2 +"], s => { str:split(@s, " ") as @tokens; all(@tokens, t => contains(@ops, @t) or str:regex_match(@t, "\\A-?[0-9]+\\z")) and { reduce(@tokens, [0, true], ([depth, valid], t) => [if(contains(@ops, @t), @depth - 1, @depth + 1), @valid and (not contains(@ops, @t) or @depth >= 2)]) as [@depth, @valid]; @depth == 1 and @valid } })'
true	false	false	false
```

这一步检查整数的写法和栈深度。若还要在转换前排除 64 位整数越界，可以沿用[金额示例的边界比较](fields.md#逐列核对整数金额)。即使每个 token 都能转换，执行算式时也要考虑整数运算溢出，以及除法和幂产生的无穷或 NaN。

### [Hailstone sequence](https://wang-q.github.io/helixexpr/#collatz)

从 27 开始，偶数除以 2，奇数乘以 3 再加 1，直到得到 1。[Rosetta Code 的 Hailstone sequence 题目](https://rosettacode.org/wiki/Hailstone_sequence)要求显示这条数列。这里用 [scan](../functions/higher-order.md#scan) 逐步更新当前值，用 [take_until](../functions/higher-order.md#take_until) 保留到 1 为止的各项。

```helixexpr
27 as @start;
if(@start == 1, [@start],
  range(0,256)
    | scan(@start, (n, step) => if(@n % 2 == 0, floor(@n / 2), 3 * @n + 1))
    | take_until(n => @n == 1)
    | concat([@start], _))
```

27 在第 111 步到达 1，连同起点共有 112 项，最大值是 9232。达到 1 后就停止步进。`scan` 只产生更新后的值，所以最后用 `concat` 加回起点。起点本身就是 1 时，直接返回 `[1]`。

把起点改成 129，仍能到达 1，用了 121 步。把 `range(0,256)` 换成 `range(0,2)`，从 27 得到 `[27,82,41]`。末项还没有到 1，表示到达给定的步数上限时只算出了前缀。

示例面向中间值可精确转成浮点数的小整数。`/` 返回浮点数，超过 9007199254740992 后用它折半可能丢失低位，参见[整数除法的精度对照](../spec/operators.md#算术)。奇数步也要遵守 64 位整数范围。

### [Towers of Hanoi](https://wang-q.github.io/helixexpr/#towers-of-hanoi)

把三只盘从 A 柱移到 C 柱，不能让大盘压在小盘上。[Rosetta Code 题目](https://rosettacode.org/wiki/Towers_of_Hanoi)的递归解法会先移动上面的小盘，再移动最大盘，最后把小盘移到目标柱。每次移动表示为 `[起点,终点]`。

```helixexpr
((self, n, from, to, spare) =>
  if(@n == 0, [],
    concat(
      @self(@self, @n - 1, @from, @spare, @to),
      [[@from, @to]],
      @self(@self, @n - 1, @spare, @to, @from)))) as @hanoi;
@hanoi(@hanoi, 3, "A", "C", "B")
```

结果含七步移动。第一步先把 A 柱顶部的盘移到 C，第二步把 A 柱剩下的大盘移到 B。递归函数将自身作为首个参数传入。盘数增加时，移动数按 `2^n - 1` 增长。

### [Longest increasing subsequence](https://wang-q.github.io/helixexpr/#lis)

从给定序列中找一条最长的严格递增子序列，保留原有先后次序。[Rosetta Code 题目](https://rosettacode.org/wiki/Longest_increasing_subsequence)提供了两组输入，这里使用较长的一组。状态保存每个位置结束时能得到的最佳子序列。

```helixexpr
[0,8,4,12,2,10,6,14,1,9,5,13,3,11,7,15] as @xs;
((best, path) => if(count(@path) > count(@best), @path, @best)) as @longer;
@xs
  | reduce([], (paths, x) => {
      @paths
        | reduce([], (best, path) =>
            if(last(@path) < @x, @longer(@best, @path), @best))
        | concat([@x]) as @next;
      concat(@paths, [@next])
    })
  | reduce([], @longer) as @best;
if(is_empty(@best), null, @best)
```

结果为 `[0,4,6,9,13,15]`，长度是 6。处理新数时，先在末项更小的路径中挑最长的一条，再把新数接到它后面。找不到前驱时，从空路径开始。处理完所有数，再从各位置的最佳路径中挑一条最长的。两次挑选都用 `@longer`，长度相同时保留先遇到的路径。例如 `[2,2,1,1,3]` 得到 `[2,3]`，空输入得到 `null`。

每个位置检查之前各位置的最佳路径，比较次数随输入长度平方增长。归约只传递一份当前路径表，每步只扩展入选的一条路径。路径内容和不断增长的路径表仍会被复制。输入较大时，可以考虑采用比较次数更少的算法。[前驱下标对照](../maintenance/test-sources.md#按键操作对照)少存路径，但两种写法的比较次数都随输入长度平方增长。

### [Hamming numbers](https://wang-q.github.io/helixexpr/#hamming-numbers)

生成前 20 个只含质因数 2、3、5 的数。[Rosetta Code 题目](https://rosettacode.org/wiki/Hamming_numbers)还要求更大的项。序列从 1 开始，每个候选分别是已有数乘以 2、3、5；每次取最小候选，并推进所有产生该值的下标。

```helixexpr
reduce(range(0,19), [[1],0,0,0], ([values,i2,i3,i5],step) => {
  2 * item(@values,@i2) as @n2;
  3 * item(@values,@i3) as @n3;
  5 * item(@values,@i5) as @n5;
  min(@n2,@n3,@n5) as @next;
  [concat(@values,[@next]),
   @i2 + if(@n2 == @next,1,0),
   @i3 + if(@n3 == @next,1,0),
   @i5 + if(@n5 == @next,1,0)]
}) | first()
```

结果是 `[1,2,3,4,5,6,8,9,10,12,15,16,18,20,24,25,27,30,32,36]`。每轮先在块里给三个候选数和最小值取名，最后用它们更新下标。6 同时是 2×3 和 3×2，所以两个下标都要前进，避免把 6 加入两次。状态保存已生成序列和三个候选位置，只计算到第 20 项。`reduce` 只保留当前状态，不保存每一轮的完整前缀；不过 `concat` 每步仍会复制不断变长的序列，总复制量随项数平方增长。

需要前 1,500 项时，直接增加迭代次数会超出工作量限制。[分块追加的对照](../maintenance/test-sources.md#增长中的数组对照)沿用相同递推，按块保存前缀并缩小复制量，已核对到第 6,144 项。

### [Josephus problem](https://wang-q.github.io/helixexpr/#josephus)

41 名囚徒从 0 开始编号，每次数到第三人就移除，求最后留下的编号。[Rosetta Code 题目](https://rosettacode.org/wiki/Josephus_problem)给出了这个具体问题。这里直接使用幸存者递推式，不模拟每一轮的淘汰名单。

```helixexpr
reduce(range(2,42), 0, (survivor,n) => (@survivor + 3) % @n)
```

结果为 `30`。一个人时幸存者编号为 0。人数从 `n-1` 增至 `n` 时，新编号是旧结果加 3 后对 `n` 取余。编号从 1 开始时，结果相应为 31。

### [Dijkstra's algorithm](https://wang-q.github.io/helixexpr/#dijkstra)

从节点 0 出发，求到图中各节点的最短距离。[Rosetta Code 题目](https://rosettacode.org/wiki/Dijkstra%27s_algorithm)要求实现 Dijkstra 算法。这里用方形邻接矩阵表示非负边权，`null` 表示没有直接边。

```helixexpr
[[0,7,9,null,null,14],[7,0,10,15,null,null],
 [9,10,0,11,null,2],[null,15,11,0,6,null],
 [null,null,null,6,0,9],[14,null,2,null,9,0]] as @graph;
range(0,count(@graph)) as @vertices;
map(@vertices, v => if(@v == 0, 0, null)) as @initial;
reduce(@vertices, [@initial, map(@vertices, v => false)], ([dist,visited], step) => {
  reduce(@vertices, null, (best, v) => {
    item(@dist, @v) as @d;
    if(not item(@visited, @v) and not is_null(@d)
      and (is_null(@best) or @d < item(@dist, @best)), @v, @best)
  }) as @u;
  if(is_null(@u), [@dist,@visited], {
    item(@graph, @u) as @edges;
    item(@dist, @u) as @base;
    map(@vertices, v => {
      item(@dist, @v) as @old;
      item(@edges, @v) as @weight;
      if(is_null(@weight) or item(@visited, @v), @old, {
        @base + @weight as @candidate;
        if(is_null(@old), @candidate, min(@old, @candidate))
      })
    }) as @next;
    [@next, map(@vertices, v => @v == @u or item(@visited, @v))]
  })
}) | first()
```

结果为 `[0,7,9,20,20,11]`。每轮先归约出距离最小的未访问节点 `@u`，距离相同则选编号较小的节点。接着用 `map` 检查从该节点出发的所有边，更新邻居距离。例如节点 2 的距离是 9，经节点 2 到节点 5 的总距离为 11。最后把 `@u` 标记为已访问。

每轮按下标查询访问标记并线性扫描各顶点，整体工作量随顶点数平方增长。没有可达的新节点时，后续轮次原样返回状态，结果中的不可达距离保持 `null`。空图返回 `[]`。示例假定矩阵为方形、边权非负，调用方应先校验这两项。
