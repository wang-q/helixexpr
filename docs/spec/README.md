# HelixExpr 语言规范

[文档目录](../README.md) · [读懂一条管道](#读懂一条管道) · [规范目录](#规范目录) · [单行速查](quick.md) · [函数索引](../functions/README.md) · [如何判定一致](#如何判定一致)

HelixExpr 按顺序执行语句，再求可选的结果表达式。失败时会指出错误类别和源码范围。下例用一条管道说明值怎样传递，更多完整程序见[主题示例](../examples/README.md#按主题选示例)。

## 读懂一条管道

从三个位置中挑出比起点至少大 3 的位置，把它们到起点的距离拼成一个标签。[试算](https://wang-q.github.io/helixexpr/#label-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
  | join(", ")
```

`as @start` 给起点取名，`@start` 读取这个值。前两行以[分号](syntax.md#多步计算和注释)结束。从第三行起，每个 `|` 把左边的结果交给右边的函数。最后一条表达式返回文本 `"3, 10"`。

| 从上往下读 | 到这一步得到什么 | 写法 |
| --- | --- | --- |
| 给起点和位置数组取名 | `@positions` 保存三个位置 | [绑定与分号](evaluation.md#绑定与分号) |
| 对每个位置减去起点 | `[0,3,10]` | [匿名函数的参数](functions.md#lambda-参数) |
| 保留至少为 3 的距离 | `[3,10]` | [管道传参](functions.md#管道)与 [filter](../functions/higher-order.md#filter-和-filter_index) |
| 在相邻两项之间插入逗号和空格 | `"3, 10"` | [join](../functions/sequences.md#join) |

试着删掉最后一行再运行，就能看到筛选后的数组。将门槛改成 11，数组会变成 `[]`。接回 `join` 后，结果是空文本 `""`。
如果还要知道距离对应的编号，可以[每次只读一个位置](rows.md#表格输入)，再[处理带缺失值的 TSV 文件](../examples/positions.md)。

## 规范目录

已知函数名时，从[签名表](../functions/README.md#内置函数)直接进入对应小节。
点“试算”可以改动输入。命令示例使用 [hxe](../cli/README.md#运行第一条命令)，输出可能[省去引号或把数组分列](../cli/output.md#输出文本和各模式)。

| 章节 | 常用写法与规则 |
| --- | --- |
| [词法与文法](syntax.md) | [引号与转义](syntax.md#文本)、[分号和注释](syntax.md#多步计算和注释)、[程序文法](syntax.md#程序)、[管道分组](syntax.md#管道和绑定) |
| [值、类型与转换](values.md) | [判断类型](values.md#类型判断)、[转换数字](values.md#输入和数值转换)、[文本表示](values.md#文本表示)、[按键取值](values.md#关联列表) |
| [运算符、优先级与条件选择](operators.md) | [优先级表](operators.md#分组规则)、[算术](operators.md#算术)、[比较](operators.md#比较)、[真假](operators.md#真假)、[条件与短路](operators.md#条件选择与短路) |
| [绑定与求值](evaluation.md) | [名字的来源](evaluation.md#名字空间)、[名字的作用域](evaluation.md#引入绑定)、[复合语句](evaluation.md#复合语句)、[定长数组解构](evaluation.md#定长数组解构)、[执行顺序](evaluation.md#一次求值)、[未选分支的错误](evaluation.md#为什么没选中的分支也会报错) |
| [函数调用、管道与闭包](functions.md) | [普通调用与管道](functions.md#调用约定)、[注册函数的全名](functions.md#注册函数的全名)、[管道占位符](functions.md#管道)、[匿名函数](functions.md#lambda-参数)、[命名选项](functions.md#声明命名选项)、[捕获](functions.md#闭包)、[递归](functions.md#用匿名函数递归) |
| [程序库与静态导入](libraries.md) | [库的结果](libraries.md#库返回什么)、[别名和输入](libraries.md#名字与输入)、[加载与初始化](libraries.md#加载检查和初始化)、[跨文件错误](libraries.md#跨文件的错误位置) |
| [表格输入与会话](rows.md) | [列名和列号](rows.md#表格输入)、[字段转换](rows.md#字段什么时候变成值)、[同名列与变量](rows.md#列名和会话变量重名时)、[跨行状态](rows.md#会话)、[保存闭包](rows.md#跨行保存闭包) |
| [错误与资源限制](diagnostics.md) | [失败阶段](diagnostics.md#失败阶段)、[错误位置](diagnostics.md#位置)、[递归深度](diagnostics.md#深度)、[工作量与容量](diagnostics.md#工作量和容量) |
| [函数库](../functions/README.md) | [数值](../functions/numbers.md)、[概率分布](../functions/probability.md)、[样本统计与检验](../functions/statistics.md)、[文本与编码](../functions/text.md)、[正则](../functions/regex.md)、[日期](../functions/datetime.md)、[截取和拼接](../functions/sequences.md)、[数组操作](../functions/collections.md)、[回调](../functions/higher-order.md#实参和回调何时执行)、[模板](../functions/fmt.md#格式模板)、[环境与输出](../functions/environment.md) |
| [排查表达式和脚本问题](troubleshooting.md) | [按错误名查找](troubleshooting.md#按错误名查找)、[定位输入记录](troubleshooting.md#从报错找到输入记录)、[在网页上重现命令](troubleshooting.md#在网页上重现终端命令) |
| [核验用例附录](cases.md) | 按组查源码、预期类型和值，或失败的阶段、类别和字节范围 |

## 适用范围

公共核心只使用显式输入。类型属于值，同一个名字可以先后绑定不同类型的值。函数也可以作为实参和返回值。
在不设资源上限的计算模型中，公共核心是[图灵完备的](../design/README.md#计算能力与终止性)，通过检查的程序仍可能无限递归。本仓库的 Rust 求值器限制执行深度和工作量。

语言由本目录的规则和[函数库](../functions/README.md)的签名与行为共同定义。示例用来说明规则。
实现与规则不一致时，用最小输入[复现](../maintenance/README.md#复核命令)，按下文的判据核对结果。

- **公共核心**包括完整语法、值、无条件提供的内置函数和显式命名输入。检查语法不需要输入数据。
- **可选能力**包括默认启用的 [`probability` 函数](../host/README.md#选择概率和统计函数)、表格输入、会话、标准环境和宿主专用函数。使用某项能力时遵循相应规则。
- **宿主约定**包括取得脚本、拆分文件、构造列名和展示结果。例如把一个数组分成多个输出字段由 [hxe](../cli/output.md#输出文本和各模式) 决定。另见 [Rust 接入](../host/README.md)和 [HXS 嵌入要求](../host/README.md#嵌入-hxs)。
- **实现限制**包括[具体计量方式与上限](diagnostics.md#资源限制)。解析算法、内存布局、诊断措辞和缓存策略留给实现。宿主可以施加额外限制，须说明拒绝执行的原因。

## 如何判定一致

先固定原始 UTF-8 源码、输入布局和值、注册的函数及其行为、会话初值和资源条件。
依次判定分词和分组、调用检查、输入绑定、输入准备、求值和状态提交。实现可以合并步骤，但必须保留下列可观察行为。

| 核对项 | 判据 |
| --- | --- |
| 程序结构 | 语句和结果表达式的划分、分组、名字来源、实参位置和静态调用检查结果相同。未选分支中的未知函数仍会导致检查失败 |
| 成功结果 | 先核对有没有返回值，区分 `null` 和 `null;`。有值时类型和值都要相同，区分 `1`、`1.0` 和 `"1"`。数组递归核对，函数按调用行为核对。数值的特殊情况见[优化约束](evaluation.md#优化约束)和[数值函数](../functions/numbers.md) |
| 失败结果 | 首次失败的阶段、错误类别和原始字节范围相同。未执行的分支不能提前引发求值错误 |
| 宿主与会话 | 函数调用的次数、次序、参数和输出相同。每次成功提交或失败后，下一次求值可见的状态相同 |

以[管道传参](functions.md#管道)为例，`2 | pow(3,_)` 与直接写出的 `pow(3,2)` 都得到整数 `9`。
核对[求值用例](cases.md#05-求值)时，还要区分 `pow(2,3)` 的整数 `8` 与 `pow(2.0,3)` 的浮点数 `8.0`；文本和空值等非数值实参报 `Type`。
换成 `2 | pow(3,2)` 时，除了核对错误类别 `Arity`，还要确认它发生在[调用检查](diagnostics.md#失败阶段)阶段，范围是 `pow` 所在的 `4..7`。

[核验用例附录](cases.md)把每段源码与独立预期写在一起，[一致性测试](../../tests/conformance/main.rs)直接读取。
[语法测试](../../tests/syntax/main.rs)另查语法树和诊断，[核心库测试](../../src/handbook.rs)核对函数签名，[命令行测试](../../cli/tests/handbook.rs)核对手册中的命令和输出。
按用例组查[专项测试](../maintenance/conformance.md#逐章审核)。更新核验表时，按[维护步骤](../maintenance/conformance.md#维护核验用例)刷新测试入口。
