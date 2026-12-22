# Rosetta Code

[示例索引](README.md#rosetta-code) · [函数索引](../functions/README.md) · [匿名函数与递归](../spec/functions.md#用匿名函数递归)

本章收录二十道 [Rosetta Code](https://rosettacode.org/) 编程题。点击题目可在浏览器中运行和修改。也可以把任一 `helixexpr` 代码块保存为 `task.hxe`，在终端执行 `hxe task.hxe`。浏览器保留数组结构，hxe 默认把最外层数组写成一行多列。

想练习如何选择数组函数，可以连着做[词频](#word-frequency)、[变位词](#anagrams)和[游程编码](#run-length-encoding)，再对照[三种分组方式各自保留了什么](../design/rosetta.md#分组时哪些信息不能丢)。

## 编程任务

### [Hello World](https://wang-q.github.io/helixexpr/#hello)

只写一个文本表达式，不加分号，就能返回这段文本。

```helixexpr
"Hello world!"
```

双引号内的文本就是结果。保存这段源码为 `hello.hxe`，执行 `hxe hello.hxe`，终端显示 `Hello world!`。不必额外调用 `print`。

### [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles)

从 99 倒数到 1。每节四行，空行分隔各节。

```helixexpr
"%(1) bottles of beer on the wall,
%(1) bottles of beer!
Take one down, pass it around,
%(2) bottles of beer on the wall!" as @verse;

range(99, 0, -1)
  | map(n => fmt(@verse, @n, @n - 1))
  | join("\n\n")
```

[fmt](../functions/fmt.md#占位符) 用同一个模板生成每一节。前两行的 `%(1)` 都填入当前瓶数，末行的 `%(2)` 填入少一瓶后的数量。`range(99, 0, -1)` 不含 0，所以最后一节从 1 减到 0。这里沿用原示例的复数形式。

`join("\n\n")` 在两节之间留一个空行。结果是一段文本，开头两行如下。

```text
99 bottles of beer on the wall,
99 bottles of beer!
```

### [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz)

从 1 数到 100。遇到 3 的倍数写 `Fizz`，遇到 5 的倍数写 `Buzz`，两个条件都满足就把两段文字连起来。

```helixexpr
range(1, 101)
  | map(n =>
      concat(if(@n % 3 == 0, "Fizz", ""),
             if(@n % 5 == 0, "Buzz", ""))
        | default(@n))
  | join("\n")
```

遇到 15 时，`concat` 拼出 `"FizzBuzz"`。遇到 16 时，两段文字都是空串，[default](../spec/operators.md#条件选择与短路) 就返回原来的整数 16。去掉最后的 `join("\n")` 可以看到这个混合数组。保留它时，hxe 在终端输出 100 行。

也可以用嵌套的 `if` 依次选择结果。这时要先检查 15 的倍数，否则 15 会在检查 3 的倍数时就返回 `"Fizz"`。下面用四个数各走一条分支。

```console
$ hxe -E '[2, 3, 5, 15] | map(n => if(@n % 15 == 0, "FizzBuzz", if(@n % 3 == 0, "Fizz", if(@n % 5 == 0, "Buzz", @n))))'
2	Fizz	Buzz	FizzBuzz
```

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
range(20)
  | scan([1, 0], (pair, i) => [last(@pair), sum(@pair)])
  | map(pair => first(@pair))
```

每一步都把 `[a,b]` 换成 `[b,a+b]`。`last` 取出后项，`sum` 把两项相加。`scan` 从第一次更新开始记录，所以把初值设为 `[1,0]`。前三步依次得到 `[0,1]`、`[1,1]`、`[1,2]`，取各对的第一项就得到 0、1、1。做 20 次更新，得到 `[0,1,1,2,3,5,8,13,21,34,55,89,144,233,377,610,987,1597,2584,4181]`。

### [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome)

先转成小写，只保留 `a` 到 `z` 和 `0` 到 `9`，再判断正读和倒读是否相同。

```helixexpr
"A man, a plan, a canal: Panama"
  | lower()
  | regex_replace("[^a-z0-9]", "")
  | split("") as @chars;
@chars == reverse(@chars)
```

去掉空格和标点后得到 `amanaplanacanalpanama`。`split("")` 把它拆成字符数组，[`==`](../spec/operators.md#比较) 逐项比较原数组和反转后的数组，结果为 `true`。如果输入只有标点，两边都是空数组，结果也为 `true`。

也可以先拆开文本，再用 `filter` 保留字母和数字。下面的 `"A1, a2"` 变成 `a1a2`，首尾字符不同。

```console
$ hxe -E '"A1, a2" | lower() | split("") | filter(c => (@c ge "a" and @c le "z") or (@c ge "0" and @c le "9")) as @chars; @chars == reverse(@chars)'
false
```

### [Word frequency](https://wang-q.github.io/helixexpr/#words)

统计每个单词出现的次数。按频数降序排列，同频时按字母顺序排列。

```helixexpr
"The  quick brown fox jumps over the lazy dog the quick brown fox"
  | lower()
  | split(" ")
  | filter(word => not is_empty(@word))
  | frequency()
  | sort_by(pair => [-last(@pair), first(@pair)])
```

`lower` 让开头的 `The` 和后面的 `the` 一起计数。`The` 后面有两个空格，`split(" ")` 会在这里产生一个空串，`filter` 将它去掉。

[frequency](../functions/collections.md#frequency) 按首次出现顺序返回每个词和它的频数。排序键的第一项是频数的相反数，第二项是单词。结果为 `[["the",3],["brown",2],["fox",2],["quick",2],["dog",1],["jumps",1],["lazy",1],["over",1]]`。

只取前三项并逐行输出时，也可以给统计结果排两次序。先用 `sort` 按每对的首项排列单词，再利用 `sort_by` 的稳定性保留同频词的顺序。两次排序都只处理八个不同的词。

```console
$ hxe -E '"the quick brown fox jumps over the lazy dog the quick brown fox" | split(" ") | frequency() | sort() | sort_by(p=>-last(@p)) | take(3) | map(p => join(@p,": ")) | join("\n")'
the: 3
brown: 2
fox: 2
```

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

### [Dot product](https://wang-q.github.io/helixexpr/#dot-product)

两个向量的点积是对应位置的乘积之和。参考 [Python 的写法](https://rosettacode.org/wiki/Dot_product#Python)，先检查长度，再用 `zip` 配对。

```helixexpr
[1, 3, -5] as @a;
[4, -2, -1] as @b;
if(count(@a) == count(@b),
  zip(@a, @b) | map(pair => first(@pair) * last(@pair)) | sum(),
  null)
```

三项乘积依次为 `4`、`-6`、`5`，相加得 `3`。试着删掉第二个向量的末项。单独用 [zip](../functions/collections.md#zip) 会在较短的向量结束时停止，算出前两项的和 `-2`。这里约定维度不同时返回 `null`。

### [Matrix transposition](https://wang-q.github.io/helixexpr/#transpose)

把三行两列的矩阵转成两行三列。用 [Haskell 示例](https://rosettacode.org/wiki/Matrix_transposition#Haskell)中的小矩阵，观察每个数去了哪里。

```helixexpr
[[1, 2], [3, 4], [5, 6]] as @rows;
len(first(@rows)) as @width;
if(all(@rows, row => count(@row) == @width),
  range(@width) | map(col => map(@rows, row => item(@row, @col))),
  null)
```

用首行的长度确定列数，再用 `all` 核对每一行的长度。行长不一时返回 `null`，无论短行在前还是在后。空矩阵的 `first([])` 是 `null`，[`len(null)`](../functions/sequences.md#lencount-和-char_len) 是 0，所以 `[]` 和没有列的矩阵 `[[],[]]` 都返回 `[]`。

外层 `map` 遍历从 0 开始的列号。内层回调捕获当前的 `@col`，依次从每行取出同一列。第 0 列组成新矩阵的第一行 `[1,3,5]`，第 1 列组成第二行 `[2,4,6]`。

### [Pangram checker](https://wang-q.github.io/helixexpr/#pangram)

一句话是否用到了全部 26 个英文字母？[Python 示例](https://rosettacode.org/wiki/Pangram_checker#Python)检查字母表是否为句中字母集合的子集。这里用 `all` 逐个检查字母。

```helixexpr
split("abcdefghijklmnopqrstuvwxyz", "") as @letters;
["The quick brown fox jumps over the lazy dog.",
 "The quick brown fox jumps over the lazy cat."]
  | map(line => lower(@line))
  | map(line => all(@letters, ch => contains(@line, @ch)))
```

结果是 `[true,false]`。把 `dog` 换成 `cat` 后，句子里少了哪些字母？把 `all` 换成 `filter`，再给 `contains` 加上前缀 `not`，就能列出缺少的字母 `d` 和 `g`。

### [Balanced brackets](https://wang-q.github.io/helixexpr/#balanced-brackets)

只考虑由 `[` 和 `]` 组成的文本。取 [Python 示例](https://rosettacode.org/wiki/Balanced_brackets#Python)中的深度计数方法，用四个固定输入检查配对规则。

```helixexpr
["", "[[]][]", "][", "[[]"]
  | map(s => scan(split(@s, ""), 0, (n, ch) => @n + if(@ch == "[", 1, -1)))
  | map(depth => is_empty(@depth) or
      (last(@depth) == 0 and all(@depth, n => @n >= 0)))
```

结果是 `[true,true,false,false]`。空串没有待配对的括号。非空串要满足两个条件，最后的深度为 0，途中深度从未小于 0。`[[]][]` 的深度依次是 `[1,2,1,0,1,0]`。后两项各违反一条规则。

- `][` 的深度是 `[-1,0]`。虽然最后回到 0，第一个右括号出现时还没有左括号。
- `[[]` 的深度是 `[1,2,1]`。中途没有负数，但最后还有一个左括号没有配对。

### [Anagrams](https://wang-q.github.io/helixexpr/#anagrams)

哪些单词可以通过重新排列字母互相转换？参考 [Python 的分组方法](https://rosettacode.org/wiki/Anagrams#Python)，把原题的词典缩成九个小写单词，找出所有并列最大的组。

```helixexpr
["eat", "stop", "tea", "tan", "pots", "ate", "ant", "post", "bat"]
  | collect_by(word => split(@word, "") | sort())
  | map(pair => last(@pair)) as @groups;
map(@groups, g => count(@g)) | max() as @size;
filter(@groups, g => count(@g) == @size)
```

`eat`、`tea` 和 `ate` 的字母排序后都是 `["a","e","t"]`。[collect_by](../functions/higher-order.md#collect_by) 直接用这个数组作键，`last` 取出每组的原词。最大组有三个单词，按分组键第一次出现的顺序返回两组。

```text
[["eat","tea","ate"],["stop","pots","post"]]
```

试着加上 `"tops"`，现在只有第二组达到四个单词。

### [Run-length encoding](https://wang-q.github.io/helixexpr/#run-length)

把连续相同的字符记成一对「字符、次数」，再还原原文。[Haskell 示例](https://rosettacode.org/wiki/Run-length_encoding#Haskell)用 `group` 找出连续段。这里用 [chunk_by](../functions/higher-order.md#chunk_by) 按字符切段。

```helixexpr
split("AAABBA", "")
  | chunk_by(c => @c)
  | map(group => [first(@group), count(@group)]) as @runs;
@runs
  | flat_map(run => map(range(last(@run)), i => first(@run)))
  | join("") as @text;
[@runs, @text]
```

首尾的 `A` 被 `B` 隔开，分成长度为 3 和 1 的两段。若用 `group_by` 把四个 `A` 合并，就无法区分 `AAABBA` 和 `AAAABB`。解码时把每段的首字符重复相应次数，再用 `join` 拼回原文。空串产生零段，解码后仍是空串。

```text
[[["A",3],["B",2],["A",1]],"AAABBA"]
```

### [Roman numerals/Decode](https://wang-q.github.io/helixexpr/#roman-decode)

给定写法正确的大写罗马数字，计算它的整数值。参考 [Python 的相邻比较法](https://rosettacode.org/wiki/Roman_numerals/Decode#Python)，当前符号比右邻小时减去它，否则加上它。

```helixexpr
zip(split("IVXLCDM", ""), [1, 5, 10, 50, 100, 500, 1000]) as @values;
["IV", "LVIII", "MCMXCIV"]
  | map(s => split(@s, "") | map(ch => lookup(@values, @ch)))
  | map(xs => concat(@xs, [0])
      | window(2)
      | map(pair => if((first(@pair) as @value) < last(@pair), -@value, @value))
      | sum())
```

结果是 `[4,58,1994]`。以 `IV` 为例，查表得到 `[1,5]`，末尾补零得到 `[1,5,0]`。[window](../functions/collections.md#window) 取出相邻两项 `[1,5]` 和 `[5,0]`。每对的第一项绑定为 `@value`，比第二项小时取负。两对分别贡献 −1 和 5，相加得 4。

补的 0 保证最后一个符号总是参与加法。把 `IV` 换成 `VI`，相同的两个符号就会算出 6。

### [Averages/Median](https://wang-q.github.io/helixexpr/#median)

[Python 示例](https://rosettacode.org/wiki/Averages/Median#Python)先排序，再找出中间位置。这里约定 `null` 表示缺失的观测值，计算中位数时保留零，忽略缺失项。

```helixexpr
[[9, 1, 5], [8, 2, 3, 6], [1, null, 3], []]
  | map(xs => filter(@xs, x => not is_null(@x)) | sort())
  | map(xs => if((count(@xs) as @n) % 2 == 1,
      item(@xs, floor(@n / 2)),
      mean(slice(@xs, @n / 2 - 1, @n / 2 + 1))))
```

四组结果依次为 `[5,4.5,2.0,null]`。第一组有三个数，直接取中间项，整数不会因求均值而损失精度。第二组排序后为 `[2,3,6,8]`，取下标 1 和 2 的平均值。[slice](../functions/sequences.md#slice) 不包含终点，所以右下标要加 1。

第三组去掉 `null` 后只剩 1 和 3，平均值是浮点数 `2.0`。没有有效观测值时切片为空，[mean](../functions/numbers.md#sum-和-mean) 返回 `null`。

### [Cartesian product of two or more lists](https://wang-q.github.io/helixexpr/#cartesian-product)

有两种样本、两个剂量和两种处理方法，怎样列出全部八种实验组合？[Python 示例](https://rosettacode.org/wiki/Cartesian_product_of_two_or_more_lists#Python)使用 `itertools.product`。这里每读入一组候选值，就把已有组合逐一扩展。

```helixexpr
[["A", "B"], [1, 2], ["x", "y"]]
  | reduce([[]], (rows, choices) =>
      flat_map(@rows, row =>
        map(@choices, x => concat(@row, [@x]))))
```

初值 `[[]]` 表示有一种尚未选择任何参数的组合。第一步得到 `[["A"],["B"]]`，第二步得到四种样本和剂量的组合，最后一步为每种组合分别添上 `"x"` 和 `"y"`。结果从 `["A",1,"x"]` 到 `["B",2,"y"]`，最右边的参数变化最快。把剂量列表换成 `[]`，就没有完整的组合了。

### [Pascal's triangle](https://wang-q.github.io/helixexpr/#pascal)

杨辉三角中，下一行的每个数都是上一行相邻两数之和。[Python 示例](https://rosettacode.org/wiki/Pascal%27s_triangle#Python)将上一行错开一位再相加。这里给上一行两端补零，再取相邻两项。

```helixexpr
range(5)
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

### [Last Friday of each month](https://wang-q.github.io/helixexpr/#last-fridays)

找出 2024 年每个月最后一个星期五。[Python 示例](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从月末往前推。这里按日期顺序生成全年日历，筛出星期五，再按月份取最后一天。

```helixexpr
2024 as @year;
fmt("%(@year)-12-31T00:00:00Z") | strftime("%j") | int() as @days;
range(1, @days + 1)
  | map(d => strptime(fmt("%(@year)-%(@d:03) 00:00"), "%Y-%j %R"))
  | filter(t => strftime(@t, "%u") eq "5")
  | chunk_by(t => strftime(@t, "%Y-%m"))
  | map(month => strftime(last(@month), "%F"))
```

所有日期按 UTC 处理。`%j` 是从 001 开始的年内日序，闰年 12 月 31 日为 366。`%u` 从星期一的 1 数到星期日的 7，所以用 `"5"` 筛出星期五。

日期按先后顺序生成，同一个月的星期五一定相邻。[chunk_by](../functions/higher-order.md#chunk_by) 在 `%Y-%m` 变化时切出新的一段，`last` 取出每段最晚的日期。键里包含年份，即使输入只列出不同年份的一月，也能分开处理。换成无序的日期时，需要先排序。

```text
["2024-01-26","2024-02-23","2024-03-29","2024-04-26",
 "2024-05-31","2024-06-28","2024-07-26","2024-08-30",
 "2024-09-27","2024-10-25","2024-11-29","2024-12-27"]
```
