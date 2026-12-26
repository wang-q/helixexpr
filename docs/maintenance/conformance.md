# 语言规范核验

[维护与验证](README.md) · [维护核验用例](#维护核验用例) · [逐章审核](#逐章审核) · [反查实现](#反查实现)

## 维护核验用例

[核验用例附录](../spec/cases.md)按主题分组，二级标题以连续的两位组号和空格开头。每组先链接相关规则，在组末表格逐行写出源码、阶段、类型或错误、值或范围。表后不要再接正文。
[一致性测试](../../tests/conformance/main.rs)编译时直接读入附录，测试名中的 `ch05` 对应求值组。例如只核对[求值用例](../spec/cases.md#05-求值)，运行 `cargo test --locked -p helixexpr --test conformance ch05`。

按[一致性判据](../spec/README.md#如何判定一致)独立写出预期。附录使用无额外函数、无输入的核心环境。
例如 `2 | pow(3,_)` 在 hxe 中显示为 `9`，核验表要写出 `float` 和 `9.0`。成功但没有返回值时，类型和值两栏填“无返回值”和 `—`。表中的管道符写成 `\|`。
错误用例须注明首次失败的阶段以及原始源码中的 UTF-8 字节范围。
进入求值的用例会在优化前后分别调用 `eval` 和 `eval_detailed`，两者核对同一份预期。调用路径、源码标识和超限原因另见[详细诊断测试](../../tests/hosts/diagnostics.rs)。

`wrapped_programs` 把每条语法合法的用例放入一层和两层[复合语句](../spec/evaluation.md#复合语句)，复用原表的预期。错误范围按前缀的字节数平移，原本无返回值的程序在块内产生 `null`。
接近[深度上限](../spec/diagnostics.md#深度)的源码可能因为花括号增加语法深度而提前失败，这类边界另放在专项测试里。

移动规范正文时，更新往返链接，保留组号和表格顺序。生成的测试入口逐行核对组号、阶段、类型或错误类别和完整源码。增删、改动这些字段或调整顺序后，按[测试入口维护步骤](../../AGENTS.md#测试与迁移)刷新对应清单。
涉及宿主回调、语法树或多次输入的用例放在[专项测试](../../tests/conformance)中。

## 逐章审核

下面按[核验用例](../spec/cases.md)的组号列出规则和专项测试。第二列对应[已确认的兼容性决定](tva.md#已确认)。
修改一条规则时，先查相应组，再检查同一输入在普通求值和优化后是否都符合预期。

| 用例组与现行规则 | 决定编号 | 相关测试 | 核对重点 |
| --- | --- | --- | --- |
| [01 词法](../spec/syntax.md#源码与分词) | 27 | [分词](../../tests/syntax/tokens.rs)、[诊断](../../tests/syntax/diagnostics.rs) | 小数点与非法点号、转义、关键字边界、列号后缀、同名宿主函数 |
| [02 文法](../spec/syntax.md#程序) | 26 | [运算符组合](../../tests/syntax/precedence.rs)、[显式分组](../../tests/syntax/grouping.rs)、[长链](../../tests/syntax/chains.rs) | 前缀和后缀、负号与乘方、分号和管道分组，见[优先级复测](test-sources.md#优先级和求值顺序) |
| [03 值与类型](../spec/values.md#值的集合) | 5、8、9.3、17、22 | [数值](../../tests/language/numeric.rs)、[函数值](../../tests/functions/function_values.rs)、[Unicode](../../tests/perl/unicode.rs) | 空值和显示、真假、标量计数、精确整数 |
| [04 名称与绑定](../spec/evaluation.md#名字空间) | 12、28、29 | [名字](../../tests/language/bindings.rs)、[闭包](../../tests/perl/closures.rs) | 形参、外部值、模板和跨行引用 |
| [05 求值](../spec/evaluation.md#一次求值) | 11、19、20、31 | [分支](../../tests/language/branches.rs)、[优化前后](../../tests/language/optimization.rs)、[属性测试](../../tests/language/properties.rs)、[回调顺序](../../tests/conformance/evaluation.rs) | 延迟分支、隐式与显式管道的首次错误和事件、逐项截取与完整遍历 |
| [06 运算符](../spec/operators.md#算术) | 1、2、15、16、18 | [运算与比较](../../tests/language/operators.rs)、[非有限数](../../tests/language/nonfinite.rs)、[整数](../../tests/perl/integer.rs) | 零、最小整数、混合数值与集合相等 |
| [07 函数](../spec/functions.md#调用约定)、[函数库](../functions/README.md)、[集合比较](../spec/operators.md#集合比较) | 3、4、6、7、9.1、9.2、13、21、23、24、25 | [签名](../../src/handbook.rs)、[数组](../../tests/functions/arrays.rs)、[序列与文本](../../tests/functions/sequences.rs)、[内置函数](../../tests/functions/builtins.rs) | 核对函数分派、回调、下标、格式、日期和异常值 |
| [08 错误](../spec/diagnostics.md#失败阶段) | 32 | [语法诊断](../../tests/syntax/diagnostics.rs)、[失败阶段和范围](../../tests/language/diagnostics.rs) | 分开检查语法树、静态调用、输入绑定和求值，保留字节范围 |
| [09 限制](../spec/diagnostics.md#资源限制) | 9.4、19 | [深度和容量](../../tests/language/limits.rs)、[语法树与表头](../../cli/tests/command/headers.rs)、[状态与捕获](../../tests/functions/function_values.rs) | 源码树与可执行深度的区别、常量折叠、运行深度、状态容量、输出限额 |
| [10 宿主](../spec/functions.md#核心和注册表)、[表格与会话](../spec/rows.md)、[标准环境](../functions/environment.md) | 10、14、30 | [标准环境](../../tests/hosts/standard.rs)、[会话](../../tests/hosts/session.rs)、[字节输入](../../tests/hosts/session_fields.rs) | 有无返回值、注册与覆盖、重绑与回滚、空列名、只读输入 |
| [11 定长数组解构](../spec/evaluation.md#定长数组解构) | [语法扩展](tva.md#定长数组解构) | [语法树](../../tests/syntax/destructuring.rs)、[求值](../../tests/language/destructuring.rs)、[顺序](../../tests/conformance/evaluation.rs) | 实参数量、行宽、重名、闭包捕获、短路和错误范围 |
| [12 复合语句](../spec/evaluation.md#复合语句) | [语法扩展](tva.md#复合语句) | [语法树与显示](../../tests/syntax/blocks.rs)、[词法作用域与额度](../../tests/language/blocks.rs)、[闭包与会话](../../tests/hosts/blocks.rs)、[执行顺序](../../tests/conformance/evaluation.rs) | 内外分号、局部遮蔽、短路、管道占位、静态检查、跨行保存和首次错误 |
| [13 字段函数管道](../spec/functions.md#调用字段中的函数) | [语法扩展](tva.md#字段函数管道) | [分组和显示](../../tests/syntax/field_pipe.rs)、[调用顺序](../../tests/conformance/evaluation.rs)、[库调用](../../tests/hosts/imports.rs)、[宿主边界](../../tests/hosts/embedding.rs) | 路径和实参的归属、占位符、字段与调用的错误位置、跨文件调用栈 |
| [14 命名选项](../spec/functions.md#声明命名选项) | [位置数量和选项名](tva.md#命名选项) | [语法树](../../tests/syntax/options.rs)、[内置签名](../../tests/functions/options.rs)、[默认表达式](../../tests/language/options.rs)、[宿主调用](../../tests/hosts/named_arguments.rs) | 默认值作用域、显式空值、回调与管道、静态与动态诊断 |
| [15 函数全名与计数](../spec/functions.md#注册函数的全名) | [第 2 项文本比较](tva.md#文本比较修订)、[第 22 项与全名](tva.md#函数全名与计数)、[第 23 项极值](tva.md#极值参数修订)、[回调检查与真假分组](tva.md#回调检查与真假分组) | [语法树](../../tests/syntax/namespaces.rs)、[注册表遍历](../../tests/functions/dispatch.rs)、[名字空间](../../tests/functions/namespaces.rs)、[成对比较](../../tests/language/comparisons.rs)、[回调](../../tests/functions/callbacks.rs)、[宿主和嵌入](../../tests/hosts/namespaces.rs) | 直接调用、函数值、同名覆盖、项数与字符数、数组和文本操作、数值与文本极值、判空、逐项截取、回调检查时机和错误范围 |

## 反查实现

核验从 HelixExpr `6f498b3` 开始。下面保留能区分两种行为的输入和回归测试。对同一段源码，先查语法树和失败阶段，再比较返回值、宿主调用顺序和状态变化。

| 输入或操作 | 原先的结果 | 决定及验证 |
| --- | --- | --- |
| `-9223372036854775808**0` | 过早合并负号，得 1 | 按已确认的[优先级](../spec/operators.md#乘方和前缀)，在 `1..20` 报 `Overflow`。带括号仍得 1。覆盖注释、前导零和四种高优先级运算 |
| `q(1+(2))` | 文本解析失败后退回普通调用，注册同名函数时会向宿主传入 3 | 按已确认的[分词规则](../spec/syntax.md#文本)在 `4..5` 报 `Syntax`。核对转义、缺右括号、非 ASCII 前缀和同名宿主调用 |
| `(x=>@x)()` | `ast::parse` 提前报 `Arity`，无法查看调用的语法树 | 按[公开语法树](../../src/ast.rs)的接口约定生成 `Apply`。执行用的 `parse` 仍在 `7..8` 报 `Arity` |
| `1 as @f; int('bad') \| @f()` | 先检查右侧，报 `Type` 的位置是 `22..24`。把左侧换成输出调用时没有输出 | 按[管道求值顺序](../spec/functions.md#管道)先求左侧一次，在 `9..12` 报 `Type`。显式占位符和省略写法均检查目标、后续实参和输出次序 |
| 动态闭包体内的常量加法 | 普通程序在 `11..12` 报 `Limit`，优化后直接返回 49 | 使用缓存前同时核对剩余工作量和深度。不能保证安全时执行原来的子树，检查最后有效层和前两个超限位置 |
| `int("9223372036854775808x")` | TVA 报类型错误，公共库因前缀过大报 `Overflow`。换成 `e` 后缀又报 `Type` | 按[第 18 项决定](tva.md#已确认)和[转换规则](../spec/values.md#输入和数值转换)检查完整文本。转换报 `Type`，表格输入保留原文。纯整数越界仍报 `Overflow`，允许合法小数及指数 |

闭包的复现程序由 `first([()=>`、48 次 `1+`、`1]) as @f; `、48 个负号和 `@f()` 依次组成。
静态检查时函数体和调用处分别符合限制，进入函数体后两部分共用运行深度。
具体断言见[求值测试](../../tests/conformance/evaluation.rs)的 `folded_calls_obey_runtime_depth`。

### 格式化与闭包额度

以 HelixExpr `778a3ad` 为改动前的基线，已确认[统一两处额度检查](migration.md#接近求值上限的调用)。

- `len(fmt("%(:999996)中中",0))` 在 TVA `5cd509f` 触发 panic，原 hxe 返回 999998。改为按完整结果的字节数检查后在 `4..7` 报 `Limit`。现版[格式化用例](../spec/cases.md#09-资源限制)用 `str:len` 数字符，`fmt` 的报错范围相应变为 `8..11`。
- 从 Rust 调用 `x=>nth(@x,1)`，数组中依次放入 100 万字节的文本和整数 42。原 `Closure` 返回 42，`Function` 报 `Limit`。现在两者都在 `3..6` 报 `Limit`。[函数值测试](../../tests/functions/function_values.rs)另查捕获、调用和宿主回调顺序。

在 `5318e44`，下面两项普通求值都报 `Limit`，`optimized()` 却只按实际消耗复用常量，跳过了对剩余额度的检查。
按[第 19 项决定](tva.md#已确认)，只有用实际消耗的额度也能完成调用时才缓存结果，否则留到运行时检查。
[核验表](../spec/cases.md#09-资源限制)同时检查相差 1 单位的成功与失败输入。

| 源码 | TVA `5cd509f` | 修复前的优化结果 | 当时普通求值及修复后的优化结果 |
| --- | --- | --- | --- |
| `len(fmt("%(:.999997)","a"))` | 1 | 1 | 精度超限，`Limit` 在 `4..7` |
| `fmt("%(:999991)",0);regex_replace("a","a","$0")` | 格式化时 panic | `"a"` | 替换展开前额度不足，`Limit` 在 `20..33` |

表中保留当时的源码和范围。现版用 `str:len` 时第一行的 `Limit` 位于 `8..11`。现版还计入扫描模板的工作量，`fmt("%(:999991)",0)` 本身已在 `0..3` 超限。
[核验表](../spec/cases.md#09-资源限制)保留原输入，并用宽度 999974 和 999975 分别验证正则替换的成功和失败。
[工作量测试](../../tests/language/work.rs)用同一组输入检查普通求值、优化求值和详细诊断的超限位置。
[共享值测试](../../tests/hosts/sharing.rs)另查跨行载入与新输入的区别，重复引用同一值时仍按逻辑大小检查宿主传参和会话容量。

### 高阶函数与会话

[回调实参](../functions/higher-order.md#实参和回调何时执行)的求值和回调函数体的执行分开检查。下列两项已确认恢复 TVA 的实参求值顺序。

- **S15** 在 `daec3ca`，`map(null,print(8) as @x); @x` 没有输出，得到 `null`。现在打印并返回 8。连续两次产生闭包时，[求值测试](../../tests/conformance/evaluation.rs)还检查第二次读到本次捕获的值。
- **S16** 在 `fd12bdc`，`reduce(1,print(2),print(3))` 没有输出。现在先打印 2 和 3，再在 `reduce` 报 `Type`。用[会话测试](../../tests/conformance/hosts.rs)核对失败前的输出仍在，下一行从上一次成功状态继续。

### 关联列表与深度

**L10** 以 `f7c7ea4` 为改动前的基线，已确认[改用关联列表](migration.md#从早期记录改用关联列表)。
[关联列表测试](../../tests/functions/associations.rs)同时检查字面量、绑定值和宿主输入。即使第一个键已经匹配，也要检查余下各项的形状。
`shared_row_obeys_runtime_depth` 检查读取共享数组时仍计算引用节点的求值深度。冒号查找和 `lookup`、`assoc`、`item`、`nth` 都在同一个 `@r` 处达到上限。

早期验证的具体批次和计数可用 `git show 778c7fa:docs/maintenance/conformance.md` 查阅。当前版本按[复核命令](README.md#复核命令)重跑。
