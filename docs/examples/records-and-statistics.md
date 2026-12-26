# 记录、查询与统计

[示例索引](README.md#按主题选示例) · [全部示例](README.md#按主题选示例)


[部门排名](records-and-statistics.md#top-rank-per-group)要保留入选者的整条记录，[倒排索引](records-and-statistics.md#inverted-index)只需为每个词留下文件名。[最大连续子段和](records-and-statistics.md#greatest-subsequential-sum)要比较所有连续片段，也把空片段纳入比较。对照[按切工汇总价格](grouping.md#按键分组求和)，看看什么时候可以提前丢掉其他列。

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
  | flat_map([file,text] => str:split(str:lower(@text), " ")
      | filter(w => str:ne(@w,""))
      | unique()
      | map(w => [@w, @file]))
  | group_by(pair => first(@pair))
  | map([word,rows] => [@word, map(@rows, row => last(@row))]) as @index;

list(@query)
  | map(w => list(lookup(@index, str:lower(@w))))
  | reduce(map(@docs, doc => first(@doc)), (files, hits) =>
      filter(@files, file => contains(@hits, @file)))
```

按空格分词，忽略大小写，标点留在词中。`a.txt` 里的 `red` 出现两次，文件内先去重，这个文件在 `@index:red` 中就只占一项。把最后一段换成 `@index`，可以看到这张[关联列表](../spec/values.md#关联列表)。

```text
[["red",["a.txt","c.txt"]],["fox",["a.txt","b.txt"]],
 ["blue",["b.txt"]],["bird",["c.txt"]]]
```

从全部文件开始，按 `red` 筛选后剩下 `a.txt` 和 `c.txt`，再按 `fox` 筛选就只剩 `["a.txt"]`。把第一行的 `["red", "fox"]` 换成 `"RED"`，结果与 `["RED"]` 相同。[`list`](../functions/collections.md#list) 把整个字符串当作一个查询词。

两次调用 `list` 都可能得到空数组，含义取决于转换的位置。

- `list(@query)` 处理查询条件。输入 `null` 或 `[]` 时没有查询词，`reduce` 直接返回初值，也就是全部文件名。
- `list(lookup(@index, str:lower(@w)))` 处理一个词的命中文件。查不到时，`lookup` 返回 `null`，转成空数组后没有文件能通过筛选。即使其他词有匹配，交集也为空。

试着把查询条件换成 `""`。它算一个查询词，分词时又已滤掉空词，所以没有文件命中。

### [Last Friday of each month](https://wang-q.github.io/helixexpr/#last-fridays)

找出 2024 年每个月最后一个星期五。[Python 示例](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从月末往前推。这里按日期顺序生成全年日历，筛出星期五，再按月份取最后一天。

```helixexpr
2024 as @year;
date:format(date:from_rfc3339(fmt("%(@year)-12-31T00:00:00Z")), "%j") | int() as @days;
range(1, @days + 1)
  | map(d => date:parse(fmt("%(@year)-%(@d:03) 00:00"), "%Y-%j %R"))
  | filter(t => str:eq(date:format(@t, "%u"), "5"))
  | chunk_by(t => date:format(@t, "%Y-%m"))
  | map(month => date:format(last(@month), "%F"))
```

所有日期按 UTC 处理。`%j` 是从 001 开始的年内日序，闰年 12 月 31 日为 366。`%u` 从星期一的 1 数到星期日的 7，所以用 `"5"` 筛出星期五。

日期按先后顺序生成，同一个月的星期五一定相邻。[chunk_by](../functions/higher-order.md#chunk_by) 在 `%Y-%m` 变化时切出新的一段，`last` 取出每段最晚的日期。键里包含年份，即使输入只列出不同年份的一月，也能分开处理。换成无序的日期时，可以先排序再切段，或用 `group_by` 收齐同月记录，对每组用 `max` 取最晚时刻。只取无序分组的最后一项可能选错日期。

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
  | map(xs => {
      count(@xs) as @n;
      floor(@n / 2) as @mid;
      if(@n % 2 == 1,
        item(@xs, @mid),
        mean(slice(@xs, @mid - 1, end=@mid + 1)))
    })
```

四组结果依次为 `[5,4.5,2.0,null]`。第一组有三个数，直接取中间项，整数不会因求均值而损失精度。第二组排序后为 `[2,3,6,8]`，取下标 1 和 2 的平均值。[slice](../functions/sequences.md#slice) 不包含终点，所以右下标要加 1。

第三组去掉 `null` 后只剩 1 和 3，平均值是浮点数 `2.0`。没有有效观测值时切片为空，[mean](../functions/numbers.md#sum-和-mean) 返回 `null`。

### [Greatest subsequential sum](https://wang-q.github.io/helixexpr/#greatest-subsequence)

从一串整数中找出和最大的连续片段。这版穷举所有起点和终点，每向右延长一项，就在上一段的和上加一个数。最佳答案只保存总和与边界。

```helixexpr
[-2, 11, -4, 13, -5, 2] as @xs;
count(@xs) as @n;
reduce(range(0,@n), [0,0,0], (best, left) => {
  reduce(range(@left, @n), [0,@best], ([sum,chosen], right) => {
    @sum + item(@xs, @right) as @total;
    [@total, if(@total > first(@chosen), [@total,@left,@right + 1], @chosen)]
  }) | last()
}) as [@total,@left,@end];
[@total, slice(@xs, @left, end=@end)]
```

结果是 `[20,[11,-4,13]]`。内层归约比较同一起点的各段，外层归约把目前的最佳答案带到下一个起点。比较共进行 `n(n+1)/2` 次，只有最后一段需要用 `slice` 取出原数据。

初始答案是和为 0 的空片段，只有和严格变大时才更新，所以空输入、全负数和单个最小整数都得到 `[0,[]]`。若两个正和相等，选起点较早的一段，同起点选较早结束的一段。例如 `[0,1]` 会选整段。累加仍要遵守[整数范围](../spec/operators.md#算术)。[Rosetta Code 的 C++ 实现](https://rosettacode.org/wiki/Greatest_subsequential_sum#C.2B.2B)采用只需一次遍历的做法，下面给出 HelixExpr 的线性扫描。

### [Greatest subsequential sum/Linear scan](https://wang-q.github.io/helixexpr/#greatest-subsequence-linear)

只需要最大和及其对应片段时，可以用 Kadane 算法线性扫描。状态保存当前片段的和与起点，以及目前最好的和与边界。

```helixexpr
[-2, 11, -4, 13, -5, 2] as @xs;
reduce(zip(@xs, range(0,count(@xs))), [0,0,0,0,0],
  ([ending,start,best,left,right],[x,i]) => {
    if(@ending >= 0, [@ending + @x,@start], [@x,@i]) as [@sum,@from];
    if(@sum > @best, [@sum,@from,@sum,@from,@i + 1],
                     [@sum,@from,@best,@left,@right])
  }) as [@ending,@start,@best,@left,@right];
[@best, slice(@xs,@left,end=@right)]
```

结果仍为 `[20,[11,-4,13]]`。归约遍历一次输入，始终只传递五个整数。这里的 `zip` 可以逐对读取，但传给它的 `range` 仍要先生成整列下标，最后的 `slice` 还要复制入选片段。

每轮的第一步决定延长原片段还是从当前项重新开始，把新和与起点分别绑定为 `@sum` 和 `@from`。第二步才与最佳片段比较。

状态从和为 0 的空片段开始。当前和等于 0 时保留原起点，所以 `[0,1]` 会选中整个数组。只有新和严格超过最佳值时才更新最佳片段，所以全负输入仍然选中空片段，并列时保留先找到的片段。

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
