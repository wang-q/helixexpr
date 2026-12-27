# 日期名字空间与 UTC

[设计原则](README.md) · [日期手册](../functions/datetime.md) · [函数索引](../functions/README.md) · [借鉴 lubridate 的依据](#从-lubridate-借鉴了哪些函数) · [现有函数的组合](#哪些需求用现有函数组合) · [复跑对照](#怎样复跑日期对照)

`date:` 与 [`str:`](language-review.md#列表与字符串的名字空间) 一样，把处理对象写进函数全名。`date:from_rfc3339(@s) | date:format("%F")` 先把文本读成[确定的时刻](README.md#时间值表示一个确定的时刻)，再按 UTC 输出日期。这样，`date:format` 无需根据首参类型决定是否解析文本。日期库的 15 个内置函数都能在没有时钟的环境中使用。

## 同一班飞机落在哪一周

[纽约航班样本](../maintenance/test-sources.md#航班样本)中，B6 707 航班计划在当地时间 2013 年 1 月 6 日周日 23:59 出发。换算到 UTC 是 1 月 7 日周一 04:59。按出发地排班，它属于 `2013-W01`。按 UTC 汇总，它属于 `2013-W02`。在 27,004 班航班中，有 4,031 班的日期随之改变，其中 541 班跨了周。

lubridate 的 [`with_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L29-L52) 保持时刻不变，换一个地区读取日历字段。[`force_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L110-L131) 保留钟面读数，重新指定时区。若把上例的 04:59 当作纽约时间，出发时刻就会推迟五小时。

HelixExpr 的 `datetime` 在换算后不保留原偏移量。要按当地日期分组，应保留原始年月日列。`date:weekday(date:make(@year,@month,@day))` 只借 UTC 零点算出给定日期的星期几。要比较各地航班的先后，则从时间列读取实际对应的时刻。已有的 [`min` 和 `max`](../functions/numbers.md#min-和-max) 可以直接选出最早和最晚的时刻。

## 为什么保留两个读取入口

逐行处理表格时，同一行单独重跑或与其他记录一起读，结果应当相同。lubridate 的 [`parse_date_time`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L624-L690) 默认会[用样本推断格式](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/guess.r#L241-L310)。给定月日年、日月年两种候选顺序，第一行都是 `01/02/2024 00:00`。第二行写 `12/31/2024 00:00` 时，第一行读成 1 月 2 日。第二行改为 `31/12/2024 00:00`，第一行就读成 2 月 1 日。

`date:parse` 要求调用者指定格式，例如 `"%m/%d/%Y %R"`。不同来源的记录可以按来源列选格式。只有日期的文本缺少时分，业务上约定为 UTC 零点时可以显式补齐，已有年月日三列时直接用 `date:make`。

另一个入口 `date:from_rfc3339` 保留了旧 `strftime` 读取文本时的校验规则。它和 `date:parse(@s,"%+")` 都能读 `2024-03-01T01:00:00+08:00`。把末尾换成 `+0800` 或 `UTC`，只有后者能读。统一换成 `%+` 会让原先拒绝的记录通过。[`date:format`](../functions/datetime.md#按指定格式输出) 只格式化时间值，批量读取文本可直接写 `map(@texts,date:from_rfc3339)`。

## 时钟怎样启用

普通调用、管道和传递函数值都写 [`date:` 全名](../spec/functions.md#注册函数的全名)。这个前缀由核心保留。即使宿主注册了 `year`，`date:year` 仍取 UTC 年份。`@date:year` 则是读取变量 `@date` 的字段。

只有 `date:now` 由宿主提供。普通 `parse` 遇到它会报 `UnknownName`。宿主可以[单独启用时钟](../host/functions.md#只启用时钟)，也可以给测试注入固定时刻。注册时位置参数范围须为 `Some(0..=0)`，命名选项须为 `None`。`Some(&[])` 会让宿主额外收到一个空列表，因而不符合签名。

传递 `date:now` 时不读钟，每次调用才读一次。多次计算要共用一个时刻时，先写 `date:now() as @t`。多行共享同一基准时刻时，由宿主传入固定值。

## 从 lubridate 借鉴了哪些函数

下文对照 [lubridate 1.9.5.9000](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/DESCRIPTION#L1-L4) 的实现。选取函数时看具体任务需要哪些输入、哪些中间结果还要继续参与计算。HelixExpr 的日期函数每次处理一组参数，遍历交给 `map`，缺项在调用处处理。

### 从月末倒推最后一个星期五

[每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)可以逐日筛选，也可以每月只查一次星期。后者用到三个函数。

1. **给定年月求当月天数。** lubridate 的 [`days_in_month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L113-L133) 从日期取出月份，内部的 `.days_in_month(m,y)` 可以直接用月和年计算。`date:days_in_month` 采用后者的做法，按年、月排列参数，与 `date:make` 一致。
2. **构造月末。** [`make_date` 和 `make_datetime`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L85-L136) 对 1900 年 2 月 29 日的处理不同。前者[检查月内日](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/src/datetime.c#L160-L199)后返回 `NA`，后者进位到 3 月 1 日。`date:make` 先检查日期，非法日期报 `Domain`，合法日期返回当天 UTC 零点。
3. **找出要回退的天数。** [`wday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L63-L109) 的周起点可以配置。`date:weekday` 固定采用 `week_start = 1` 的编号，周一为 1，周五为 5。若月末为 `@end`，星期编号为 `@w`，最后一个周五就是 `@end - ((@w - 5 + 7) % 7)`。2024 年 2 月 29 日是周四，回退 6 天得到 23 日。5 月 31 日恰好是周五，回退 0 天。

### 取字段时怎样保持签名一致

lubridate 的 [`year`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L23-L35) 可以从时刻取公历年，也可以从 `Period` 取年分量。[`month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L32-L53) 可以返回编号或标签。这里让[七个字段函数](../functions/datetime.md#提取-utc-字段)沿用 `date:weekday` 的签名，接收一个 `datetime`，返回一个 UTC 整数字段。按年月分组用 `[date:year(@t),date:month(@t)]`，就能分开不同年份的一月。

月内日和年内日序各有用途。`2024-03-01T01:04:05.250+08:00` 在 UTC 是 2 月 29 日 17:04:05.250。`date:day` 得 29，可与当月天数比较来判断是否月末。`date:day_of_year` 像 [`yday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L135-L142) 一样从 1 数起，得 60。

[`second`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-second.r#L20-L32) 可以返回小数。这里的 `date:second` 与 `%S` 一致，取整秒且不舍入。`23:59:59.999999999` 取 59，闰秒 `23:59:60.250` 取 60。用 Unix 秒数对 60 取余会把这两个值都算成 59。需要小数部分时用 `date:format(@t,"%f")` 取九位纳秒文本。

### 从计划整点还原出发时刻

航班表的 `time_hour` 只记计划整点。先加计划分钟，再加有正负号的延误分钟。1 月 1 日的 MQ 3944 航班从 `23:00Z` 加 35 分钟得到 `23:35Z`，再加 853 分钟得到次日 `13:48Z`。缺少延误的记录保留计划时刻，实际出发时刻记为 `null`。

lubridate 的 [`dminutes`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/durations.r#L320-L328) 将分钟换成秒，再把[时长加到时刻上](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-addition.r#L16-L36)。这里直接写 `date:add_seconds(@scheduled,60 * @dep_delay)`。固定秒数适合处理延误。推算当地次日同一钟点还要考虑夏令时，推算[下个月的同一天](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-m+.r#L123-L151)还要约定目标月缺少这一天时如何处理。

### 为什么取整后仍返回时刻

借鉴 [`floor_date`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/round.r#L187-L207)，`date:floor(@t,"week")` 返回所在周的周一 UTC 零点。用它作 [`collect_by` 的分组键](../functions/datetime.md#按-utc-取整)，2020 年 12 月 28 日和 2021 年 1 月 3 日归到同一组，1 月 4 日另开一组。分组后仍能按时刻比较或排序，输出时再决定用周一的日期还是周编号作标签。

## 哪些需求用现有函数组合

ISO 周年、ISO 周数、闰年判断、今天和季度这五项都能用现有函数表达，不再为它们单独增加函数。

| 需求 | 现有写法 | 选择依据 |
| --- | --- | --- |
| ISO 周年和周数 | `date:format(@t,"%G-W%V")` | [`isoyear`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L73-L86) 与 [`isoweek`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-week.r#L36-L51) 要配套使用。需要整数时可分别对 `%G` 和 `%V` 的结果用 `int` |
| 判断闰年 | `date:days_in_month(@year,2) == 29` | 直接复用二月天数的规则。输入时刻时先用 `date:year` 取年份 |
| 今天的 UTC 零点 | `date:floor(date:now(),"day")` | [`today`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L38-L52) 取决于时钟和时区。只需 UTC 日期文本可用 `date:format(date:now(),"%F")` |
| 自然季度 | `floor((date:month(@t)-1)/3)+1` | 1 月至 3 月为第一季度。[财年起点](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-quarter.r#L11-L40)由业务决定 |

跨年时尤其要区分公历年 `%Y` 和 ISO 周年 `%G`。2018 年 1 月 1 日和 12 月 31 日都是周一。用 `%Y-W%V` 会把两天都写成 `2018-W01`。用 `%G-W%V` 分别得到 `2018-W01` 和 `2019-W01`。

## 怎样复跑日期对照

[日期测试](../../tests/functions/datetime.rs)核对返回值、参数检查和错误位置。[宿主测试](../../tests/hosts/namespaces.rs)核对全名、短名和时钟注册。常规构建和测试无需 R 或 `ref/`。

要独立核对日历和航班结果，可在仓库根目录运行[对照脚本](../../tools/probes/lubridate.R)。复测环境为 R 4.4.2、上述 lubridate 版本和 timechange 0.4.0。

```sh
cargo build --locked --release --bin hxe
Rscript --vanilla tools/probes/lubridate.R target/release/hxe
```

- **公历周期。** 2000 至 2399 年共 146,097 天，其中 687 天的公历年与 ISO 周年不同。脚本逐日核对 UTC 字段、星期、ISO 周标签和周一起点，并用逐日筛选出的 4,800 个最后周五校验月末倒推。
- **跨日和精度。** 遍历 2024 年 3 月 1 日偏移量为 `+05:45` 的 86,400 个整秒，其中 20,700 个落在 UTC 的 2 月 29 日。R 的 `POSIXct` 无法保留闰秒，还可能把最后一纳秒舍入到次日，这些边界用写明的预期值核对。
- **航班。** 核对 27,004 个计划时刻和所属的 UTC 周一起点。26,483 个实际出发时刻换算回纽约钟点后与 `dep_time` 一致，另有 521 条缺项。

脚本还会在合法样本上对照[早期脚本原型](../../tools/probes/date-candidates.hxe)。传入两个程序路径时，旧版（如 `bdb25ad`）在前，负责读取、格式化和运行原型。现版在后，负责内置日历运算和字段提取。
