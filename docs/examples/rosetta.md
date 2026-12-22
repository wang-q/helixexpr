# Rosetta Code

[实例目录](README.md#rosetta-code) · [语言规范](../spec/README.md) · [函数索引](../functions/README.md) · [表格处理实例](README.md#表格处理实例)

这里用 HelixExpr 解三十道 [Rosetta Code](https://rosettacode.org/) 编程题。点击题名就能在浏览器中运行。修改后点 Run 或按 Ctrl+Enter、Command+Enter，点 Reset 恢复原例。网址只记录原例，想保留修改时请另存源码。

也可以把代码块保存为 `task.hxe`，在终端执行 `hxe task.hxe`。浏览器保留数组结构，hxe 默认把最外层数组写成一行多列。

## 编程任务

[文本和分组](#文本和分组) · [记录、查询与统计](#记录查询与统计) · [配对、矩阵与区间](#配对矩阵与区间) · [逐步计算](#逐步计算) · [组合、函数与数论](#组合函数与数论) · [条件与输出](#条件与输出)

## 文本和分组

先比较前三题。[词频](#word-frequency)只保留次数，[变位词](#anagrams)还要保留原词，[游程编码](#run-length-encoding)连相同字符出现在哪一段都要保留。选函数时，先看[分组后还需要哪些信息](../design/rosetta.md#分组时哪些信息不能丢)。

### [Word frequency](https://wang-q.github.io/helixexpr/#words)

统计每个单词出现的次数。按频数降序排列，同频时按字母顺序排列。

```helixexpr
"The  quick brown fox jumps over the lazy dog the quick brown fox"
  | lower()
  | split(" ")
  | filter(word => not is_empty(@word))
  | frequency()
  | sort_by([word,n] => [-@n, @word])
```

`lower` 让开头的 `The` 和后面的 `the` 一起计数。`The` 后面有两个空格，`split(" ")` 会在这里产生一个空串，`filter` 将它去掉。

[frequency](../functions/collections.md#frequency) 按首次出现顺序返回每个词和它的频数。[数组形参](../spec/functions.md#数组形参) `[word,n]` 拆开每一对。排序键的第一项是频数的相反数，第二项是单词。结果为 `[["the",3],["brown",2],["fox",2],["quick",2],["dog",1],["jumps",1],["lazy",1],["over",1]]`。

只取前三项并逐行输出时，也可以给统计结果排两次序。先用 `sort` 按每对的首项排列单词，再利用 `sort_by` 的稳定性保留同频词的顺序。两次排序都只处理八个不同的词。

```console
$ hxe -E '"the quick brown fox jumps over the lazy dog the quick brown fox" | split(" ") | frequency() | sort() | sort_by(p=>-last(@p)) | take(3) | map(p => join(@p,": ")) | join("\n")'
the: 3
brown: 2
fox: 2
```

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
  | flat_map([ch,n] => map(range(@n), i => @ch))
  | join("") as @text;
[@runs, @text]
```

首尾的 `A` 被 `B` 隔开，分成长度为 3 和 1 的两段。若用 `group_by` 把四个 `A` 合并，就无法区分 `AAABBA` 和 `AAAABB`。解码时，`[ch,n]` 拆开每一对。内层回调记住这一段的 `@ch`，把它重复 `@n` 次，再用 `join` 拼回原文。空串产生零段，解码后仍是空串。

```text
[[["A",3],["B",2],["A",1]],"AAABBA"]
```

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

## 记录、查询与统计

[部门排名](#top-rank-per-group)要保留入选者的整条记录，[倒排索引](#inverted-index)只需为每个词留下文件名。对照[按切工汇总价格](grouping.md#按键分组求和)，看看什么时候可以提前丢掉其他列。

### [Top rank per group](https://wang-q.github.io/helixexpr/#top-per-group)

按部门列出薪资最高的前 `@n` 人。[Python 示例](https://rosettacode.org/wiki/Top_rank_per_group#Python)按部门分组后调用 `nlargest`。这里沿用原题的 13 条记录，只取部门、员工编号和薪资三列。将第一行的 3 改成其他非负整数，就能调整每组的名额。

```helixexpr
3 as @n;
[["D101", "E10297", 32000], ["D050", "E21437", 47000],
 ["D101", "E00127", 53500], ["D202", "E63535", 18000],
 ["D202", "E39876", 27800], ["D101", "E04242", 41500],
 ["D202", "E01234", 49500], ["D050", "E41298", 21900],
 ["D101", "E43128", 15900], ["D202", "E27002", 19250],
 ["D101", "E03033", 27000], ["D190", "E10001", 57000],
 ["D190", "E16398", 29900]]
  | group_by(row => first(@row))
  | sort_by(group => first(@group))
  | flat_map([dept,rows] =>
      sort_by(@rows, row => -last(@row)) | take(@n))
```

外层按部门编号升序排列，内层按薪资降序排列。`take(@n)` 放在回调里，每个部门都有三个名额。部门 D050 只有两人，全部入选。D101 有五人，入选的三人工资依次为 53500、41500 和 32000。四个部门共返回十条记录。

[稳定排序](../functions/higher-order.md#稳定排序)让同薪员工保留输入顺序。若最后一个名额有两人同薪，排在前面的人入选。试着把 `take(@n)` 移到 `flat_map` 外面，就只会留下整张结果表的前三行。

### [Inverted index](https://wang-q.github.io/helixexpr/#inverted-index)

哪些文件同时包含 `red` 和 `fox`？参考 [Python 的倒排索引](https://rosettacode.org/wiki/Inverted_index#Python)，先为每个词列出包含它的文件，再取多个列表的交集。这里把三份文件的内容直接放在数组里，修改第一行就能换一组查询词。

```helixexpr
["red", "fox"] as @query;
[["a.txt", "Red fox red"],
 ["b.txt", "blue fox"],
 ["c.txt", "red bird"]] as @docs;

@docs
  | flat_map([file,text] => split(lower(@text), " ")
      | filter(w => @w ne "")
      | unique()
      | map(w => [@w, @file]))
  | group_by(pair => first(@pair))
  | map([word,rows] => [@word, map(@rows, row => last(@row))]) as @index;

@query
  | map(w => default(lookup(@index, lower(@w)), []))
  | reduce(map(@docs, doc => first(@doc)), (files, hits) =>
      filter(@files, file => contains(@hits, @file)))
```

按空格分词，忽略大小写，标点留在词中。`a.txt` 里的 `red` 出现两次，文件内先去重，这个文件在 `@index:red` 中就只占一项。把最后一段换成 `@index`，可以看到这张[关联列表](../spec/values.md#关联列表)。

```text
[["red",["a.txt","c.txt"]],["fox",["a.txt","b.txt"]],
 ["blue",["b.txt"]],["bird",["c.txt"]]]
```

从全部文件开始，按 `red` 筛选后剩下 `a.txt` 和 `c.txt`，再按 `fox` 筛选就只剩 `["a.txt"]`。有一个词查不到时，`default` 给出空数组，交集也为空。查询词数组为 `[]` 时，没有筛选条件，返回全部文件名。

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

### [Cumulative standard deviation](https://wang-q.github.io/helixexpr/#cumulative-sd)

每读入一个数，就计算截至此时的总体标准差。参考 [V 的 Welford 算法实现](https://rosettacode.org/wiki/Cumulative_standard_deviation#V_%28Vlang%29)，用三个数记录已经读了几项、当前均值和离均差平方和。这里由 `scan` 把上一步的状态传给下一步。

```helixexpr
(([n,mean,m2], x) => [
  @n + 1 as @k,
  @mean + (@x - @mean) / @k as @next,
  @m2 + (@x - @mean) * (@x - @next)
]) as @update;

[2, 4, 4, 4, 5, 5, 7, 9]
  | scan([0, 0.0, 0.0], @update)
  | map([n,mean,m2] => sqrt(@m2 / @n))
  | map(sd => fmt("%(:.4)", @sd))
```

数组从左到右求值。第一项绑定新项数 `@k`，第二项用它算出新均值 `@next`，第三项同时用到新旧均值。

读到 2 时，状态为 `[1,2.0,0.0]`。再读到 4，新均值 `@next` 是 3。用 4 减去旧均值和新均值，得到 2 和 1，相乘后给平方和增加 2。此时有两项，总体标准差是 √(2 / 2) = 1。

最后一步的状态是 `[8,5.0,32.0]`。按原题要求除以总项数 8，开方得到 2。只在最后显示时保留四位小数，去掉最后一行就能拿到浮点数数组。

```text
["0.0000","1.0000","0.9428","0.8660","0.9798","1.0000","1.3997","2.0000"]
```

## 配对、矩阵与区间

配对时要留意两端。[点积](#dot-product)先检查长度，[多边形面积](#shoelace-formula-for-polygonal-area)把末点连回起点，[罗马数字](#roman-numeralsdecode)在末尾补零。最后两题可以连起来运行，检查[区间展开](#range-expansion)能否还原[压缩前的数组](#range-extraction)。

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
[[1, 2], [3, 4], [5, 6]] as @rows;
len(first(@rows)) as @width;
if(all(@rows, row => count(@row) == @width),
  range(@width) | map(col => map(@rows, row => item(@row, @col))),
  null)
```

用首行的长度确定列数，再用 `all` 核对每一行的长度。行长不一时返回 `null`，无论短行在前还是在后。空矩阵的 `first([])` 是 `null`，[`len(null)`](../functions/sequences.md#lencount-和-char_len) 是 0，所以 `[]` 和没有列的矩阵 `[[],[]]` 都返回 `[]`。

外层 `map` 遍历从 0 开始的列号。内层回调捕获当前的 `@col`，依次从每行取出同一列。第 0 列组成新矩阵的第一行 `[1,3,5]`，第 1 列组成第二行 `[2,4,6]`。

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

给定写法正确的大写罗马数字，计算它的整数值。参考 [Python 的相邻比较法](https://rosettacode.org/wiki/Roman_numerals/Decode#Python)，当前符号比右邻小时减去它，否则加上它。

```helixexpr
zip(split("IVXLCDM", ""), [1, 5, 10, 50, 100, 500, 1000]) as @values;
["IV", "LVIII", "MCMXCIV"]
  | map(s => split(@s, "") | map(ch => lookup(@values, @ch)))
  | map(xs => concat(@xs, [0])
      | window(2)
      | map([v,next] => if(@v < @next, -@v, @v))
      | sum())
```

结果是 `[4,58,1994]`。以 `IV` 为例，查表得到 `[1,5]`，末尾补零得到 `[1,5,0]`。[window](../functions/collections.md#window) 取出相邻两项 `[1,5]` 和 `[5,0]`。`[v,next]` 分别绑定当前值和右邻值。若 `@v` 小于 `@next`，就把 `@v` 取负。两对分别贡献 −1 和 5，相加得 4。

补的 0 保证最后一个符号总是参与加法。把 `IV` 换成 `VI`，相同的两个符号就会算出 6。

### [Range extraction](https://wang-q.github.io/helixexpr/#range-extraction)

把严格递增的整数数组写成紧凑的区间文本。原题规定，连续三个或更多整数才写成区间。[Haskell 的一种写法](https://rosettacode.org/wiki/Range_extraction#Haskell)逐对判断是否连续。这里用数值减去下标。连续整数每次增长 1，下标也增长 1，两者之差保持不变。

```helixexpr
(xs => zip(@xs, range(count(@xs)))
  | chunk_by([x,i] => @x - @i)
  | map(run => map(@run, pair => first(@pair)))
  | map(run => if(count(@run) < 3, join(@run, ","),
      concat(first(@run), "-", last(@run))))
  | join(",")) as @pack;

@pack([0, 1, 2, 4, 6, 7, 8, 11, 12, 14, 15, 16, 17, 18, 19, 20,
       21, 22, 23, 24, 25, 27, 28, 29, 30, 31, 32, 33, 35, 36, 37, 38, 39])
```

前七个数减去各自的下标，得到 `[0,0,0,1,2,2,2]`。[chunk_by](../functions/higher-order.md#chunk_by) 据此切出三段，去掉下标后是 `[[0,1,2],[4],[6,7,8]]`。后面相邻的 11 和 12 只有两项，仍写成 `11,12`。完整结果是 `"0-2,4,6-8,11,12,14-25,27-33,35-39"`。

### [Range expansion](https://wang-q.github.io/helixexpr/#range-expansion)

把上一题的格式还原成整数数组。遇到 `-3--1` 时，哪一条短横线是区间分隔符？参考 [Perl 示例](https://rosettacode.org/wiki/Range_expansion#Perl)，只把紧跟数字的短横线当作分隔符，保留两端的负号。

```helixexpr
((lo, hi) => concat(range(@lo, @hi), [@hi])) as @closed;
(s => if(@s eq "", [],
    regex_replace(@s, "([0-9])-", "$1:")
      | split(",")
      | map(part => split(@part, ":") | map(n => int(@n)))
      | flat_map(ns => @closed(first(@ns), last(@ns))))) as @expand;

@expand("-6,-3--1,3-5,7-11,14,15,17-20")
```

[替换模板](../functions/regex.md#替换模板)中的 `$1` 放回匹配到的数字，`-3--1` 变成 `-3:-1`。拆开后得到两个端点 −3 和 −1。[range](../functions/collections.md#范围生成) 不含右端点，`@closed` 把它补回。只有一个数时两端相等，`range` 为空，补回的就是这个数。

```text
[-6,-3,-2,-1,3,4,5,7,8,9,10,11,14,15,17,18,19,20]
```

输入约定为格式正确的区间文本，空串对应空数组。把[上一题](#range-extraction)的结果传给 `@expand`，可以取回那 33 个整数。

## 逐步计算

算下一步要记住多少东西？[阶乘](#factorial)只要上一个乘积，[斐波那契数列](#fibonacci-sequence)要记住两个数，[编辑距离](#levenshtein-distance)要保留上一整行。可以对照[累计标准差](#cumulative-standard-deviation)怎样用三个数概括此前的全部观测。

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
  | scan([1, 0], ([a,b], i) => [@b, @a + @b])
  | map(pair => first(@pair))
```

回调用[数组形参](../spec/functions.md#数组形参)拆开上一步的状态 `[a,b]`，返回 `[b,a+b]`。`range(20)` 控制步数。第二个形参 `i` 接收当前步的序号，递推式用不到它。`scan` 从第一次更新开始记录，所以把初值设为 `[1,0]`。前三步依次得到 `[0,1]`、`[1,1]`、`[1,2]`，取各对的第一项就得到 0、1、1。做 20 次更新，得到 `[0,1,1,2,3,5,8,13,21,34,55,89,144,233,377,610,987,1597,2584,4181]`。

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
((xs, ys) => reduce(@xs, range(count(@ys) + 1), (prev, x) =>
    zip(@ys, @prev, drop(@prev, 1))
      | scan(first(@prev) + 1 as @start, (left, [y,diag,up]) =>
          min(@left + 1, @up + 1, @diag + if(@x eq @y, 0, 1)))
      | concat([@start], _))
  | last()) as @distance;

["kitten", "sitting"] | map(s => split(@s, "")) as [@xs,@ys];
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

算到完整表格的右下角，`kitten` 到 `sitting` 的距离是 3。把 `k` 换成 `s`，把 `e` 换成 `i`，末尾再加 `g` 即可。这里按 [Unicode 标量](../functions/sequences.md#split)比较，`"中😀"` 到 `"中😄"` 只要替换一次。

## 组合、函数与数论

[笛卡尔积](#cartesian-product-of-two-or-more-lists)从每组各选一项，[幂集](#power-set)对每个元素都可以选或不选。再看[函数组合](#function-composition)怎样返回函数，[最大公约数](#greatest-common-divisor)怎样把函数自身作为参数传入。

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

## 条件与输出

[一句问候](#hello-world)直接返回文本。[FizzBuzz](#fizzbuzz) 把一百项连成一列，[99 节歌词](#99-bottles-of-beer)则把每一节先排成四行，再在节与节之间留出空行。

### [Hello World](https://wang-q.github.io/helixexpr/#hello)

只写一个文本表达式，不加分号，就能返回这段文本。

```helixexpr
"Hello world!"
```

双引号内的文本就是结果。保存这段源码为 `hello.hxe`，执行 `hxe hello.hxe`，终端显示 `Hello world!`。不必额外调用 `print`。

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
