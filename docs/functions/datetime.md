# 日期时间与 UTC

[函数索引](README.md) · [日期时间](#日期时间) · [解析时间](#从文本读出时刻) · [读取 RFC 3339 文本](#读取-rfc-3339-文本) · [构造时刻](#构造时刻) · [当月天数](#当月天数) · [星期几](#星期几) · [提取 UTC 字段](#提取-utc-字段) · [平移固定秒数](#平移固定秒数) · [按 UTC 取整](#按-utc-取整) · [按时刻比较](#比较两个时刻) · [输出日期](#按指定格式输出) · [读取时钟](#读取当前时间) · [常用日历计算](#常用日历计算)

## 日期时间

两条记录都写着 3 月 1 日凌晨 1 点，偏移量分别是东八区和西四区。按记录上的日期分组，它们在同一组。按 UTC 日期分组，第一条落在 2 月 29 日，第二条落在 3 月 1 日。[试算](https://wang-q.github.io/helixexpr/#utc)

```helixexpr
["2024-03-01 01:00 +0800", "2024-03-01 01:00 -0400"] |
map(s => date:parse(@s, "%F %R %z") | date:format("%F"))
```

`date:parse` 按指定格式读出一个时刻，`date:format` 把时间值写成指定格式的 UTC 文本。`date:from_rfc3339` 单独读取 RFC 3339 文本。
换算后不保留原偏移量和当地日期。需要原始日期时，在转换前保留原字段或文本。下例的输入都以固定十位的年、月、日开头。

```console
$ hxe -n ts -r 2024-03-01T01:00:00+08:00 -r 2024-03-01T01:00:00-04:00 -E '[str:substr(@ts,0,length=10),date:from_rfc3339(@ts) | date:format("%F")]'
2024-03-01	2024-02-29
2024-03-01	2024-03-01
```

## 从文本读出时刻

`date:parse` 的原文和格式都须为文本。格式由调用者指定，函数不会根据其他行猜测。比如 `01/02/2024 00:00` 按 `"%m/%d/%Y %R"` 读取是 1 月 2 日，按 `"%d/%m/%Y %R"` 读取是 2 月 1 日。混合来源的表可以按来源列选择格式。

下表中的说明符可以组合，分隔符也要写进格式中。

| 原文片段 | 说明符 | 读到的内容 |
| --- | --- | --- |
| `2024-02-29` | `%F` 或 `%Y-%m-%d` | 年、月、日 |
| `01:00` | `%R` | 时、分 |
| `01:02:03` | `%T` | 时、分、秒 |
| `-1` | `%s` | Unix 时间戳的整秒部分 |
| `+0800`、`+08:00` | `%z`、`%:z` | 相对 UTC 的数字偏移量 |

```console
$ hxe -E 'date:parse("2024-03-01 01:00 +0800","%F %R %z") as @t; [type(@t),@t]'
datetime	2024-02-29T17:00:00+00:00
$ hxe -E 'date:parse("2024-02-29 00:00:00","%F %T")'
2024-02-29T00:00:00+00:00
```

没有偏移量时按 UTC 解释，不读取系统时区。只有日期时，`date:parse("2024-02-29","%F")` 报 `Domain`。如果业务上约定为当天零点，像第二条命令那样补上时间。
非法日期、偏移量或格式也报 `Domain`。格式采用 chrono 的说明符，`date:parse` 不解析时区名称，使用 `%Z` 会报 `Domain`。涉及地区名或夏令时规则时，先由宿主确定当时的数字偏移量。

[`--inspect`](../cli/options.md#查看引用和检查列名) 检查写在源码里的格式。`date:parse` 和 `date:format` 都会提示无法识别的说明符（如 `%Q`）和末尾单独的 `%`。只有 `date:parse` 会对 `%Z` 给出提示。`date:format` 可以输出时区名，`%%Z` 表示字面文本 `%Z`。检查不会读取日期数据，也不能保证字段齐全或日期有效。

`%s` 以 `1970-01-01T00:00:00Z` 为零。读取和写出纪元前的秒数都用负号。
要保留亚秒精度，可以组合 `%s%.f`。例如 `-1.250` 表示从 `-1` 秒起再过 250 毫秒，即 `1969-12-31T23:59:59.250Z`。
`%s%.f` 无法区分闰秒和前一秒。要保留 `23:59:60`，可用 `%+` 读写 RFC 3339 文本。

```console
$ hxe -E 'date:format(date:from_rfc3339("1969-12-31T23:59:59Z"),"%s") as @s; [@s,date:parse(@s,"%s")]'
-1	1969-12-31T23:59:59+00:00
```

## 读取 RFC 3339 文本

`date:from_rfc3339(s)` 只接受带时区指示的 RFC 3339 文本，换算为 UTC 时刻。非文本报 `Type`，非法日期、偏移量或缺少时区报 `Domain`。批量文本可直接传给高阶函数，例如 `map(@texts,date:from_rfc3339)`。

```console
$ hxe -E 'date:from_rfc3339("2024-03-01T01:00:00+08:00")'
2024-02-29T17:00:00+00:00
```

两种读取方式接受的时区写法不同。`2024-03-01T01:00:00+08:00` 两者都能读。把末尾改成 `+0800` 或 `UTC` 时，`date:parse(@s,"%+")` 仍能读取，`date:from_rfc3339(@s)` 报 `Domain`。两者都拒绝缺少分钟的 `+08`。

## 构造时刻

`date:make(year, month, day)` 把年、月、日组成当天 UTC 零点的时刻。年份从 −262143 到 262142，包含两端和 0 年。整个范围都按公历规则计算。年份越界或日期无效报 `Domain`，例如 `date:make(1900,2,29)` 和 `date:make(2024,4,31)` 都不会进位到下月。

年月日和位移秒数沿用[整数值规则](sequences.md#位置与数量)。`2.0` 可用，`2.5` 和非有限数报 `Domain`，超出有符号 64 位整数范围报 `Overflow`。其他类型（含 `null`）报 `Type`。需要保留缺项时在调用处用 `if` 判断。

```console
$ hxe -E 'date:make(2024,2,29)'
2024-02-29T00:00:00+00:00
$ hxe -E '2024 | date:make(2,29) | date:format("%F")'
2024-02-29
```

年份小于 0 或大于 9999 时，`str` 输出带正负号的年份。用 `date:parse(@s,"%+")` 可以读回这些时刻，`date:from_rfc3339(@s)` 要求四位年份，遇到带符号的年份报 `Domain`。

```console
$ hxe -E 'date:make(10000,1,1) as @t; [str(@t),date:parse(str(@t),"%+") == @t]'
+10000-01-01T00:00:00+00:00	true
```

## 当月天数

`date:days_in_month(year, month)` 返回当月天数，取值为 28 至 31。年份范围与 [`date:make`](#构造时刻) 相同，月份从 1 到 12。任一字段越界都报 `Domain`。世纪年只有能被 400 整除才是闰年。

```console
$ hxe -E '[date:days_in_month(1900,2),date:days_in_month(2000,2),date:days_in_month(2024,4)]'
28	29	30
```

## 星期几

`date:weekday(t)` 只接收时间值，按 UTC 日期返回整数，周一为 1，周日为 7。`date:format(@t,"%u")` 的编号相同，返回文本。

按记录上的原始年月日判断星期几时，先用 `date:make` 构造这一天。第二条命令中的当地日期是周五，换算到 UTC 还是周四。

```console
$ hxe -E 'map([date:make(2021,1,3),date:make(2021,1,4)],date:weekday)'
7	1
$ hxe -E 'date:from_rfc3339("2024-03-01T01:00:00+08:00") as @t; [date:weekday(@t),date:weekday(date:make(2024,3,1))]'
4	5
```

从月末倒推[每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)时，用月末的星期编号算出要回退的天数。2024 年 2 月 29 日是周四，回退 6 天得到 23 日。

```console
$ hxe -E 'date:days_in_month(2024,2) as @end; date:make(2024,2,@end) | date:weekday() as @w; @end - ((@w - 5 + 7) % 7)'
23
```

## 提取 UTC 字段

下例的 `2024-03-01 01:04:05.250 +08:00` 换算到 UTC 是 2 月 29 日 17:04:05.250。程序返回 `[2024,2,29,60,17,4,5]`。这一天是 2 月的第 29 天，也是全年的第 60 天。[试算](https://wang-q.github.io/helixexpr/#utc-fields)

```helixexpr
date:from_rfc3339("2024-03-01T01:04:05.250+08:00") as @t;
[date:year(@t), date:month(@t), date:day(@t), date:day_of_year(@t),
 date:hour(@t), date:minute(@t), date:second(@t)]
```

这七个函数都只接收一个 `datetime`，按 UTC 返回整数，不接收命名选项。直接传入文本、`null`、数组或其他类型都报 `Type`。文本先用 [`date:from_rfc3339`](#读取-rfc-3339-文本) 或 [`date:parse`](#从文本读出时刻) 读取。保留缺项可写 `if(is_null(@t),null,date:year(@t))`。

- `date:year` 取[公历年](#构造时刻)，包括 0 年和负年份。`date:month` 取 1 至 12 月。
- `date:day` 从每月 1 日数起。`date:day_of_year` 从 1 月 1 日数起，平年最后一天为 365，闰年为 366。
- `date:hour` 取 0 至 23 时，`date:minute` 取 0 至 59 分。`date:second` 取整秒，不舍入，普通秒为 0 至 59，闰秒为 60。需要小数部分时，`date:format(@t,"%f")` 返回九位纳秒文本，例如 `"250000000"`。

批量取秒可把 `date:second` 直接传给 `map`。下面的两个时刻相差不到一秒，分别落在闰秒和它前面的普通秒内。

```console
$ hxe -E 'map([date:from_rfc3339("2016-12-31T23:59:60.250Z"),date:from_rfc3339("2016-12-31T23:59:59.999999999Z")],date:second)'
60	59
```

用这些函数可以直接判断当天是否为月末，无需先格式化再转整数。闰年 2 月 29 日和 2023 年 2 月 28 日都是各自月份的最后一天。

```console
$ hxe -E '[date:make(2024,2,28),date:make(2024,2,29),date:make(2023,2,28)] | map(t => date:day(@t) == date:days_in_month(date:year(@t),date:month(@t)))'
false	true	true
```

按 UTC 年月[分组](higher-order.md#collect_by)时用 `[date:year(@t),date:month(@t)]` 作键，这样不同年份的一月会分开。按当地日期排班时保留原始年月日列，或用这三列调用 [`date:make`](#构造时刻)。

## 平移固定秒数

`date:add_seconds(t, n)` 给时间值加上整数秒 `n`，保留原有的小数秒，允许跨日、跨年。负数表示向前移动，例如 `-2.0` 表示提前两秒。`t` 只接受时间值，`n` 的检查规则见[构造时刻](#构造时刻)。位移或结果超出时间范围报 `Overflow`。

从普通秒出发不会推算历史闰秒。从闰秒出发时，加 0 保留原值，减 1 到前一秒，加 1 到下一分钟。下例保留了原来的 250 毫秒。

```console
$ hxe -E 'date:from_rfc3339("1969-12-31T23:59:59.250Z") | date:add_seconds(1) | date:format("%FT%T%.3fZ")'
1970-01-01T00:00:00.250Z
$ hxe -E 'map([-1,0,1],n => date:from_rfc3339("2016-12-31T23:59:60.250Z") | date:add_seconds(@n) | date:format("%FT%T%.3fZ"))'
2016-12-31T23:59:59.250Z	2016-12-31T23:59:60.250Z	2017-01-01T00:00:00.250Z
```

## 按 UTC 取整

`date:floor(t, unit)` 返回所在小时、日、周、月或年的 UTC 起点。周从周一零点开始。恰好落在起点的时刻保持原样，回退超出时间范围报 `Overflow`。

`t` 只接受时间值，`unit` 只接受文本，其他类型报 `Type`。通过类型检查后，按单位名的 UTF-8 字节数计入[求值工作量](../spec/diagnostics.md#读取值和处理内容)。额度不足报 `Limit`。单位名只接受小写的 `"hour"`、`"day"`、`"week"`、`"month"` 或 `"year"`，其他文本报 `Domain`。

按周汇总时，用 [`collect_by`](higher-order.md#collect_by) 保留每周起点作为时间值，可以继续比较和排序。最后再用 `date:format` 生成标签。

```console
$ hxe -E '["2020-12-28T00:00:00Z","2021-01-03T22:12:34Z","2021-01-04T00:00:00Z"] | map(date:from_rfc3339) | collect_by(t => date:floor(@t,"week")) | map([start,rows] => [date:format(@start,"%F"),len(@rows)]) | str()'
[["2020-12-28",2],["2021-01-04",1]]
```

## 比较两个时刻

两个日期时间按 [UTC 时刻](../spec/values.md#时间值与-utc)比较。下例的日期相差一天，换算后指向同一时刻。

```console
$ hxe -E 'date:parse("2024-03-01 01:00 +0800","%F %R %z") as @a; date:parse("2024-02-29 17:00 +0000","%F %R %z") as @b; [@a == @b, @a < @b]'
true	false
```

要按时间给记录排序，先解析再取排序键，例如 `sort_by(@rows,r=>date:parse(@r:time,"%F %R %z"))`。同一时刻的记录保持[原顺序](higher-order.md#稳定排序)。

只要最早和最晚的时刻，可以对解析后的数组用 [`min` 和 `max`](numbers.md#min-和-max)。下例中，原文写作 3 月 1 日的时刻反而更早。

```console
$ hxe -E '["2024-03-01 01:00 +0800","2024-02-29 18:00 +0000"] | map(t=>date:parse(@t,"%F %R %z")) as @times; [min(@times),max(@times)]'
2024-02-29T17:00:00+00:00	2024-02-29T18:00:00+00:00
```

## 按指定格式输出

`date:format` 只接受时间值和文本格式，按 UTC 输出。非法格式报 `Domain`，文本或其他类型报 `Type`。文本先经 `date:from_rfc3339` 或 `date:parse` 解析。

```console
$ hxe -E 'date:from_rfc3339("2024-01-01T00:15:00+05:30") | date:format("%F %T")'
2023-12-31 18:45:00
$ hxe -E 'date:parse("2024-02-29 01:02:03","%F %T") | date:format("%Y/%m/%d")'
2024/02/29
```

第一条结果跨了年。需要在标签上显示时区时，可在输出格式末尾加 `%:z`，得到 `+00:00`。要给日期加上编号等其他内容，把结果交给 [fmt](fmt.md#格式化)。

## 读取当前时间

即使没有时钟，除 `date:now` 外的十五个内置日期函数也能使用。hxe 和在线演示通过[标准环境](environment.md#时钟版本和进程信息)提供 `date:now()`，Rust 宿主也可[单独注册时钟](../host/functions.md#只启用时钟)。普通 `parse` 遇到 `date:now` 会报 `UnknownName`。

把 `date:now` 作为函数值传递时不会读钟，每次调用才读取一次。要在一次计算中反复引用同一时刻，先用 `as` 保存它，例如 `date:now() as @t; [@t,date:format(@t,"%F")]`。
需要在多行中使用同一时刻时，可以让[宿主传入](../host/rows.md#选择输入方式)一个固定值。

## 常用日历计算

下表中 `@t` 是时间值，`@year` 是公历年份。按周[分组](#按-utc-取整)时用 `date:floor(@t,"week")` 保留周一起点，输出周标签时再格式化。

| 要算什么 | 写法 | 结果 |
| --- | --- | --- |
| ISO 周年和周数 | `date:format(@t,"%G-W%V")` | 形如 `"2019-W01"` 的文本。单独取整数用 `int(date:format(@t,"%G"))` 或 `int(date:format(@t,"%V"))` |
| 判断闰年 | `date:days_in_month(@year,2) == 29` | 1900 年为假，2000 年为真 |
| 今天的 UTC 零点 | `date:floor(date:now(),"day")` | 需[启用时钟](#读取当前时间)，返回时间值。只需日期文本时用 `date:format(date:now(),"%F")` |
| 自然季度 | `floor((date:month(@t)-1)/3)+1` | 1 至 4，第一季度从 1 月开始 |

跨年时，ISO 周年 `%G` 和公历年 `%Y` 可能不同。2018 年 1 月 1 日和 12 月 31 日都是周一。用 `%Y-W%V` 会把两天都标为 `2018-W01`。用 `%G-W%V` 才能区分这两周。

```console
$ hxe -E 'map([date:make(2018,1,1),date:make(2018,12,31)],t=>date:format(@t,"%G-W%V"))'
2018-W01	2019-W01
$ hxe -E 'date:make(2024,4,1) as @t; [date:days_in_month(date:year(@t),2) == 29,floor((date:month(@t)-1)/3)+1]'
true	2
```

按当地日期和按 UTC 分周也可能得到不同结果，见[航班跨日和跨周](../examples/flights.md#航班跨日和跨周)。日历边界的验证见[与 lubridate 的对照](../maintenance/test-sources.md#用-lubridate-复核日期计算)。
