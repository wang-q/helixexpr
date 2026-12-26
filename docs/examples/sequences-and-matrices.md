# 配对、矩阵与区间

[示例索引](README.md#按主题选示例) · [全部示例](README.md#按主题选示例)


配对时要留意两端。[点积](sequences-and-matrices.md#dot-product)先检查长度，[多边形面积](sequences-and-matrices.md#shoelace-formula-for-polygonal-area)把末点连回起点，[罗马数字](sequences-and-matrices.md#roman-numeralsdecode)在末尾补零。[螺旋矩阵](sequences-and-matrices.md#spiral-matrix)按格子所在的环直接算值，[罗马数字编码](sequences-and-matrices.md#roman-numeralsencode)按符号值逐步扣除。最后两题可以连起来运行，检查[区间展开](sequences-and-matrices.md#range-expansion)能否还原[压缩前的数组](sequences-and-matrices.md#range-extraction)。

### [Dot product](https://wang-q.github.io/helixexpr/#dot-product)

两个向量的点积是对应位置的乘积之和。参考 [Python 的写法](https://rosettacode.org/wiki/Dot_product#Python)，先检查长度，再用 `zip` 配对。

```helixexpr
[1, 3, -5] as @a;
[4, -2, -1] as @b;
if(count(@a) == count(@b),
  zip(@a, @b) | map([x,y] => @x * @y) | sum(),
  null)
```

`[x,y]` 只能检查已经配成的每一对。三项乘积依次为 `4`、`-6`、`5`，相加得 `3`。试着删掉第二个向量的末项。单独用 [zip](../functions/collections.md#zip) 会在较短的向量结束时停止，算出前两项的和 `-2`。这里约定维度不同时返回 `null`。

### [Matrix transposition](https://wang-q.github.io/helixexpr/#transpose)

把三行两列的矩阵转成两行三列。用 [Haskell 示例](https://rosettacode.org/wiki/Matrix_transposition#Haskell)中的小矩阵，观察每个数去了哪里。

```helixexpr
(rows =>
  if(is_list(@rows) and (count(@rows) == 0 or is_list(first(@rows))), {
    if(count(@rows) == 0,0,count(first(@rows))) as @width;
    if(all(@rows, row => is_list(@row) and count(@row) == @width),
      range(0,@width) | map(col => map(@rows, row => item(@row, @col))),
      null)
  }, null)) as @transpose;
[@transpose([[1, 2], [3, 4], [5, 6]]), @transpose([]), @transpose([[], []]),
 @transpose([[1, 2], [3]]), @transpose([1, 2]), @transpose("rows")]
```

先确认参数是列表，且矩阵为空或首行是列表。只有通过了这一步，才进入真分支的块，确定列数 `@width`，再用 `all` 检查其余各行。示例对非列表参数、非列表行和行长不一返回 `null`。空矩阵 `[]` 与没有列的矩阵 `[[],[]]` 都返回 `[]`，因为仅用行数组无法区分零行矩阵的列数。多次矩阵变换之间需要保留形状时，可以把列数与行数组一起传递。

外层 `map` 遍历从 0 开始的列号。内层回调捕获当前的 `@col`，依次从每行取出同一列。第 0 列组成新矩阵的第一行 `[1,3,5]`，第 1 列组成第二行 `[2,4,6]`。

### [Spiral matrix](https://wang-q.github.io/helixexpr/#spiral-matrix)

按顺时针方向把 `0` 到 `n² - 1` 填进方阵。[Rust 实现](https://rosettacode.org/wiki/Spiral_matrix#Rust)逐步转向。这里直接根据每个格子所在的环和环上位置计算数值。

```helixexpr
5 as @n;
map(range(0,@n), r =>
  map(range(0,@n), c => {
    min([@r, @c, @n - 1 - @r, @n - 1 - @c]) as @layer;
    @n - 2 * @layer as @side;
    @n - 1 - @layer as @last;
    @n * @n - @side * @side as @base;
    @base + if(@r == @layer, @c - @layer,
      if(@c == @last, @side - 1 + @r - @layer,
        if(@r == @last, 2 * (@side - 1) + @last - @c,
                        3 * (@side - 1) + @last - @r)))
  }))
```

内层回调的[块](../spec/evaluation.md#复合语句)依次算出每格到最近边界的距离 `@layer`、环的边长 `@side` 和右下角的行列号 `@last`。
外层各环已经填了 `@base` 个格子。按上、右、下、左的顺序找到当前格所在的边，把沿环走过的步数加到 `@base` 上。结果第一行是 `[0,1,2,3,4]`，最后一行是 `[12,11,10,9,8]`。把 `5` 改成 `1` 或 `2`，可检查最小方阵。

### [Shoelace formula for polygonal area](https://wang-q.github.io/helixexpr/#shoelace)

按边界顺序给出简单多边形的顶点，用鞋带公式求面积。[Python 示例](https://rosettacode.org/wiki/Shoelace_formula_for_polygonal_area#Python)将两列坐标错开一位。这里把首个顶点接到末尾，让最后一条边也能被 `window(2)` 取到。

```helixexpr
(([x1,y1], [x2,y2]) => @x1 * @y2 - @x2 * @y1) as @cross;
(points => (concat(@points, [first(@points)])
  | window(2)
  | map([a,b] => @cross(@a, @b))
  | sum()
  | abs()) / 2) as @area;
@area([[3, 4], [5, 11], [12, 8], [9, 5], [5, 6]])
```

`[a,b]` 拆出一条边的两个端点，`@cross` 再把每个点拆成两个坐标。第一条边贡献 3 × 11 − 4 × 5 = 13，末点回到起点的边贡献 5 × 4 − 6 × 3 = 2。五条边合计 −60，取绝对值再除以 2，面积是 `30.0`，hxe 默认显示 `30`。倒过来遍历顶点，和变成 60，面积不变。

### [Roman numerals/Decode](https://wang-q.github.io/helixexpr/#roman-decode)

给定规范的大写罗马数字，计算它的整数值。参考 [Python 的相邻比较法](https://rosettacode.org/wiki/Roman_numerals/Decode#Python)，当前符号比右邻小时减去它，否则加上它。这里只按相邻数值计算，不检查罗马数字的书写规则。例如 `IM` 会算成 `999`，但不是规范写法。输入应由 `I`、`V`、`X`、`L`、`C`、`D`、`M` 组成，并符合常见的减法规则。

```helixexpr
zip(str:split("IVXLCDM", ""), [1, 5, 10, 50, 100, 500, 1000]) as @values;
["IV", "LVIII", "MCMXCIV", "IM"]
  | map(s => str:split(@s, "") | map(ch => lookup(@values, @ch)))
  | map(xs => concat(@xs, [0])
      | window(2)
      | map([v,next] => if(@v < @next, -@v, @v))
      | sum())
```

结果是 `[4,58,1994,999]`。前三项是规范写法，最后一项 `IM` 仅按相邻比较算出 999，说明这个算法没有验证输入格式。以 `IV` 为例，查表得到 `[1,5]`，末尾补零得到 `[1,5,0]`。[window](../functions/collections.md#window) 取出相邻两项 `[1,5]` 和 `[5,0]`。`[v,next]` 分别绑定当前值和右邻值。若 `@v` 小于 `@next`，就把 `@v` 取负。两对分别贡献 −1 和 5，相加得 4。

补的 0 保证最后一个符号总是参与加法。把 `IV` 换成 `VI`，相同的两个符号就会算出 6。

### [Roman numerals/Encode](https://wang-q.github.io/helixexpr/#roman-encode)

把 `1` 到 `3999` 的整数编码成罗马数字。[Rust 实现](https://rosettacode.org/wiki/Roman_numerals/Encode#Rust)按降序符号值反复扣除。这里用同样的贪心顺序，并用 `range` 重复拼接符号。

```helixexpr
3999 as @n;
[[1000,"M"],[900,"CM"],[500,"D"],[400,"CD"],[100,"C"],[90,"XC"],
 [50,"L"],[40,"XL"],[10,"X"],[9,"IX"],[5,"V"],[4,"IV"],[1,"I"]]
  | reduce([@n, ""], ([left, text], [value, symbol]) =>
      [@left % @value,
       str:concat(@text,
         map(range(0,floor(@left / @value)), i => @symbol) | join(""))])
  | last()
```

结果是 `"MMMCMXCIX"`。每个符号值只在剩余值足够时重复添加。先放 `900`、`400`、`90`、`40`、`9` 和 `4`，就能直接写出减法形式。示例使用 `3999` 作为上限，避开更大数值的写法差异。

### [Range extraction](https://wang-q.github.io/helixexpr/#range-extraction)

把严格递增的整数数组写成紧凑的区间文本。原题规定，连续三个或更多整数才写成区间。[Haskell 的一种写法](https://rosettacode.org/wiki/Range_extraction#Haskell)逐对判断是否连续。这里用数值减去下标。连续整数每次增长 1，下标也增长 1，两者之差保持不变。

```helixexpr
(xs => zip(@xs, range(0,count(@xs)))
  | chunk_by([x,i] => @x - @i)
  | map(run => map(@run, pair => first(@pair)))
  | map(run => if(count(@run) < 3, join(@run, ","),
      join([first(@run),last(@run)], "-")))
  | join(",")) as @pack;

@pack([0, 1, 2, 4, 6, 7, 8, 11, 12, 14, 15, 16, 17, 18, 19, 20,
       21, 22, 23, 24, 25, 27, 28, 29, 30, 31, 32, 33, 35, 36, 37, 38, 39])
```

前七个数减去各自的下标，得到 `[0,0,0,1,2,2,2]`。[chunk_by](../functions/higher-order.md#chunk_by) 据此切出三段，去掉下标后是 `[[0,1,2],[4],[6,7,8]]`。后面相邻的 11 和 12 只有两项，仍写成 `11,12`。完整结果是 `"0-2,4,6-8,11,12,14-25,27-33,35-39"`。

### [Range expansion](https://wang-q.github.io/helixexpr/#range-expansion)

把上一题生成的格式还原成整数数组。遇到 `-3--1` 时，哪一条短横线是区间分隔符？参考 [Perl 示例](https://rosettacode.org/wiki/Range_expansion#Perl)，只把紧跟数字的短横线当作分隔符，保留两端的负号。这个表达式按格式拆分，不验证一般输入。区间须从小到大，且各项须为整数；例如 `5-3` 会展开成 `[3]`，因为 `range(5,3)` 为空，随后仍会追加右端点。

```helixexpr
((lo, hi) => concat(range(@lo, @hi), [@hi])) as @closed;
(s => if(str:eq(@s,""), [],
    str:regex_replace(@s, "([0-9])-", "$1:")
      | str:split(",")
      | map(part => str:split(@part, ":") | map(n => int(@n)))
      | flat_map(ns => @closed(first(@ns), last(@ns))))) as @expand;

[@expand("-6,-3--1,3-5,7-11,14,15,17-20"), @expand("5-3")]
```

[替换模板](../functions/regex.md#替换模板)中的 `$1` 放回匹配到的数字，`-3--1` 变成 `-3:-1`。拆开后得到两个端点 −3 和 −1。[range](../functions/collections.md#范围生成) 不含右端点，`@closed` 把它补回。只有一个数时两端相等，`range` 为空，补回的就是这个数。

```text
[[-6,-3,-2,-1,3,4,5,7,8,9,10,11,14,15,17,18,19,20],[3]]
```

空串对应空数组。把[上一题](sequences-and-matrices.md#range-extraction)的结果传给 `@expand`，可以取回那 33 个整数。输入含非整数、格式错误或超出整数范围时，转换可能报错；超大区间还可能触发求值资源限制。

### [Pythagorean triples](https://wang-q.github.io/helixexpr/#pythagorean-triples)

列出周长不超过 100 的毕达哥拉斯三元组，并数出其中的本原三元组。[Rosetta Code 题目](https://rosettacode.org/wiki/Pythagorean_triples)把本原三元组定义为三边两两互质。按 `a ≤ b` 搜索，只需检查正整数 `a`、`b`，再由平方和求 `c`。

```helixexpr
100 as @limit;
((self,a,b) =>
  if(@b == 0, @a, @self(@self, @b, @a % @b))) as @gcd;
range(1, @limit + 1)
  | flat_map(a => range(@a, @limit + 1)
      | map(b => [@a, @b, int(sqrt(@a * @a + @b * @b))]))
  | filter([a,b,c] =>
      @c * @c == @a * @a + @b * @b and
      @a + @b + @c <= @limit) as @triples;
[count(@triples),
 count(filter(@triples, [a,b,c] => @gcd(@gcd, @a, @b) == 1))]
```

结果 `[17,7]` 分别表示符合周长上限的三元组数和本原三元组数。`sqrt` 只生成待检验的候选 `c`，平方相等条件会排除非整数根。搜索上限直接取周长上限，适合题目的 100；若要处理很大的上限，这个双重枚举需要改用更高效的生成算法。

### [Matrix multiplication](https://wang-q.github.io/helixexpr/#matrix-multiplication)

将一个 `2 × 3` 矩阵乘以一个 `3 × 2` 矩阵。[Rosetta Code 题目](https://rosettacode.org/wiki/Matrix_multiplication)允许任意维度，只要求左矩阵的列数等于右矩阵的行数。这里先检查两个矩阵和各行都是列表、矩阵非空、各自行宽一致且乘法维度相容，不满足时返回 `null`，再按结果的行列位置计算每个点积。由于列表不记录零行矩阵的列数，这个例子把空矩阵和零列矩阵也视为无效输入。矩阵元素须为数值。

```helixexpr
((a,b) =>
  if(is_list(@a) and is_list(@b)
      and count(@a) > 0 and count(@b) > 0
      and is_list(first(@a)) and is_list(first(@b))
      and len(first(@a)) > 0 and len(first(@b)) > 0
      and all(@a, row => is_list(@row) and len(@row) == len(first(@a)))
      and all(@b, row => is_list(@row) and len(@row) == len(first(@b)))
      and all(@a, row => all(@row, x => is_numeric(@x)))
      and all(@b, row => all(@row, x => is_numeric(@x)))
      and len(first(@a)) == count(@b),
    map(range(0,count(@a)), i =>
      map(range(0,len(first(@b))), j =>
        sum(map(range(0,count(@b)), k =>
          item(item(@a,@i),@k) * item(item(@b,@k),@j))))),
    null)) as @multiply;
[@multiply([[1,2,3],[4,5,6]],[[7,8],[9,10],[11,12]]),
 @multiply([[1,2]],[[3,4],[5,6],[7,8]]),
 @multiply([[1,2],[3]],[[4],[5]]),
 @multiply([],[[1]]),
 @multiply([[],[]],[[1]]),
 @multiply([1],[[1]]),
 @multiply([[1,"x"]],[[2],[3]])]
```

结果为 `[[[58,64],[139,154]],null,null,null,null,null,null]`。第一格是 `1×7 + 2×9 + 3×11 = 58`。外层遍历左矩阵的行，内层遍历右矩阵的列，最内层把同一位置的元素相乘并求和。其余各项依次展示维度不相容、左矩阵行宽不一、空矩阵、零列矩阵、非列表行和非数值元素时返回 `null`。数值运算自身的溢出仍会报错。
