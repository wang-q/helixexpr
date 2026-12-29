# 函数索引

[文档目录](../README.md) · [读懂一条管道](../spec/README.md#读懂一条管道) · [按用途查函数](#按用途查函数) · [内置函数 A–Z](#内置函数) · [标准环境](#标准环境) · [函数调用与管道](../spec/functions.md#调用约定)

已知函数名时，在本页搜索 `名字(`，点击签名可跳到该函数的规则与示例。找不到 `print`、`env` 或 `date:now` 时，先核对宿主是否注册了[相应的环境函数](#标准环境)。

## 按用途查函数

| 我想做什么 | 查阅位置 |
| --- | --- |
| 认出空值，决定要不要填补 | [类型判断](../spec/values.md#类型判断)、[空字段](../spec/rows.md#字段什么时候变成值)、[选择备用值](../spec/operators.md#选择备用值) |
| 转换数字、取整或汇总 | [数值函数](numbers.md)、[统计时怎样处理空值](numbers.md#数值与缺省值)、[无穷和 NaN](../spec/values.md#非有限浮点数) |
| 按分布计算概率、分位数或抽样 | [概率分布](probability.md)、[上尾和下尾](probability.md#上尾和下尾)、[给定种子重放样本](probability.md#可复现抽样) |
| 总结观测数据或检验假设 | [描述统计](statistics.md#描述统计)、[假设检验](statistics.md#假设检验)、[多重检验校正](statistics.md#多重检验校正) |
| 判断相等或先后 | [按值比较、数值和日期时间的顺序](../spec/operators.md#比较)、[文本比较](text.md#文本比较) |
| 取最小值或最大值 | [数值和日期时间](numbers.md#min-和-max)、[按字典序选取文本](text.md#strmin-和-strmax) |
| 测量、查找或截取文本和数组 | [长度和空值](sequences.md#长度和空值)、[查子串或数组成员](sequences.md#contains)、[按终点或长度截取](sequences.md#位置与数量) |
| 清理文本、提取内容或生成标签 | [大小写与替换](text.md#文本处理)、[正则表达式](regex.md#正则表达式)、[拆分和拼接](sequences.md#拆分和拼接)、[格式化](fmt.md)、[编码和摘要](text.md#编码和摘要) |
| 计算日期和时间 | [解析、比较与显示](datetime.md)、[提取 UTC 字段](datetime.md#提取-utc-字段)、[读取当前时间](datetime.md#读取当前时间)、[ISO 周、闰年和季度](datetime.md#常用日历计算) |
| 生成数组，取一项或合并多组数据 | [转为数组](collections.md#list)、[生成序列](collections.md#范围生成)、[按下标取值](collections.md#数组操作)、[按键取值](../spec/values.md#关联列表)、[组合和分组](collections.md#修改和组合数组)、[空数组和缺失的数组](collections.md#数组与空值) |
| 按出现次序分析一组数据 | [统计频次](collections.md#frequency)、[切分连续段](higher-order.md#chunk_by)、[滑动窗口](collections.md#window)、[按文本键分组](higher-order.md#group_by)、[按多列分组](higher-order.md#collect_by) |
| 判断是否有元素满足条件，或是否全部满足 | [any 和 all](higher-order.md#any-和-all) |
| 按条件取开头的一段，或在累计值到达目标时停止 | [take_while](higher-order.md#take_while-和-partition)、[take_until](higher-order.md#take_until) |
| 对每一项使用同一个函数 | [映射、筛选和归约](higher-order.md#高阶函数)、[稳定排序](higher-order.md#稳定排序)、[编写回调](../spec/functions.md#lambda-参数) |
| 查看运行环境或中间结果 | [读取进程信息](environment.md#时钟版本和进程信息)、[打印并返回一个值](environment.md#输出和返回值) |

## 内置函数

表中 76 个短名属于默认名字空间 `std`。调用时可以写 `abs(-2)` 或 `std:abs(-2)`，传递函数值时要写[全名](../spec/functions.md#注册函数的全名)，如 `map([-2,3],std:abs)`。

字符串库的 33 个函数和日期库的 15 个内置函数始终保留 `str:` 和 `date:` 前缀。例如 `reverse(@cities)` 颠倒城市顺序，`map(@cities,str:reverse)` 逐个反转城市名，`map(@times,date:from_rfc3339)` 逐个读取时刻。时钟 `date:now` 另列在[标准环境](#标准环境)中。

默认启用的 `probability` 特性提供 40 个 [`dist:` 分布函数](probability.md)和 15 个 [`stat:` 统计函数](statistics.md)。调用和传递函数值时都须保留前缀。关闭该特性时，两个名字空间都[交给宿主](../host/README.md#选择概率和统计函数)。

`str(x)` 转换任意值，`join` 用分隔符连接数组中的各项，`fmt` 按模板排版。这三个函数都属于 `std`。处理文本本身时写全名，例如 `str:upper("abc")` 和 `str:split("a,b",",")`。

位置参数必须传入，`...` 允许追加位置实参。`名字=默认值` 标记只能按名字传入的选项，`=…` 表示省略时取到末尾。
例如 `str:substr("abc",1,length=1)` 取一个字符，省略 `length` 时取到末尾。`zip(xs, ys, ...)` 至少需要两个。
两张签名表和各项链接中的函数规则都是[语言规范](../spec/README.md#适用范围)的一部分。返回列给出常规类型，空值和错误等特殊情况见各项链接。

| 调用 | 返回 | 说明 |
| --- | --- | --- |
| [`abs(x)`](numbers.md#absceilfloorround-和-sqrt) | 数值 | 绝对值，最小整数的绝对值越界 |
| [`all(xs, predicate)`](higher-order.md#any-和-all) | 布尔 | 每项都满足条件时为真，遇到第一个假值就停 |
| [`any(xs, predicate)`](higher-order.md#any-和-all) | 布尔 | 有一项满足条件即为真，遇到第一个真值就停 |
| [`assoc(xs, key)`](../spec/values.md#关联列表) | 数组或空值 | 第一对匹配的 `[键,值]`，缺键返回 `null` |
| [`ceil(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 向上取整 |
| [`chunk_by(xs, key)`](higher-order.md#chunk_by) | 数组 | 把相邻且键相同的原值放在同一段，按输入顺序返回各段 |
| [`collect_by(xs, key)`](higher-order.md#collect_by) | 数组 | 按集合比较分组，按首次出现顺序返回原键和该组的全部记录 |
| [`concat(xs, ...)`](sequences.md#concat) | 数组 | 按顺序连接数组，跳过任意位置的 `null` |
| [`contains(xs, value)`](sequences.md#contains) | 布尔 | 按集合比较查找数组成员 |
| [`cos(x)`](numbers.md#三角函数) | 浮点 | 余弦，输入弧度 |
| [`count(xs)`](sequences.md#lencount-和-strlen) | 整数 | 元素总数，`null` 元素也计入 |
| [`date:add_seconds(t, n)`](datetime.md#平移固定秒数) | 日期时间 | 加上整数秒，保留小数秒，越界报 `Overflow` |
| [`date:day(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回月内日，1 至 31 |
| [`date:day_of_year(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回年内日序，1 至 365 或 366 |
| [`date:days_in_month(year, month)`](datetime.md#当月天数) | 整数 | 公历年月的天数，含闰年判断 |
| [`date:floor(t, unit)`](datetime.md#按-utc-取整) | 日期时间 | 按 UTC 向下取整到小时、日、周、月或年起点 |
| [`date:format(t, format)`](datetime.md#按指定格式输出) | 文本 | 按 UTC 格式化时间值 |
| [`date:from_rfc3339(s)`](datetime.md#读取-rfc-3339-文本) | 日期时间 | 读取 RFC 3339 文本并换算到 UTC |
| [`date:hour(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回 24 小时制的时，0 至 23 |
| [`date:make(year, month, day)`](datetime.md#构造时刻) | 日期时间 | 用年月日构造 UTC 当天零点 |
| [`date:minute(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回分，0 至 59 |
| [`date:month(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回月，1 至 12 |
| [`date:parse(s, format)`](datetime.md#从文本读出时刻) | 日期时间 | 按指定格式读入时刻，换算到 UTC |
| [`date:second(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回整秒，闰秒为 60，不舍入 |
| [`date:weekday(t)`](datetime.md#星期几) | 整数 | 按 UTC 返回周一 1 到周日 7 |
| [`date:year(t)`](datetime.md#提取-utc-字段) | 整数 | 按 UTC 返回公历年，含 0 年和扩展年份 |
| [`default(value, fallback)`](../spec/operators.md#条件选择与短路) | 值 | 仅当原值为 `null` 时计算并返回备用值 |
| [`dist:beta_cdf(x, shape1, shape2, upper_tail=false)`](probability.md#beta-分布) | 浮点 | Beta 分布的累计概率 |
| [`dist:beta_pdf(x, shape1, shape2)`](probability.md#beta-分布) | 浮点 | Beta 分布的概率密度 |
| [`dist:beta_quantile(p, shape1, shape2, upper_tail=false)`](probability.md#beta-分布) | 浮点 | Beta 分布的分位数 |
| [`dist:beta_sample(n, seed, shape1, shape2)`](probability.md#beta-分布) | 数组 | 按种子生成 Beta 分布样本 |
| [`dist:binomial_cdf(x, trials, prob, upper_tail=false)`](probability.md#二项分布) | 浮点 | 二项分布的累计概率 |
| [`dist:binomial_pmf(x, trials, prob)`](probability.md#二项分布) | 浮点 | 二项分布的单点概率 |
| [`dist:binomial_quantile(p, trials, prob, upper_tail=false)`](probability.md#二项分布) | 整数 | 二项分布的分位数 |
| [`dist:binomial_sample(n, seed, trials, prob)`](probability.md#二项分布) | 数组 | 按种子生成二项分布样本 |
| [`dist:chi_square_cdf(x, df, upper_tail=false)`](probability.md#卡方分布) | 浮点 | 卡方分布的累计概率 |
| [`dist:chi_square_pdf(x, df)`](probability.md#卡方分布) | 浮点 | 卡方分布的概率密度 |
| [`dist:chi_square_quantile(p, df, upper_tail=false)`](probability.md#卡方分布) | 浮点 | 卡方分布的分位数 |
| [`dist:chi_square_sample(n, seed, df)`](probability.md#卡方分布) | 数组 | 按种子生成卡方分布样本 |
| [`dist:exponential_cdf(x, rate, upper_tail=false)`](probability.md#指数分布) | 浮点 | 指数分布的累计概率 |
| [`dist:exponential_pdf(x, rate)`](probability.md#指数分布) | 浮点 | 指数分布的概率密度 |
| [`dist:exponential_quantile(p, rate, upper_tail=false)`](probability.md#指数分布) | 浮点 | 指数分布的分位数 |
| [`dist:exponential_sample(n, seed, rate)`](probability.md#指数分布) | 数组 | 按种子生成指数分布样本 |
| [`dist:f_cdf(x, df1, df2, upper_tail=false)`](probability.md#f-分布) | 浮点 | F 分布的累计概率 |
| [`dist:f_pdf(x, df1, df2)`](probability.md#f-分布) | 浮点 | F 分布的概率密度 |
| [`dist:f_quantile(p, df1, df2, upper_tail=false)`](probability.md#f-分布) | 浮点 | F 分布的分位数 |
| [`dist:f_sample(n, seed, df1, df2)`](probability.md#f-分布) | 数组 | 按种子生成 F 分布样本 |
| [`dist:gamma_cdf(x, shape, scale, upper_tail=false)`](probability.md#gamma-分布) | 浮点 | Gamma 分布的累计概率 |
| [`dist:gamma_pdf(x, shape, scale)`](probability.md#gamma-分布) | 浮点 | Gamma 分布的概率密度 |
| [`dist:gamma_quantile(p, shape, scale, upper_tail=false)`](probability.md#gamma-分布) | 浮点 | Gamma 分布的分位数 |
| [`dist:gamma_sample(n, seed, shape, scale)`](probability.md#gamma-分布) | 数组 | 按种子生成 Gamma 分布样本 |
| [`dist:normal_cdf(x, mean=0, sd=1, upper_tail=false)`](probability.md#正态分布) | 浮点 | 正态分布的累计概率 |
| [`dist:normal_pdf(x, mean=0, sd=1)`](probability.md#正态分布) | 浮点 | 正态分布的概率密度 |
| [`dist:normal_quantile(p, mean=0, sd=1, upper_tail=false)`](probability.md#正态分布) | 浮点 | 正态分布的分位数 |
| [`dist:normal_sample(n, seed, mean=0, sd=1)`](probability.md#正态分布) | 数组 | 按种子生成正态分布样本 |
| [`dist:poisson_cdf(x, lambda, upper_tail=false)`](probability.md#泊松分布) | 浮点 | 泊松分布的累计概率 |
| [`dist:poisson_pmf(x, lambda)`](probability.md#泊松分布) | 浮点 | 泊松分布的单点概率 |
| [`dist:poisson_quantile(p, lambda, upper_tail=false)`](probability.md#泊松分布) | 整数 | 泊松分布的分位数 |
| [`dist:poisson_sample(n, seed, lambda)`](probability.md#泊松分布) | 数组 | 按种子生成泊松分布样本 |
| [`dist:t_cdf(x, df, upper_tail=false)`](probability.md#中心-t-分布) | 浮点 | 中心 t 分布的累计概率 |
| [`dist:t_pdf(x, df)`](probability.md#中心-t-分布) | 浮点 | 中心 t 分布的概率密度 |
| [`dist:t_quantile(p, df, upper_tail=false)`](probability.md#中心-t-分布) | 浮点 | 中心 t 分布的分位数 |
| [`dist:t_sample(n, seed, df)`](probability.md#中心-t-分布) | 数组 | 按种子生成中心 t 分布样本 |
| [`dist:uniform_cdf(x, min=0, max=1, upper_tail=false)`](probability.md#均匀分布) | 浮点 | 均匀分布的累计概率 |
| [`dist:uniform_pdf(x, min=0, max=1)`](probability.md#均匀分布) | 浮点 | 均匀分布的概率密度 |
| [`dist:uniform_quantile(p, min=0, max=1, upper_tail=false)`](probability.md#均匀分布) | 浮点 | 均匀分布的分位数 |
| [`dist:uniform_sample(n, seed, min=0, max=1)`](probability.md#均匀分布) | 数组 | 按种子生成均匀分布样本 |
| [`drop(xs, n)`](sequences.md#take-和-drop) | 数组或空值 | 从切分点取到数组末尾，负数从末尾倒数 |
| [`exp(x)`](numbers.md#幂和对数) | 浮点 | 自然指数 |
| [`filter(xs, predicate)`](higher-order.md#filter-和-filter_index) | 数组 | 保留满足条件的原元素 |
| [`filter_index(xs, predicate)`](higher-order.md#filter-和-filter_index) | 数组 | 返回这些元素从 0 开始的下标 |
| [`first(xs)`](collections.md#first-和-last) | 值 | 第一项，空数组返回 `null` |
| [`flat_map(xs, f)`](higher-order.md#flat_map) | 数组 | 映射后展开一层 |
| [`flatten(xs)`](collections.md#flatten-和-reverse) | 数组 | 展开一层嵌套数组 |
| [`float(x)`](numbers.md#int-和-float) | 浮点 | 转为双精度数 |
| [`floor(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 向下取整 |
| [`fmt(template, ...)`](fmt.md#格式化) | 文本 | 把参数或绑定值填入模板 |
| [`frequency(xs)`](collections.md#frequency) | 数组 | 按首次出现顺序返回每个不同值和它的出现次数 |
| [`group_by(xs, key)`](higher-order.md#group_by) | 数组 | 按文本键分组，返回按键首次出现顺序排列的关联列表 |
| [`grouped(xs, size)`](collections.md#grouped) | 数组 | 按组长切分，保留最后不足一组的部分 |
| [`if(condition, yes, no)`](../spec/operators.md#条件选择与短路) | 值 | 只求选中一支，三个实参都要写 |
| [`int(x)`](numbers.md#int-和-float) | 整数 | 向零截断，整数文本保留全部有效位 |
| [`is_bool(x)`](../spec/values.md#类型判断) | 布尔 | 是否为布尔值 |
| [`is_empty(x)`](sequences.md#is_empty) | 布尔 | 是否为零项，仅 `null` 和 `[]` 为真 |
| [`is_finite(x)`](../spec/values.md#非有限浮点数) | 布尔 | 是否为有限数值 |
| [`is_float(x)`](../spec/values.md#类型判断) | 布尔 | 是否为浮点数 |
| [`is_inf(x)`](../spec/values.md#非有限浮点数) | 布尔 | 是否为正无穷或负无穷 |
| [`is_int(x)`](../spec/values.md#类型判断) | 布尔 | 是否为整数 |
| [`is_list(x)`](../spec/values.md#类型判断) | 布尔 | 是否为数组 |
| [`is_nan(x)`](../spec/values.md#非有限浮点数) | 布尔 | 是否为浮点 NaN |
| [`is_null(x)`](../spec/values.md#类型判断) | 布尔 | 是否为空值 |
| [`is_numeric(x)`](../spec/values.md#类型判断) | 布尔 | 是否为整数或浮点数 |
| [`is_string(x)`](../spec/values.md#类型判断) | 布尔 | 是否为文本 |
| [`item(xs, index)`](collections.md#itemnth-和-replace_nth) | 值 | 取一项，越界报 `Bounds` |
| [`join(xs, separator)`](sequences.md#join) | 文本 | 在相邻项之间插入分隔符 |
| [`last(xs)`](collections.md#first-和-last) | 值 | 最后一项，空数组返回 `null` |
| [`len(x)`](sequences.md#lencount-和-strlen) | 整数 | 按 `list(x)` 计项，`null` 为 0，文本、数字和函数各为 1 |
| [`list(x)`](collections.md#list) | 数组 | 空值转为空数组，数组原样返回，其他值各包成一项 |
| [`ln(x)`](numbers.md#幂和对数) | 浮点 | 自然对数 |
| [`log10(x)`](numbers.md#幂和对数) | 浮点 | 以 10 为底的对数 |
| [`lookup(xs, key)`](../spec/values.md#关联列表) | 值 | 第一对匹配的值，缺键返回 `null` |
| [`map(xs, f)`](higher-order.md#map) | 数组 | 每项映射到一个结果 |
| [`max(x, ...)`](numbers.md#min-和-max) | 数值、日期时间或空值 | 取最大值或最晚时刻，允许一维数组 |
| [`mean(xs)`](numbers.md#sum-和-mean) | 浮点或空值 | 算术平均数，空数组得 `null` |
| [`min(x, ...)`](numbers.md#min-和-max) | 数值、日期时间或空值 | 取最小值或最早时刻，允许一维数组 |
| [`nth(xs, index)`](collections.md#itemnth-和-replace_nth) | 值 | 取一项，越界返回 `null` |
| [`partition(xs, predicate)`](higher-order.md#take_while-和-partition) | 数组 | 按谓词结果的真假分为两组，真值组在前 |
| [`pow(x, y)`](numbers.md#幂和对数) | 数值 | 计算 `x` 的 `y` 次方，整数结果保留精度 |
| [`range(start, end, step=1)`](collections.md#范围生成) | 数组 | 从起点按步长生成，终点不包含在内 |
| [`reduce(xs, initial, f)`](higher-order.md#reduce) | 值 | 从左向右归约，每次传入累计值和当前项 |
| [`replace_nth(xs, index, value)`](collections.md#itemnth-和-replace_nth) | 数组 | 生成替换一项后的新数组 |
| [`reverse(xs)`](collections.md#flatten-和-reverse) | 数组或空值 | 颠倒数组最外层元素的顺序 |
| [`round(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 舍入到最近整数，正好居中时远离零 |
| [`scan(xs, initial, f)`](higher-order.md#scan) | 数组 | 从左向右保留每步的新累计值，结果不含初值 |
| [`sin(x)`](numbers.md#三角函数) | 浮点 | 正弦，输入弧度 |
| [`sin_deg(x)`](numbers.md#三角函数) | 浮点 | 正弦，输入度数 |
| [`sin_rad(x)`](numbers.md#三角函数) | 浮点 | 与 `sin` 相同 |
| [`slice(xs, start, end=…)`](sequences.md#slice) | 数组 | 从起点取到终点之前 |
| [`sort(xs)`](higher-order.md#稳定排序) | 数组 | 按元素值稳定排序 |
| [`sort_by(xs, key)`](higher-order.md#稳定排序) | 数组 | 按计算出的键稳定排序 |
| [`sqrt(x)`](numbers.md#absceilfloorround-和-sqrt) | 浮点 | 平方根，负数得 `NaN` |
| [`stat:adjust_p(ps, method="holm")`](statistics.md#多重检验校正) | 数组 | 按原顺序返回 Holm、BH 或 Bonferroni 校正值 |
| [`stat:chi_square_independence_test(table, correct=true)`](statistics.md#卡方独立性检验) | 关联列表 | 检验列联表的行和列是否独立 |
| [`stat:cor(xs, ys)`](statistics.md#方差与相关) | 浮点或空值 | 成对观测的 Pearson 相关系数 |
| [`stat:cov(xs, ys)`](statistics.md#方差与相关) | 浮点或空值 | 成对观测的样本协方差 |
| [`stat:exact_binomial_test(k, trials, prob, alternative="two_sided", confidence=0.95)`](statistics.md#二项精确检验) | 关联列表 | 检验成功概率 |
| [`stat:median(xs)`](statistics.md#中位数与分位数) | 浮点或空值 | 样本中位数 |
| [`stat:median_abs_dev(xs)`](statistics.md#中位数与分位数) | 浮点或空值 | 到中位数的绝对距离的中位数，不缩放 |
| [`stat:one_sample_t_test(xs, mu=0, alternative="two_sided", confidence=0.95)`](statistics.md#均值的-t-检验) | 关联列表 | 检验单组的总体均值 |
| [`stat:paired_t_test(xs, ys, mu=0, alternative="two_sided", confidence=0.95)`](statistics.md#均值的-t-检验) | 关联列表 | 检验配对差值的总体均值 |
| [`stat:pearson_cor_test(xs, ys, alternative="two_sided", confidence=0.95)`](statistics.md#pearson-相关性检验) | 关联列表 | 检验总体相关系数是否为零 |
| [`stat:quantile(xs, p)`](statistics.md#中位数与分位数) | 浮点或空值 | 在有序样本上做线性插值 |
| [`stat:rank(xs)`](statistics.md#秩) | 数组 | 从 1 起给秩，并列取平均 |
| [`stat:sd(xs)`](statistics.md#方差与相关) | 浮点或空值 | 样本标准差 |
| [`stat:var(xs)`](statistics.md#方差与相关) | 浮点或空值 | 样本方差，分母为有效项数减一 |
| [`stat:welch_t_test(xs, ys, mu=0, alternative="two_sided", confidence=0.95)`](statistics.md#均值的-t-检验) | 关联列表 | 检验两独立总体的均值差，允许方差不同 |
| [`str(x)`](../spec/values.md#文本表示) | 文本 | 标量转文本，集合转紧凑表示，函数显示为 `<lambda>` |
| [`str:base64(s)`](text.md#编码和摘要) | 文本 | 将 UTF-8 编码成 Base64 |
| [`str:byte_len(s)`](text.md#strbyte_len) | 整数 | 文本的 UTF-8 字节数，空文本为 0 |
| [`str:concat(s, ...)`](sequences.md#concat) | 文本 | 按顺序拼接一个或多个文本 |
| [`str:contains(s, part)`](sequences.md#contains) | 布尔 | 按字面查找子串，区分大小写 |
| [`str:drop(s, n)`](sequences.md#take-和-drop) | 文本 | 从切分点取到文本末尾 |
| [`str:ends_with(s, suffix)`](text.md#strstarts_withstrends_with-和-strreplace) | 布尔 | 检查后缀 |
| [`str:eq(a, b)`](text.md#文本比较) | 布尔 | 两段文本是否完全相同 |
| [`str:ge(a, b)`](text.md#文本比较) | 布尔 | 按字典序，`a` 是否在 `b` 之后或与它相同 |
| [`str:gt(a, b)`](text.md#文本比较) | 布尔 | 按字典序，`a` 是否在 `b` 之后 |
| [`str:is_empty(s)`](sequences.md#is_empty) | 布尔 | 文本是否为空字符串 |
| [`str:le(a, b)`](text.md#文本比较) | 布尔 | 按字典序，`a` 是否在 `b` 之前或与它相同 |
| [`str:len(s)`](sequences.md#lencount-和-strlen) | 整数 | 文本的 Unicode 标量数，空文本为 0 |
| [`str:lower(s)`](text.md#strtrimstrupper-和-strlower) | 文本 | 转小写 |
| [`str:lt(a, b)`](text.md#文本比较) | 布尔 | 按字典序，`a` 是否在 `b` 之前 |
| [`str:max(a, b)`](text.md#strmin-和-strmax) | 文本 | 返回两段文本中字典序靠后的原文 |
| [`str:md5(s)`](text.md#编码和摘要) | 文本 | MD5 摘要 |
| [`str:min(a, b)`](text.md#strmin-和-strmax) | 文本 | 返回两段文本中字典序靠前的原文 |
| [`str:ne(a, b)`](text.md#文本比较) | 布尔 | 两段文本是否不同 |
| [`str:regex_extract(s, pattern, group=0)`](regex.md#捕获组和空结果) | 文本或空值 | 首次匹配的全文或指定捕获组 |
| [`str:regex_match(s, pattern)`](regex.md#正则表达式) | 布尔 | 字符串中是否有匹配 |
| [`str:regex_replace(s, pattern, replacement)`](regex.md#替换模板) | 文本 | 替换全部匹配，替换文本可引用捕获组 |
| [`str:replace(s, from, to)`](text.md#strstarts_withstrends_with-和-strreplace) | 文本 | 替换全部不重叠的匹配 |
| [`str:reverse(s)`](collections.md#flatten-和-reverse) | 文本 | 按 Unicode 标量反转文本 |
| [`str:sha256(s)`](text.md#编码和摘要) | 文本 | SHA-256 摘要 |
| [`str:split(s, separator)`](sequences.md#strsplit) | 数组 | 按字面分隔符拆分 |
| [`str:starts_with(s, prefix)`](text.md#strstarts_withstrends_with-和-strreplace) | 布尔 | 检查前缀 |
| [`str:substr(s, start, length=…)`](sequences.md#strsubstr) | 文本 | 从起点取指定长度，省略长度时取到末尾 |
| [`str:take(s, n)`](sequences.md#take-和-drop) | 文本 | 取文本切分点之前的部分 |
| [`str:trim(s)`](text.md#strtrimstrupper-和-strlower) | 文本 | 去掉两端空白 |
| [`str:truncate(s, length, suffix="...")`](sequences.md#strtruncate) | 文本 | 超长时截短，结果不超过指定长度，默认后缀 `...` |
| [`str:unbase64(s)`](text.md#编码和摘要) | 文本 | 将 Base64 还原为 UTF-8 文本 |
| [`str:upper(s)`](text.md#strtrimstrupper-和-strlower) | 文本 | 转大写 |
| [`str:wordcount(s)`](text.md#strwordcount) | 整数 | 按空白分词并计数 |
| [`sum(xs)`](numbers.md#sum-和-mean) | 数值 | 数组求和，空数组得整数 0 |
| [`take(xs, n)`](sequences.md#take-和-drop) | 数组或空值 | 取数组切分点之前的部分，负数从末尾倒数 |
| [`take_until(xs, predicate)`](higher-order.md#take_until) | 数组 | 取开头到第一个满足停止条件的项，保留该项 |
| [`take_while(xs, predicate)`](higher-order.md#take_while-和-partition) | 数组 | 取开头到第一个不满足保留条件的项之前 |
| [`tan(x)`](numbers.md#三角函数) | 浮点 | 正切，输入弧度 |
| [`type(x)`](../spec/values.md#类型判断) | 文本 | 返回类型名 |
| [`unique(xs)`](collections.md#去重和查找) | 数组 | 去重，保留最先出现的一项 |
| [`window(xs, size, step=1)`](collections.md#window) | 数组 | 从第一项起按步长取完整窗口，默认每次向右移动一项 |
| [`zip(xs, ys, ...)`](collections.md#zip) | 数组 | 按位置组成多个数组，长度取最短 |

## 标准环境

以下七个函数由宿主选择注册。hxe、在线演示和原生演示都启用它们，普通 Rust `parse` 不启用。
`print` 和 `eprint` 还接受可选的命名参数 `sep` 和 `end`；hxe 和在线演示在解析时启用它们，规则见[输出和返回值](environment.md#输出和返回值)。
只有执行到调用处才读取环境或写出内容，未选中的分支和常量折叠都不会提前调用这些函数。

| 调用 | 返回 | 说明 |
| --- | --- | --- |
| [`cwd()`](environment.md#时钟版本和进程信息) | 文本或空值 | 当前工作目录，读取失败返回 `null` |
| [`date:now()`](environment.md#时钟版本和进程信息) | 日期时间 | 当前 UTC 时间，浏览器使用用户设备的时钟 |
| [`env(name)`](environment.md#时钟版本和进程信息) | 文本或空值 | 读取环境变量，未设置或无法读取时返回 `null` |
| [`eprint(value, ..., sep=" ", end="\n")`](environment.md#输出和返回值) | 最后一个实参 | 向标准错误写一行，可用 `sep` 和 `end` |
| [`platform()`](environment.md#时钟版本和进程信息) | 文本 | 编译目标系统名，浏览器为 `wasm` |
| [`print(value, ..., sep=" ", end="\n")`](environment.md#输出和返回值) | 最后一个实参 | 向标准输出写一行，可用 `sep` 和 `end` |
| [`version()`](environment.md#时钟版本和进程信息) | 文本 | 宿主提供的程序版本 |
