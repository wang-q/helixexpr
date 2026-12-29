# 概率分布与可复现抽样实施计划

[设计原则](README.md) · [待决事项](#评审时要决定什么) · [首批签名](#首批签名) · [实施顺序](#实施顺序) · [数值对照](#数值对照) · [诊断用例](#诊断用例) · [独立验收](#独立验收)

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
| 算法与依赖 | 先比较精度、最坏工作量、WASM 支持和体积，再定数值算法与种子映射 | 这份计划不指定新依赖。需要引入包时，先说明现有方案的限制、用途和特性范围，另行确认 |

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

### 第二步　选择数值算法和抽样方法

先用[数值对照](#数值对照)筛选候选实现，再比较同一构建配置下的运行时间、最坏迭代次数、传递依赖和 WASM 产物大小。记录算法来源、许可和适用范围。常规测试使用独立参考值，构建和运行均不依赖 R、`ref/` 或 HelixLang。

- 正态先验证能否直接求很小的上尾概率和相应分位数。R 中 `1-pnorm(9)` 在双精度下为 0，`1-1e-20` 为 1，这两次减法都会丢失所需精度。
- 中心 t 先测 `dist:qt` 的整数和小数自由度，再用同一尾部的 `dist:pt` 回算。对接近 0 的自由度、极小概率和极大自由度分别检查精度与终止条件。保留迭代上限，区分数值未收敛、数学结果超出范围和工作量耗尽。
- 抽样先试每项取一个开区间均匀数，再用相应分位数变换。与其他候选比较 `rnorm`、`rt` 的速度和尾部精度。若算法含拒绝重抽，需证明某一项在不同平台多重试一次不会改变后续所有样本。

选定前给出可复算的候选结果，包括原始整数序列、三种分布的短样本和超限时的行为。若某项达不到指标，保留失败输入，先处理原因再确定算法。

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

每次调用只使用本次实参，不读取时钟或全局状态。默认均匀样本逐项满足 `0 < x < 1`。指定区间时，舍入后也不越界。无须与 R 的随机序列相同。
记录生成器版本、种子到初始状态的映射、整数到开区间均匀数的转换和各分布的取样方法。将来若改变同一种子的输出，注明受影响的函数及复算旧样本所需的版本。

```text
dist:rnorm(8,42) as @a;
dist:runif(3,7);
[count(@a),@a==dist:rnorm(8,42),@a==take(dist:rnorm(12,42),8)]
```

预期 `[8,true,true]`。三种分布都要检查增加数量只延长序列。复用一次绑定依次送入种子 42、43、42，检查第一组等于第三组，第二组使用新种子。跨行反复调用 `dist:rnorm(1,42)` 每次都返回同一项。

1. 先校验参数，检查数量转换、容量和剩余额度，再分配。每个输出位置至少计一个构造单位，迭代或重试有明确上限。超限报 `Limit`，原因记为 `Work`，不交付部分数组。`count` 和 `first` 都要承担整组样本的工作量。
2. 初版建议让三个抽样函数跳过[常量折叠](../../src/plan.rs)，防止为未选分支预先分配数组。标量调用若折叠，仍须回放费用，额度不足时保留原始首错和位置。
3. 用 `WorkBudget::charged()` 测单次扣费 `c`。同一份[共享额度](../host/README.md#跨程序共享工作量)下连续运行两次，`2*c` 刚好成功，`2*c-1` 第二次失败。换足额预算重试，样本与首次逐项相同。另查 `if(false,dist:runif(9223372036854775807,42),1)` 返回 1。
4. 为 0、负数、42、相邻的大整数及有符号 64 位边界保存短序列。原生与 WASI 比较原始整数和默认均匀数的位模式。同一目标重复运行逐项相等。跨目标涉及超越函数时，有限样本按 `abs(a-b) <= 1e-10 * max(1,abs(a),abs(b))` 检查。
5. 用种子 42 分别取 10,000 项。标准均匀样本落在 [0.25,0.75]、标准正态和自由度 4 的 t 样本落在 [−1,1] 的比例应接近 0.5、0.68268949、0.62609903。绝对偏差超过 0.02 时保留失败样本并排查。固定序列和分布比例分别检查。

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

复算时将下面的代码保存为 `check.R`，运行 `Rscript --vanilla check.R`。前十一项按表格顺序排列，最后两项对应 4,000 个 QQ 点的首尾位置。接口取舍可对照 R 自带的 `Uniform`、`Normal`、`TDist`、`ppoints` 和 `Random` 帮助页。

```r
options(digits=17)
c(dnorm(0), pnorm(9,lower.tail=FALSE), qnorm(0.975),
  qnorm(0.975,mean=10,sd=2), qnorm(1e-20,lower.tail=FALSE),
  pt(2,4), pt(40,4,lower.tail=FALSE), qt(0.975,c(4,8,2.5)),
  qt(1e-20,4,lower.tail=FALSE), qnorm(ppoints(4000))[c(1,4000)])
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
