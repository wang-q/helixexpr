# 用 hxe 处理一整月的航班记录

[实例目录](README.md) · [查看几列](#先查看几列) · [筛选](#筛出延误的航班) · [跨日和跨周](#航班跨日和跨周) · [追加计算列](#计算延误的变化) · [两列配对](#按列计算时保留原行号) · [移动平均](#每个窗口有几条观测)

[航班样本](../data/nyc-flights-2013-01.tsv)有 27,004 条记录、19 列，约 2.5 MB。它取自 [nycflights13 的 flights 表](https://nycflights13.tidyverse.org/reference/flights.html)，包含该表在 2013 年 1 月从 JFK、LGA 和 EWR 出发的全部记录，也保留没有实际起飞或到达时间的记录。原始数据来自美国运输统计局，分发所用的 [nycflights13 1.0.2](https://github.com/tidyverse/nycflights13/blob/2d67fceeb80b415ee8ba6d4b50bb0cb49c961a92/DESCRIPTION) 标注为 CC0。样本保留原有列和行序，把缺失值写成空字段。导出详情见[测试数据来源](../maintenance/test-sources.md#航班样本)。

| 字段 | 含义 |
| --- | --- |
| `year`、`month`、`day` | 当地出发日期 |
| `dep_time`、`sched_dep_time`、`arr_time`、`sched_arr_time` | 实际和计划的当地出发、到达时刻。`517` 表示 05:17 |
| `dep_delay`、`arr_delay` | 出发和到达延误，单位为分钟。负数表示提前 |
| `carrier`、`flight`、`tailnum`、`origin`、`dest` | 航空公司、航班号、飞机注册号、出发和到达机场 |
| `air_time`、`distance` | 飞行分钟数、机场之间的距离（英里） |
| `hour`、`minute`、`time_hour` | 当地计划出发小时、分钟和以 UTC 表示的计划出发整点 |

## 先查看几列

在[终端](../cli/README.md#运行第一条命令)运行。`-H` 读取列名，`-o` 把所有结果写到文件，再用 `head` 预览前四条记录。下面几段命令共用同一个临时目录。

```sh
input=docs/data/nyc-flights-2013-01.tsv
scratch=$(mktemp -d)
hxe -HE '[@origin,@dest,@carrier,@flight,@dep_delay,@arr_delay]' "$input" -o "$scratch/selected.tsv"
head -n 5 "$scratch/selected.tsv"
```

```tsv
origin	dest	carrier	flight	dep_delay	arr_delay
EWR	IAH	UA	1545	2	11
LGA	IAH	UA	1714	4	20
JFK	MIA	AA	1141	2	33
JFK	BQN	B6	725	-1	-18
```

结果文件仍有 27,004 条记录。`-E` 的数组决定结果里有哪些列及其顺序。

## 筛出延误的航班

找出从 JFK 出发、到达延误至少 60 分钟的航班。`is_numeric` 先判断是否有可比较的延误值，`-f` 保留匹配记录的原有 19 列及列名。

```sh
hxe -HfE 'str:eq(@origin,"JFK") and is_numeric(@arr_delay) and @arr_delay >= 60' \
  "$input" -o "$scratch/jfk-late.tsv"
wc -l < "$scratch/jfk-late.tsv"
```

得到 499 行，其中一行为表头。

## 航班跨日和跨周

`time_hour` 只记计划出发的整点。加上 `minute` 得到计划时刻，再加上 `dep_delay` 得到实际时刻。两列都以分钟为单位，传给 [`date:add_seconds`](../functions/datetime.md#平移固定秒数) 前要乘以 60。延误为负表示提前，缺失时保留计划时刻，实际时刻留空。

沿用[前面的输入和临时目录](#先查看几列)。`@local` 用原表的年月日构造 UTC 零点，只用来查纽约排班日期所属的 [ISO 周](../functions/datetime.md#常用日历计算)。算 UTC 周和实际出发时刻都用 `@plan`。

```sh
hxe -HE '
  date:from_rfc3339(@time_hour) | date:add_seconds(60 * @minute) as @plan;
  if(is_null(@dep_delay),null,date:add_seconds(@plan,60 * @dep_delay)) as @actual;
  date:make(@year,@month,@day) as @local;
  [@day,@carrier,@flight,@plan,@actual,
   date:format(@local,"%G-W%V") as @local_week,
   date:format(@plan,"%G-W%V") as @utc_week]' "$input" -o "$scratch/departures.tsv"
hxe -HfE '(@day == 1 and str:eq(@carrier,"MQ") and @flight == 3944) or
  (@day == 6 and str:eq(@carrier,"B6") and @flight == 707)' "$scratch/departures.tsv"
```

```tsv
day	carrier	flight	plan	actual	local_week	utc_week
1	MQ	3944	2013-01-01T23:35:00+00:00	2013-01-02T13:48:00+00:00	2013-W01	2013-W01
6	B6	707	2013-01-07T04:59:00+00:00	2013-01-07T05:16:00+00:00	2013-W01	2013-W02
```

MQ 3944 延误 853 分钟，按 UTC 已跨到次日。B6 707 计划在纽约时间 1 月 6 日周日 23:59 出发，换算到 UTC 已是周一。整月有 4,031 班的计划日期在换算后改变，其中 541 班跨周。要找出这 541 班，把第二条命令的筛选条件换成 `str:ne(@local_week,@utc_week)`。

## 计算延误的变化

在整张表上追加 `delay_change`。有出发和到达延误时，计算两者的差。缺少任一项时，结果留空。第一条记录出发晚了 2 分钟，到达晚了 11 分钟，差为 9 分钟。

```sh
hxe -HaE 'if(is_null(@dep_delay) or is_null(@arr_delay),null,@arr_delay - @dep_delay) as @delay_change' \
  "$input" -o "$scratch/with-delay.tsv"
hxe -HsE 'if(@__index <= 4,@delay_change,null) as @delay_change' "$scratch/with-delay.tsv"
```

```tsv
delay_change
9
16
31
-17
```

`with-delay.tsv` 保留全部记录，末列有 606 个空字段。第二条命令读回结果并预览前四行的计算值。用完后可以删除 `scratch` 指向的临时目录，输入表始终保留原样。

### 按列计算时保留原行号

如果手头已有两列数组，先用 [`zip`](../functions/collections.md#zip) 按原行配对。取样本中第 471 到 473 条记录，第二班有出发延误，缺少到达延误。

```console
$ hxe -E 'zip([105,-5,-4],[125,null,24]) | map([d,a]=>if(is_null(@d) or is_null(@a),null,@a-@d)) | str()'
[20,null,28]
$ hxe -E 'zip([105,-5,-4],[125,null,24]) | flat_map([d,a]=>if(is_null(@d) or is_null(@a),[],@a-@d)) | str()'
[20,28]
```

要把结果写回原表，选第一种。只想收集完整记录的差值，选第二种。若先从到达列删除空项，第三班的 24 就会配上第二班的 −5，算出 29。正确和错误的配对都能给出两个数字，核对行数发现不了这个错误。

在整月记录中，按原行计算有 26,398 个有效差值，9,185 个大于零。计算平均变化时可以直接对包含空项的数组调用 [`mean`](../functions/numbers.md#数值与缺省值)。用 `default` 把空项补成零会把另外 606 班也计入分母。

### 区分缺少输入和计算结果为空

如果回调本身可能返回 `null`，直接筛掉所有空值就无法知道哪些航班参与了计算。在仓库根目录用 [paired.hxe](../../examples/library/paired.hxe) 试一下。这里约定延误没有变化时返回 `null`。

```console
$ hxe --imports examples/library -E 'import("paired.hxe") as @pair; @pair([105,-5,-4],[125,null,-4],(d,a)=>if(@a==@d,null,@a-@d)) as @s; str([@s,flatten(@s)])'
[[[20],[],[null]],[20,null]]
```

这里把第三班的到达延误改成了 −4。第二班缺少输入，留下 `[]`。第三班参与了计算，留下 `[null]`。用 `flatten` 去掉外面一层，第三班的结果仍在。回调返回坐标数组时也会保留整个坐标。

下面用 `print` 查看调用顺序。两列在不同位置缺值，只有第二、第四对执行回调。绑定一次后，既可以用 `first` 按原位置写回，也可以只收集参与计算的结果。写回时两种空值都会显示为 `null`。

```console
$ hxe --imports examples/library -E 'import("paired.hxe") as @pair; @pair([null,0,3,9],[2,0,null,12],(d,a)=>print(@a-@d)) as @s; str([map(@s,x=>first(@x)),flatten(@s)])'
0
3
[[null,0,null,3],[0,3]]
```

两列都必须是数组。长度不同时库返回整个 `null`，不会调用回调。长度不确定时先用 `is_null(@s)` 检查。两个空数组配对得到 `[]`。等长也要保证两列沿用相同的行序。

## 每个窗口有几条观测

要统计相邻航班的平均到达延误，先决定“相邻”按什么算。假设按原表顺序取五条记录，到达延误为 `[1,null,null,4,8]`，每次看连续两条。[统计库](../../examples/library/sample_stats.hxe)的 `@stats:summary` 对每个窗口返回 `[非空项数,平均值]`。平均值只计有记录的分钟数，零也算一条。

```console
$ hxe --imports examples/library -E 'import("sample_stats.hxe") as @stats; [1,null,null,4,8] | window(2) | map(@stats:summary) | str()'
[[1,1.0],[0,null],[1,4.0],[2,6.0]]
$ hxe --imports examples/library -E 'import("sample_stats.hxe") as @stats; [1,null,null,4,8] | @stats:observed() | window(2) | map(@stats:summary) | str()'
[[2,2.5],[2,6.0]]
```

第一条命令按原表分窗，第二个窗口的两班都没有数据。第二条先删去缺值，让 1 和 4 相邻，算出 2.5。若只关心原表中两班都有数据的窗口，给第一条命令的 `map` 后面接上 `| filter([n,avg] => @n == 2)`，只留下 `[[2,6.0]]`。
[定长解构](../spec/functions.md#数组形参)还会检查每个统计结果恰有两项。假如统计库漏掉了平均值，只返回 `[2]`，这里会在 `[n,avg]` 报 `Type`。

要用不同的步长反复统计同一列，可以把分窗和统计封装成 `@roll`。宽度必传，步长沿用 `window` 的[命名选项](../spec/functions.md#声明命名选项)。第一次调用按默认步长逐行移动，得到四个窗口。第二次每两行取一窗，最后一行不够分窗。

```console
$ hxe --imports examples/library -E 'import("sample_stats.hxe") as @stats; ((xs,size,step=1)=>window(@xs,@size,step=@step) | map(@stats:summary)) as @roll; [1,null,null,4,8] as @xs; str([@roll(@xs,2),@xs | @roll(2,step=2)])'
[[[1,1.0],[0,null],[1,4.0],[2,6.0]],[[1,1.0],[1,4.0]]]
```

现在按原表行序每十条统计一次，窗口互不重叠。在仓库根目录运行下面的命令。第一步用 `print` 单独输出到达延误，末尾分号让 hxe 省去结果表头。`paste` 把这一列合为一行，空行仍占一个位置。这里的分钟数只含整数和空项，可以用逗号分隔。

```sh
hxe -HE 'print(@arr_delay);' docs/data/nyc-flights-2013-01.tsv |
    paste -sd, - |
    hxe --imports examples/library -E 'import("sample_stats.hxe") as @stats;
        str:split(@1,",") | map(x => if(str:eq(@x,""), null, int(@x)))
          | window(10, step=10) | map(@stats:summary) as @groups;
        [count(@groups), count(filter(@groups, [n,avg] => @n == 0)),
         first(@groups), last(@groups)]' stdin
```

得到 2,700 个[完整窗口](../functions/collections.md#window)，其中 32 个全为空项。首组是 `[10,3.8]`，末组是 `[0,null]`。余下四条记录不够再分一组。这里按记录条数分窗，窗口覆盖的实际时间长短可以不同。
