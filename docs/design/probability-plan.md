# 概率分布与可复现抽样实施计划

[设计原则](README.md) · [待决事项](#评审时要决定什么) · [首批签名](#首批签名) · [算法和依赖选型](#算法和依赖选型) · [实施顺序](#实施顺序) · [数值对照](#数值对照) · [诊断用例](#诊断用例) · [独立验收](#独立验收)

**待评审，尚未实施。** 基线为 HelixExpr 0.2.2（`b8f8a8c`）。需求来自 HelixLang `f404d142` 的 `docs/design/40-helixexpr-probability.md`，其中的绘图基线为 `77af77cf`。
下文的 `dist:` 是拟议接口。现行用法见[函数索引](../functions/README.md)。

让同一个分位数函数既能直接计算，也能交给别的程序调用。下面的表达式应返回约 `[-1.9599639845,0.0,1.9599639845]`。

```text
map([0.025,0.5,0.975],dist:qnorm)
```

首批覆盖均匀、正态和中心 t 分布，共十二个函数。沿用[注册函数全名](../spec/functions.md#注册函数的全名)、[命名选项](../spec/functions.md#调用约定)和普通数组，无需新语法、分布对象或会话状态。

## 需求和分工

| 用途 | HelixExpr 提供 | HelixLang 保留 |
| --- | --- | --- |
| 正态或 t 分布 QQ 图 | 一元函数值 `dist:qnorm`，或固定自由度的 `p=>dist:qt(@p,4)` | 清洗、排序、概率位置、有限坐标检查和绘图。样本分位数仍在样本中插值 |
| 分组回归 | `dist:qt(0.975,4)` 得约 2.776445，换成自由度 8 得约 2.306004 | 拟合、残差自由度和置信水平。每组求一次临界值，预测网格共用 |
| 多图共用样本 | `dist:rnorm(1000,42,mean=10,sd=2) as @xs` 固定一次抽样 | 让分箱和 QQ 图读取同一个 `@xs`。图层次序、抖动和数值列处理由宿主决定 |

在 HelixLang 中导入 `plot.hxs` 后运行 `count(@plot:stat:qq(range(0,4000),@plot:stat:normal_quantile))`，含库初始化、没有绘图，原生实测扣费 1,130,177 单位。
把原生额度设为网页的 1,000,000 后，原生与画廊 WASM 都在 `map` 下标 3515 报 `Limit`。换成 `std:abs` 后扣费 175,182，只用来估算遍历和回调的开销。
现有脚本在 `p=0.975` 算得 1.959963986120195，与 R 相差约 `1.58e-9`。直接搬用这组近似系数仍达不到[目标精度](#数值对照)。

首批不做离散分布、非中心参数、对数概率、`sample`、`shuffle` 或文件抽样。后续分布另议，尤其要先定义离散分位数在跳跃点的取值。

## 评审时要决定什么

| 议题 | 建议 | 影响 |
| --- | --- | --- |
| 构建方式 | 新增独立特性 `probability`，默认启用 `cli` 和 `probability`。两者互不依赖 | 默认发行的 hxe 可用，纯库宿主可单独选入，在线演示显式选入 |
| 名字归属 | 启用时保留整个 `dist:`，关闭时沿用[宿主注册规则](../spec/functions.md#核心和注册表) | 现有宿主若注册 `dist:qnorm`，启用后该全名改指内置。自定义 `dist:other` 也须换用应用前缀或关闭特性 |
| 合法参数的结果超出浮点范围 | 建议沿用[浮点运算](../spec/values.md#非有限浮点数)的无穷和下溢零，单独测试可表示却因中间运算溢出的情况 | 例如 `dist:qt(0.975,0.001)` 的数学结果超出双精度范围。须在选算法前确定返回 `Inf` 还是报 `Overflow`，并说明对抽样的影响 |
| 算法与依赖 | [选型试验](#算法和依赖选型)后建议优先验证 StatOxide 的 `so-special 0.8.1` 和 `rand_xoshiro 0.8.2`，均只由 `probability` 启用 | HelixExpr 需要维护中心 t 的分布公式、极端参数处理和计费。两项依赖均待确认，尚未写入清单 |
| 种子与重放 | [每项消耗一个整数](#第五步实现可重放的抽样)，再按分布求分位数 | 同一种子的三组样本共用概率位置，改变分布不会产生独立样本。评审时一起确认短样本和跨平台容差 |

## 首批签名

借用 R `stats` 的 `d`、`p`、`q`、`r` 命名。前三类分别求密度、累计概率和分位数，每次处理一个数，返回 `float`。批量计算显式用 `map`。
`r` 一次返回含 `n` 个 `float` 的数组。签名中带 `=` 的参数只能按名字提供，等号右侧是默认值。其余参数必须按位置提供。

| 分布 | 拟议签名 | 验收要点 |
| --- | --- | --- |
| 均匀 | `dist:dunif(x, min=0, max=1)` | 闭区间内为区间长度的倒数，区间外为 0 |
| 均匀 | `dist:punif(x, min=0, max=1, lower_tail=true)` | 区间 [2,6] 在 3 处下尾为 0.25 |
| 均匀 | `dist:qunif(p, min=0, max=1, lower_tail=true)` | 同一区间的下尾 0.25 分位数为 3 |
| 均匀 | `dist:runif(n, seed, min=0, max=1)` | 默认区间严格排除 0 和 1 |
| 正态 | `dist:dnorm(x, mean=0, sd=1)` | 标准差为 0.1 时均值处密度大于 1 |
| 正态 | `dist:pnorm(x, mean=0, sd=1, lower_tail=true)` | 均值处两尾各为 0.5 |
| 正态 | `dist:qnorm(p, mean=0, sd=1, lower_tail=true)` | 中位数等于均值 |
| 正态 | `dist:rnorm(n, seed, mean=0, sd=1)` | `sd` 为标准差 |
| 中心 t | `dist:dt(x, df)` | `dist:dt(0,4)` 得 0.375 |
| 中心 t | `dist:pt(x, df, lower_tail=true)` | 在 0 处两尾各为 0.5 |
| 中心 t | `dist:qt(p, df, lower_tail=true)` | `dist:qt(0.75,1)` 得约 1 |
| 中心 t | `dist:rt(n, seed, df)` | 第三项是必需的自由度，可以有小数 |

数值参数只收整数或浮点数，`lower_tail` 只收布尔值。省略才使用默认值。文本、数组、布尔值不能代替数值，显式 `null` 报 `Type`。
均匀分布要求两端有限且 `min < max`。正态分布要求均值有限、标准差有限且为正。自由度须有限且为正。非法分布参数与 `NaN` 报 `Domain`。

`lower_tail=true` 使用 P(X ≤ x)，`false` 使用 P(X > x)。`p` 函数返回所选尾部概率，`q` 函数接收同一尾部的概率，范围为 [0,1]。
先验证分布参数，再处理端点和零项抽样。

| 输入 | 下尾 | 上尾 |
| --- | --- | --- |
| `x` 依次为 `-Inf`、`Inf` | 累计概率依次为 0、1 | 累计概率依次为 1、0 |
| 均匀分位数的概率依次为 0、1 | `min`、`max` | `max`、`min` |
| 正态或中心 t 分位数的概率依次为 0、1 | `-Inf`、`Inf` | `Inf`、`-Inf` |

三种密度在正负无穷处都返回 0。标准正态和中心 t 的 0.5 分位数都应精确为浮点零。

## 算法和依赖选型

**建议复用特殊函数和随机数生成器，在 HelixExpr 里组合分布。** 项目最低版本 Rust 1.97.1 上，调用 `f64::erfc` 和 `f64::ln_gamma` 仍报 E0658。现有依赖也没有所需的分位数实现。从零实现还要自行维护不完全 Beta 函数、求逆和收敛判定。

| 工作 | 建议分工 |
| --- | --- |
| 均匀分布 | 自行实现区间检查、密度、两尾概率和插值，处理两个端点都有限而宽度溢出的情形 |
| 正态分布 | 复用 StatOxide 的 [`so-special` 正态函数](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/erf.rs#L198-L226)。用 `norm_ppf` 和 `norm_isf` 分别求两尾分位数，自己处理均值和标准差 |
| 中心 t 分布 | 复用 [`student_t_cdf`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/noncentral.rs#L635-L663)、`lbeta` 和[两种逆不完全 Beta 函数](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L577-L627)。自己实现密度、分位数和极端参数分支 |
| 抽样和求值 | `rand_xoshiro` 只生成整数。种子映射、开区间转换、每项消耗、参数检查、诊断和工作量都由 HelixExpr 规定 |

### 两种接入 StatOxide 的方式

按 0.8.1 发布包比较。[`so-dist` 的清单](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/Cargo.toml)直接依赖自动微分和线性代数，关闭默认特性后仍间接引入 Rayon。
它的 [`StudentT`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L1056-L1083) 对自由度 1、2、4 有专门公式，重复使用同一自由度时可以只构造一次。
[`so-special` 的清单](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/Cargo.toml)只依赖 `libm`。它没有直接的中心 t 分位数接口，组合方式影响精度。

五组[数值对照](#怎样复核选型结果)共 10,142 项。表中记录通过数，原生和两个 WASM 目标各跑一次。第一行使用现成的分布接口，第三、四行在库外处理极端参数。第二行和第四行的差异来自本地公式，使用的是同一个版本的 `so-special`。

| 试验实现 | 基础 5,554 项 | 回归 2,000 项 | 大自由度 1,344 项 | 密度和上尾 1,140 项 | 中位数附近 104 项 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `so-dist` 直接调用 | 5,552 | 2,000 | 1,339 | 1,129 | 99 |
| `so-special` 只用下尾逆 Beta，按概率选公式 | 5,505 | 2,000 | 883 | 1,113 | 38 |
| `so-dist` 加极端参数处理 | 5,554 | 2,000 | 1,344 | 1,140 | 99 |
| `so-special` 分开求两尾，加极端参数处理 | 5,554 | 2,000 | 1,344 | 1,140 | 104 |

**同一个分位数在三种目标上可能算出不同的值。** 例如 `dist:qt(0.4999999999999999,1e-16,lower_tail=false)` 的[高精度参考值](#容易误判的边界)约为 `4.551439015188661e-8`。在 Rust 中单独调用 `StudentT::new(1e-16).unwrap().isf(0.4999999999999999)`，确认三个目标读到的两个实参都逐位相同，仍能复现下表第一行的差异。

| 上尾分位数 | Linux 原生 | `wasm32-wasip1` | `wasm32-unknown-unknown` |
| --- | ---: | ---: | ---: |
| `so-dist` | `7.42963843e13` | `0.0774320952` | `2.36677207e22` |
| `so-special` 加分布公式 | `4.55143902e-8` | `4.55143902e-8` | `4.55143902e-8` |

StatOxide 的[开区间生成方法](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-core/src/rng.rs#L262-L277)与本计划的 52 位中点法相同。
但 [`Uniform`](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L3393-L3499) 拒绝 `[-1e308,1e308]`，抽样使用允许 0 的 `next_f64()`。
它的[正态抽样](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-core/src/rng.rs#L369-L386)和 t 抽样用到的 [Gamma 抽样](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L50-L75)都有拒绝重抽，单项消耗不固定。建议统一使用第五步的分位数变换。

### 和其他候选的取舍

| 候选 | 实测结果及取舍 |
| --- | --- |
| [`epistat-stats 0.3.0`](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/t.rs#L152-L222) | 原先的首选，有直接上尾接口，基础和回归对照全过，下表中 WASI 增量最小。但 `qt(0.975,1e308)` 在本机超过 5 秒被终止，`df=1e19` 时 `x=9` 的上尾约为 0.414，参考值约为 `1.13e-19`。[连分式上限](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/beta.rs#L85-L94)随参数增大，调用方不能中断。改用正态极限后通过大自由度对照，极小自由度仍有误差 |
| [`scioxide-random 0.1.0`](https://github.com/kakune/scioxide/blob/a023b9d0bac667a6179ddbff2bf2d552f9d0a670/crates/scioxide-random/src/distribution/mod.rs#L72-L115) | 基础、回归和大自由度对照均过，内含所需生成器。`LawOptions` 可限制一次计算的工作量，若必须直接控制库内迭代，优先复核此方案。WASI 增量最大，且 `df=0.001` 时把最大有限数处的上尾算成了零 |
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

包数按 `cargo tree -e normal` 与关闭默认特性的 HelixExpr 取包名和版本的差集。前三行计入 `rand_xoshiro`，第四行使用自带生成器。若 `so-dist` 改用 `so-core` 的 `SoRng`，新增 27 个包，种子对应的序列也会变化。

WASI 用临时复制的[演示程序](../../examples/playground.rs)强制链接标量计算，减去基线 2,226,808 字节。未计入正式注册、抽样和诊断，也没有测量 HelixLang 画廊。
计时用 Ryzen 9 7945HX、Rust 1.100.1、Linux 原生 `release`，预热后每组取 13 轮中位数，再取 5 组的中位数。含建表，不含脚本解析。
t 抽样固定自由度 4，每项按标量调用。提前构造一次 `StudentT` 后，`so-dist` 约 0.23 毫秒，SciOxide 约 15.55 毫秒。其他自由度要另测。

**取舍。** 首批主要用途是 QQ 图和每组一次的回归临界值。`so-special` 加生成器只多出 `so-special`、`libm`、`rand_xoshiro`、`rand_core` 四个包，能保留对两尾计算的控制。代价是要维护下文的 t 分布公式。
若以后大量抽取固定自由度的 t 样本成为主要开销，可在解决中位数附近的反例后再评估 `so-dist`。首批只选一套实现。
上表所列数值包和生成器均声明 MIT 或 Apache-2.0。若选 SciOxide，还要核对其第三方声明。

## 实施顺序

下面六步合起来交付姊妹项目所称的 P0。每步先写能独立失败的用例，再改实现。同一入口分别跑普通程序和 `optimized()`，核对类型、值、可见绑定、回调顺序、首错和[工作量](../spec/diagnostics.md#工作量和容量)。

### 第一步　让内置函数接收多个命名选项

`dist:qnorm(0.5,mean=2)` 应得 2.0，`dist:qnorm(0.5,sd=2)` 应得 0.0。两次调用的值都是 `0.5` 和 `2`，必须保留第二个值对应的选项名。

| 路径 | 0.2.2 的限制 | 拟改法 |
| --- | --- | --- |
| [签名登记](../../src/builtin/mod.rs) | `builtins!` 只允许一个选项 | 按声明顺序登记选项名，位置数量独立。沿用 `builtin_arity` 和 `builtin_named_arguments` |
| [直接调用](../../src/parser.rs) | `check_registered` 核对名称后只把实参节点交给内置调用 | 保留每个显式选项在签名中的下标。[执行计划](../../src/plan.rs)保留源码顺序，[求值](../../src/eval.rs)完成后再按下标取值 |
| [函数值](../../src/program.rs) | `function_ref` 为省略或提供唯一选项生成两个调用，`Parameters::Builtin` 只能记一个名字 | 保存完整选项表。让[函数调用](../../src/function.rs)把已求出的选项交给同一套取值逻辑，避免按所有选项组合生成调用 |
| [高阶回调](../../src/higher_order.rs) | 本地一元回调可以直接运行函数体 | 检查省略全部选项的路径和从容器取出的函数。显式传过选项后再用作回调，仍取默认值 |

保留[语法树](../../src/ast.rs)的 `NamedArgument`、`FunctionRef` 和管道分支。宿主继续接收[按书写顺序排列的选项列表](../host/functions.md#宿主的命名参数)，用户函数继续按声明顺序求缺省表达式。内置函数在自己的参数检查中处理缺省值，不能把省略编码为 `Value::Null`。

先用内部测试区分未传、只传末项、倒序和显式空值，复跑[现有选项测试](../../tests/functions/options.rs)中的 `range`、`window`、`slice`、`str:substr`、`str:truncate`、`str:regex_extract`。
第三步用 `dist:qunif` 检查三个选项的全部八种传入组合。同组的选项值都写成字面量时，换序应得到相同结果。第四步再跑下面的正态例子。

```text
dist:qnorm as @q;
[dist:qnorm(0.5,sd=2 as @s,mean=@s+8),
 0.5 | dist:qnorm(mean=10,sd=2),
 2 | @q(0.5,sd=_,mean=10),
 first([@q])(0.5,mean=10),
 map([0.5],@q)]
```

预期 `[10.0,10.0,10.0,10.0,[0.0]]`。第一项先绑定 `@s`，随后才用它求均值。再用记录调用顺序的宿主回调检查每项只求一次，前项表达式失败后不执行后项。
让[静态库](../host/libraries.md#加载静态依赖)返回 `dist:qnorm`，入口执行 `import("normal") as @q; @q(0.5,sd=2)`，预期 0.0。Rust 侧检查 `Function` 和 `Closure` 的 `option_names()`、`call_with_options` 及详细诊断。

### 第二步　确认数值实现和工作量上限

先用[边界反例](#容易误判的边界)检验候选方案。以下是 `so-special` 试验中有效的计算方法，阈值仍需检查相邻浮点数和误差界。常规测试保存独立参考值，构建和运行均不依赖 R、`ref/` 或 HelixLang。

1. 正态和中心 t 直接求所选尾部，标准分布可利用对称性。R 中 `1-pnorm(9)` 在双精度下为 0，`1-1e-20` 为 1。上尾传入的小概率必须原样进入求逆过程。
2. 令 `ν = df`、`a = ν/2`。中心 t 的对数密度为 `-ln(ν)/2 - ln B(a,1/2) - (ν+1) ln(1+x²/ν)/2`。最后一项用 `ln_1p`，若比值已溢出，用 `2 ln|x| - ln(ν)` 求对数。普通下尾用 `student_t_cdf(x,ν)`，上尾用 `student_t_cdf(-x,ν)`。
3. 除去端点和中位数，取较小的尾部概率 `u = min(p,1-p)`。先求 `w = betainccinv(1/2,a,2u)`。若 `w ≤ 1/2`，分位数绝对值是 `sqrt(νw/(1-w))`。否则直接求 `z = betaincinv(a,1/2,2u)`，用 `sqrt(ν(1-z)/z)`。这样可保留接近 0 的一侧。最后按尾部和 `p` 在中位数哪一侧决定正负。
4. 即使分位数有限，`z` 也可能下溢。试验在 `z < 1e-285` 时改用[不完全 Beta 的首项](https://github.com/tkragholm/epistat/blob/c6c6d67058801461e021684ff59a59ac3be20409/crates/epistat-stats/src/dist/t.rs#L91-L108)，求 `ln|x| ≈ ln(ν)/2 - (ln(2u) + L)/ν`，其中 `L = ln(a B(a,1/2))`。在 `|x| > 1e20` 时用同一关系回算小尾部。对 `ν < 1e-4`，用[级数](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-dist/src/continuous.rs#L590-L605)的前三项 `L/ν ≈ ln(2) - π²ν/24 + ζ(3)ν²/4`，避免两个接近的数相减后再除以极小的自由度。
5. 试验在 `ν ≥ 1e17` 时使用标准正态极限。在 `ν < 1e-20` 时单独检查有限 `x` 的两尾是否均舍入为 0.5、非中位分位数是否均超出双精度范围。密度用 `sqrt(ν)/2 × (sqrt(ν)/hypot(sqrt(ν),x))` 近似。实施前须说明这些近似适用的范围，保留正自由度的公开约定。

**计费仍待解决。** `so-special` 的[反解](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L519-L575)最多迭代 100 次，内部[连分式](https://github.com/EthanNOV56/StatOxide/blob/1823255bfe518a14c573d4654773d64b25f56798/crates/so-special/src/beta.rs#L272-L324)最多迭代 9,999 次。一次分位数可能求逆两次。库返回浮点数，调用方不能在中途扣费，也拿不到收敛状态。
先验证最坏输入的成本和同尾回算，检查每次调用及整批抽样能否预扣合理的费用。若无法控制单次开销或辨认未收敛，回到选型步骤。进程超时只用于隔离试验。计算未收敛、数学结果超出浮点范围、求值额度耗尽须分别处理。

### 第三步　注册 dist 函数并实现均匀分布

在 [Cargo.toml](../../Cargo.toml) 中按评审结果设置特性。同步修改 `Resolved::lookup` 和 `named_callee`，让直接调用、管道、函数值和 `embed::Source` 按同一规则选函数。分布计算放在 `src/builtin/`，普通 `parse` 无需注册标准环境。

| 写法 | 开启 `probability` | 关闭 `probability` |
| --- | --- | --- |
| `dist:qunif(0.25,min=2,max=6)` | 返回 3.0，宿主不能覆盖，`references()` 不列作宿主调用 | 无宿主注册时检查报 `UnknownName`，有注册时按宿主签名调用 |
| `qunif(0.25)`、`std:qunif(0.25)` | 均无内置别名 | 同左 |
| `[["qunif",x=>@x]] as @dist; @dist:qunif(0.25)` | 读取字段，返回 0.25 | 同左 |

先实现 `dist:dunif`、`dist:punif`、`dist:qunif`，抽样在第五步统一实现。`dist:qunif(0.25,lower_tail=false,max=6,min=2)` 应得 5.0。再测 `min=-1e308,max=1e308`，中位数应为 0.0，在 0 处的累计概率应为 0.5。直接相减求宽度会得到 `Inf`，需要避免中间值溢出。

### 第四步　实现正态和中心 t 分布

先实现 `dist:qnorm` 和 `dist:qt`，通过实际回调和分组临界值用例，再补 `dist:dnorm`、`dist:pnorm`、`dist:dt`、`dist:pt`。共用分布参数校验和尾部选择。

- `builtin_arity("dist:qnorm")` 应为 `Some(1..=1)`，选项顺序为 `mean`、`sd`、`lower_tail`。比较 `dist:qnorm(0.975,mean=10,sd=2)` 和 `dist:qnorm(0.025,lower_tail=false,sd=2,mean=10)`。
- 比较 `dist:qt(0.975,4)`、`0.975 | dist:qt(4)` 和 `4 | dist:qt(0.975,_)`。`map([0.5],p=>dist:qt(@p,4))` 得 `[0.0]`。直接传 `dist:qt` 缺一个位置参数，即使输入数组为空也要报告错误。

### 第五步　实现可重放的抽样

`dist:runif`、`dist:rnorm`、`dist:rt` 都以 `n, seed` 开头。复用[整数值检查](../../src/value.rs) `exact_index`。数量非负，种子保留有符号 64 位整数的全部位数。`42` 和 `42.0` 相同，`9007199254740992` 和 `9007199254740993` 必须分别进入生成器。

每次调用只使用本次实参，不读取时钟或全局状态。建议采用以下重放约定。

1. 把 `i64` 种子按原位模式转为 `u64`。用 [`rand_xoshiro 0.8.2` 的 `Xoshiro256StarStar::seed_from_u64`](https://github.com/rust-random/rngs/blob/aeaa3f312f915fdf72f0d43af6a84197b079bf81/rand_xoshiro/src/xoshiro256starstar.rs#L137-L142) 通过 SplitMix64 初始化 `xoshiro256**`。
2. 每项调用一次 `next_u64()`，取高 52 位为 `k`，令 `u = (k + 0.5) / 2^52`。最小值为 `2^-53`，最大值为 `1 - 2^-53`，两端都可精确表示。均匀分布按区间插值，舍入后也不越界。其余两种分布取各自的下尾分位数。
3. 同一种子在三种分布中产生相同的一串 `u`。这适合比较同一概率位置，不适合把两组结果当作独立样本。需要分开抽样时应换种子。无须与 R 的随机序列相同。将来若改变同一种子的输出，说明受影响的函数和复算旧样本所需的版本。

种子 42 的试验向量如下。整数和默认均匀数逐位核对，后两列为近似值。

| 次序 | 原始整数（十六进制） | 默认均匀数 | 标准正态 | 自由度 4 的 t |
| ---: | --- | ---: | ---: | ---: |
| 1 | `15780b2e0c2ec716` | 0.08386297105988227 | −1.3795477253060313 | −1.6826838548562848 |
| 2 | `6104d9866d113a7e` | 0.3789802506626686 | −0.3081601135037895 | −0.3299981297005161 |
| 3 | `ae17533239e499a1` | 0.6800434110281394 | 0.4678201943365251 | 0.5053095646559251 |

```text
dist:rnorm(8,42) as @a;
dist:runif(3,7);
[count(@a),@a==dist:rnorm(8,42),@a==take(dist:rnorm(12,42),8)]
```

预期 `[8,true,true]`。三种分布都要检查增加数量只延长序列。复用一次绑定依次送入种子 42、43、42，检查第一组等于第三组，第二组使用新种子。跨行反复调用 `dist:rnorm(1,42)` 每次都返回同一项。

1. 先校验参数，检查数量转换、容量和剩余额度，再分配。每个输出位置至少计一个构造单位，迭代或重试有明确上限。超限报 `Limit`，原因记为 `Work`，不交付部分数组。`count` 和 `first` 都要承担整组样本的工作量。
2. 初版建议让三个抽样函数跳过[常量折叠](../../src/plan.rs)，防止为未选分支预先分配数组。标量调用若折叠，仍须回放费用，额度不足时保留原始首错和位置。
3. 用 `WorkBudget::charged()` 测单次扣费 `c`。同一份[共享额度](../host/README.md#跨程序共享工作量)下连续运行两次，`2*c` 刚好成功，`2*c-1` 第二次失败。换足额预算重试，样本与首次逐项相同。另查 `if(false,dist:runif(9223372036854775807,42),1)` 返回 1。
4. 为 0、1、−1、42、43、上述相邻大整数和有符号 64 位两端保存短序列。原生与 WASI 的试验中，九个种子的前八项以及种子 42 的 10,000 项，原始整数和默认均匀数逐位相等。同一目标重复运行逐项相等。跨目标涉及超越函数时，有限样本按 `abs(a-b) <= 1e-10 * max(1,abs(a),abs(b))` 检查。
5. 用种子 42 分别取 10,000 项。标准均匀样本落在 [0.25,0.75]、标准正态和自由度 4 的 t 样本落在 [−1,1] 的比例应接近 0.5、0.68268949、0.62609903。试验中分别落入 4,964、6,836、6,273 项。比例绝对偏差超过 0.02 时保留失败样本并排查。固定序列和分布比例分别检查。

### 第六步　更新发行配置和手册

- [函数索引](../functions/README.md)标注特性条件，新增 `docs/functions/probability.md` 说明参数、精度和种子重放。[手册核对](../../src/handbook.rs)与[逐函数调用测试](../../tests/functions/dispatch.rs)同时覆盖开启和关闭两种构建。以当前索引计，启用后共 143 项，`std:` 可省略前缀的仍为 76 项，更新[站点断言](../../site/test.mjs)。
- [函数规范](../spec/functions.md)补名字归属，[资源限制](../spec/diagnostics.md#工作量和容量)补扣费规则。按[核验规则](../maintenance/conformance.md#维护核验用例)更新共同语义的[用例](../spec/cases.md#14-命名选项)。依赖特性的输入另放 `tests/functions/probability.rs`，在 `main.rs` 登记，关闭特性时也保留名字查找测试。
- README、[宿主接入](../host/README.md)、Rustdoc 和变更日志说明构建选择。给 hxe 的 `-E` 和文件入口各跑一遍相同的公共表达式。只开 `cli` 时，[命令行手册测试](../../cli/tests/handbook.rs)须区分需要 `probability` 的示例和通用示例。
- [站点构建](../../tools/pages.py)为原生和 WASI 演示同时选入 `probability`，核对示例、链接和诊断。保留[无默认特性回归](../../tools/regressions.py)，另跑开启概率模块的 WASI 测试。
- 完成[独立验收](#独立验收)后，把长期规则和验证依据并入手册，按[章节维护约定](../maintenance/handbook.md#新增或移动章节)更新链接与书签，移除本计划。

## 数值对照

以下参考值用 R 4.4.2 的 `stats` 复算。普通有限读数要求绝对误差不超过 `1e-10`。标为相对误差的行要求 `abs(实际值 / 参考值 - 1) <= 1e-10`，防止小概率被算成零仍通过测试。

| 表达式 | 参考值 | 误差 |
| --- | ---: | --- |
| `dist:dnorm(0)` | 0.3989422804014327 | 绝对 |
| `dist:pnorm(9,lower_tail=false)` | 1.1285884059538408e-19 | 相对 |
| `dist:qnorm(0.975)` | 1.9599639845400536 | 绝对 |
| `dist:qnorm(0.975,mean=10,sd=2)` | 13.919927969080106 | 绝对 |
| `dist:qnorm(1e-20,lower_tail=false)` | 9.262340089798405 | 绝对 |
| `dist:pt(2,4)` | 0.9419417382415922 | 绝对 |
| `dist:pt(40,4,lower_tail=false)` | 1.1670081613006347e-6 | 相对 |
| `dist:qt(0.975,4)` | 2.7764451051977934 | 绝对 |
| `dist:qt(0.975,8)` | 2.3060041352041658 | 绝对 |
| `dist:qt(0.975,2.5)` | 3.574654842003692 | 绝对 |
| `dist:qt(1e-20,4,lower_tail=false)` | 131607.40128258528 | 相对 |

最后一行再用 `dist:pt` 按上尾回算 `1e-20`，检查相对误差。三种分布都用递增概率检查下尾分位数单调不减、上尾单调不增，分别在同一尾部回算中间概率和小概率。端点、无穷和精确中位数单独断言。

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

2026 年 12 月 29 日在仓库外的临时 Cargo 项目中锁定上述版本，关闭 HelixExpr 的默认特性。两种 StatOxide 方案都在 Rust 1.97.1 上检查编译。用 Rust 1.100.1 构建原生、`wasm32-wasip1` 和 `wasm32-unknown-unknown`，后两种由 Node 24.22.2 实际运行。后一种模块不导入宿主函数。三种目标的[通过数](#两种接入-statoxide-的方式)一致。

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

### 容易误判的边界

仅靠 R 或同一实现的回算可能漏错。R 4.4.2 的 `qt(1e-20,0.1,lower.tail=FALSE)` 得到 `Inf`，实际分位数有限。
下表省略 `dist:`，上尾均指 `lower_tail=false`。`M` 为最大有限双精度数。每行都要保留为独立用例。

| 输入 | 参考结果 | 试验中发现的问题 |
| --- | --- | --- |
| `qt(1e-20,0.1)` 上尾，再以该结果求 `pt` 上尾 | 分位数约 `1.60442570566653e196`，回算约 `1e-20` | `so-dist` 的分位数正确，回算却得 0。直接计算分位数的平方会溢出 |
| `dt(1e155,0.001)` | 约 `3.484730149196818e-159` | 最初的本地密度公式先算 `x²`，得到错误的零 |
| `pt(M,0.001)` 上尾和 `qt(0.975,0.001)` 下尾 | 上尾约 `0.24485807859019467`，分位数约 `1.69e1299`，超出双精度范围 | `so-dist` 和 SciOxide 的上尾都得零。SciOxide 求分位数时明确报溢出 |
| `dt(0,1e-310)` 和 `qt(0.975,1e-310)` 下尾 | 密度约 `5e-156`，分位数超出双精度范围 | `so-dist` 的密度为 `NaN`，`epistat-stats` 的分位数约为 `3.11e-61` |
| `pt(1e-8,1e308)` 下尾 | 约 `0.5000000039894228` | `so-dist` 得 0.5，计算 `x²/(ν+x²)` 时丢失有效位 |

对正的 `x`，上尾为 `I_z(ν/2,1/2)/2`，其中 `z = ν/(ν+x²)`，`I` 是正则化不完全 Beta 函数。用 mpmath 1.3.0 先把双精度输入转为高精度数，保留脚本实际传入的值。基础对照中，小自由度的极小尾概率用 90 位十进制精度求逆，`df=1e308` 时靠近 0 的累计概率用 370 位精度核对。

下面的 Python 代码在 `ln(x)` 上二分，可独立复算上表第一项和[中位数附近的反例](#两种接入-statoxide-的方式)。两项应分别得 `1.60442570566653e196`、`4.551439015188661e-8`。

```python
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
```

## 诊断用例

以下输入假定已启用 `probability`。按[失败阶段](../spec/diagnostics.md#失败阶段)断言首次错误和原始 UTF-8 字节范围。`ast::parse` 只查写法，执行前的调用检查仍覆盖未选分支。补带中文前缀的变体，验证位置按字节平移。

| 输入 | 预期 |
| --- | --- |
| `dist:qnorm(0.5,sd=1,sd=2)` | 语法阶段 `Duplicate`，第二个 `sd`，`20..22` |
| `if(false,dist:rnorm(3),1)` | 调用检查 `Arity`，`dist:rnorm`，`9..19` |
| `if(false,dist:qnorm(0.5,s=1),1)` | 调用检查 `UnknownName`，`s`，`24..25` |
| `map([],dist:qt)` | 调用检查 `Arity`，`map`，`0..3` |
| `if(false,dist:qnorm(-1),1)` | 得整数 1，未选分支不做值检查 |
| `map([0.5,-1,0.9],dist:qnorm)` | 求值 `Domain`，`dist:qnorm`，`17..27`，详细诊断含 `map` 下标 1 |
| `dist:pnorm(null)`、`dist:qnorm([0.5])`、`dist:qnorm(0.5,mean=null)`、`dist:qt(0.5,"4")`、`dist:pt(0,4,lower_tail=1)` | 求值 `Type` |
| `dist:dnorm(NaN)`、`dist:qunif(1.1)`、`dist:qt(0,0)`、`dist:punif(3,min=6,max=2)`、`dist:rnorm(0,42,sd=0)` | 求值 `Domain` |
| `dist:runif(0,0)`、`dist:rnorm(1,42)` | 空数组、含一个浮点数的数组 |
| `dist:rt(-1,42,4)`、`dist:runif(1.5,0)`、`dist:rnorm(2,0.5)` | 求值 `Domain` |
| `dist:rnorm(1,1e30)` | 求值 `Overflow`，种子超出有符号 64 位范围 |
| `dist:runif(9223372036854775807,42)` | 默认额度下在 `dist:runif` 报 `Limit`，32 位目标也不能截断数量 |

## 独立验收

下面的程序在 HelixExpr 内构造概率位置，不加载绘图库。默认 1,000,000 单位内应得到 `[4000,-3.6622599308877004,3.6622599308876151]`。计数精确相等，端点按绝对误差核对。记录普通程序和优化程序各自的实际扣费。

```text
map(range(0,4000),i=>(@i+0.5)/4000) as @ps;
map(@ps,dist:qnorm) as @qs;
[count(@qs),first(@qs),last(@qs)]
```

隔离试验用 [`parse_with_functions`](../host/functions.md#宿主调用) 临时注册 `dist:qnorm`，普通和优化程序均调用 4,000 次，扣费 52,016 单位。该读数只涵盖当前求值器和宿主回调，不含数值库内部工作，也没有加载绘图库。正式内置函数接入后重新测量。

实施后在[常规检查](../maintenance/README.md#复核命令)之外核对下列组合。用 `cargo tree -e normal` 配同一组特性核对运行依赖。构建矩阵和演示构建分别落实在 [Build](../../.github/workflows/build.yml) 和 [Playground](../../.github/workflows/pages.yml)。

| 命令 | 通过条件 |
| --- | --- |
| `cargo test --locked --no-default-features` | 不含 CLI 和概率专用依赖。`dist:qnorm(0.5)` 默认报 `UnknownName`，`0..10`。同名宿主可注册 |
| `cargo test --locked --no-default-features --features probability` | 纯库通过十二个签名、计算、诊断、导入和额度测试，不引入 CLI 依赖 |
| `cargo test --locked --no-default-features --features cli` | hxe 能独立运行，未启用的概率函数不出现在内置表中 |
| `cargo test --workspace --locked` | 默认库、hxe 与手册一致，普通解析、注册表解析和嵌入入口读到同一批函数 |
| `python3 tools/pages.py` 和 `python3 tools/regressions.py` | 对照原生和 WASI 演示，实际执行抽样、数值和超限重试用例，保留无特性的回归 |
| `cargo build --locked --lib --target wasm32-unknown-unknown --no-default-features --features probability` | 编译纯库。画廊中的实际执行另由 HelixLang 验证 |

**交给 HelixLang 复测。** 提供特性选择、签名、短样本和实际扣费。HelixLang 在根包依赖上显式选入 `probability`，使无 CLI 的宿主也能静态加载引用分布函数的 `plot.hxs`。
由绘图项目复测 4,000 点 QQ 图、不同样本量的回归区间和两幅图共享 1,000 项样本的结果。原有 `normal_quantile` 对 `0 < p < 1` 的限制和绘图诊断仍由绘图库处理。HelixExpr 的构建、测试和发布检查都可以独立完成。
