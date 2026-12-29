# 概率分布与可复现抽样

[函数索引](README.md) · [上尾和下尾](#上尾和下尾) · [连续分布](#均匀分布) · [计数分布](#离散观测和分位数) · [可复现抽样](#可复现抽样) · [样本统计与检验](statistics.md)

给定理论分布和参数，用 `dist:` 求概率、分位数或生成样本。拿到一列观测值后，用 [`stat:`](statistics.md) 求样本分位数、标准差或做检验。两个名字空间都随默认特性 [`probability`](../host/README.md#选择概率和统计函数) 启用。

## 从概率求分位数

标准正态分布中间 95% 的范围约为 −1.96 到 1.96。把下端、中点、上端的累计概率交给同一个函数，就能得到三个位置。[试算](https://wang-q.github.io/helixexpr/#normal-quantiles)

```helixexpr
map([0.025,0.5,0.975],dist:normal_quantile)
  | map(x=>fmt("%(:.4)",@x))
```

十种分布各有四个操作。标量函数一次算一个数，多项计算显式用 `map`。同一种分布的参数在四个操作中保持相同的顺序。`_sample` 的前两个位置固定为数量和种子。

| 操作 | 第一个参数 | 返回值 |
| --- | --- | --- |
| 连续分布 `_pdf` | 位置 `x` | 概率密度，可大于 1，端点处可为 `Inf` |
| 离散分布 `_pmf` | 观测 `x` | 取到该值的概率 |
| `_cdf` | 位置 `x` | 累计概率，默认包含当前位置 |
| `_quantile` | 概率 `p` | 对应的位置，计数分布返回整数，其他分布返回浮点数 |
| `_sample` | 数量 `n` | 由该分布的分位数组成的数组，抽一项也返回数组 |

签名里的默认值只在省略选项时使用。数值参数接受整数或浮点数，`upper_tail` 只接受布尔值。显式传 `null`、用文本代替数字或用数字代替布尔值报 `Type`。`NaN`、超出闭区间 [0,1] 的概率和非法分布参数报 `Domain`。即使在端点上求值或抽取零项也会检查参数。

## 上尾和下尾

默认下尾为 P(X ≤ x)，`upper_tail=true` 选上尾 P(X > x)。`_cdf` 返回所选尾部的概率，`_quantile` 接收同一尾部的概率。上尾很小时直接传入，双精度下 `1-1e-20` 已经等于 1。

```console
$ hxe -E 'fmt("%(:.6)",dist:normal_quantile(1e-20,upper_tail=true))'
9.262340
$ hxe -E '[dist:normal_cdf(9,upper_tail=true)>0,1-dist:normal_cdf(9)]'
true	0
```

在 `-Inf`、`Inf` 处，下尾分别为 0、1，上尾分别为 1、0，密度或单点概率均为 0。连续分布的下尾分位数在 `p=0` 和 `p=1` 取支撑区间的左右端点，上尾交换两个端点。无界的端点用 `-Inf` 或 `Inf` 表示。浮点结果超出表示范围时可能为无穷或下溢到零，例如 `dist:t_quantile(0.975,0.001)` 得 `Inf`。算法达到[迭代上限](../spec/diagnostics.md#分布与统计的工作量)仍未收敛时报 `Limit`。

## 均匀分布

`dist:uniform_pdf`、`dist:uniform_cdf`、`dist:uniform_quantile` 和 `dist:uniform_sample` 默认区间为 [0,1]。选项 `min` 和 `max` 都须有限，且 `min < max`。密度在闭区间内是宽度的倒数，区间外为 0。比较位置和端点、计算区间宽度时保留整数差。例如 `dist:uniform_cdf(9007199254740993,min=9007199254740992,max=9007199254740994)` 得 0.5。分位数和抽样结果仍是浮点数，可能无法精确表示这些大整数。

```console
$ hxe -E '[dist:uniform_pdf(2,min=2,max=6),dist:uniform_cdf(3,min=2,max=6),0.25 | dist:uniform_quantile(upper_tail=true,max=6,min=2)]'
0.25	0.25	5
```

## 正态分布

`dist:normal_pdf`、`dist:normal_cdf`、`dist:normal_quantile` 和 `dist:normal_sample` 默认均值 `mean=0`、标准差 `sd=1`。均值须有限，标准差须有限且大于零。均值处两尾都是 0.5，`0.5` 分位数就是均值。计算标准化位置时先求观测与均值之差，保留相邻大整数的距离。例如 `dist:normal_cdf(9007199254740993,mean=9007199254740992)` 等于 `dist:normal_cdf(1)`。

```console
$ hxe -E 'dist:normal_quantile as @q; [@q(0.5,sd=2,mean=10),map([0.5],@q)]'
10	[0.0]
$ hxe -E 'fmt("%(:.4)",dist:normal_pdf(0,sd=0.1))'
3.9894
```

选项按书写顺序求值。上例第一次调用的 `mean` 和 `sd` 只作用于该次调用。把 `@q` 交给 `map` 时仍使用默认参数。

## 中心 t 分布

`dist:t_pdf`、`dist:t_cdf`、`dist:t_quantile` 和 `dist:t_sample` 要求自由度 `df` 有限且为正，可以有小数。分布关于零对称。求多组临界值时，每组按自己的自由度计算。固定自由度后可用 `p=>dist:t_quantile(@p,4)` 接收一个概率。

```console
$ hxe -E 'map([4,8],df=>fmt("%(:.6)",dist:t_quantile(0.975,@df)))'
2.776445	2.306004
$ hxe -E 'fmt("%(:.6)",2*dist:t_cdf(abs(5.8501012137),4,upper_tail=true))'
0.004259
```

第二条命令从已有 t 值和自由度求双侧 p 值。直接检验样本均值见[均值的 t 检验](statistics.md#均值的-t-检验)。

## 指数分布

`dist:exponential_pdf`、`dist:exponential_cdf`、`dist:exponential_quantile` 和 `dist:exponential_sample` 使用有限的正速率 `rate`。取值范围从 0 到正无穷，平均等待时间为 `1/rate`。例如平均每小时发生两次，等候超过一小时的概率为 `dist:exponential_cdf(1,2,upper_tail=true)`，约 0.135335。

## Gamma 分布

`dist:gamma_pdf`、`dist:gamma_cdf`、`dist:gamma_quantile` 和 `dist:gamma_sample` 依次接收形状 `shape`、尺度 `scale`，两者都须有限且为正。取值范围从 0 到正无穷，均值为 `shape*scale`。形状为 1 时相当于速率为 `1/scale` 的指数分布。零点密度随形状小于、等于或大于 1 分别为 `Inf`、`1/scale`、0。

## Beta 分布

`dist:beta_pdf`、`dist:beta_cdf`、`dist:beta_quantile` 和 `dist:beta_sample` 的两个形状参数 `shape1`、`shape2` 都须有限且为正。取值范围为 [0,1]，两参数相等时关于 0.5 对称。零点密度随第一个形状参数小于、等于或大于 1 分别为 `Inf`、`shape2`、0。右端点将两个参数互换。

## 卡方分布

`dist:chi_square_pdf`、`dist:chi_square_cdf`、`dist:chi_square_quantile` 和 `dist:chi_square_sample` 要求自由度 `df` 有限且为正。它等于形状为 `df/2`、尺度为 2 的 Gamma 分布。从列联表直接求检验结果见[卡方独立性检验](statistics.md#卡方独立性检验)。

## F 分布

`dist:f_pdf`、`dist:f_cdf`、`dist:f_quantile` 和 `dist:f_sample` 依次接收分子、分母的自由度 `df1`、`df2`，都须有限且为正。取值范围从 0 到正无穷。零点密度随 `df1` 小于、等于或大于 2 分别为 `Inf`、1、0。两自由度相同时中位数为 1。

```console
$ hxe -E '[dist:gamma_cdf(2,1,2)==dist:chi_square_cdf(2,2),dist:beta_cdf(0.5,2,2),dist:f_quantile(0.5,4,4)]'
true	0.5	1
```

## 离散观测和分位数

二项和泊松分布只在非负整数处有概率质量。非整数观测的 `_pmf` 为 0，`_cdf` 向下取整到最近的整数。要算至少 `k` 次，取 `k-1` 处的上尾。

对 `0 < p < 1`，下尾分位数取使 P(X ≤ k) ≥ p 的最小整数 `k`，上尾分位数取使 P(X > k) ≤ p 的最小整数 `k`。概率恰好落在台阶上时取台阶的左端。端点按实际可能取到的最小值和最大值处理，退化分布的所有分位数都等于唯一可能值。

当累计概率非常接近 1，舍入可能让它略高于原来的台阶。例如 20 次试验、单次成功率 0.1 时，成功超过 17 次的概率约为 `1.5571e-16`。在 17 处求下尾，结果舍入为 `0.9999999999999999`，用这个值反查得到 18。要保留小概率的精度，求概率和反查分位数时都选上尾。

```console
$ hxe -E 'dist:binomial_cdf(17,20,0.1) as @p; dist:binomial_cdf(17,20,0.1,upper_tail=true) as @q; [@p,dist:binomial_quantile(@p,20,0.1),dist:binomial_quantile(@q,20,0.1,upper_tail=true)]'
0.9999999999999999	18	17
```

## 二项分布

`dist:binomial_pmf`、`dist:binomial_cdf`、`dist:binomial_quantile` 和 `dist:binomial_sample` 接收非负整数试验次数 `trials` 和单次成功概率 `prob`。零次试验或成功率为 0 时总是得到 0，成功率为 1 时得到 `trials`。

两次公平试验中，恰好一次、至多一次和多于一次的概率分别为 0.5、0.75、0.25。成功零次的概率为 0.25，看分位数怎样跨过这个跳点。[试算](https://wang-q.github.io/helixexpr/#binomial-jumps)

```helixexpr
[dist:binomial_pmf(1,2,0.5),
 dist:binomial_cdf(1,2,0.5),
 dist:binomial_cdf(1,2,0.5,upper_tail=true),
 map([0.25,0.250001],p=>dist:binomial_quantile(@p,2,0.5))]
```

## 泊松分布

`dist:poisson_pmf`、`dist:poisson_cdf`、`dist:poisson_quantile` 和 `dist:poisson_sample` 接收有限且非负的平均事件数 `lambda`。均值为 0 时总是得到 0。正均值时没有最大整数，`dist:poisson_quantile(1,2)` 和 `dist:poisson_quantile(0,2,upper_tail=true)` 均报 `Overflow`。结果超出有符号 64 位整数范围时也报 `Overflow`，抽样中出现这种情况则整批失败。

## 可复现抽样

`n` 是非负整数，`seed` 是有符号 64 位整数。这两个参数及二项分布的 `trials` 都可用整数值浮点数，例如 `42.0`。小数和非有限数报 `Domain`，超出整数范围报 `Overflow`。传大种子时用整数字面量，以免浮点数先丢失低位。计数分布抽出整数，连续分布抽出浮点数。

固定参数和种子，每次调用都从头生成样本，没有进程状态或跨行状态。增加数量会保留原来的前缀。要共用同一批样本，直接绑定一次，后续从 `@xs` 读取。[试算](https://wang-q.github.io/helixexpr/#repeat-sample)

```helixexpr
dist:normal_sample(8,42) as @xs;
[count(@xs), @xs==dist:normal_sample(8,42),
 @xs==take(dist:normal_sample(12,42),8)]
```

种子按原位模式交给 SplitMix64，连续四个输出初始化 `xoshiro256** 1.0`。每项只用一个 64 位输出，取高 52 位为 `k`，用 `(k+0.5)/pow(2,52)` 得到严格在 0 和 1 之间的概率，再取下尾分位数。自定义区间的均匀样本经浮点舍入可能落在端点。同一种子用于不同分布时共用概率位置，需要独立抽样时换种子。

种子 42 的前三个默认均匀数为 `0.08386297105988227`、`0.3789802506626686`、`0.6800434110281394`。整数流和默认均匀数可逐位核对。涉及对数等运算的样本在不同平台上可能有末位差异。整组样本在分配前[预扣工作量](../spec/diagnostics.md#分布与统计的工作量)，即使用 `first` 或 `count` 也要付整组费用。
