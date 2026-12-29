# 概率分布、可复现抽样与统计计算计划

[设计原则](README.md) · [分期和范围](#分期和范围) · [函数命名](#函数命名) · [首批待决事项](#评审时要决定什么) · [首批签名](#首批签名) · [算法和依赖选型](#算法和依赖选型) · [首批实施顺序](#实施顺序) · [数值对照](#数值对照) · [诊断用例](#诊断用例) · [首批验收](#独立验收)

**计划分三批实现十种概率分布，首批为均匀、正态和中心 t 分布。** 首批之后先补描述统计，再扩充分布。假设检验和多重检验校正单独设计，不影响 HelixLang 接入首批函数。

已决定自研，首批不增加 Cargo 依赖。[数值原型](#算法和依赖选型)已在原生和两种 WASM 目标上验证。计划中的 `dist:` 和 `stat:` 尚未接入表达式库或 hxe。现行用法见[函数索引](../functions/README.md)。

基线为 HelixExpr 0.2.2（`b8f8a8c`）。需求来自 HelixLang `f404d142` 的 `docs/design/40-helixexpr-probability.md`，其中的绘图基线为 `77af77cf`。

让同一个分位数函数既能直接计算，也能交给别的程序调用。下面的表达式应返回约 `[-1.9599639845,0.0,1.9599639845]`。

```text
map([0.025,0.5,0.975],dist:normal_quantile)
```

## 分期和范围

P0、P1、P2 沿用 HelixLang 需求稿的**分布批次**。下表按 HelixExpr 的实施顺序排列。每种分布提供四个函数，前三个求密度或单点概率、累计概率和分位数，第四个生成样本。

| 实施顺序 | 新增 | 用途 |
| --- | ---: | --- |
| 1. [首批分布 P0](#首批签名) | 12 | 均匀、正态和中心 t 分布。支持 QQ 图、回归临界值和可复现抽样 |
| 2. [描述统计](#描述统计) | 8 | 用 `stat:` 汇总单列和成对观测值 |
| 3. [后续分布 P1、P2](#后续七种分布) | 28 | 先做二项、泊松、指数，再做 Gamma、Beta、卡方、F |
| 4. [假设检验](#假设检验) | 6 | 用 `stat:` 中以 `_test` 结尾的函数从样本或计数求检验结果 |
| 5. [多重检验校正](#多重检验校正) | 1 | 用 `stat:adjust_p` 校正一组 p 值，保留原顺序 |

合计 55 个入口，`dist:` 占 40 个，`stat:` 占 15 个。首批按[六步](#实施顺序)独立实施和验收。后续各节给出用途、候选写法和对照用例，具体签名、名字归属和构建特性在各阶段实施前评审。

分布和检验分开组织的做法可对照 StatOxide 的 [`so-dist`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/lib.rs) 和 [`so-stats`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-stats/src/lib.rs)。HelixExpr 沿用[注册函数全名](../spec/functions.md#注册函数的全名)、[命名选项](../spec/functions.md#调用约定)和普通数组，无需新语法、分布对象或会话状态。

## 函数命名

给定分布及其参数，用 `dist:` 计算理论值或生成样本。已有观测、计数或一组 p 值，用 `stat:` 汇总、检验或校正。调用和传递函数值时都保留前缀，每个操作只提供一个名字。

| 要算什么 | 写法 | 结果 |
| --- | --- | --- |
| 标准正态分布的下四分位数 | `dist:normal_quantile(0.25)` | 约 −0.67449 |
| 样本的下四分位数 | `stat:quantile([0,10,20,30],0.25)` | 7.5 |
| 两列样本的 Pearson 相关系数 | `stat:cor(@xs,@ys)` | 一个数 |
| 总体相关系数是否为零 | `stat:pearson_cor_test(@xs,@ys)` | 检验结果，可用 `:p_value` 取出 p 值 |
| 一组检验的校正后 p 值 | `stat:adjust_p(@ps,method="BH")` | 与输入逐项对应的数组 |

**检验归入统计。** 单独的 `test:` 容易被理解为软件测试，现有[宿主测试](../../tests/hosts/namespaces.rs)也用 `test:tap` 和 `test:keep` 注册辅助函数。这个前缀继续由宿主使用。六个假设检验统一以 `_test` 结尾，具体方法写在前面，例如 `stat:paired_t_test` 和 `stat:welch_t_test`。即使实参都是两列等长数组，读者也能看出是否配对。校正已有 p 值用动词 `adjust`，没有新的原假设要检验。

### 十种分布的全名

统一写成 `dist:分布名_操作名`。分布名用完整单词，保留统计学通用的 `t` 和 `f`。下表每行依次列出密度或单点概率、累计概率、分位数和抽样函数。

| 分布与 R 词干 | HelixExpr 函数全名 |
| --- | --- |
| P0 均匀 `unif` | `dist:uniform_pdf` `dist:uniform_cdf` `dist:uniform_quantile` `dist:uniform_sample` |
| P0 正态 `norm` | `dist:normal_pdf` `dist:normal_cdf` `dist:normal_quantile` `dist:normal_sample` |
| P0 中心 t `t` | `dist:t_pdf` `dist:t_cdf` `dist:t_quantile` `dist:t_sample` |
| P1 二项 `binom` | `dist:binomial_pmf` `dist:binomial_cdf` `dist:binomial_quantile` `dist:binomial_sample` |
| P1 泊松 `pois` | `dist:poisson_pmf` `dist:poisson_cdf` `dist:poisson_quantile` `dist:poisson_sample` |
| P1 指数 `exp` | `dist:exponential_pdf` `dist:exponential_cdf` `dist:exponential_quantile` `dist:exponential_sample` |
| P2 Gamma `gamma` | `dist:gamma_pdf` `dist:gamma_cdf` `dist:gamma_quantile` `dist:gamma_sample` |
| P2 Beta `beta` | `dist:beta_pdf` `dist:beta_cdf` `dist:beta_quantile` `dist:beta_sample` |
| P2 卡方 `chisq` | `dist:chi_square_pdf` `dist:chi_square_cdf` `dist:chi_square_quantile` `dist:chi_square_sample` |
| P2 F `f` | `dist:f_pdf` `dist:f_cdf` `dist:f_quantile` `dist:f_sample` |

- 连续分布用 `_pdf` 求密度，密度可以大于 1。例如 `dist:normal_pdf(0,sd=0.1)` 约为 3.9894。离散分布用 `_pmf` 求恰好取到某个值的概率。`dist:binomial_pmf(1,2,0.5)` 得 0.5，同一组参数用 `dist:binomial_cdf(1,2,0.5)` 累加到 1 得 0.75。
- `_cdf` 从观测值求累计概率，`_quantile` 从概率求分位数。后者与 `stat:quantile` 和 HelixLang 现有的 `@plot:stat:normal_quantile` 用词一致。[离散分布的跳跃处](#后续七种分布)要按不等式检查。
- `_sample` 生成一组样本，位置参数从数量和种子开始。即使只抽一项也返回数组。按[函数命名原则](README.md#函数名怎样读)使用单数。

### 与 R 和 HelixLang 的对照

给表中的 R 词干依次加上 `d`、`p`、`q`、`r` 前缀，就能在 R `stats` 中找到同一行的四个对照函数。R 的 `df` 表示 F 分布密度，写成 `dist:f_pdf` 可与参数 `df`（自由度）区分。沿用 R 的分组方式，复算代码保留 R 原名。HelixExpr 不注册 R 风格别名，抽样也不承诺与 R 生成相同序列。

HelixLang 需求稿里的 `dist:qnorm`、`dist:qt`、`dist:rnorm` 分别对应 `dist:normal_quantile`、`dist:t_quantile`、`dist:normal_sample`。需求稿的 `lower_tail=false` 对应 `upper_tail=true`。接入时连同函数值、管道和宿主的静态检查用例一起换写。两份设计稿的写法都尚未作为内置函数发布。

按十种分布的 40 个全名计算，含 `dist:` 的平均长度从 9.6 个字符增加到 17 个。按[手册的字母顺序](../../src/handbook.rs)排这 40 个全名，正态分布的四个操作从第 7、17、27、37 位移到相邻的第 25 至 28 位。

缩短名字还要考虑宿主和现有语法。用 `normal:pdf` 需要为每种分布占用一个名字空间。写成 `dist:normal:quantile` 时，解析器把第二个冒号读作[字段访问](../spec/values.md#关联列表)。把分位数缩成 `normal:q(0.5)` 又会遇到已有的 [`q(...)` 文本语法](../spec/syntax.md#文本)。

用[宿主接口](../host/functions.md#宿主调用)临时注册 55 个全名，逐个核对直接调用、管道自动传入首参、管道 `_` 占位和函数值调用。普通与优化程序都能把实参交给预期的函数。这项试验只核对名字和调用方式，各阶段还要独立验收数值、错误和工作量。

## 需求和分工

HelixLang 首批只需要下列三项。即使以后提供了样本统计和检验，选取哪些记录、如何分组和怎样绘图仍由调用方决定。

| 用途 | HelixExpr 提供 | HelixLang 保留 |
| --- | --- | --- |
| 正态或 t 分布 QQ 图 | 一元函数值 `dist:normal_quantile`，或固定自由度的 `p=>dist:t_quantile(@p,4)` | 清洗、排序、概率位置、有限坐标检查和绘图。样本分位数仍在样本中插值 |
| 分组回归 | `dist:t_quantile(0.975,4)` 得约 2.776445，换成自由度 8 得约 2.306004 | 拟合、残差自由度和置信水平。每组求一次临界值，预测网格共用 |
| 多图共用样本 | `dist:normal_sample(1000,42,mean=10,sd=2) as @xs` 固定一次抽样 | 让分箱和 QQ 图读取同一个 `@xs`。图层次序、抖动和数值列处理由宿主决定 |

在 HelixLang 中导入 `plot.hxs` 后运行 `count(@plot:stat:qq(range(0,4000),@plot:stat:normal_quantile))`，含库初始化、没有绘图，原生实测扣费 1,130,177 单位。
把原生额度设为网页的 1,000,000 后，原生与画廊 WASM 都在 `map` 下标 3515 报 `Limit`。换成 `std:abs` 后扣费 175,182，只用来估算遍历和回调的开销。
现有脚本在 `p=0.975` 算得 1.959963986120195，与 R 相差约 `1.58e-9`。直接搬用这组近似系数仍达不到[目标精度](#数值对照)。

离散分布从 P1 开始。非中心参数、对数概率、从已有数组抽取元素的 `sample`、打乱数组的 `shuffle` 和文件抽样都不在这十种分布的计划中。

## 评审时要决定什么

下表只涉及 P0。这个阶段宿主仍可按现行规则注册 `stat:` 下的名字。到描述统计阶段再评审 `stat:` 的归属和启用方式。

| 议题 | 建议 | 影响 |
| --- | --- | --- |
| 构建方式 | 新增独立特性 `probability = []`，默认启用 `cli` 和 `probability`。特性控制内置函数及名字的可用性 | 默认发行的 hxe 可用，纯库宿主可单独选入，在线演示显式选入。开启前后纯库的依赖树相同 |
| 名字归属 | 启用时保留整个 `dist:`，关闭时沿用[宿主注册规则](../spec/functions.md#核心和注册表) | 现有宿主若注册 `dist:normal_quantile`，启用后该全名改指内置。自定义 `dist:other` 也须换用应用前缀或关闭特性 |
| 合法参数的结果超出浮点范围 | 建议沿用[浮点运算](../spec/values.md#非有限浮点数)的无穷和下溢零。原型据此核验 | `dist:t_quantile(0.975,0.001)` 得 `Inf`，抽样可能含无穷。若决定报 `Overflow`，同一输入报错，遇到这种样本整批失败。可表示的结果都要防止中间溢出 |
| 计算费用 | 建议按函数预扣固定费用，批量按项计，算法另设[迭代上限](#第二步确认数值实现和工作量上限) | 若逐轮扣用户额度，收敛步数的细微差别会让同一程序在原生和 WASM 上先后超限。具体费用仍待接入后校准 |
| 种子与重放 | [每项消耗一个整数](#第五步实现可重放的抽样)，再按分布求分位数 | 同一种子的三组样本共用概率位置，改变分布不会产生独立样本。评审时一起确认短样本和跨平台容差 |

## 首批签名

首批均为连续分布。`_pdf`、`_cdf`、`_quantile` 每次处理一个数，返回 `float`。批量计算显式用 `map`。
`_sample` 一次返回含 `n` 个 `float` 的数组。签名中带 `=` 的参数只能按名字提供，等号右侧是默认值。其余参数必须按位置提供。

| 分布 | 拟议签名 | 验收要点 |
| --- | --- | --- |
| 均匀 | `dist:uniform_pdf(x, min=0, max=1)` | 闭区间内为区间长度的倒数，区间外为 0 |
| 均匀 | `dist:uniform_cdf(x, min=0, max=1, upper_tail=false)` | 区间 [2,6] 在 3 处下尾为 0.25 |
| 均匀 | `dist:uniform_quantile(p, min=0, max=1, upper_tail=false)` | 同一区间的下尾 0.25 分位数为 3 |
| 均匀 | `dist:uniform_sample(n, seed, min=0, max=1)` | 默认区间严格排除 0 和 1 |
| 正态 | `dist:normal_pdf(x, mean=0, sd=1)` | 标准差为 0.1 时均值处密度大于 1 |
| 正态 | `dist:normal_cdf(x, mean=0, sd=1, upper_tail=false)` | 均值处两尾各为 0.5 |
| 正态 | `dist:normal_quantile(p, mean=0, sd=1, upper_tail=false)` | 中位数等于均值 |
| 正态 | `dist:normal_sample(n, seed, mean=0, sd=1)` | `sd` 为标准差 |
| 中心 t | `dist:t_pdf(x, df)` | `dist:t_pdf(0,4)` 得 0.375 |
| 中心 t | `dist:t_cdf(x, df, upper_tail=false)` | 在 0 处两尾各为 0.5 |
| 中心 t | `dist:t_quantile(p, df, upper_tail=false)` | `dist:t_quantile(0.75,1)` 得约 1 |
| 中心 t | `dist:t_sample(n, seed, df)` | 第三项是必需的自由度，可以有小数 |

数值参数只收整数或浮点数，`upper_tail` 只收布尔值。省略才使用默认值。文本、数组、布尔值不能代替数值，显式 `null` 报 `Type`。
均匀分布要求两端有限且 `min < max`。正态分布要求均值有限、标准差有限且为正。自由度须有限且为正。非法分布参数与 `NaN` 报 `Domain`。

默认 `upper_tail=false` 取下尾 P(X ≤ x)，求上尾 P(X > x) 时直接写 `upper_tail=true`。`_cdf` 返回所选尾部的概率，`_quantile` 接收同一尾部的概率，范围为 [0,1]。
例如 `0.975 | dist:t_quantile(4)` 和 `dist:t_quantile(0.025,4,upper_tail=true)` 都得约 2.776445。求极小的上尾概率时必须直接计算，见[数值实现](#第二步确认数值实现和工作量上限)。
先验证分布参数，再处理端点和零项抽样。

| 输入 | 下尾 | 上尾 |
| --- | --- | --- |
| `x` 依次为 `-Inf`、`Inf` | 累计概率依次为 0、1 | 累计概率依次为 1、0 |
| 均匀分位数的概率依次为 0、1 | `min`、`max` | `max`、`min` |
| 正态或中心 t 分位数的概率依次为 0、1 | `-Inf`、`Inf` | `Inf`、`-Inf` |

三种密度在正负无穷处都返回 0。标准正态和中心 t 的 0.5 分位数都应精确为浮点零。

## 算法和依赖选型

**自己实现首批分布和种子重放，外部库只用于对照。** 最低 Rust 版本 1.97.1 上，调用 `f64::erfc` 和 `f64::ln_gamma` 仍报 E0658。首批只需要标准正态和中心 t 的两尾及反解，t 的不完全 Beta 函数始终有一个参数为 1/2。把实现限在这个范围内，可以直接检查收敛状态、限制嵌套迭代，保留很小的上尾概率。[通用的不完全 Beta 和 Gamma 函数](#后续七种分布)留到 P1。

| 工作 | [原型](../../tools/probes/probability/mod.rs)的做法和依据 |
| --- | --- |
| 均匀分布 | 两尾分别用到左右端点的距离。宽度溢出时先把端点和位置减半。跨零插值用 `mul_add` 保留相消时的舍入误差 |
| 正态分布 | 按 NIST DLMF [7.6.2](https://dlmf.nist.gov/7.6#E2) 的正项级数求中心概率，按 [7.9.1](https://dlmf.nist.gov/7.9#E1) 的连分式求尾概率与密度之比。对小尾概率的对数做牛顿迭代求分位数 |
| 中心 t 分布 | 按 [8.17](https://dlmf.nist.gov/8.17) 的对称关系、两种级数和连分式直接求较小的一尾。[Gamma 倍角公式](https://dlmf.nist.gov/5.5#E5)、[零点附近的展开](https://dlmf.nist.gov/5.7#E3)和 [Stirling 展开](https://dlmf.nist.gov/5.11#E1)只用于求归一化常数。直接在 `ln(abs(x))` 上求逆，省去通用逆 Beta 接口 |
| 可复现抽样 | 按作者公布的 [SplitMix64](https://prng.di.unimi.it/splitmix64.c) 和 [`xoshiro256** 1.0`](https://prng.di.unimi.it/xoshiro256starstar.c) 实现整数生成器。三种分布共用[开区间转换和分位数变换](#第五步实现可重放的抽样) |

### 源码借鉴和验证范围

分布公式按上述数学资料实现。极端输入的处理也参考了 [epistat 的远尾首项](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/t.rs#L91-L108)和 [StatOxide 的小自由度展开](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L590-L605)。原型从公式计算所需系数，没有移入候选库的源文件或系数表。

`rv` 和 `statrs` 标明 MIT，`so-special` 和 `rand_xoshiro` 标明 MIT 或 Apache-2.0。两份生成器参考代码有公有领域声明和使用许可，Rust 实现标注了作者和来源。以后若直接移植第三方代码，逐文件核对上游版本、作者、许可和转引来源。采用 [MIT 许可](https://opensource.org/license/mit) 的代码时保留相应版权与许可声明，检查发布包和网页产物是否随附。R 和 mpmath 用于独立复算，常规构建和测试不依赖它们。

原型只接收已经验证过的参数。[独立测试](../../tools/probes/probability/tests.rs)保留两尾、极端输入、工作量、QQ 点和种子向量。以下命令可在独立检出中运行。后两行需要 WASI 目标和 Node。

```sh
mkdir -p target
rustc --edition 2024 -O --test tools/probes/probability/mod.rs -o target/probability-tests
target/probability-tests --nocapture
rustc --edition 2024 -O --test --target wasm32-wasip1 tools/probes/probability/mod.rs -o target/probability-tests.wasm
node --no-warnings tools/wasi.mjs target/probability-tests.wasm --nocapture
```

在原生、WASI 和无宿主导入的 WASM 上，原型分别通过下表的 10,142 项对照和[新增的 5,219 项边界对照](#自研原型的补充对照)。这些批量读数来自隔离试验，上面的命令只跑保留在仓库中的回归测试。多选项、`dist:` 注册、诊断和真实求值额度留到[正式接入](#实施顺序)时验证。

### 两种接入 StatOxide 的方式

按 0.8.1 发布包比较。[`so-dist` 的清单](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/Cargo.toml)直接依赖自动微分和线性代数，关闭默认特性后仍间接引入 Rayon。
它的 [`StudentT`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L1056-L1083) 对自由度 1、2、4 有专门公式，重复使用同一自由度时可以只构造一次。
[`so-special` 的清单](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/Cargo.toml)只依赖 `libm`。它有[正态分位数](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/erf.rs#L198-L226)和[中心 t 累计概率](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/noncentral.rs#L635-L663)。中心 t 分位数需要组合[两种逆不完全 Beta 函数](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L577-L627)，组合方式影响精度。

五组[数值对照](#怎样复核选型结果)共 10,142 项。表中记录通过数，原生和两个 WASM 目标各跑一次。第一行使用现成的分布接口，第三、四行在库外处理极端参数。第二行和第四行的差异来自本地公式，使用的是同一个版本的 `so-special`。

| 试验实现 | 基础 5,554 项 | 回归 2,000 项 | 大自由度 1,344 项 | 密度和上尾 1,140 项 | 中位数附近 104 项 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `so-dist` 直接调用 | 5,552 | 2,000 | 1,339 | 1,129 | 99 |
| `so-special` 只用下尾逆 Beta，按概率选公式 | 5,505 | 2,000 | 883 | 1,113 | 38 |
| `so-dist` 加极端参数处理 | 5,554 | 2,000 | 1,344 | 1,140 | 99 |
| `so-special` 分开求两尾，加极端参数处理 | 5,554 | 2,000 | 1,344 | 1,140 | 104 |
| HelixExpr 自研原型 | 5,554 | 2,000 | 1,344 | 1,140 | 104 |

**同一个分位数在三种目标上可能算出不同的值。** 例如 `dist:t_quantile(0.4999999999999999,1e-16,upper_tail=true)` 的[高精度参考值](#容易误判的边界)约为 `4.551439015188661e-8`。在 Rust 中单独调用 `StudentT::new(1e-16).unwrap().isf(0.4999999999999999)`，确认三个目标读到的两个实参都逐位相同，仍能复现下表第一行的差异。

| 上尾分位数 | Linux 原生 | `wasm32-wasip1` | `wasm32-unknown-unknown` |
| --- | ---: | ---: | ---: |
| `so-dist` | `7.42963843e13` | `0.0774320952` | `2.36677207e22` |
| `so-special` 加分布公式 | `4.55143902e-8` | `4.55143902e-8` | `4.55143902e-8` |
| HelixExpr 自研原型 | `4.55143902e-8` | `4.55143902e-8` | `4.55143902e-8` |

StatOxide 的[开区间生成方法](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-core/src/rng.rs#L262-L277)与本计划的 52 位中点法相同。
但 [`Uniform`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L3393-L3499) 拒绝 `[-1e308,1e308]`，抽样使用允许 0 的 `next_f64()`。
它的[正态抽样](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-core/src/rng.rs#L369-L386)和 t 抽样用到的 [Gamma 抽样](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L50-L75)都有拒绝重抽，单项消耗不固定。建议统一使用第五步的分位数变换。

### 和其他候选的取舍

| 候选 | 实测结果及取舍 |
| --- | --- |
| [`epistat-stats 0.3.0`](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/t.rs#L152-L222) | 有直接上尾接口，基础和回归对照全过，下表中 WASI 增量最小。但 `qt(0.975,1e308)` 在本机超过 5 秒被终止，`df=1e19` 时 `x=9` 的上尾约为 0.414，参考值约为 `1.13e-19`。[连分式上限](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/beta.rs#L85-L94)随参数增大，调用方不能中断。改用正态极限后通过大自由度对照，极小自由度仍有误差 |
| [`scioxide-random 0.1.0`](https://github.com/kakune/scioxide/blob/a023b9d0bac667a6179ddbff2bf2d552f9d0a670/crates/scioxide-random/src/distribution/mod.rs#L72-L115) | 基础、回归和大自由度对照均过，内含所需生成器。`LawOptions` 可限制一次计算的工作量。WASI 增量最大，且 `df=0.001` 时把最大有限数处的上尾算成了零 |
| [`rv 0.20.2`](https://github.com/promised-ai/rv/blob/3a63db9182916c846a80ec94ff012741a0e78b01/src/dist/students_t.rs#L158-L243) | 4,000 个正态 QQ 点通过。[正态](https://github.com/promised-ai/rv/blob/3a63db9182916c846a80ec94ff012741a0e78b01/src/dist/gaussian.rs#L374-L391)的 `sf(9)` 和 `cdf(-9)` 都得零，`-invcdf(1e-20)` 得 `NaN`。中心 t 调用 `cdf`、`invcdf` 均报 E0599。关闭默认特性仍引入 `getrandom 0.3.4`，WASI 可编译，无 JS 绑定的网页目标编译失败 |
| [`statrs 0.19.1`](https://github.com/statrs-dev/statrs/blob/4775e876d0d6d1c46ef4dada162fc001a7ebea0e/src/distribution/students_t.rs#L221-L237) | 只开 `std`，下文 11 项和回归对照均过。但自由度 1 的上尾 `1e-20` 分位数得约 `9.20e7`，柯西分布公式 `1/tan(πp)` 得约 `3.18e19`。`qt(0.975,1e10)` 超过 5 秒被终止 |
| [`cdflib 0.4.4`](https://github.com/vigna/CDFLIB-rs/blob/98476cddbd07ed33a61f5471678f2938674ee167/src/dist/students_t.rs#L9-L13) | 11 项均过，但 `qt(0.975,df)` 在 1 至 500 中有 70 项超差，最大绝对误差约 `8.30e-9`，出现在自由度 39 |
| 其余四种 | `distrs 0.2.3` 和 `solow-distributions 0.7.4` 分别通过 6 和 10 项。用 `spec_math 0.1.6` 或 `ricemath-special 0.1.2` 组合 t 分布都能通过 11 项，试验公式在扩展对照中仍有误差 |

### 引入成本与速度

| 试验组合 | 新增包数 | WASI 增量（字节） | 4,000 个正态分位数（毫秒） | 10,000 个正态样本（毫秒） | 10,000 个 t 样本（毫秒） |
| --- | ---: | ---: | ---: | ---: | ---: |
| `so-special` 加分布公式 | 4 | 67,467 | 0.031 | 0.074 | 9.06 |
| `so-dist` 加极端参数处理 | 29 | 43,223 | 0.036 | 0.084 | 0.99 |
| `epistat-stats` 加大自由度处理 | 15 | 10,239 | 0.032 | 0.083 | 14.53 |
| `scioxide-random` | 9 | 268,497 | 0.081 | 0.230 | 21.27 |
| HelixExpr 自研原型 | 0 | 12,438 | 0.686 | 1.974 | 0.264 |

包数按 `cargo tree -e normal` 与关闭默认特性的 HelixExpr 取包名和版本的差集。前三行计入 `rand_xoshiro`，第四行使用自带生成器。第一行的四个包分别是 `so-special`、`libm`、`rand_xoshiro` 和 `rand_core`。若 `so-dist` 改用 `so-core` 的 `SoRng`，新增 27 个包，种子对应的序列也会变化。

WASI 用临时复制的[演示程序](../../examples/playground.rs)强制链接标量计算，减去基线 2,226,808 字节。未计入正式注册、抽样和诊断，也没有测量 HelixLang 画廊。
计时用 Ryzen 9 7945HX、Rust 1.100.1、Linux 原生 `release`，预热后每组取 13 轮中位数，再取 5 组的中位数。含建表，不含脚本解析。
t 抽样固定自由度 4，每项按标量调用。提前构造一次 `StudentT` 后，`so-dist` 约 0.23 毫秒，SciOxide 约 15.55 毫秒。自研原型对自由度 4 有专用公式。换成自由度 2.5、8、30，原型生成一万项分别约 5.81、5.41、5.15 毫秒。

自研正态分位数慢于 `so-special`，本机 4,000 个 QQ 点的差距约 0.65 毫秒。首批接受这项成本，以便限制单次开销、辨认未收敛并减少发布依赖。维护成本集中在 t 的两尾、切换阈值和溢出判定，修改这些公式时须复跑[边界对照](#自研原型的补充对照)。

`so-special` 加本地公式的数值对照也全部通过，但[反解](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L519-L575)最多迭代 100 次，内部[连分式](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L272-L324)最多迭代 9,999 次。一次分位数可能求逆两次，调用方无法中断或检查收敛状态。

## 实施顺序

下面六步合起来交付姊妹项目所称的 P0。每步先写能独立失败的用例，再改实现。同一入口分别跑普通程序和 `optimized()`，核对类型、值、可见绑定、回调顺序、首错和[工作量](../spec/diagnostics.md#工作量和容量)。

### 第一步　让内置函数接收多个命名选项

`dist:normal_quantile(0.5,mean=2)` 应得 2.0，`dist:normal_quantile(0.5,sd=2)` 应得 0.0。两次调用的值都是 `0.5` 和 `2`，必须保留第二个值对应的选项名。

| 路径 | 0.2.2 的限制 | 拟改法 |
| --- | --- | --- |
| [签名登记](../../src/builtin/mod.rs) | `builtins!` 只允许一个选项 | 按声明顺序登记选项名，位置数量独立。沿用 `builtin_arity` 和 `builtin_named_arguments` |
| [直接调用](../../src/parser.rs) | `check_registered` 核对名称后只把实参节点交给内置调用 | 保留每个显式选项在签名中的下标。[执行计划](../../src/plan.rs)保留源码顺序，[求值](../../src/eval.rs)完成后再按下标取值 |
| [函数值](../../src/program.rs) | `function_ref` 为省略或提供唯一选项生成两个调用，`Parameters::Builtin` 只能记一个名字 | 保存完整选项表。让[函数调用](../../src/function.rs)把已求出的选项交给同一套取值逻辑，避免按所有选项组合生成调用 |
| [高阶回调](../../src/higher_order.rs) | 本地一元回调可以直接运行函数体 | 检查省略全部选项的路径和从容器取出的函数。显式传过选项后再用作回调，仍取默认值 |

保留[语法树](../../src/ast.rs)的 `NamedArgument`、`FunctionRef` 和管道分支。宿主继续接收[按书写顺序排列的选项列表](../host/functions.md#宿主的命名参数)，用户函数继续按声明顺序求缺省表达式。内置函数在自己的参数检查中处理缺省值，不能把省略编码为 `Value::Null`。

先用内部测试区分未传、只传末项、倒序和显式空值，复跑[现有选项测试](../../tests/functions/options.rs)中的 `range`、`window`、`slice`、`str:substr`、`str:truncate`、`str:regex_extract`。
第三步用 `dist:uniform_quantile` 检查三个选项的全部八种传入组合。同组的选项值都写成字面量时，换序应得到相同结果。第四步再跑下面的正态例子。

```text
dist:normal_quantile as @q;
[dist:normal_quantile(0.5,sd=2 as @s,mean=@s+8),
 0.5 | dist:normal_quantile(mean=10,sd=2),
 2 | @q(0.5,sd=_,mean=10),
 first([@q])(0.5,mean=10),
 map([0.5],@q)]
```

预期 `[10.0,10.0,10.0,10.0,[0.0]]`。第一项先绑定 `@s`，随后才用它求均值。再用记录调用顺序的宿主回调检查每项只求一次，前项表达式失败后不执行后项。
让[静态库](../host/libraries.md#加载静态依赖)返回 `dist:normal_quantile`，入口执行 `import("normal") as @q; @q(0.5,sd=2)`，预期 0.0。Rust 侧检查 `Function` 和 `Closure` 的 `option_names()`、`call_with_options` 及详细诊断。

### 第二步　确认数值实现和工作量上限

把[原型](../../tools/probes/probability/mod.rs)经过复核的部分移到 `src/builtin/` 下的私有模块。数值计算只接收已校验的参数，注册层负责 `Value`、默认值、额度和错误位置。迁入后把独立预期转为库测试，移除原型中重复的实现。构建与测试均可脱离姊妹仓库、`ref/` 和本机统计软件。

#### 两尾和求逆

正态和中心 t 利用对称性，先处理端点和中位数，再取 `u = min(p,1-p)`。求上尾分位数时，小概率原样进入计算。双精度的 `1-pnorm(9)` 为 0，`1-1e-20` 为 1，先求补数会丢掉整个尾部。

1. 标准正态在 `abs(x) < 2.5` 时算中心概率，外侧直接算小尾概率。用 `ln(2u)` 作目标，牛顿步由尾概率与密度之比给出。非标准正态在对数密度中扣除 `ln(sd)`，还原分位数时用 `mul_add`，避免 `sd * q` 溢出后才加均值。
2. 令 `ν = df`、`a = ν/2`、`L = ln(a B(a,1/2))`、`z = ν/(ν+x²)`。中心 t 的对数密度是 `ln(ν)/2 - ln(2) - L + (ν+1) ln(z)/2`。用 `-ln_1p(x²/ν)` 求 `ln(z)`。比值溢出时用 `ln(ν) - 2 ln(abs(x))`。当 `ν ≤ 0.01` 时直接展开 `L/ν`，其余把 `a` 递推到至少 10 后用 Stirling 展开。
3. t 的较小尾概率为 `I_z(a,1/2)/2`。`z ≤ 1/2` 时按 `z` 展开，把首项后的修正单独累加。其余用 `w = -exp_m1(ln(z))` 保住接近零的 `1-z`。`a w ≤ 1.5` 时按 `w` 展开中心概率，否则把连分式的奇偶两层合并，避免 `z` 接近 1 时分母相消。
4. 自由度 1、2、4 用专用分位数公式。其余在 `ln(abs(x))` 上用牛顿法求解 `ln(I_z) = ln(2u)`，越出当前区间时改取中点。右侧远尾满足 `-(ln(2u)+L)/ν > 20` 时用首项 `ln(abs(x)) ≈ ln(ν)/2 - (ln(2u)+L)/ν`，避免先把极小的 `z` 舍入为 0。接近浮点上限时另做[溢出判定](#自研原型的补充对照)。
5. 原型在 `ν ≥ 1e17` 时用标准正态极限。在 `ν < 1e-20` 时，有限位置的两尾均舍入为 0.5，非中位分位数均超出双精度范围，密度近似为 `sqrt(ν)/2 × (sqrt(ν)/hypot(sqrt(ν),x))`。这些阈值经过抽点对照，正式接入时还要复核适用范围和截断误差。

#### 迭代和求值额度

原型用 `Meter` 记录数值计算的迭代次数。级数和求逆逐轮检查，固定深度的连分式预扣。下表给出代码中的上限，实际运行通常提前收敛。

| 计算 | 内部上限 |
| --- | --- |
| 正态 | 求逆最多 10 步，每步求尾概率用至多 48 项级数或 72 层连分式 |
| 中心 t | 归一化最多平移 10 次，求逆最多 64 步。每步只选一种算法，最多 80 或 96 项级数，或 128 对连分式系数 |
| t 分位数贴近浮点上限 | 走独立分支，最多平移 16 次、求 4 个对数，每个对数 18 项 |

**用户额度建议按函数固定预扣。** 种子 42、自由度 8、抽 10,000 项，按每轮迭代和每项输出各计 1，原生需 1,078,300，WASI 需 1,078,342。浮点末位会影响收敛步数。若直接按实跑轮数扣费，恰好给前一个额度时，同一批输入在 WASI 会失败。

正式实现先校验实参，标量按函数收费，批量按 `n × (单次费用 + 1)` 预扣。乘法溢出或费用超过剩余额度时，在分配数组前报 `Limit`，原因记为 `Work`。固定费用用[独立验收](#独立验收)的 4,000 点 QQ 和[抽样试验](#第五步实现可重放的抽样)的 10,000 项样本校准。每次计算仍有上述硬上限。算法未收敛与数学结果超出浮点范围分开处理，未收敛时禁止把最后一次近似当作成功结果。

### 第三步　注册 dist 函数并实现均匀分布

在 [Cargo.toml](../../Cargo.toml) 中按评审结果设置特性。同步修改 `Resolved::lookup` 和 `named_callee`，让直接调用、管道、函数值和 `embed::Source` 按同一规则选函数。分布计算放在 `src/builtin/`，普通 `parse` 无需注册标准环境。

| 写法 | 开启 `probability` | 关闭 `probability` |
| --- | --- | --- |
| `dist:uniform_quantile(0.25,min=2,max=6)` | 返回 3.0，宿主不能覆盖，`references()` 不列作宿主调用 | 无宿主注册时检查报 `UnknownName`，有注册时按宿主签名调用 |
| `uniform_quantile(0.25)`、`std:uniform_quantile(0.25)` | 均无内置别名 | 同左 |
| `dist:qunif(0.25)` | R 风格的名字没有内置别名，报 `UnknownName` | 按宿主注册规则查找 |
| `[["uniform_quantile",x=>@x]] as @dist; @dist:uniform_quantile(0.25)` | 读取字段，返回 0.25 | 同左 |
| `map([[1,2],[3,4]],stat:sd)`、`map([1,2],test:tap)` | P0 时分别注册两个一元宿主函数，核对每次收到的全名和实参 | 同左 |

先实现 `dist:uniform_pdf`、`dist:uniform_cdf`、`dist:uniform_quantile`，抽样在第五步统一实现。`dist:uniform_quantile(0.25,upper_tail=true,max=6,min=2)` 应得 5.0。再测 `min=-1e308,max=1e308`，中位数应为 0.0，在 0 处的累计概率应为 0.5。直接相减求宽度会得到 `Inf`，需要避免中间值溢出。

### 第四步　实现正态和中心 t 分布

先实现 `dist:normal_quantile` 和 `dist:t_quantile`，通过实际回调和分组临界值用例，再补 `dist:normal_pdf`、`dist:normal_cdf`、`dist:t_pdf`、`dist:t_cdf`。共用分布参数校验和尾部选择。

- `builtin_arity("dist:normal_quantile")` 应为 `Some(1..=1)`，选项顺序为 `mean`、`sd`、`upper_tail`。比较 `dist:normal_quantile(0.975,mean=10,sd=2)` 和 `dist:normal_quantile(0.025,upper_tail=true,sd=2,mean=10)`。
- 比较 `dist:t_quantile(0.975,4)`、`0.975 | dist:t_quantile(4)` 和 `4 | dist:t_quantile(0.975,_)`。`map([0.5],p=>dist:t_quantile(@p,4))` 得 `[0.0]`。直接传 `dist:t_quantile` 缺一个位置参数，即使输入数组为空也要报告错误。

### 第五步　实现可重放的抽样

`dist:uniform_sample`、`dist:normal_sample`、`dist:t_sample` 都以 `n, seed` 开头。复用[整数值检查](../../src/value.rs) `exact_index`。数量非负，种子保留有符号 64 位整数的全部位数。`42` 和 `42.0` 相同，`9007199254740992` 和 `9007199254740993` 必须分别进入生成器。

每次调用只使用本次实参，不读取时钟或全局状态。建议采用以下重放约定。

1. 把 `i64` 种子按原位模式转为 `u64`，作为 SplitMix64 的初始状态。连续取四个 64 位输出，依次放进 `xoshiro256** 1.0` 的四个状态字。加法和乘法按模 `2^64` 计算。该约定也可与 [`rand_xoshiro 0.8.2` 的初始化](https://github.com/rust-random/rngs/blob/aeaa3f312f915fdf72f0d43af6a84197b079bf81/rand_xoshiro/src/xoshiro256starstar.rs#L137-L142)对照。
2. 每项推进一次生成器，取输出的高 52 位为 `k`，令 `u = (k + 0.5) / 2^52`。最小值为 `2^-53`，最大值为 `1 - 2^-53`，两端都可精确表示。均匀分布按区间插值，舍入后也不越界。其余两种分布取各自的下尾分位数。
3. 同一种子在三种分布中产生相同的一串 `u`。这适合比较同一概率位置，不适合把两组结果当作独立样本。需要分开抽样时应换种子。无须与 R 的随机序列相同。将来若改变同一种子的输出，说明受影响的函数和复算旧样本所需的版本。

种子 42 的试验向量如下。整数和默认均匀数逐位核对，后两列为近似值。

| 次序 | 原始整数（十六进制） | 默认均匀数 | 标准正态 | 自由度 4 的 t |
| ---: | --- | ---: | ---: | ---: |
| 1 | `15780b2e0c2ec716` | 0.08386297105988227 | −1.3795477253060313 | −1.6826838548562848 |
| 2 | `6104d9866d113a7e` | 0.3789802506626686 | −0.3081601135037895 | −0.3299981297005161 |
| 3 | `ae17533239e499a1` | 0.6800434110281394 | 0.4678201943365251 | 0.5053095646559251 |

```text
dist:normal_sample(8,42) as @a;
dist:uniform_sample(3,7);
[count(@a),@a==dist:normal_sample(8,42),@a==take(dist:normal_sample(12,42),8)]
```

预期 `[8,true,true]`。三种分布都要检查增加数量只延长序列。复用一次绑定依次送入种子 42、43、42，检查第一组等于第三组，第二组使用新种子。跨行反复调用 `dist:normal_sample(1,42)` 每次都返回同一项。

1. 先校验参数，检查数量转换、容量和剩余额度，再分配。每个输出位置至少计一个构造单位，迭代或重试有明确上限。超限报 `Limit`，原因记为 `Work`，不交付部分数组。`count` 和 `first` 都要承担整组样本的工作量。
2. 初版建议让三个抽样函数跳过[常量折叠](../../src/plan.rs)，防止为未选分支预先分配数组。标量调用若折叠，仍须回放费用，额度不足时保留原始首错和位置。
3. 用 `WorkBudget::charged()` 测单次扣费 `c`。同一份[共享额度](../host/README.md#跨程序共享工作量)下连续运行两次，`2*c` 刚好成功，`2*c-1` 第二次失败。换足额预算重试，样本与首次逐项相同。另查 `if(false,dist:uniform_sample(9223372036854775807,42),1)` 返回 1。
4. 为 0、1、−1、42、43、上述相邻大整数和有符号 64 位两端保存短序列。九个种子的前八项加上种子 42 的 10,000 项，共 10,072 个原始整数与作者的 C 参考实现逐位相同。原生和 WASI 的默认均匀数也逐位相同。同一目标重复运行逐项相等。跨目标涉及超越函数时，有限样本按 `abs(a-b) <= 1e-10 * max(1,abs(a),abs(b))` 检查。
5. 用种子 42 分别取 10,000 项。标准均匀样本落在 [0.25,0.75]、标准正态和自由度 4 的 t 样本落在 [−1,1] 的比例应接近 0.5、0.68268949、0.62609903。试验中分别落入 4,964、6,836、6,273 项。比例绝对偏差超过 0.02 时保留失败样本并排查。固定序列和分布比例分别检查。

### 第六步　更新发行配置和手册

- [函数索引](../functions/README.md)标注特性条件，新增 `docs/functions/probability.md` 说明参数、精度和种子重放。[手册核对](../../src/handbook.rs)与[逐函数调用测试](../../tests/functions/dispatch.rs)同时覆盖开启和关闭两种构建。以当前索引计，启用后共 143 项，`std:` 可省略前缀的仍为 76 项，更新[站点断言](../../site/test.mjs)。
- [函数规范](../spec/functions.md)补名字归属，[资源限制](../spec/diagnostics.md#工作量和容量)补扣费规则。按[核验规则](../maintenance/conformance.md#维护核验用例)更新共同语义的[用例](../spec/cases.md#14-命名选项)。依赖特性的输入另放 `tests/functions/probability.rs`，在 `main.rs` 登记，关闭特性时也保留名字查找测试。
- README、[宿主接入](../host/README.md)、Rustdoc 和变更日志说明构建选择。给 hxe 的 `-E` 和文件入口各跑一遍相同的公共表达式。只开 `cli` 时，[命令行手册测试](../../cli/tests/handbook.rs)须区分需要 `probability` 的示例和通用示例。
- [站点构建](../../tools/pages.py)为原生和 WASI 演示同时选入 `probability`，核对示例、链接和诊断。保留[无默认特性回归](../../tools/regressions.py)，另跑开启概率模块的 WASI 测试。
- 每批通过验收后，把已定规则、示例和验证依据并入手册和测试，按[章节维护约定](../maintenance/handbook.md#新增或移动章节)更新链接与书签。删去已完成的实施步骤，保留尚未评审或实施的部分，全部处理后移除本计划。

## 数值对照

以下参考值用 R 4.4.2 的 `stats` 复算。普通有限读数要求绝对误差不超过 `1e-10`。标为相对误差的行要求 `abs(实际值 / 参考值 - 1) <= 1e-10`，防止小概率被算成零仍通过测试。

| 表达式 | 参考值 | 误差 |
| --- | ---: | --- |
| `dist:normal_pdf(0)` | 0.3989422804014327 | 绝对 |
| `dist:normal_cdf(9,upper_tail=true)` | 1.1285884059538408e-19 | 相对 |
| `dist:normal_quantile(0.975)` | 1.9599639845400536 | 绝对 |
| `dist:normal_quantile(0.975,mean=10,sd=2)` | 13.919927969080106 | 绝对 |
| `dist:normal_quantile(1e-20,upper_tail=true)` | 9.262340089798405 | 绝对 |
| `dist:t_cdf(2,4)` | 0.9419417382415922 | 绝对 |
| `dist:t_cdf(40,4,upper_tail=true)` | 1.1670081613006347e-6 | 相对 |
| `dist:t_quantile(0.975,4)` | 2.7764451051977934 | 绝对 |
| `dist:t_quantile(0.975,8)` | 2.3060041352041658 | 绝对 |
| `dist:t_quantile(0.975,2.5)` | 3.574654842003692 | 绝对 |
| `dist:t_quantile(1e-20,4,upper_tail=true)` | 131607.40128258528 | 相对 |

最后一行再用 `dist:t_cdf` 按上尾回算 `1e-20`，检查相对误差。三种分布都用递增概率检查下尾分位数单调不减、上尾单调不增，分别在同一尾部回算中间概率和小概率。端点、无穷和精确中位数单独断言。

复算时将下面的代码保存为 `check.R`，运行 `Rscript --vanilla check.R`。前十一项按表格顺序排列，最后两项对应 4,000 个 QQ 点的首尾位置。`critical` 的四列是回归临界值。接口取舍可对照 R 自带的 `Uniform`、`Normal`、`TDist`、`ppoints` 和 `Random` 帮助页。

```r
options(digits=17)
c(dnorm(0), pnorm(9,lower.tail=FALSE), qnorm(0.975),
  qnorm(0.975,mean=10,sd=2), qnorm(1e-20,lower.tail=FALSE),
  pt(2,4), pt(40,4,lower.tail=FALSE), qt(0.975,c(4,8,2.5)),
  qt(1e-20,4,lower.tail=FALSE), qnorm(ppoints(4000))[c(1,4000)])
critical <- outer(1:500, c(.975,.995,.9995,.99995), function(df,p) qt(p,df))
stopifnot(all(dim(critical) == c(500,4)))
```

### 怎样复核选型结果

2026 年 12 月 29 日在仓库外的临时 Cargo 项目中锁定上述版本，关闭 HelixExpr 的默认特性。Rust 1.97.1 上检查了两种 StatOxide 方案的编译，也运行了自研原型的独立测试。用 Rust 1.100.1 构建原生、`wasm32-wasip1` 和 `wasm32-unknown-unknown`，后两种由 Node 24.22.2 实际运行。后一种模块不导入宿主函数。三种目标的[通过数](#两种接入-statoxide-的方式)一致。

| 组别 | 输入和判据 |
| --- | --- |
| 基础 5,554 项 | 上表 11 项和最后一项的同尾回算，`qnorm(ppoints(4000))` 的全部读数及单调性，另加 114 项标准正态和 1,428 项中心 t。扩展部分的密度、概率和同尾回算按相对误差，正态分位数按绝对误差，t 分位数按 `abs(实测-参考)/max(1,abs(参考))`，上限均为 `1e-10` |
| 回归 2,000 项 | 逐项与 `critical` 比较，绝对误差不超过 `1e-10`。另查非整数自由度，避免只验证整数专用公式 |
| 大自由度 1,344 项 | 从 `1e10` 到 `1e308` 取 14 个自由度，含 `1e17` 及两侧相邻浮点数。每组在 19 个位置检查密度和两尾概率，在 13 个概率位置检查两尾分位数和上尾回算，最小概率 `1e-290`。分位数按绝对误差，其余按相对误差 |
| 密度和上尾 1,140 项 | 30 个自由度，每组在 11 个位置检查密度和上尾概率，在 16 个概率位置检查上尾分位数。覆盖 `x=1e155`、非整数自由度和 `so-dist` 切换近似算法的 `df=200000` |
| 中位数附近 104 项 | 取 11 个极小自由度，用与自由度成比例的偏移量从 0.5 向下取概率。跳过已舍入为 0.5 的值，检查上尾分位数 |

后两组用 200 位十进制精度生成参考值，按基础组的扩展判据检查。共 51 项分位数超出双精度范围，试验中按正无穷核对。有限参考值为零时要求结果也为零。

下面的 R 代码列出输入。在 `xN` 和 `xT` 处分别求正态和 t 的密度与两尾概率，在 `p` 处求两尾分位数并回算上尾。每个 `dfT` 都跑完整的一组 t 输入。大自由度换用 `dfL`、`xL` 和 `pL`。密度和上尾用 `dfA`、`xA` 和 `pA`。中位数附近用 `dfS` 各项对应的 `pS` 行。

```r
mirror <- function(x) c(-rev(x), 0, x)
xN <- mirror(c(1e-9,.02,1,3,6,9,12,20))
xT <- mirror(c(1e-8,.0001,1,3,10,40))
dfT <- c(.1,.25,.5,1,2,2.5,4,8,30,100,1000,1e4,1e6,1e10)
p <- c(1e-20,1e-16,1e-12,1e-9,.000125,.001,.005,.025,.1,.25,.4,
       .49,.49999999,.5,.50000001,.6,.75,.9,.975,.999875,1-1e-12)
xL <- mirror(c(1e-8,.01,1,1.96,3,9,20,25,36))
dfL <- c(1e10,1e12,1e14,1e15,1e16,1e17-16,1e17,1e17+16,1e18,1e19,1e50,1e100,1e155,1e308)
pL <- c(1e-290,1e-100,1e-30,1e-20,1e-12,.000125,.025,.25,.49999999,.5,.75,.975,1-1e-12)
dfA <- c(1e-5,.0001,.001,.002,.01,.05,.2,.9,1.1,1.9,2.25,2.75,3,3.5,4.1,
         5,6,9,10,11,19,20,21,29,32,99,999,1001,199999,2e5)
xA <- c(0,1e-10,1e-5,.33,1.5,5.5,11,22,1e4,1e64,1e155)
pA <- c(1e-50,1e-25,1e-14,1e-7,.00075,.0125,.05,.125,.175,.24,.251,.399,.48,.499,.49999,.499999999)
dfS <- 10^(-c(4,5,7,8,9,10,12,14,16,18,19))
pS <- .5 - outer(dfS, c(.05,.5,1,3,6,10,25,75,150,300,355))
stopifnot(sum(pS < .5) == 104)
```

### 自研原型的补充对照

另用 mpmath 1.3.0 检查公式切换和浮点范围。下列 5,219 项只跑了自研原型，未计入外部库的比较。有限值沿用基础组扩展判据，无穷须与预期同号。

| 组别 | 输入和独立预期 |
| --- | --- |
| 公式切换和边界共 1,639 项 | 用 110 位十进制精度检查 45 项正态值、1,236 项 t 密度和上尾、358 项 t 上尾分位数。取切换点及两侧相邻浮点数，覆盖正态的 2.5、4、8，t 的 `z=1/2`、`a w=1.5`、极小自由度和专用公式。t 求逆用下节的高精度二分 |
| 分位数溢出共 3,580 项 | 取 `ν = 10^(-19+19k/1200)`，`k = 0..1200` 含两端。以 100 位精度求最大有限数 `M` 处的上尾分界，取舍入值及左右邻居，只留 `0 < p < 0.5`。用远尾首项在对数域判定分位数是否超过 `M`，此处分界的高阶修正小于所用精度 |

第一组最初有 5 项把应溢出的分位数算成了有限数。例如自由度 0.01 时，两个相邻上尾概率 `0.0004012640746830277` 和 `0.00040126407468302775` 的分位数应分别为 `Inf` 和约 `1.7976931348623077e308`，直接计算的 `ln(abs(x))` 却都舍入为 `ln(M)`。

[修正分支](../../tools/probes/probability/boundary.rs)只在估计的对数距 `ln(M)` 小于 `1e-10` 时启用。保留浮点运算的舍入余量，判定 `D = ln(2u) + L + ν (ln(M) - ln(ν)/2)` 的符号。`D < 0` 表示超出上限，其余用 `M × exp(-D/ν)` 还原。修正后再跑第二组，三种目标均能区分这些输入。该试验没有证明所有双精度输入都能正确舍入。

### 容易误判的边界

仅靠 R 或同一实现的回算可能漏错。R 4.4.2 的 `qt(1e-20,0.1,lower.tail=FALSE)` 得到 `Inf`，实际分位数有限。
下表用 `1.7976931348623157e308 as @m` 绑定最大有限双精度数。每行都要保留为独立用例。

| 输入 | 参考结果 | 试验中发现的问题 |
| --- | --- | --- |
| `dist:t_quantile(1e-20,0.1,upper_tail=true) as @x`，再求 `dist:t_cdf(@x,0.1,upper_tail=true)` | 分位数约 `1.60442570566653e196`，回算约 `1e-20` | `so-dist` 的分位数正确，回算却得 0。直接计算分位数的平方会溢出 |
| `dist:t_pdf(1e155,0.001)` | 约 `3.484730149196818e-159` | 最初的本地密度公式先算 `x²`，得到错误的零 |
| `dist:t_cdf(@m,0.001,upper_tail=true)` 和 `dist:t_quantile(0.975,0.001)` | 上尾约 `0.24485807859019467`，分位数约 `1.69e1299`，超出双精度范围 | `so-dist` 和 SciOxide 的上尾都得零。SciOxide 求分位数时明确报溢出 |
| `dist:t_pdf(0,1e-310)` 和 `dist:t_quantile(0.975,1e-310)` 下尾 | 密度约 `5e-156`，分位数超出双精度范围 | `so-dist` 的密度为 `NaN`，`epistat-stats` 的分位数约为 `3.11e-61` |
| `dist:t_cdf(1e-8,1e308)` 下尾 | 约 `0.5000000039894228` | `so-dist` 得 0.5，计算 `x²/(ν+x²)` 时丢失有效位 |

对正的 `x`，上尾为 `I_z(ν/2,1/2)/2`，其中 `z = ν/(ν+x²)`，`I` 是正则化不完全 Beta 函数。用 mpmath 1.3.0 先把双精度输入转为高精度数，保留脚本实际传入的值。基础对照中，小自由度的极小尾概率用 90 位十进制精度求逆，`df=1e308` 时靠近 0 的累计概率用 370 位精度核对。

下面的 Python 代码在 `ln(x)` 上二分，可独立复算上表第一项和[中位数附近的反例](#两种接入-statoxide-的方式)。两项应分别得 `1.60442570566653e196`、`4.551439015188661e-8`。末段直接用不完全 Beta 函数求 `M` 处的上尾，独立检查溢出判定。3,580 项里有 1,800 项应超过上限。

```python
import math, sys
from mpmath import mp
mp.dps = 110
def upper(x, df):
    z = df / (df + x*x)
    return mp.betainc(df/2, mp.mpf(".5"), 0, z, regularized=True) / 2

for p, df in [(1e-20, .1), (.4999999999999999, 1e-16)]:
    p, df = mp.mpf(p), mp.mpf(df)
    lo, hi = mp.mpf(-40), mp.mpf(720)
    assert upper(mp.exp(lo), df) > p > upper(mp.exp(hi), df)
    for _ in range(200):
        mid = (lo + hi) / 2
        if upper(mp.exp(mid), df) > p:
            lo = mid
        else:
            hi = mid
    print(mp.nstr(mp.exp((lo + hi)/2), 16))

M = mp.mpf(sys.float_info.max)
total = outside = 0
for k in range(1201):
    df = mp.mpf(float(mp.power(10, -19 + 19*k/1200)))
    limit = upper(M, df)
    p = float(limit)
    for q in [math.nextafter(p, 0), p, math.nextafter(p, 1)]:
        if 0 < q < .5:
            total += 1
            outside += q < limit
assert (total, outside) == (3580, 1800)
```

## 诊断用例

以下输入假定已启用 `probability`。按[失败阶段](../spec/diagnostics.md#失败阶段)断言首次错误和原始 UTF-8 字节范围。`ast::parse` 只查写法，执行前的调用检查仍覆盖未选分支。补带中文前缀的变体，验证位置按字节平移。

| 输入 | 预期 |
| --- | --- |
| `dist:normal_quantile(0.5,sd=1,sd=2)` | 语法阶段 `Duplicate`，第二个 `sd`，`30..32` |
| `if(false,dist:normal_sample(3),1)` | 调用检查 `Arity`，`dist:normal_sample`，`9..27` |
| `if(false,dist:normal_quantile(0.5,s=1),1)` | 调用检查 `UnknownName`，`s`，`34..35` |
| `map([],dist:t_quantile)` | 调用检查 `Arity`，`map`，`0..3` |
| `if(false,dist:normal_quantile(-1),1)` | 得整数 1，未选分支不做值检查 |
| `map([0.5,-1,0.9],dist:normal_quantile)` | 求值 `Domain`，`dist:normal_quantile`，`17..37`，详细诊断含 `map` 下标 1 |
| `dist:normal_cdf(null)`、`dist:normal_quantile([0.5])`、`dist:normal_quantile(0.5,mean=null)`、`dist:t_quantile(0.5,"4")`、`dist:t_cdf(0,4,upper_tail=1)` | 求值 `Type` |
| `dist:normal_pdf(NaN)`、`dist:uniform_quantile(1.1)`、`dist:t_quantile(0,0)`、`dist:uniform_cdf(3,min=6,max=2)`、`dist:normal_sample(0,42,sd=0)` | 求值 `Domain` |
| `dist:uniform_sample(0,0)`、`dist:normal_sample(1,42)` | 空数组、含一个浮点数的数组 |
| `dist:t_sample(-1,42,4)`、`dist:uniform_sample(1.5,0)`、`dist:normal_sample(2,0.5)` | 求值 `Domain` |
| `dist:normal_sample(1,1e30)` | 求值 `Overflow`，种子超出有符号 64 位范围 |
| `dist:uniform_sample(9223372036854775807,42)` | 默认额度下在 `dist:uniform_sample` 报 `Limit`，32 位目标也不能截断数量 |

## 独立验收

以下验收只覆盖 P0。下面的程序在 HelixExpr 内构造概率位置，不加载绘图库。默认 1,000,000 单位内应得到 `[4000,-3.6622599308877004,3.6622599308876151]`。计数精确相等，端点按绝对误差核对。记录普通程序和优化程序各自的实际扣费。

```text
map(range(0,4000),i=>(@i+0.5)/4000) as @ps;
map(@ps,dist:normal_quantile) as @qs;
[count(@qs),first(@qs),last(@qs)]
```

隔离试验用 [`parse_with_functions`](../host/functions.md#宿主调用) 临时注册自研的 `dist:normal_quantile`，普通和优化程序均调用 4,000 次，求值器和宿主回调扣费 52,016 单位。原型另记 263,148 次数值迭代，按每次 1 单位估算合计 315,164。未加载绘图库，该估算也不代表正式内置函数的扣费。接入后按选定的预扣规则重新测量。

实施后在[常规检查](../maintenance/README.md#复核命令)之外核对下列组合。用 `cargo tree -e normal` 配同一组特性核对运行依赖。构建矩阵和演示构建分别落实在 [Build](../../.github/workflows/build.yml) 和 [Playground](../../.github/workflows/pages.yml)。

| 命令 | 通过条件 |
| --- | --- |
| `cargo test --locked --no-default-features` | 不含 CLI 和内置分布函数。`dist:normal_quantile(0.5)` 默认报 `UnknownName`，`0..20`。同名宿主可注册 |
| `cargo test --locked --no-default-features --features probability` | 纯库通过十二个签名、计算、诊断、导入和额度测试。与上一行相比没有新增包 |
| `cargo test --locked --no-default-features --features cli` | hxe 能独立运行，未启用的概率函数不出现在内置表中 |
| `cargo test --workspace --locked` | 默认库、hxe 与手册一致，普通解析、注册表解析和嵌入入口读到同一批函数 |
| `python3 tools/pages.py` 和 `python3 tools/regressions.py` | 对照原生和 WASI 演示，实际执行抽样、数值和超限重试用例，保留无特性的回归 |
| `cargo build --locked --lib --target wasm32-unknown-unknown --no-default-features --features probability` | 编译纯库。画廊中的实际执行另由 HelixLang 验证 |

**交给 HelixLang 复测。** 提供特性选择、签名、短样本和实际扣费。HelixLang 在根包依赖上显式选入 `probability`，使无 CLI 的宿主也能静态加载引用分布函数的 `plot.hxs`。
由绘图项目复测 4,000 点 QQ 图、不同样本量的回归区间和两幅图共享 1,000 项样本的结果。原有 `normal_quantile` 对 `0 < p < 1` 的限制和绘图诊断仍由绘图库处理。HelixExpr 的构建、测试和发布检查都可以独立完成。

## 描述统计

P0 之后先做样本统计。手册已有用排序求[中位数](../examples/records-and-statistics.md#averagesmedian)和逐项更新[总体标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)的例子。HelixLang 的 `library/stat/distribution.hxs` 在有序样本上插值，`comparison.hxs` 计算相关矩阵。表格计算也需要这些基础运算。

样本分位数与[理论分位数](#函数命名)共用 `quantile` 这个词。绘图库仍负责 QQ 图的概率位置、箱线图的须和离群点。样本方差、标准差、协方差和相关系数沿用常见缩写 `var`、`sd`、`cov`、`cor`。例如 `map(@groups,stat:sd)` 逐组计算样本标准差，正态分布的 `sd` 选项也表示标准差。

| 候选写法 | 拟采用的算法与对照 |
| --- | --- |
| `stat:median(xs)`、`stat:quantile(xs,p)` | 对照 R 的第 7 类样本分位数，升序后在从零计的 `(n-1)*p` 处线性插值。中位数与 `p=0.5` 一致 |
| `stat:var(xs)`、`stat:sd(xs)` | 样本方差用 `n-1` 作分母，标准差为其平方根。`[1,3]` 的样本方差为 2，同一输入按总体分母 `n` 计算得 1 |
| `stat:cov(xs,ys)`、`stat:cor(xs,ys)` | 样本协方差和 Pearson 相关系数。`[1,2,3]` 与 `[2,4,6]` 分别得 2 和 1 |
| `stat:rank(xs)` | 从 1 起给秩，并列取平均，按原顺序返回。`[2,1,2]` 得 `[2.5,1,2.5]` |
| `stat:median_abs_dev(xs)` | 取各项到中位数的绝对距离，再取中位数。`[1,2,3]` 的原始值为 1，R 的 `mad` 默认乘以 1.4826。实施前决定是否缩放 |

`mad` 容易混淆中位数绝对偏差与平均绝对偏差，因此把 `median` 写进函数名。对 `[1,1,10]`，中位数是 1，到它的绝对距离为 `[0,0,9]`，中位数绝对偏差为 0。改用均值 4 作中心再对距离求平均，结果为 4。

保留现有 [`sum` 和 `mean`](../functions/numbers.md#sum-和-mean)、`min`、`max` 的名字与行为，不在 `stat:` 重复登记。新函数先用 `[]`、`[null]`、`[1]`、`[1,null,3]`、常量列和非有限数确定哪些结果可以计算、哪些返回 `null` 或报错。给秩时还要确定缺失项如何保留位置。检验需要的有效样本数必须跟实际参与计算的项一致。

成对运算先检查两列等长。若允许跳过缺失，按[原始位置配对](list-conversion.md#先配对还是先删空)后一起筛选。精度测试加入 `[9007199254740992,9007199254740993]`，两项的样本方差为 0.5，提前转成双精度会误算成零。另查排序和中间数组的工作量上限。

## 后续七种分布

HelixLang 的直方图示例已用到 5,000 个泊松计数。P1 先支持这类计数、固定次数的成功数和等待时间。P2 再公开形状可调的分布以及卡方、F 两种检验常用的参考分布。[四类操作](#十种分布的全名)使用相同的分布参数顺序。例如 `dist:binomial_quantile(p,trials,prob)` 的 `p` 是分位数对应的概率，`prob` 是单次成功概率。`dist:binomial_sample(n,seed,trials,prob)` 抽取 `n` 个计数，每个计数来自 `trials` 次试验。

| 分布 | 参数 | 可独立复算的例子 |
| --- | --- | --- |
| P1 二项 | 试验次数、成功概率 | `dist:binomial_pmf(1,2,0.5)` 得 0.5 |
| P1 泊松 | 平均事件数 | `dist:poisson_pmf(0,2)` 得 `exp(-2)` |
| P1 指数 | 速率 | `dist:exponential_cdf(1,2,upper_tail=true)` 得 `exp(-2)` |
| P2 Gamma | 形状、尺度 | `dist:gamma_cdf(2,1,2)` 等于 `dist:exponential_cdf(2,0.5)` |
| P2 Beta | 两个形状参数 | `dist:beta_cdf(0.5,2,2)` 得 0.5 |
| P2 卡方 | 自由度 | `dist:chi_square_cdf(2,2)` 等于 `dist:gamma_cdf(2,1,2)` |
| P2 F | 分子、分母自由度 | `dist:f_quantile(0.5,4,4)` 得 1 |

**先复用数值算法，再逐批公开函数。** 对照 R `stats` 的 `Binomial`、`Poisson`、`Chisquare` 和 `pf` 帮助页，二项、Beta 和 F 的累计概率可用正则化不完全 Beta 函数，泊松、Gamma 和卡方的累计概率可用正则化不完全 Gamma 函数。P0 的 t 分布只实现了一个形状参数为 1/2 的特例。P1 要分别验证通用的两尾计算，P2 再核对连续分位数的反解。专供内部计算的特殊函数无需注册给脚本。

**离散分布先定跳跃处的规则。** `_pmf` 给单点概率，`_cdf` 的下尾仍含当前点，上尾仍不含。整数 k 处要算 P(X ≥ k)，应取 k−1 处的上尾。以上述二项分布为例，`dist:binomial_cdf(1,2,0.5,upper_tail=true)` 得 0.25，把首参换成 0 才得到至少成功一次的概率 0.75。

建议对 `0 < p < 1` 取使 F(k) ≥ p 的最小整数 k。上述二项分布的下尾分位数在 0.25 处取 0，在 0.250001 处取 1。验收应检查 F(k−1) < p ≤ F(k)，跳跃处不能要求回算恰好相等。上尾直接检查 P(X > k) ≤ p < P(X ≥ k)，避免计算 `1-p` 丢失小概率。

实施前还要决定非整数观测、退化参数、分位数端点和离散分布的 `_quantile` 返回类型及 `_sample` 元素类型。尤其要处理泊松分位数超出 `i64` 的情况。复用[显式种子和短序列](#第五步实现可重放的抽样)检查重放，另测接近跳跃点时原生与 WASM 是否选中同一个整数。

**十种之后暂停扩充。** HelixLang 列为 P3 的对数正态、负二项、超几何暂留候选。正态样本取指数即可生成对数正态样本。出现方差大于均值的计数建模需求时再评估负二项，无放回抽取或 Fisher 精确检验需要时再评估超几何。

## 假设检验

原假设下统计量服从中心 t 分布时，双侧 p 值可直接写成 `2 * dist:t_cdf(abs(@t),@df,upper_tail=true)`。P0 就能用这个算例验收上尾。HelixLang 的六点回归例中，斜率的 t 值约为 5.8501012137，自由度为 4，双侧 p 值约为 0.0042589541。回归拟合仍由绘图库完成。

从原始观测开始做检验，还要确定比较什么、哪些观测成对、怎样估计标准误。六个 `stat:` 检验函数用名字指定方法，固定位置参数接收样本或计数，命名选项表达备择假设等设置。每个检验返回含 `p_value` 的[关联列表](../spec/values.md#关联列表)，由调用方选择显著性阈值。

| 候选写法 | 输入与所检验的假设 | 参考分布 |
| --- | --- | --- |
| `stat:one_sample_t_test(xs,mu=0)` | 单样本 t 检验，检验总体均值是否等于给定值 | t |
| `stat:welch_t_test(xs,ys)` | 独立双样本 Welch t 检验，检验两个总体的均值是否相同，分别估计方差，保留小数自由度 | t |
| `stat:paired_t_test(xs,ys)` | 配对 t 检验，检验同一对象的两次观测之差的总体均值是否为零 | t |
| `stat:pearson_cor_test(xs,ys)` | Pearson 相关性检验，检验成对观测的总体相关系数是否为零 | t |
| `stat:exact_binomial_test(k,trials,prob)` | 二项精确检验，给定成功数与试验次数，检验成功概率是否等于指定值 | 二项 |
| `stat:chi_square_independence_test(table)` | Pearson 卡方独立性检验，输入为列联表。实施前评审表的格式和连续性校正，另议拟合优度 | 卡方 |

例如独立两组的候选写法如下。这里比较第一组均值减去第二组均值，取双侧概率。

```text
[1,2,3,4] as @xs;
[3,4,4,6] as @ys;
stat:welch_t_test(@xs,@ys) as @r;
[@r:estimate,@r:statistic,@r:df,@r:p_value]
```

同一份数据可以代表两组独立观测，也可以代表四个对象的前后测量。即使两列等长，也要由调用者明确选择检验。下表用宿主临时注册原型的 `dist:t_cdf`，由表达式计算统计量和自由度。普通与优化程序的结果一致，并用 R 复算。

| 结果 | Welch t | 配对 t |
| --- | ---: | ---: |
| 均值差 | −1.75 | −1.75 |
| t 值 | −1.9414506868 | −7 |
| 自由度 | 5.9960578187 | 3 |
| 双侧 p 值 | 0.1002718177 | 0.0059862557 |

这两列还可以检查另外两项检验。逐对相减得到 `[-2,-2,-1,-2]`，`stat:one_sample_t_test([-2,-2,-1,-2]):p_value` 应与 `stat:paired_t_test(@xs,@ys):p_value` 一致。对原始两列，`stat:cor(@xs,@ys)` 给出相关系数约 0.923381，`stat:pearson_cor_test(@xs,@ys):p_value` 给出双侧 p 值约 0.076619。

同样重要的是[删空顺序](list-conversion.md#先配对还是先删空)。用[航班样本](../data/nyc-flights-2013-01.tsv)计算到达延误减出发延误，按原行配对后保留完整观测，配对 t 值约为 −38.660816。两列各自删空再截到相同长度，仍有 26,398 对，t 值却变为 −11.622230。后者作为错误配对的反例。

**双侧检验要按具体方法定义。** 10 次试验中成功 0 次，假设成功概率为 0.2。按 R 的 `binom.test`，把单点概率不大于观测点的结果相加，计入 0 次和 4 至 10 次，共 0.228248064。直接把下尾乘二会得到 0.2147483648。列联表 `[[12,8],[3,17]]` 的卡方检验也要区分有无连续性校正，两者的 p 值分别约为 0.008981 和 0.003289。

用 `stat:welch_t_test(@xs,@ys,alternative="greater")` 核对方向。若备择假设为第一组总体均值更大，上例单侧 p 值约为 0.9498640912。实施前逐项确定适用的选项、返回字段和置信区间，特别是二项精确检验没有自由度这一字段。另查样本过少、零标准误、常量列、非法计数、零期望频数和超限时的诊断。

方差分析、完整回归模型、非参数检验、正态性检验和生存分析暂不纳入。

## 多重检验校正

用一个函数接收整组原始 p 值，通过命名选项选方法，例如 `stat:adjust_p(@ps,method="BH")`。输入可以来自表格或不同检验。调用方决定哪些假设放在同一组，函数按输入顺序返回校正值，方便与原始记录逐项对应。

下面对三组观测分别做单样本 t 检验，原假设均值为零。取出三个双侧 p 值后一起校正。

```text
[[1,2,3,4],[-2,-2,-1,-2],[-1,0,1]]
  | map(stat:one_sample_t_test)
  | map(r=>@r:p_value)
  | stat:adjust_p(method="BH")
```

校正前约为 `[0.03046629,0.00598626,1]`，校正后约为 `[0.04569944,0.01795877,1]`。验收时检查 `stat:one_sample_t_test` 可以作为一元函数值传递，`stat:adjust_p` 一次接收整个数组。

用 `[0.06,0.01,0.06,0.4]` 同时检查乱序、并列和结果不超过 1。Bonferroni 和 Holm 控制家族错误率，Benjamini–Hochberg（BH）用于控制错误发现率。实施前明确默认方法、空数组、缺失项是否计入检验总数和越界概率的处理。

| 方法 | 校正后的 p 值 |
| --- | --- |
| Bonferroni | `[0.24,0.04,0.24,1]` |
| Holm | `[0.18,0.04,0.18,0.4]` |
| BH | `[0.08,0.04,0.08,0.4]` |

## 复算统计示例

在仓库根目录用 R 4.4.2 的 `stats` 运行下列代码。算法和选项可查 R 自带的 `quantile`、`mad`、`t.test`、`cor.test`、`binom.test`、`chisq.test` 和 `p.adjust` 帮助页。正式测试直接保存独立预期，不要求安装 R。

```r
options(digits=15)
quantile(c(0,10,20,30), c(.25,.5), type=7)
c(var(c(1,3)), sd(c(1,3)), mad(1:3,constant=1), mad(1:3))
x <- c(1,1,10)
c(mad(x,constant=1), mean(abs(x-mean(x))))
c(cov(1:3,c(2,4,6)), cor(1:3,c(2,4,6)), rank(c(2,1,2)))
c(dbinom(1,2,.5), dpois(0,2), pexp(1,rate=2,lower.tail=FALSE))
c(pbinom(1,2,.5), pbinom(1:0,2,.5,lower.tail=FALSE))
c(pgamma(2,shape=1,scale=2), pexp(2,rate=.5), pchisq(2,df=2), pbeta(.5,2,2), qf(.5,4,4))
qbinom(c(.25,.250001), 2, .5)
qbinom(c(.75,.749999), 2, .5, lower.tail=FALSE)
summary(lm(y~x, data=data.frame(x=1:6,y=c(2,4,3,7,8,9))))$coefficients["x",]

a <- 1:4
b <- c(3,4,4,6)
for (paired in c(FALSE,TRUE)) {
    z <- t.test(a,b,paired=paired,var.equal=FALSE)
    print(c(mean(a)-mean(b),z$statistic,z$parameter,z$p.value))
}
t.test(a,b,alternative="greater",var.equal=FALSE)$p.value
t.test(a-b,mu=0)$p.value
r <- cor.test(a,b,method="pearson")
c(r$estimate,r$p.value)
f <- read.delim("docs/data/nyc-flights-2013-01.tsv")
t.test(f$arr_delay,f$dep_delay,paired=TRUE)$statistic
arr <- na.omit(f$arr_delay)
t.test(arr,head(na.omit(f$dep_delay),length(arr)),paired=TRUE)$statistic

c(binom.test(0,10,p=.2)$p.value, 2*pbinom(0,10,.2))
tab <- matrix(c(12,8,3,17),nrow=2,byrow=TRUE)
sapply(c(TRUE,FALSE), function(b) chisq.test(tab,correct=b)$p.value)
groups <- list(1:4, c(-2,-2,-1,-2), c(-1,0,1))
ps <- vapply(groups, function(xs) t.test(xs,mu=0)$p.value, numeric(1))
rbind(ps, p.adjust(ps,method="BH"))
sapply(c("bonferroni","holm","BH"), function(m) p.adjust(c(.06,.01,.06,.4),method=m))
```
