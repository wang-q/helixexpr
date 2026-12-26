# 用 hxe 处理一整月的航班记录

[实例目录](README.md) · [查看几列](#先查看几列) · [筛选](#筛出延误的航班) · [追加计算列](#计算延误的变化) · [两列配对](#按列计算时保留原行号)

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
hxe -HfE '@origin eq "JFK" and is_numeric(@arr_delay) and @arr_delay >= 60' \
  "$input" -o "$scratch/jfk-late.tsv"
wc -l < "$scratch/jfk-late.tsv"
```

得到 499 行，其中一行为表头。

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
