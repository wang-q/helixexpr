# 语言规范核验

[维护与验证](README.md) · [维护核验用例](#维护核验用例) · [逐章审核](#逐章审核)

## 维护核验用例

[核验用例附录](../spec/cases.md)按主题分组，二级标题以连续的两位组号和空格开头。每组先链接相关规则，在组末表格逐行写出源码、阶段、类型或错误、值或范围。表后不要再接正文。
[一致性测试](../../tests/conformance/main.rs)编译时直接读入附录，测试名中的 `ch05` 对应求值组。例如只核对[求值用例](../spec/cases.md#05-求值)，运行 `cargo test --locked -p helixexpr --test conformance ch05`。

按[一致性判据](../spec/README.md#如何判定一致)独立写出预期。附录使用无额外函数、无输入的核心环境。
例如 `2 | pow(3,_)` 在 hxe 中显示为 `9`，核验表要写出 `int` 和 `9`；需要区分类型时对照 `pow(2.0,3)` 的 `float` 与 `8.0`。成功但没有返回值时，类型和值两栏填“无返回值”和 `—`。表中的管道符写成 `\|`。
错误用例须注明首次失败的阶段以及原始源码中的 UTF-8 字节范围。
进入求值的用例会在优化前后分别调用 `eval` 和 `eval_detailed`，两者核对同一份预期。调用路径、源码标识和超限原因另见[详细诊断测试](../../tests/hosts/diagnostics.rs)。

`wrapped_programs` 把每条语法合法的用例放入一层和两层[复合语句](../spec/evaluation.md#复合语句)，复用原表的预期。错误范围按前缀的字节数平移，原本无返回值的程序在块内产生 `null`。
接近[深度上限](../spec/diagnostics.md#深度)的源码可能因为花括号增加语法深度而提前失败，这类边界另放在专项测试里。

移动规范正文时，更新往返链接，保留组号和表格顺序。增删用例、调整顺序或改动组号、阶段、类型或错误类别、源码后，运行下面两条命令[重新生成](../../tests/support/entries.rs)并核对[测试入口](../../tests/fixtures/conformance_entries.rs)。只改预期值或错误范围时直接运行第二条。

```sh
UPDATE_SPEC_ENTRIES=1 cargo test --locked -p helixexpr --test conformance entry_list_matches_fixtures
cargo test --locked -p helixexpr --test conformance
```

涉及宿主回调、语法树或多次输入的用例放在[专项测试](../../tests/conformance)中。

## 逐章审核

下面按[核验用例](../spec/cases.md)的组号列出规则和专项测试。
修改一条规则时，先查相应组，再检查同一输入在普通求值和优化后是否都符合预期。

| 用例组与现行规则 | 相关测试 | 核对重点 |
| --- | --- | --- |
| [01 词法](../spec/syntax.md#源码与分词) | [分词](../../tests/syntax/tokens.rs)、[诊断](../../tests/syntax/diagnostics.rs) | 小数点与非法点号、转义、关键字边界、列号后缀、同名宿主函数 |
| [02 文法](../spec/syntax.md#程序) | [运算符组合](../../tests/syntax/precedence.rs)、[显式分组](../../tests/syntax/grouping.rs)、[长链](../../tests/syntax/chains.rs) | 前缀和后缀、负号与乘方、分号和管道分组 |
| [03 值与类型](../spec/values.md#值的集合) | [数值](../../tests/language/numeric.rs)、[函数值](../../tests/functions/function_values.rs)、[Unicode](../../tests/perl/unicode.rs) | 空值和显示、真假、标量计数、精确整数 |
| [04 名称与绑定](../spec/evaluation.md#名字空间) | [名字](../../tests/language/bindings.rs)、[闭包](../../tests/perl/closures.rs) | 形参、外部值、模板和跨行引用 |
| [05 求值](../spec/evaluation.md#一次求值) | [分支](../../tests/language/branches.rs)、[优化前后](../../tests/language/optimization.rs)、[属性测试](../../tests/language/properties.rs)、[回调顺序](../../tests/conformance/evaluation.rs) | 延迟分支、隐式与显式管道的首次错误和事件、逐项截取与完整遍历 |
| [06 运算符](../spec/operators.md#算术) | [运算与比较](../../tests/language/operators.rs)、[非有限数](../../tests/language/nonfinite.rs)、[整数](../../tests/perl/integer.rs) | 零、最小整数、混合数值与集合相等 |
| [07 函数](../spec/functions.md#调用约定)、[函数库](../functions/README.md)、[集合比较](../spec/operators.md#集合比较) | [签名](../../src/handbook.rs)、[数组](../../tests/functions/arrays.rs)、[序列与文本](../../tests/functions/sequences.rs)、[内置函数](../../tests/functions/builtins.rs) | 核对函数分派、回调、下标、格式、日期和异常值 |
| [08 错误](../spec/diagnostics.md#失败阶段) | [语法诊断](../../tests/syntax/diagnostics.rs)、[失败阶段和范围](../../tests/language/diagnostics.rs) | 分开检查语法树、静态调用、输入绑定和求值，保留字节范围 |
| [09 资源限制](../spec/diagnostics.md#资源限制) | [深度和容量](../../tests/language/limits.rs)、[语法树与表头](../../cli/tests/command/headers.rs)、[状态与捕获](../../tests/functions/function_values.rs) | 源码树与可执行深度的区别、常量折叠、运行深度、状态容量、输出限额 |
| [10 宿主与扩展](../spec/functions.md#核心和注册表)、[表格与会话](../spec/rows.md)、[标准环境](../functions/environment.md) | [标准环境](../../tests/hosts/standard.rs)、[会话](../../tests/hosts/session.rs)、[字节输入](../../tests/hosts/session_fields.rs) | 有无返回值、注册与覆盖、重绑与回滚、空列名、只读输入 |
| [11 定长数组解构](../spec/evaluation.md#定长数组解构) | [语法树](../../tests/syntax/destructuring.rs)、[求值](../../tests/language/destructuring.rs)、[顺序](../../tests/conformance/evaluation.rs) | 实参数量、行宽、重名、闭包捕获、短路和错误范围 |
| [12 复合语句](../spec/evaluation.md#复合语句) | [语法树与显示](../../tests/syntax/blocks.rs)、[词法作用域与额度](../../tests/language/blocks.rs)、[闭包与会话](../../tests/hosts/blocks.rs)、[执行顺序](../../tests/conformance/evaluation.rs) | 内外分号、局部遮蔽、短路、管道占位、静态检查、跨行保存和首次错误 |
| [13 字段函数管道](../spec/functions.md#调用字段中的函数) | [分组和显示](../../tests/syntax/field_pipe.rs)、[调用顺序](../../tests/conformance/evaluation.rs)、[库调用](../../tests/hosts/imports.rs)、[宿主边界](../../tests/hosts/embedding.rs) | 路径和实参的归属、占位符、字段与调用的错误位置、跨文件调用栈 |
| [14 命名选项](../spec/functions.md#声明命名选项) | [语法树](../../tests/syntax/options.rs)、[内置签名](../../tests/functions/options.rs)、[默认表达式](../../tests/language/options.rs)、[宿主调用](../../tests/hosts/named_arguments.rs) | 默认值作用域、显式空值、回调与管道、静态与动态诊断 |
| [15 函数全名与计数](../spec/functions.md#注册函数的全名) | [语法树](../../tests/syntax/namespaces.rs)、[注册表遍历](../../tests/functions/dispatch.rs)、[名字空间](../../tests/functions/namespaces.rs)、[成对比较](../../tests/language/comparisons.rs)、[回调](../../tests/functions/callbacks.rs)、[宿主和嵌入](../../tests/hosts/namespaces.rs) | 直接调用、函数值、同名覆盖、项数与字符数、数组和文本操作、数值与文本极值、判空、逐项截取、回调检查时机和错误范围 |
