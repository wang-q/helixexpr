# tva 表达式迁移

公共语法与函数行为优先兼容 tva 的表格计算。整数比较、数值转换和聚合须保留数据精度。
绘图需要的单精度转换留在 HelixLang 的输出边界。旧实现先转浮点数会丢失整数低位时，
以[精度回归用例](../tests/numeric.rs)为准。

基线为 tva `5cd509f` 的 `src/libs/expr/functions/mod.rs`。P4.5 从 81 个注册名开始核对。
74 个通用函数均在 HelixLang 的 `tools/check_expr_hosts.py` 中用 tva 和公共库对照。
每个名字至少覆盖一个共同输入，核对值、类型与优化前后的一致性。不同输入的兼容边界见下文。
7 个宿主函数由调用方提供环境、时钟或输出。公共库不主动读取进程状态。
旧版示例保存在 [tva 资料](../reference/tva/)，公共语法见[语言手册](LANGUAGE.md)。

| tva 函数 | 归属或对照批次 |
| --- | --- |
| `abs` | 早期实现 |
| `base64` | 编码与摘要 |
| `ceil` | 数值与缺省值 |
| `char_len` | 数组与文本 |
| `concat` | 数组第一批 |
| `contains` | 数组与文本 |
| `cos` | 数值与缺省值 |
| `cwd` | 宿主 |
| `default` | 数值与缺省值 |
| `drop` | 数组第一批 |
| `ends_with` | 数组与文本 |
| `env` | 宿主 |
| `eprint` | 宿主 |
| `exp` | 数值与缺省值 |
| `filter` | 早期实现 |
| `filter_index` | 数组第一批 |
| `first` | 早期实现 |
| `flat_map` | 数组第一批 |
| `flatten` | 数组第一批 |
| `float` | 数值与缺省值 |
| `floor` | 数值与缺省值 |
| `fmt` | 早期实现 |
| `grouped` | 数组第一批 |
| `if` | 早期实现 |
| `int` | 数值与缺省值 |
| `is_bool` | 类型判断 |
| `is_empty` | 数组第一批 |
| `is_float` | 类型判断 |
| `is_int` | 类型判断 |
| `is_list` | 类型判断 |
| `is_null` | 类型判断 |
| `is_numeric` | 类型判断 |
| `is_string` | 类型判断 |
| `join` | 早期实现 |
| `last` | 早期实现 |
| `len` | 早期实现 |
| `ln` | 数值与缺省值 |
| `log10` | 数值与缺省值 |
| `lower` | 早期实现 |
| `map` | 早期实现 |
| `max` | 早期实现 |
| `md5` | 编码与摘要 |
| `min` | 早期实现 |
| `now` | 宿主 |
| `nth` | 数组第一批 |
| `partition` | 数组第一批 |
| `platform` | 宿主 |
| `pow` | 数值与缺省值 |
| `print` | 宿主 |
| `range` | 早期实现 |
| `reduce` | 早期实现 |
| `regex_extract` | 正则 |
| `regex_match` | 正则 |
| `regex_replace` | 正则 |
| `replace` | 数组与文本 |
| `replace_nth` | 数组第一批 |
| `reverse` | 早期实现 |
| `round` | 数值与缺省值 |
| `sha256` | 编码与摘要 |
| `sin` | 数值与缺省值 |
| `slice` | 早期实现 |
| `sort` | 早期实现 |
| `sort_by` | 早期实现 |
| `split` | 早期实现 |
| `sqrt` | 早期实现 |
| `starts_with` | 数组与文本 |
| `strftime` | 日期时间 |
| `strptime` | 日期时间 |
| `substr` | 数组与文本 |
| `take` | 数组第一批 |
| `take_while` | 数组第一批 |
| `tan` | 数值与缺省值 |
| `trim` | 早期实现 |
| `truncate` | 数组与文本 |
| `type` | 类型判断 |
| `unbase64` | 编码与摘要 |
| `unique` | 数组与文本 |
| `upper` | 早期实现 |
| `version` | 宿主 |
| `wordcount` | 数组与文本 |
| `zip` | 数组第一批 |

## 数组第一批

[速查表](QUICK.md#functions)前 13 例分别用 tva CLI 和网页求值器核对过。tva 的
Lambda 参数引用去掉 `@`，比较数组时按元素核对，忽略 CLI 的制表符和调试格式。
[原生测试](../tests/tva.rs)还核对短路、外层变量捕获、空数组和错误位置。

取值、切片和范围沿用 tva 的浮点取整规则，`item` 仍要求整数下标。
`len` 按 UTF-8 字节计算文本长度。旧公共表达式需要字符数时改用 `char_len`。
空值处理按公开入口核对。例如 tva 的数组版 `take` 对空值返回空值，公开入口
把 `null` 交给文本版，`take(null,2)` 得 `"nu"`。其他规则见[取值和组合](LANGUAGE.md#取值和组合)。
`take` 和 `drop` 用 Unicode 标量计数，tva 旧实现按字节切分。
`replace_nth` 越界报 `Bounds`，tva 旧实现报类型错误。

## 数组与文本

tva 的 `unique` 和数组版 `contains` 按显示文本比较。公共库区分数字与文本，
保留文本编号；整数和浮点数按数值比较。数组与记录逐层比较。
`substr` 和 `truncate` 与 `take` 一样按 Unicode 标量计数。负的起点和长度报
`Bounds`。`truncate` 接受两个或三个参数，后缀长于上限时仍完整保留。
`sort(["10",2,"1"])` 在旧版按比较双方的类型切换数字和文本顺序，无法保证比较的传递性。
公共库拒绝不可比较的混合键。`concat(123,[])` 也报 `Type`，避免将数组的调试输出用作数据格式。

## 类型判断

`type` 和七个类型判断函数沿用 tva 对共同值类型的命名和判据。
公共库另有记录，`type({x:1})` 得 `"record"`。日期时间的类型名为 `"datetime"`。Lambda 可绑定、调用和捕获，不能作为数组或记录元素返回。

## 数值、模板和文本处理

- 算术运算符要求数值。取整、绝对值、平方根和标量极值沿用 tva 的数字文本转换，详见[数值与缺省值](LANGUAGE.md#数值与缺省值)。整数溢出、无穷和非数值分别报错。三角函数默认按弧度计算。旧 HXS 图稿的度数由宿主处理。
- `default` 沿用 tva 的假值判据和实参求值顺序。`if`、`and` 和 `or` 沿用相同的假值判据。旧版 `if` 先计算三个实参，公共库只计算选中的分支。
- `fmt` 支持顺序、位置、进制、对齐、宽度和精度。模板中的列和变量改成显式实参，例如 `fmt("%(@price:.2)")` 改成 `fmt("%(:.2)",@price)`。序号 0 报 `Bounds`。显式对齐优先于整数的默认补零。
- 正则、摘要与 Base64 的输入为文本。日期时间按 UTC 比较和输出。无效模式、日期、编码及格式的例子见[回归测试](../tests/functions.rs)。
- `now`、`env`、`cwd`、`version`、`platform`、`print` 和 `eprint` 需要调用方决定时钟、进程信息或输出方式，网页不提供这些函数。

## 早期实现的差异

`split("中文","")` 得 `["中","文"]`，两端不补空项。空数组取首尾得到 `null`。
排序只接受可比较的键，同键保留原顺序。`range` 的步长取整后须非零。
`min` 和 `max` 接受数值数组或多个数值。更完整的[语法迁移示例](LANGUAGE.md#从-tva-迁移)
列出参数引用、管道和表头的处理。

## 旧测试的迁移范围

[公共用例表](../tests/fixtures/tva_cases.rs)改写了 tva `5cd509f` 中
`src/libs/expr` 下全部 388 条 `#[test_case]` 参数行。重复的输入按原测试分别保留。
下表只统计参数行。

| 来源 | 参数行 | 公共接口的检查方式 |
| --- | ---: | --- |
| functions/numeric.rs | 118 | 数值、类型、定义域和转换 |
| functions/string.rs | 42 | 将第一列的输入写成文本，检查字符串和格式化结果 |
| mod.rs | 40 | 比较常量折叠前后的求值结果 |
| functions/list.rs | 44 | 检查空数组、切片、范围和高阶函数，零参数 Lambda 在解析时拒绝 |
| runtime/mod.rs | 56 | 用管道传入占位符的值，二元运算放在 `first([_ + 10])` 这样的调用内 |
| runtime/value.rs | 88 | 用条件、比较、类型判断和格式化表达式检查值的行为 |

另有 71 个单独编写的 `#[test]` 已核对。哈希与编码 18 个、正则 22 个、
日期时间 16 个、逻辑函数 15 个。按断言拆分、合并重复输入后，公共用例表新增
114 条表达式。宿主联测另查 `now()` 的返回类型和 `if(@1 > @2, …)` 的列推断。
原来传给 `strftime` 的内部零参数闭包改写为 `x=>1`，检查传入函数时报类型错误。

运行时另核对 11 个独立测试，新增 41 条表达式，覆盖真假判断、短路、管道和筛选。
其中 `runtime/mod.rs` 涉及 `test_eval_logical`、`test_integration_logical_operators`、
`test_eval_boolean_operations`、`test_eval_unary_not_non_bool`、`test_unary_not_with_underscore`
及四个名称含 `short_circuit` 的测试。`runtime/value.rs` 涉及 `test_as_bool_with_datetime`
和 `test_as_bool_edge_cases`。最小正规双精度正数由[绑定参数测试](../tests/semantics.rs)检查。

`functions/string.rs` 的 29 个、`functions/list.rs` 的 90 个和 `functions/numeric.rs` 的
114 个独立测试已按公开入口核对。三组共新增 350 条表达式。宿主联测另查 10 组数值列输入。
直接传入的无穷和 NaN 在[数值测试](../tests/numeric.rs)中检查，公共库报 `NonFinite`。
旧版标量极值会跳过数组、日期和函数，公共库对这些混合实参报 `Type`，避免漏算。

按原文件的 `#[test]` 计数，已核对 315 个，余下 620 个尚待分类。函数注册、Pest 构造器、
表头和跨行状态等测试需要分别确认公共接口和宿主的责任。

[独立测试](../tests/tva_cases.rs)检查公共库的结果、错误类别、UTF-8 字节范围和优化前后的一致性。
旧实现内部的类型读取方法没有直接对应的语法。例如 `as_float` 只读取已有浮点值，
用 `if(is_float(@x),@x,null)` 表示。原来的 AST 形状、宿主列查找和内部报错文本不在这里验收。

HelixLang 的 `tools/check_expr_hosts.py` 另用两个公开求值器执行同一份用例表。
共 893 条，其中 668 条成功且类型和值一致，浮点数允许小于 `1e-10` 的绝对误差。198 条双方均拒绝，
只核对失败状态。另有 27 条结果有差异，联测分别检查两边的预期。
例如 `5 == 5.0` 在 tva 中为假，在公共库中为真。

正则捕获组号 `1.0` 在旧版按第 1 组处理，公共库要求写成整数 `1`。
解析 `2024-03-15 14:30:00 +05:00` 时，格式 `%Y-%m-%d %H:%M:%S %z`
在旧版得 UTC 14:30，公共库按偏移量换算为 UTC 09:30。

表中行尾注释保留原单元测试的不同预期。内部方法和公开求值器的结果可能不同。
例如旧常量折叠测试期望 `20 / 4` 得到整数 5，两个公开求值器都返回浮点数 5.0。
旧字符串函数直接调用 `concat()` 得到空文本，两个公开入口都要求至少一个参数。
