# 组合、函数与数论

[示例索引](README.md#按主题选示例) · [全部示例](README.md#按主题选示例)


[笛卡尔积](combinatorics-and-functions.md#cartesian-product-of-two-or-more-lists)从每组各选一项，[幂集](combinatorics-and-functions.md#power-set)对每个元素都可以选或不选。[N 皇后](combinatorics-and-functions.md#n-queens-problem)逐列扩展时会剔除冲突的部分棋盘。再看[函数组合](combinatorics-and-functions.md#function-composition)怎样返回函数，[最大公约数](combinatorics-and-functions.md#greatest-common-divisor)怎样把函数自身作为参数传入。

### [Cartesian product of two or more lists](https://wang-q.github.io/helixexpr/#cartesian-product)

有两种样本、两个剂量和两种处理方法，怎样列出全部八种实验组合？[Python 示例](https://rosettacode.org/wiki/Cartesian_product_of_two_or_more_lists#Python)使用 `itertools.product`。这里每读入一组候选值，就把已有组合逐一扩展。

```helixexpr
[["A", "B"], [1, 2], ["x", "y"]]
  | reduce([[]], (rows, choices) =>
      flat_map(@rows, row =>
        map(@choices, x => concat(@row, [@x]))))
```

初值 `[[]]` 表示有一种尚未选择任何参数的组合。第一步得到 `[["A"],["B"]]`，第二步得到四种样本和剂量的组合，最后一步为每种组合分别添上 `"x"` 和 `"y"`。结果从 `["A",1,"x"]` 到 `["B",2,"y"]`，最右边的参数变化最快。把剂量列表换成 `[]`，就没有完整的组合了。

### [Power set](https://wang-q.github.io/helixexpr/#power-set)

列出一个集合的所有子集，包括空集和它自身。参考 [Haskell 的折叠写法](https://rosettacode.org/wiki/Power_set#Haskell)，每读到一个新元素，就保留全部已有的子集，再给每个子集添上这个元素，得到同样多的新子集。

```helixexpr
(xs => unique(@xs)
  | reduce([[]], (sets, x) =>
      concat(@sets, map(@sets, s => concat(@s, [@x]))))) as @power;
@power([1, 2, 3, 4])
```

只读到 1 时有 `[[],[1]]`。读到 2 后追加 `[[2],[1,2]]`，子集数翻倍。[unique](../functions/collections.md#去重和查找) 先去掉输入中的重复项，四个不同元素一共产生 16 个子集。

试着比较 `@power([])` 和 `@power([[]])`。空集只有一个子集，结果是 `[[]]`。第二个输入含有一个元素，这个元素本身是空集，结果是 `[[],[[]]]`。内层 `concat` 中的 `[@x]` 让整个元素占一个位置。

### [N-queens problem](https://wang-q.github.io/helixexpr/#n-queens)

在 `8 × 8` 棋盘上放置八个皇后，使任意两枚都不同行、不同列、不同斜线。[Common Lisp 实现](https://rosettacode.org/wiki/N-queens_problem#Common_Lisp)逐行搜索并撤销不合要求的放置。这里逐列扩展部分棋盘，只保留与已有皇后不冲突的行号。

```helixexpr
8 as @n;
reduce(range(@n), [[]], (boards, col) =>
  flat_map(@boards, board =>
    flat_map(range(@n), row =>
      if(all(range(len(@board)), i =>
          @row != item(@board, @i)
            and abs(@row - item(@board, @i)) != @col - @i),
        [concat(@board, [@row])], []))))
  | count()
```

每个部分棋盘的第 `col` 项记录该列皇后的行号。与已有皇后比较时，同时排除同一行和斜线。八皇后共有 92 种摆法。把第一行的 `8` 改成 `4`，结果为 `2`；改成 `2`，结果为 `0`。搜索会逐层生成所有仍合法的部分棋盘，规模随棋盘扩大迅速增长；这个列表写法适合小棋盘计数，不适合作为大规模搜索器。

### [Function composition](https://wang-q.github.io/helixexpr/#compose)

给定两个一元函数，怎样把它们合成一个新函数？[Raku 示例](https://rosettacode.org/wiki/Function_composition#Raku)用 `∘` 表示组合。这里让 `@compose(@f, @g)` 返回一个[闭包](../spec/functions.md#闭包)，它先调用 `@g`，再把结果交给 `@f`。

```helixexpr
((f, g) => x => @f(@g(@x))) as @compose;
(x => @x + 1) as @inc;
(x => @x * 2) as @double;
[@compose(@double, @inc), @compose(@inc, @double)]
  | map(f => map([1, 2, 3], @f))
```

数组中存着两个函数。外层 `map` 依次取出它们，内层 `map` 把同一组数交给当前函数。对 3 先加一再翻倍得到 8，先翻倍再加一得到 7。两行结果是 `[[4,6,8],[3,5,7]]`。

### [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd)

用辗转相除法求 48 和 18 的最大公约数。输入为两个非负整数，其中至少一个为正。

```helixexpr
((self, a, b) =>
  if(@b == 0, @a, @self(@self, @b, @a % @b))) as @gcd;
@gcd(@gcd, 48, 18)
```

48 除以 18 余 12。能同时整除 48 和 18 的数，也能整除 `48 − 2 × 18`，反过来能同时整除 18 和 12 的数也能整除 48。因此把 `(48,18)` 换成 `(18,12)`，公约数不变。

继续取余，依次得到 `(12,6)`、`(6,0)`。第二个数为 0 时，`if` 直接返回第一个数 6，跳过取余和递归。试着用 `(0,18)` 和 `(18,0)` 运行，哪一组会多做一次取余？

这里用[匿名函数递归](../spec/functions.md#用匿名函数递归)。调用时，第一个 `@gcd` 指定要调用的函数，括号里的 `@gcd` 把它传给形参 `self`。这样函数体内就能用 `@self` 继续求下一对数的最大公约数。

### [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve)

找出不超过 100 的全部素数。每找到一个素数 p，就从 p² 开始筛掉它的倍数。

```helixexpr
100 as @limit;
range(2, @limit + 1) as @numbers;
@numbers
  | take_while(p => @p * @p <= @limit)
  | reduce(@numbers, (candidates, p) =>
      if(contains(@candidates, @p),
        filter(@candidates, x => @x < @p * @p or @x % @p != 0),
        @candidates))
```

不超过 100 的合数至少有一个不超过 10 的素因子。`@numbers` 按升序排列，[take_while](../functions/higher-order.md#take_while-和-partition) 遇到 11 就停。`reduce` 只遍历 2 到 10，初始候选数组仍包含 2 到 100。

[contains](../functions/sequences.md#contains) 检查 p 是否还在候选数组里。轮到 4 时，它已被 2 筛掉，直接沿用当前数组。轮到 5 时，从 25 开始筛，因为 10、15、20 都已被更小的素数筛掉。最后剩下 25 个素数。

```text
[2,3,5,7,11,13,17,19,23,29,31,37,41,43,47,53,59,61,67,71,73,79,83,89,97]
```

试着把上限改为 49。条件中的 `<=` 会保留 7 这一轮，刚好能筛掉 49。

### [100 doors](https://wang-q.github.io/helixexpr/#one-hundred-doors)

一百扇门开始时全都关闭。第 `n` 轮切换每第 `n` 扇门。[Rosetta Code 题目](https://rosettacode.org/wiki/100_doors)也列出一种优化观察：只有门号为完全平方数时，切换次数是奇数。下面直接数每个门号的正因子个数，保留因子数为奇数的门。

```helixexpr
range(1, 101)
  | filter(door =>
      count(filter(range(1, @door + 1), divisor =>
        @door % @divisor == 0)) % 2 == 1)
```

结果为 `[1,4,9,16,25,36,49,64,81,100]`。因子通常成对出现，例如 12 的因子有 `(1,12)`、`(2,6)`、`(3,4)`。完全平方数的平方根与自己配成同一个因子，因子数才是奇数。这是题目提到的优化思路，代码没有模拟 100 轮逐扇门切换。

### [Perfect numbers](https://wang-q.github.io/helixexpr/#perfect-numbers)

一个正整数若等于所有小于自身的正因子之和，就叫完全数。[Rosetta Code 题目](https://rosettacode.org/wiki/Perfect_numbers)要求找出这类数。这里检查一组小数值，筛出 6、28、496 和 8128。

```helixexpr
((n) => sum(filter(range(1, @n), d => @n % @d == 0)) == @n) as @perfect;
[6, 28, 496, 8128, 12] | map(n => @perfect(@n))
```

结果为 `[true,true,true,true,false]`。`range(1,@n)` 不包含 `@n`，因此只累加真因子。此写法适合说明定义和检查小范围候选数；逐个枚举因子会随着输入变大而变慢。

### [Knapsack problem/0-1](https://wang-q.github.io/helixexpr/#knapsack)

从 Rosetta Code 给出的物品中挑选一部分，总重量不超过 400 dag，并让总价值尽可能高。[0/1 背包题目](https://rosettacode.org/wiki/Knapsack_problem/0-1)规定每件物品最多取一件。每个容量格保存当前最大价值和对应的物品名。

```helixexpr
[["map",9,150],["compass",13,35],["water",153,200],["sandwich",50,160],
 ["glucose",15,60],["tin",68,45],["banana",27,60],["apple",39,40],
 ["cheese",23,30],["beer",52,10],["suntan cream",11,70],["camera",32,30],
 ["T-shirt",24,15],["trousers",48,10],["umbrella",73,40],
 ["waterproof trousers",42,70],["waterproof overclothes",43,75],
 ["note-case",22,80],["sunglasses",7,20],["towel",18,12],
 ["socks",4,50],["book",30,10]] as @items;
((previous,entry,capacity) =>
  if(@capacity >= item(@entry,1),
    ((skip,take) =>
      if(item(@skip,0) >= item(@take,0), @skip, @take))(
        item(@previous,@capacity),
        [item(item(@previous,@capacity-item(@entry,1)),0)+item(@entry,2),
         concat(item(item(@previous,@capacity-item(@entry,1)),1),[item(@entry,0)])]),
    item(@previous,@capacity))) as @update;
reduce(@items, map(range(401), c => [0,[]]), (previous,entry) =>
  map(range(401), capacity => @update(@previous,@entry,@capacity))) as @result;
item(@result,400) as @answer;
[first(@answer),
 sum(map(filter(@items,entry => contains(last(@answer),first(@entry))),
         entry => item(@entry,1))),
 last(@answer)]
```

结果为 `[1030,396,["map","compass","water","sandwich","glucose","banana","suntan cream","waterproof trousers","waterproof overclothes","note-case","sunglasses","socks"]]`，总重量为 396 dag。每件物品都更新 0 到 400 dag 的最佳结果。某个容量格比较不选当前物品和选当前物品两种方案，并保留价值较高者；同值时沿用原方案。`reduce` 只保留最后一行状态，因此物品处理完后直接读取容量 400 的格子。

### [Gray code](https://wang-q.github.io/helixexpr/#gray-code)

生成三位 binary reflected Gray code，并验证解码结果。[Rosetta Code 题目](https://rosettacode.org/wiki/Gray_code)要求展示二进制、Gray code 和解码后的值。这里用前缀递推生成两种编码，再以逐位异或的等价规则恢复二进制。

```helixexpr
range(2)
  | scan(["0","1"], (codes, step) =>
      concat(map(@codes, code => join(["0",@code], "")),
             map(@codes, code => join(["1",@code], ""))))
  | last() as @binary;
range(2)
  | scan(["0","1"], (codes, step) =>
      concat(map(@codes, code => join(["0",@code], "")),
             map(reverse(@codes), code => join(["1",@code], ""))))
  | last() as @gray;
((code) =>
  scan(split(@code,""), [0,[]], ([previous,bits],bit) =>
    [(int(@previous)+int(@bit))%2,
     concat(@bits,[str((int(@previous)+int(@bit))%2)])])
    | last() | last() | join("")) as @decode;
zip(@binary, @gray, map(@gray, code => @decode(@code)))
```

每行依次是普通二进制、Gray code 和解码结果。相邻 Gray code 只改变一位。解码时，当前二进制位等于上一个二进制位与当前 Gray 位的异或；扫描状态保存前一位和已恢复的前缀。两轮 `scan` 分别生成三位普通二进制和 Gray code。
