# TVA 迁移来源与复核

[维护与验证](../README.md) · [脚本迁移指南](../../migration/README.md) · [按原函数名查阅](#按原函数名查阅) · [文档来源与章节对照](#文档来源与章节对照)

本轮迁移以 TVA `5cd509f` 的 `expr`、`extend`、`mutate` 及相关测试为基线。
原版与 HelixExpr `f7c8394` 的差异按当时的实际行为记录。后续修复不回填到旧输出中。

| 要找什么 | 从哪里查 |
| --- | --- |
| 某项差异的编号和确认进度 | [277 项审核清单](differences.md)，按编号查找，方框只记录维护者确认进度 |
| 两个版本在哪些输入上不同 | [联测样本](results.md)，按库测试编号、命令参数和原书行号查询 |
| 差异条目里的“迁 4”指什么 | 查[32 项已确认的决定](decisions.md#已确认)中的第 4 项，再查[对应规范章节](../conformance.md#逐章审核) |
| 审核后修改了什么 | [首轮审核](review.md)和[规范核验](../conformance.md)记录各次修改的依据和复测结果 |
| 原实现、测试和基准移到了哪里 | [命令行实现和联测](cli.md)、[原测试与公共接口](tests.md#原测试与公共接口的对应关系)、[性能复测](tests.md#性能复测) |

## 从 TVA 迁出脚本能力

| 原有内容 | 长期归属 |
| --- | --- |
| TVA 的表达式解析器、求值器和通用函数 | HelixExpr 核心，语义差异见[迁移清单](../../migration/README.md) |
| expr 的求值、跳过空值和表达式过滤 | hxe 的 eval、skip-null、filter 模式 |
| extend、mutate 及 expr 中的同名模式 | hxe 的 extend、mutate 模式 |
| 语言文档、演示和测试 | HelixExpr 仓库，语言行为由库测试，进程和文件行为由 CLI 测试 |
| 原生 filter、select 等命令 | 继续由 TVA 维护 |

先用原有脚本和测试验证 hxe，再在 TVA 中安排旧入口的迁移和移除。对有意改变的行为记录原因和改写方法。旧入口的移除时间另行决定。长期保留转发命令会让 TVA 同时承担参数兼容、帮助同步和 hxe 版本匹配，因此目标架构不要求 tva 调用 hxe 或链接 HelixExpr。

HelixExpr 继承通用语言能力和函数，用 Chumsky 替换 Pest，重写名称绑定、求值和常量折叠。
原有测试、文档和演示随之迁移，确保独立检出也能构建验证。宿主的目标依赖和职责见[项目分工](../../design/hosts.md#项目分工)。

精度问题按[回归用例](../../../tests/numeric.rs)检查，整数比较、转换和聚合须保留有效数字，绘图需要的单精度转换留在 HelixLang。
优化前后核对类型、值和错误位置。两种行为都有合理用途时，先列明同一输入在两边的结果、脚本影响和改写方法，
决定后更新规范、手册、迁移指南及回归用例。未决问题列入[待审清单](../README.md#待审清单)。

## 按原函数名查阅

基线为 tva `5cd509f` 的 `src/libs/expr/functions/mod.rs`。P4.5 从 81 个注册名开始核对。
74 个通用函数均在 HelixLang 的 `tools/check_expr_hosts.py` 中用 tva 和公共库对照。
每个名字至少覆盖一个共同输入，核对值、类型与优化前后的一致性。
其余 7 个函数由标准环境提供，普通求值入口不读取进程状态。
以上是迁移基线。当前[函数手册](../../functions/README.md)列出 86 个内置函数和 7 个标准环境函数。旧文档的去向见[章节对照](#文档来源与章节对照)。

下表合并原注册表的迁移批次和固定版本的审核编号。点击编号前往对应分组，再按编号查找。
表中“未见专属变化”只覆盖当时查过的实现和输入。

对照时的 10 个新增名字见 [M23](differences.md#原书与现版手册)。所有调用都受 [S02](differences.md#调用管道和匿名函数) 的静态检查和 [I08](differences.md#嵌入接口和错误) 的资源限制，转文本时还要留意 [E01](differences.md#输出和标准环境) 的无穷拼写。后来加入的 [`assoc` 和 `lookup`](../../spec/values.md#关联列表)也不计入原来的 81 个名字。

注册表中有五个名字的实参数量范围变化。`substr` 由恰好 3 个改为 2 至 3 个。`truncate`、`slice`、`regex_extract` 由至少 2 个改为 2 至 3 个。`range` 由至少 1 个改为 1 至 3 个。旧注册表允许传入的参数也可能在函数体内被拒绝，见 [A15](differences.md#数组和序列)。

| TVA 函数 | 归属或对照批次 | 审核项 |
| --- | --- | --- |
| `len` | 早期实现 | [T01、T20](differences.md#文本和隐式转换)。长度计量和函数值 |
| `is_empty` | 数组第一批 | [T01、T20](differences.md#文本和隐式转换)。长度计量和函数值 |
| `contains` | 数组与文本 | [T15、T19、T20](differences.md#文本和隐式转换) 的文本查找，[A17、A18、A24](differences.md#数组和序列)、[S24](differences.md#调用管道和匿名函数) 的数组查找 |
| `take`、`drop` | 数组第一批 | [T02、T11、T20](differences.md#文本和隐式转换)、[A08、A09、A11](differences.md#数组和序列) |
| `concat` | 数组第一批 | [T11、T12、T14、T20](differences.md#文本和隐式转换)。原 `++` 另见 [O02、O03](differences.md#运算符和比较) |
| `join` | 早期实现 | [T11、T12、T14、T20](differences.md#文本和隐式转换)。原 `++` 另见 [O02、O03](differences.md#运算符和比较) |
| `trim`、`upper`、`lower` | 早期实现 | [T19、T20](differences.md#文本和隐式转换) |
| `substr` | 数组与文本 | [T03 至 T06、T17](differences.md#文本和隐式转换) |
| `truncate` | 数组与文本 | [T07 至 T09、T17](differences.md#文本和隐式转换) |
| `split` | 早期实现 | [T10、T14 至 T16](differences.md#文本和隐式转换) |
| `starts_with`、`ends_with`、`replace` | 数组与文本 | [T10、T14 至 T16](differences.md#文本和隐式转换) |
| `char_len`、`wordcount` | 数组与文本 | [T01、T18](differences.md#文本和隐式转换) |
| `fmt` | 早期实现 | [F01 至 F26](differences.md#格式化) |
| `abs` | 早期实现 | [O07](differences.md#运算符和比较)、[N05](differences.md#数值函数和聚合) |
| `round`、`ceil`、`floor`、`int` | 数值与缺省值 | [N02 至 N05](differences.md#数值函数和聚合)、[M11](differences.md#原书与现版手册) |
| `min`、`max` | 早期实现 | [N05 至 N10、N15](differences.md#数值函数和聚合) |
| `sqrt` | 早期实现 | [N01、N05](differences.md#数值函数和聚合) |
| `ln`、`log10` | 数值与缺省值 | [N01、N05](differences.md#数值函数和聚合) |
| `pow` | 数值与缺省值 | [O08、O09](differences.md#运算符和比较)、[N05](differences.md#数值函数和聚合) |
| `sin`、`cos`、`tan`、`exp` | 数值与缺省值 | [N05](differences.md#数值函数和聚合)。三角函数的单位见 [N14](differences.md#数值函数和聚合) |
| `float` | 数值与缺省值 | 未见专属变化。[N05](differences.md#数值函数和聚合) 说明何时需要显式转换，[M11](differences.md#原书与现版手册) 订正失败时的结果 |
| `if` | 早期实现 | [S03、S04](differences.md#调用管道和匿名函数)、[M24、M25](differences.md#原书与现版手册)。只有内置 `if` 改成按条件选择分支求值 |
| `default` | 数值与缺省值 | [S03、S04](differences.md#调用管道和匿名函数)、[M24、M25](differences.md#原书与现版手册)。只有内置 `if` 改成按条件选择分支求值 |
| `nth`、`replace_nth` | 数组第一批 | [A03 至 A07、A11](differences.md#数组和序列) |
| `slice` | 早期实现 | [A03 至 A07、A11](differences.md#数组和序列) |
| `grouped` | 数组第一批 | [A10 至 A15](differences.md#数组和序列) |
| `range` | 早期实现 | [A10 至 A15](differences.md#数组和序列) |
| `unique` | 数组与文本 | [A16、A18、A24](differences.md#数组和序列)、[S24](differences.md#调用管道和匿名函数) |
| `sort`、`sort_by` | 早期实现 | [A19 至 A23](differences.md#数组和序列)。`sort_by` 还受下列回调规则影响 |
| `map`、`filter`、`reduce` | 早期实现 | [S11 至 S20、S25、S26](differences.md#调用管道和匿名函数)。函数作为值调用见 [S21、S22](differences.md#调用管道和匿名函数) |
| `filter_index`、`take_while`、`partition`、`flat_map` | 数组第一批 | [S11 至 S20、S25、S26](differences.md#调用管道和匿名函数)。函数作为值调用见 [S21、S22](differences.md#调用管道和匿名函数) |
| `first`、`last`、`reverse` | 早期实现 | 未见专属变化。嵌套数组结果写入终端见 [E02](differences.md#输出和标准环境) |
| `flatten`、`zip` | 数组第一批 | 未见专属变化。嵌套数组结果写入终端见 [E02](differences.md#输出和标准环境) |
| `regex_match`、`regex_extract`、`regex_replace` | 正则 | [D01 至 D04](differences.md#正则编码和日期) |
| `md5`、`sha256`、`base64`、`unbase64` | 编码与摘要 | [D05、D06](differences.md#正则编码和日期) |
| `strptime`、`strftime` | 日期时间 | [D07 至 D10](differences.md#正则编码和日期)。日期比较见 [O12](differences.md#运算符和比较) |
| `type` | 类型判断 | [L10](differences.md#字面量和名字)、[M26](differences.md#原书与现版手册)。原有类型的名字沿用 |
| `is_null`、`is_int`、`is_float`、`is_numeric`、`is_string`、`is_bool`、`is_list` | 类型判断 | 未见专属变化。[O08](differences.md#运算符和比较) 的乘方结果类型会影响判断 |
| `print`、`eprint` | 标准环境 | [E03 至 E07、E10 至 E12](differences.md#输出和标准环境)。与结果的写出顺序见 [H28](differences.md#命令行入口和文件) |
| `now`、`env`、`cwd`、`version`、`platform` | 标准环境 | [E07 至 E10](differences.md#输出和标准环境) |

### 数组第一批

当时分别用 tva CLI 和网页求值器核对了 13 个例子。按原顺序涉及 `take`、`drop`、`nth`、`replace_nth`、`is_empty`、`concat`、`flatten`、`zip`、`grouped`、`partition`、`flat_map`、`take_while` 和 `filter_index`。今天的[速查表](../../examples/quick.md#数组和排序)按用途归类。tva 的
Lambda 参数引用去掉 `@`，比较数组时按元素核对，忽略 CLI 的制表符和调试格式。
[原生测试](../../../tests/tva.rs)还核对短路、外层变量捕获、空数组和错误位置。

## 文档来源与章节对照

[入门教程](../../examples/tutorial.md)、[语言规范](../../spec/README.md)和[函数库](../../functions/README.md)中的部分内容从 TVA 提交 `5cd509f09c506d164b26a2bf8a111ca4e32d8641` 的手册改编。下表按原书 `docs/SUMMARY.md` 的主题排列。表中 `expr/` 和 `help/` 均相对于 TVA 的 `docs/`。示例使用 hxe 或网页运行。原文及本仓库的改编均为 Copyright (c) 2026 Qiang Wang，适用[仓库的 MIT 许可](../../../LICENSE)。构建手册不读取 TVA 源码或历史快照。

| TVA 的来源 | 现在查阅 | 核对或修订内容 |
| --- | --- | --- |
| `docs/expr.md` | [语言入门](../../examples/tutorial.md)、[求值过程](../../examples/totals.md#一次处理一个数组)、[在网页上重现终端命令](../../examples/troubleshooting.md#在网页上重现终端命令)、[五种输出模式](../../cli/README.md#用同一张表比较五种模式)、[多文件表头](../../cli/input.md#列顺序和行宽变化) | 快速示例、主题索引、输入和输出列对照、多文件表头。使用本仓库的三行样例 |
| `expr/literals.md` | [类型表](../../spec/values.md#值的集合)、[字段和类型转换](../../spec/values.md#输入和数值转换)、[引号](../../spec/syntax.md#文本)、[关联列表](../../spec/values.md#关联列表) | 类型表、转换、空字段、引号、q 字符串、数组、整数、浮点、布尔和 Lambda。新增关联列表用法并区分空值与 NaN |
| `expr/variables.md` | [列引用和变量](../../spec/evaluation.md) | 列名与列号、类型推断、绑定和遮蔽、参数作用域、分号、累计。换文件延续会话，内置只读名字为 `@__index`、`@__file` |
| `expr/operators.md` | [优先级表](../../spec/operators.md#分组规则)、[算术](../../spec/operators.md#算术)、[条件](../../spec/operators.md#条件选择与短路)、[管道和分组](../../spec/syntax.md#管道和绑定) | 优先级、算术、文本、比较、短路、管道及分组。拼接用 `concat`，连续加号仍是算术 |
| `expr/functions.md` | [函数索引](../../functions/README.md)、[数值](../../functions/numbers.md)、[文本](../../functions/text.md)、[正则](../../functions/regex.md)、[日期时间](../../functions/datetime.md)、[集合](../../functions/collections.md)、[高阶函数](../../functions/higher-order.md)、[标准环境](../../functions/environment.md) | 按用途查看签名和用例。订正 `int` 转换失败、`len` 字符计数、负下标、`if` 参数数量、日期和标准环境 |
| `expr/fmt.md` | [字符串格式化](../../functions/fmt.md)、[GNU Parallel](../../examples/files.md#与-gnu-parallel-一起使用) | 占位符、格式说明、列与变量、转义、GNU Parallel 和 Rust 对照。Lambda 参数也通过 `@` 引用 |
| `expr/syntax.md` | [函数调用](../../spec/functions.md)、[闭包](../../spec/functions.md#闭包)、[排错](../../examples/troubleshooting.md#输出与错误) | 三种调用、组合、Lambda、复杂管道、多步计算、注释、输出和错误。加入闭包与预绑定 |
| `expr/rosetta.md` | [Rosetta Code](../../examples/rosetta.md) | 九道题保留输入、程序和结果说明，网页直接提取这里的程序 |
| `help/expr.md` 和 `--help-expr` | [命令行](../../cli/README.md)、[参数和模式](../../cli/options.md)、[输入](../../cli/input.md)、[输出](../../cli/output.md)、[速查](../../examples/quick.md) | 输入选项、结果列名、表头、条件、选列和更新。以 hxe 帮助及实跑结果为准 |
| `docs/benchmarks.md` 第 7 节 | [历史实验](tests.md#历史实验) | 保留两个工作负载和原数据的测量范围，不推断当前版本的速度 |
