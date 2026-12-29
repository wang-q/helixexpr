# 样本统计与假设检验

[函数索引](README.md) · [描述统计](#描述统计) · [假设检验](#假设检验) · [多重检验校正](#多重检验校正) · [概率分布](probability.md)

`stat:` 处理已有观测、计数或一组 p 值，随默认特性 [`probability`](../host/README.md#选择概率和统计函数) 启用。求和、均值和极值仍用 [`sum`、`mean`、`min` 和 `max`](numbers.md)。

## 描述统计

样本须为数组，观测须为整数或有限浮点数，允许用 `null` 标记缺失。文本、布尔值和子数组报 `Type`，`NaN` 和无穷报 `Domain`。数值文本需要显式转换。没有观测用 `[]` 表示，整个数组传 `null` 报 `Type`。

单列计算跳过缺失项。成对计算要求原数组等长，按原位置配对后，只保留双方都有值的观测。长度不同报 `Domain`，被舍弃行里的非空值仍须合法。独立两组分别去掉缺失项。秩和校正结果按输入位置返回，缺失处仍为 `null`。

## 中位数与分位数

`stat:quantile` 先将有效观测升序排列，再在从零计的 `(n-1)*p` 处做线性插值。这是 R 的第 7 类样本分位数。概率 `p` 必须在 [0,1] 内，端点分别取最小值和最大值。`stat:median` 等于取 `p=0.5`。

`stat:median_abs_dev` 先算中位数，再取每项与它的绝对距离的中位数。返回原始距离，不乘正态尺度因子。三个函数对空样本都返回 `null`。只有一项时分位数都是该值，绝对偏差为 0。

```console
$ hxe -E '[0,10,20,30] as @xs; [stat:quantile(@xs,0.25),stat:median(@xs),stat:median_abs_dev([1,2,3])]'
7.5	15	1
```

## 方差与相关

`stat:var` 和 `stat:sd` 返回样本方差和标准差。`stat:cov` 返回样本协方差，`stat:cor` 返回 Pearson 相关系数。样本方差和协方差的分母为有效项数减一。少于两项时都返回 `null`，常量列的方差为 0，涉及常量列的相关系数为 `null`。

中间两行分别缺少一侧，留下的两对为 `[1,2]`、`[3,6]`。若各列先单独删空，会把 7 和 30 错配在一起。[试算](https://wang-q.github.io/helixexpr/#paired-statistics)

```helixexpr
[1,null,7,3] as @x;
[2,30,null,6] as @y;
[stat:cov(@x,@y),stat:cor(@x,@y),stat:var([1,null,3])]
```

```console
$ hxe -E '[stat:var([9007199254740992,9007199254740993]),is_null(stat:sd([1]))]'
0.5	true
```

## 秩

`stat:rank` 按值从小到大给出从 1 开始的秩。并列时取这些位置的平均秩，缺失项不占名次。输出顺序跟输入相同，空数组得到空数组。

```console
$ hxe -E 'str(stat:rank([2,null,1,2]))'
[2.5,null,1.0,2.5]
```

## 假设检验

六种检验均返回[关联列表](../spec/values.md#关联列表)，用 `:p_value` 取 p 值。显著性阈值由调用方选择。`:statistic` 是检验统计量，`:n` 是有效样本数或总计数。需要自由度的检验提供浮点数 `:df`。

三个均值检验、Pearson 相关性检验和二项精确检验还返回点估计 `:estimate` 与置信区间 `:confidence_interval`。区间通常为 `[下限,上限]`。选项 `confidence` 默认 0.95，必须大于 0 且小于 1。`alternative` 决定备择方向，区分大小写。

| `alternative` | 备择假设 | 区间 |
| --- | --- | --- |
| `"two_sided"`（默认） | 参数不同于原假设值 | 双侧，各侧留出一半尾概率 |
| `"less"` | 参数更小 | 只估计上限，下端取参数下界 |
| `"greater"` | 参数更大 | 只估计下限，上端取参数上界 |

无界的区间端点为 `-Inf` 或 `Inf`。改变置信水平不改变 p 值。检验的有效样本数不足、标准误为零或选项取值越界都报 `Domain`。需要单独展示无法检验的组时，先检查样本数和方差。

## 均值的 t 检验

- `stat:one_sample_t_test` 检验一组的总体均值，至少两项。
- `stat:paired_t_test` 检验同一对象两次观测之差，先按原位置保留完整的对，再逐对用第一列减第二列。至少两对。
- `stat:welch_t_test` 检验独立两组的总体均值差。两组各需至少两项，长度可以不同。采用第一组均值减第二组均值，分别估计方差，保留 Welch–Satterthwaite 自由度的小数部分。`:n` 为两组各自的有效项数 `[nx,ny]`。

三个函数的 `mu` 都是原假设下的均值或均值差，默认 0，须为有限数。`:estimate` 返回样本均值或均值差。检验统计量为 `(估计值-mu)/标准误`。置信区间以估计值为中心，用[中心 t 分布](probability.md#中心-t-分布)求临界值。

下面两组观测的均值差都是 −1.75。作为独立样本，Welch 检验的双侧 p 值约为 0.100272。作为四个对象的前后测量，差值为 `[-2,-2,-1,-2]`，配对检验得到约 0.005986。应根据观测的来源选择检验。[试算](https://wang-q.github.io/helixexpr/#paired-and-welch)

```helixexpr
[1,2,3,4] as @x;
[3,4,4,6] as @y;
[stat:welch_t_test(@x,@y),stat:paired_t_test(@x,@y)]
  | map(r=>fmt("%(:.6)",@r:p_value))
```

```console
$ hxe -E 'stat:one_sample_t_test([1,2,3,4],mu=1.5,confidence=0.9) as @r; [@r:n,@r:estimate,@r:df,fmt("%(:.4)",first(@r:confidence_interval))]'
4	2.5	3	0.9809
```

## Pearson 相关性检验

`stat:pearson_cor_test` 检验总体相关系数是否为零，至少需要三对完整观测，两列都要有变化。`:estimate` 为样本相关系数 `r`，统计量为 `r*sqrt((n-2)/(1-r*r))`，自由度为 `n-2`。完全正相关或负相关时统计量为相应的无穷，双侧 p 值为 0。接近完全相关时，浮点数 `:estimate` 可能舍入为 1 或 −1。检验直接从观测的残差计算统计量，此时 p 值仍可能大于 0。恰有三对时 `:confidence_interval` 为 `null`，四对起用 Fisher 的 z 变换给出近似区间，取值范围为 [−1,1]。

例如下面的第三个点偏离直线 1 个单位。取出估计值后自行代入公式会丢失这一差别。

```console
$ hxe -E 'stat:pearson_cor_test([0,1,2],[0,100000000,200000001]) as @r; [@r:estimate, @r:statistic<Inf, @r:p_value>0]'
1	true	true
```

## 二项精确检验

`stat:exact_binomial_test` 接收成功数 `k`、试验次数 `trials` 和原假设的单次成功概率 `prob`。次数为正整数，成功数为 0 到次数之间的整数，概率可取 0 和 1。`:statistic` 是整数 `k`，`:estimate` 是成功比例，`:n` 是试验次数。区间用 Clopper–Pearson 方法计算，没有 `df` 字段。

单侧概率包含观测点。双侧检验把单点概率不大于观测点概率的所有结果计入 p 值。比较时将舍入误差内的概率视为并列。例如试验 9 次、成功率为 0.1 时，成功 0 次和 1 次的概率相同，观察到 0 次时双侧 p 值为 1。

下面的例子中，10 次试验成功 0 次，假设成功率为 0.2。双侧检验计入 0 次和 4 到 10 次。下尾乘二会得到另一个数。

```console
$ hxe -E 'fmt("%(:.9)",stat:exact_binomial_test(0,10,0.2):p_value)'
0.228248064
```

## 卡方独立性检验

`stat:chi_square_independence_test` 对按行排列的列联表做 Pearson 卡方独立性检验。输入至少两行两列，每行等长，每格都是非负整数。行合计和列合计必须为正，不能有缺失。总数超出有符号 64 位整数范围报 `Overflow`。

期望频数为行合计乘列合计再除以总数。统计量为各格观测与期望之差的平方除以期望后求和，自由度为 `(行数−1) × (列数−1)`，p 值取卡方分布上尾。2×2 表默认做 Yates 连续性校正，各格绝对差先减 0.5，最小取 0。用 `correct=false` 关闭。其他大小的表始终不校正。`:corrected` 表示是否实际校正，`:n` 为总计数。

```console
$ hxe -E '[[12,8],[3,17]] as @t; map([true,false],c=>fmt("%(:.6)",stat:chi_square_independence_test(@t,correct=@c):p_value))'
0.008981	0.003289
```

## 多重检验校正

`stat:adjust_p` 接收一组 [0,1] 范围内的 p 值。先选定要一起校正的假设，函数按原顺序返回校正值。`null` 保持原位，且不计入检验总数。结果最大为 1，空数组返回空数组。

| `method` | 计算方法 | 用途 |
| --- | --- | --- |
| `"holm"`（默认） | 升序后依次乘剩余项数，再取截至当前位置的最大值 | 控制家族错误率 |
| `"bonferroni"` | 各项乘检验总数 | 控制家族错误率 |
| `"BH"` | 升序后乘总数、除以从 1 起的序号，再从后向前取累计最小值 | Benjamini–Hochberg 校正，控制错误发现率 |

本例逐组检验，再把三个 p 值放到同一个数组里校正。先对每组单独做校正就无法得到这个结果。[试算](https://wang-q.github.io/helixexpr/#adjust-p-values)

```helixexpr
[[1,2,3,4],[-2,-2,-1,-2],[-1,0,1]]
  | map(stat:one_sample_t_test)
  | map(r=>@r:p_value)
  | stat:adjust_p(method="BH")
  | map(p=>fmt("%(:.6)",@p))
```
