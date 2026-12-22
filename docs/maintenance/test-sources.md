# 测试来源与复测

[维护与验证](README.md) · [钻石样本](#钻石样本) · [航班样本](#航班样本) · [函数与宿主](#函数共享值和宿主边界) · [TVA 回归](#从-tva-迁入的测试) · [Perl 边界](#perl-边界用例) · [JSONata 分组](#jsonata-测试分组复核) · [语法测试](#从-perl-和-jsonata-借鉴的语法测试) · [优先级](#优先级和求值顺序)

日常构建和测试只使用仓库中的数据。TVA 的测试随原有功能迁入，CEL、Perl 和 JSONata 提供边界输入，预期按 [HelixExpr 规范](../spec/README.md)判断。
规范用例的组织参考了 CEL 的 `cel-spec`（`18643d3`）和 `cel-conformance`（`0f664b3`），见[规范核验](conformance.md)。

## 钻石样本

[完整钻石 TSV](../data/diamonds.tsv) 从 TVA 提交 `5cd509f09c506d164b26a2bf8a111ca4e32d8641` 的 `docs/data/diamonds.tsv` 原样复制。文件含一行表头和 53,940 条记录，每行 10 列，大小为 2,448,483 字节，SHA-256 为 `206d846ce4cbedad7f5c129f62d2cbfa5f705d50056e6cca48eab3de8ca56569`。将各列读成数值或文本后，与 [ggplot2 4.0.3 的 diamonds 数据](https://github.com/tidyverse/ggplot2/blob/v4.0.3/data/diamonds.rda)逐行一致。字段含义见 [ggplot2 手册](https://ggplot2.tidyverse.org/reference/diamonds.html)，授权文本见 [diamonds.LICENSE](../data/diamonds.LICENSE)。

[整表筛选示例](../cli/README.md#筛选完整的钻石表)和[性能矩阵](README.md#跨版本和堆分配复测)直接读取本仓库的全表。[三行钻石表](../data/diamonds-example.tsv)用于入门、在线演示和便于手算的示例。

## 航班样本

[航班 TSV](../data/nyc-flights-2013-01.tsv)由[命令行实例](../examples/flights.md)、[进程测试](../../cli/tests/command/flights.rs)和[性能矩阵](README.md#跨版本和堆分配复测)共用。文件含一行表头和 27,004 条记录，27,005 行均为 19 列。进程测试用 Rust 按列读取原表，独立计算筛选和追加列的预期，再逐行核对 hxe 的结果。输入列反序的副本在临时目录生成，用来检查跨文件的列绑定、输出列顺序和连续行号。

使用 [nycflights13 1.0.2 中的 flights.rda](https://github.com/tidyverse/nycflights13/blob/2d67fceeb80b415ee8ba6d4b50bb0cb49c961a92/data/flights.rda) 固定样本。导出时取当地日期在 2013 年 1 月的记录，保持原始顺序和 19 个字段。`time_hour` 写为 UTC 的 ISO 8601 时间，R 的 `NA` 写为空字段。文件用 UTF-8 和 LF，大小为 2,475,605 字节，SHA-256 为 `5e096eced7a65f5af6bc0d60e339c998a1553e204b7034b079fae32ca9a63d33`。

跟着手册操作、构建和测试直接读仓库里的 TSV。以下命令只用于复核来源和重新导出，需要联网和本机的 R，无需安装 R 扩展包。

```sh
scratch=$(mktemp -d)
curl --fail --location \
  https://raw.githubusercontent.com/tidyverse/nycflights13/2d67fceeb80b415ee8ba6d4b50bb0cb49c961a92/data/flights.rda \
  --output "$scratch/flights.rda"
Rscript --vanilla tools/import_flights.R "$scratch/flights.rda" "$scratch/flights.tsv"
cmp docs/data/nyc-flights-2013-01.tsv "$scratch/flights.tsv"
```

## 函数、共享值和宿主边界

给每个内置函数选一组能看出实参顺序的输入，在[调用样例表](../../tests/functions/dispatch.rs)中逐个写出实参和预期值。
同一行会生成普通调用、管道省略首参和逐个位置填入 `_` 的写法。短路分支另查参数数量上下界，宿主注册同名函数后再查签名和实际调用。
样例表与[函数索引](../functions/README.md)核对名字和顺序，[签名测试](../../src/handbook.rs)再把索引与注册表核对。

| 参考测试 | 在 HelixExpr 中核对什么 |
| --- | --- |
| CEL-Java `986f0868` 的 `CelLateFunctionBindingsTest`，CEL-C++ `f8d2a842` 的 `function_registry_test.cc` | 同名宿主签名不符时不能退回内置函数。分别检查解析时查询签名的次数、运行时缺少实现的错误和回调收到的值 |
| CEL 的 `comparisons`、`conversions`、`timestamps`，CEL-Java 的 `ComparisonFunctionsTest` | [比较](../../tests/language/comparisons.rs)先写好等价组及顺序，再交换两侧，分别检查比较、排序、去重、成员判断和极值。保留大整数、负零和相差一纳秒的时间。[宿主取值](../../tests/hosts/inputs.rs)区分读取浮点数、数值转浮点数与转整数 |
| CEL-Go `114eca5` 的 `mutability_test.go`、`comprehension_slots_test.go`、`runtimecost_test.go` 和 `runtimememory_test.go` | [回调](../../tests/functions/callbacks.rs)保存每一步的旧值，核对遮蔽、短路和访问顺序。[工作量](../../tests/language/work.rs)分别耗尽在访问、执行和保存结果时的额度。[共享值](../../tests/hosts/sharing.rs)检查状态提交失败后能否重试 |
| CEL 的 `string_ext`、`regex_ext`，CEL-Rust `bf9d201` 的 `extensions/strings.rs`，JSONata 的 `function-substring`、`function-split` 和 `regex` | [文本](../../tests/functions/text.rs)区分空白和不可见字符，用更宽的整数算出截取区间。[正则](../../tests/functions/regex.rs)让同一个程序依次收到有效、无效和不匹配的模式 |
| Perl 5.42.0 的 `op/sprintf.t`、`op/range.t` 和 JSONata 的 `range-operator` | [格式化](../../tests/functions/formatting.rs)交叉检查类型码、值类型和三种括号。[浮点序列](../../tests/functions/sequences.rs)检查端点附近的舍入、步长失效和非有限输入 |
| Perl 的 `io/argv.t`、`io/print.t` 和 JSONata 的 `quoted-selectors` | [命令行](../../cli/tests/command/input.rs)交替读取文件和显式 `stdin`，把含控制字符和反斜杠的[生成表头](../../cli/tests/command/headers.rs)再交给 hxe 按名读取。[标准环境](../../tests/hosts/standard.rs)检查消息转义后超限时不交付部分输出 |

在线演示另由[网页测试](../../site/test.mjs)对照原生和 WASI 的输出。消息可以跨多次写入，也可能包含形似错误报告的文字。原生错误位置按 UTF-8 字节核对，网页选区按 UTF-16 码元核对。

### CEL 一致性测试的取舍

按文件复核 `cel-conformance` 上述版本中 `tests/simple/testdata/` 的 33 份 `.textproto`。前 20 份中只选有对应语义的场景，例如从集合操作借用嵌套数组和混合数值，按 HelixExpr 的[集合比较](../spec/operators.md#集合比较)写预期。各组的文件数不代表移植的用例数。

| 范围 | 文件数 | 文件名（省略扩展名） |
| --- | ---: | --- |
| 语法、绑定、分支与遍历 | 7 | `basic`、`bindings_ext`、`fields`、`logic`、`macros`、`macros2`、`parse` |
| 比较、转换、算术与时间 | 6 | `comparisons`、`conversions`、`fp_math`、`integer_math`、`math_ext`、`timestamps` |
| 编码、文本、正则与数组 | 7 | `encoders_ext`、`lists`、`lists_ext`、`regex_ext`、`sets_ext`、`string`、`string_ext` |
| 跳过 CEL 专有的类型、扩展、名称解析与测试设施 | 12 | `block_ext`、`dynamic`、`enums`、`namespace`、`network_ext`、`optionals`、`plumbing`、`proto2`、`proto2_ext`、`proto3`、`type_deduction`、`wrappers` |
| 只有说明，没有测试输入 | 1 | `unknowns` |

### 用临时改动复核运行时测试

从 `31b15e7` 导出两份源码，只给第二份换上补充后的测试。先确认各自通过，再一次改错一处，运行 `cargo test --workspace --locked --no-fail-fast`，复原后再测下一处。最后恢复两份源码，重跑全部测试。
这 28 种人为改动中，原测试能发现 8 种，补充后能发现全部 28 种。下表列出原测试未发现的 20 种。这个实验只统计 Rust 工作区，网页测试另跑。

| 复测入口 | 逐项引入的错误 |
| --- | --- |
| [浮点序列](../../tests/functions/sequences.rs) | 乘加分两次舍入、只与起点比较来判断步长失效、端点容差系数从 4 改为 2 |
| [比较与集合](../../tests/language/comparisons.rs) | 时间去重只看整秒、数组长度不同时跳过键检查、在空数组中查找时忽略查询值内的函数 |
| [工作量](../../tests/language/work.rs) | 后缀按完整参数计费、文本比较只取左侧长度、正则替换漏计未匹配的尾部、预检漏算 `$$`、短路遍历免收访问成本、访问超限时丢掉回调位置 |
| [函数分派](../../tests/functions/dispatch.rs)和[宿主接口](../../tests/hosts/main.rs) | 重复查询同名函数、`as_float` 接受整数、遗漏未初始化的会话槽位、行宽不符只标最后一项、输出漏计空格、控制字符用大写十六进制转义 |
| [命令行](../../cli/tests/command/main.rs) | 允许把 `stdin` 当脚本路径、把会话保留量超限误报为单次求值工作量超限 |

### 再查嵌套、复用和读入边界

继续采用同一批参考版本。语法以本项目的分组为准，运行结果和首次错误分别检查。多组输入共用一个绑定程序时，每次都与独立预期核对。

| 参考测试 | 补充的检查 |
| --- | --- |
| CEL-Go `fuzz_parser_test.go`、`fuzz_pratt_parser_test.go`，JSONata `parser-recovery.js` | [语法组合](../../tests/syntax/composition.rs)将表达式套入两层语法环境，检查显示再读得到同一棵树。再按 UTF-8 字符逐一截断输入，核对错误位置，以及恢复原输入后能否继续解析 |
| CEL-C++ `internal/overflow_test.cc`、CEL-Go `common/types/int_test.go`，Perl `t/opbasic/arith.t` | [整数运算](../../tests/language/integer_math.rs)用 `i128` 计算精确结果，对照字面量和绑定输入，检查溢出、余数和大指数奇偶性。[汇总](../../tests/language/numeric.rs)核对中间和溢出后重算时的补偿项 |
| CEL-Go 和 CEL-Java 的常量折叠测试，CEL-C++ `regex_precompilation_optimization_test.cc`，CEL `regex_ext` | [求值顺序](../../tests/conformance/evaluation.rs)组合可返回真假或错误的宿主调用，核对短路、首个错误和重复优化。[正则](../../tests/functions/regex.rs)对照字面、常量组合和动态模式，覆盖两位数捕获组、零宽匹配和同一回调多次换模式 |
| JSONata `implementation-tests.js`，Perl `t/op/sort.t` | [排序](../../tests/jsonata/functions.rs)核对打乱的十万项的每个输出位置，包括投影键相同的元素是否保留原顺序 |
| CEL-Go `timestamp_test.go`，JSONata `function-tomillis` | [日期](../../tests/functions/datetime.rs)检查 ISO 周跨年、纳秒往返、互相冲突的日期字段，以及两种 RFC 3339 输入入口的诊断 |
| CEL-Go `env_test.go`，CEL-Rust `context.rs`，JSONata `implementation-tests.js` | [宿主复用](../../tests/hosts/reuse.rs)覆盖重入、独立会话和并发复用。[共享值](../../tests/hosts/sharing.rs)核对条件、查键和闭包选出的值仍共享存储 |
| Perl `t/op/readline.t`，IO-Compress `107multi-gzip.t` 和 `101truncate-gzip.t` | [命令行读入](../../cli/tests/command/input.rs)把一条记录拆在两次读取里，或者拆到多个 gzip 成员。分别在首次输出前和已有输出后引入读取错误，检查行号、退出码和结果文件 |

这轮新增 132 个独立测试入口。以上一轮 14,863 项测试为基准，在两个独立副本中逐项引入 18 种临时错误，并分别运行整个工作区。上一轮能发现其中 6 种，补充后能发现 18 种。
例如，用取负后相加代替减法，会误拒绝两个最小整数相减。把重算的缩放量改成项数，会让本应有限的总和变成无穷。
另外补上了负零作为乘方底数时的括号、相同排序键的输入顺序，以及损坏的 gzip 成员所在行。临时改动均未保留。

### 实现优化的对照用例

这些用例按本项目的求值和资源规则写预期。参考实现的源码用于选择测试边界，常规测试不读取 `ref/`。

| 参考实现 | 仓库中的对照 |
| --- | --- |
| Perl 5.42.0 的 `pp.c` 中的 `split` 处理，以及 `t/io/pipe.t` | [切分查询](../../tests/functions/text.rs)对照直接消费、先绑定和两种管道写法，覆盖重叠分隔符与尾空段。[进程测试](../../cli/tests/command/input.rs)覆盖子进程在读入前退出，同时检查退出码、空 stdout 和实际诊断。测试助手只在错误码为 1 或 2 且已有 stderr 诊断时容许写线程返回 `BrokenPipe` |
| JSONata `8be5a9b` 的 `src/jsonata.js` 中的区间展开，以及 CEL-Go `114eca5` 的 `interpreter/tracing.go` | [小额度回放](../../src/eval/work.rs)从不足到刚好足够，对照完整数组与直接消费、拼接前的类型检查、转义边界。在嵌套回调中检查同一源码位置的多次访问、各层回调下标、已扣额度和实际发生的宿主事件 |
| CEL-Java `986f0868` 的 `LiteralValidator` 和 CEL-C++ `f8d2a842` 的 `regex_validator.cc` | [静态查询](../../tests/hosts/inspection.rs)覆盖未选分支、动态格式、同名宿主覆盖和原始字节范围。[命令行](../../cli/tests/command/inspect.rs)同时核对 `--inspect` 的提示、`--check` 及普通执行 |
| CEL-Rust `bf9d201` 的 `fuzz_pratt_parser.rs` | [分组预期](../../tests/syntax/precedence.rs)独立写出带符号的乘方树。[多入口测试](../../tests/syntax/composition.rs)按 UTF-8 边界截断，区分未完成的语法和已经能判断的实参数量或未知函数错误 |

### 复跑扩展探针

[复测脚本](../../tools/check_eval.py)从 Git 提交分别导出源码，给各版指定独立的构建目录，并临时加入 [Rust 探针](../../tools/probes/)。用例按固定顺序生成，不读历史日志。下列命令复现 `61b304c` 的验证，默认待测提交为 `HEAD`。

```sh
python3 tools/check_eval.py syntax --candidate 61b304c
python3 tools/check_eval.py dates --baseline fe4245a --candidate 61b304c
python3 tools/check_eval.py work --baseline cfb8f1c --candidate 61b304c
```

| 入口 | 核对内容 | 历史结果 |
| --- | --- | --- |
| `syntax` | 独立的运算符栈推导语法树，检查混用前缀和中缀的分组以及比较链的错误。另生成并截断脚本，核对解析入口、UTF-8 范围和显示后重读 | 186,624 组独立分组预期，180,000 条生成或截断的输入，其中 135,309 条通过了纯语法解析并能显示后重读 |
| `dates` | 修改日期文本或格式各个 UTF-8 边界，同一输入对照普通和优化程序，再比较两个提交的全部结果 | 63,896 组输入，616 组成功。两个提交的记录逐字节一致 |
| `work` | 在不同额度和宿主覆盖设置下比较返回值、详细错误、已扣工作量及宿主事件顺序 | 779 条脚本产生 329,280 组对照。普通和优化程序一致，两提交的记录也逐字节一致 |

日期和额度对照打印完整记录的摘要，有差异时报告第一个不同的输入。额度探针依赖求值器的内部接口，改动内部结构后需同步调整对应探针。扩展批次不计入工作区测试数，日常复测用 `cargo test --locked -p helixexpr --lib eval::work::` 和相应的集成测试。

`61b304c` 的记录摘要如下。可用它们核对同一批输入是否完整复现。

```text
dates  6e2596c1b645456ef2d4619238495fe18470bf47a11a5d4189aab2ff2ce37198
work   a2553fda645827098bf0f20c69ca8aa39cb9f75c0160dfb1f9d27d055fd34451
```

## 从 TVA 迁入的测试

基线为 TVA `5cd509f`。[来源清单](../../tests/fixtures/tva_original_tests.tsv)按 `src/libs/expr/` 下的相对路径和函数名记录原版 935 个普通 `#[test]`，同名函数按路径区分。原版的 `#[test_case]` 和命令行用例另计。

查找时先看[迁移对应表](../../tests/fixtures/tva_test_map.tsv)，未列入的按原名查[语法](../../tests/syntax/main.rs)和[运行时与函数](../../tests/ported/main.rs)。改名、换模块或合并时更新对应表，保留来源清单。例如 `functions/datetime.rs` 中的 `test_now` 现在是 `host::test_now`，函数名没变也需要登记。多个来源可以指向同一测试。

[原生检查](../../tests/support/tva_names.rs)对照测试程序实际列出的名称，报告未知来源、重复登记和找不到的目标。修改去向时还要逐条核对断言。运行 `cargo test --locked -p helixexpr --test syntax --test ported every_original_test_has_a_target` 可复核，无需检出 TVA。

迁入的命令行用例保留在 [cli/tests/tva_cli](../../cli/tests/tva_cli) 的七份 `cli_expr*.rs` 中，用 `cargo test --locked -p hxe --test tva_cli` 复跑。当前 hxe 的[进程行为](../../cli/tests/command/main.rs)和[手册命令](../../cli/tests/handbook.rs)各有独立入口。

[通用表](../../tests/fixtures/tva_cases.rs)有 896 条，[按行表](../../tests/fixtures/tva_rows.rs)有 505 条。编号从零开始，重复表达式按来源保留。用 `cargo test --locked --test tva_cases case_0000_` 单独运行第一条。短名只用于筛选，[生成器](../../tests/support/entries.rs)同时核对完整源码，按行表还核对表头和带类型的输入值。改动用例后[刷新测试入口](../../AGENTS.md#测试与迁移)。

[取消点号调用](tva.md#取消点号调用)后，按行表保留原 487 条的编号和输入。原来用点号调用的 18 条现在检查 `Syntax` 和点号位置。
编号 0487 至 0504 用相同的行和表头核对改写结果，其中 16 条返回原值，另两条仍因 `to_string` 未注册而报 `UnknownName`。
原先在多处重复的解析用例合并到[后缀测试](../../tests/syntax/postfix.rs)，同时核对原输入的报错和改写后的语法树。原有的格式化用例改查[普通调用与管道的表头](../../tests/syntax/ast.rs)，对应关系保留在迁移对应表。

按[结果列名修正](tva.md#自动生成的结果列名)更新了四个语法树测试，保留原名。浮点零显示为 `0.0`，文本换用能容纳内容的引号，普通引号中的换行显示为 `\n`。
[字面量测试](../../tests/syntax/display.rs)在每个有限的二进制浮点指数下取三个数，显示后重新解析，核对类型和值。文本测试在四种引号组合下逐对拼接反斜杠、括号、控制字符等，检查能否还原原文，并核对生成的列名。

### 重跑命令行对照

只在复查旧行为时使用上述提交构建的 TVA。原版的 `src/cmd_tva/expr.rs` 统一处理三种命令。hxe 用 [HelixTSV 读取记录和表头](../../cli/src/table.rs)，换文件或行宽变化时[重新绑定列](../../cli/src/layout.rs)，[结果文件](../../cli/src/output.rs)在首次写出或成功结束时才打开。

```sh
cargo build --locked -p hxe
python3 tools/compare_tva.py --tva ../tva/target/debug/tva
```

[对照脚本](../../tools/compare_tva.py)检查退出码、标准输出、结果文件和诊断。已知差异包括[点号调用](tva.md#取消点号调用)、[末尾分号](tva.md#程序末尾的分号)、嵌套数组的显示方式、缺列时 `print` 是否执行，以及[浮点数、空结果字段和替换目标的修正](tva.md#命令行输出修正)。新差异按[兼容性决定](tva.md)和[进程测试](../../cli/tests/command/main.rs)复核。

HelixExpr `61b304c` 与上述 TVA 基线的 1,364 条对照中，899 条成功一致，254 条失败一致，211 条差异符合预期。对照覆盖缺失子串、缺失数组及无效的其他参数，以及表格处理中出错前已写出的记录。缺失值的[现行规则](tva.md#文本截取和查找中的缺失值)见兼容性决定。

## Perl 边界用例

[独立测试](../../tests/perl/main.rs)借鉴 Perl 5.42.0 的 `t/op/` 和 `t/re/`，按本语言规范编写预期。运行 `cargo test --test perl` 可检查优化前后的结果，无须安装 Perl。

Perl 和 JSONata 的本地参考源码放在 HelixExpr 根目录的 `ref/` 下，Git 忽略此目录。两组测试都可以脱离参考源码运行。
Perl 源码来自 CPAN 的 `https://www.cpan.org/src/5.0/perl-5.42.0.tar.xz`。按同目录下的 `perl-5.42.0.tar.xz.sha256.txt` 核对压缩包后解压到 `ref/`。此次压缩包的 SHA-256 为 `73cf6cc1ea2b2b1c110a18c14bbbc73a362073003893ffcedc26d22ebdbdd0c3`。

| 参考文件 | 检查范围 |
| --- | --- |
| split.t、split_unicode.t、substr.t、index.t | [文本](../../tests/perl/text.rs)中的空字段、Unicode 标量、NUL 和区间交集。搜索通过 contains 检查是否匹配 |
| sort.t、pow.t、arith2.t | [排序与数值](../../tests/perl/order.rs)中的相同键、公共前缀、指数奇偶、整数边界与极小浮点数 |
| sprintf.t | [格式化](../../tests/perl/format.rs)中的符号、进制前缀、宽度、精度和字符计数 |
| op/lc.t | [大小写转换](../../tests/perl/text.rs)中的字符展开、词尾形式和 NUL |
| re/pat.t、re/subst.t | [正则](../../tests/perl/regex.rs)中的空匹配、可选组、重复捕获和替换模板 |
| op/join.t、op/reverse.t、op/grep.t | [数组](../../tests/perl/arrays.rs)的空字段、浅反转、映射层数和筛选结果 |
| op/cond.t、op/bool.t | [条件与逻辑](../../tests/perl/logic.rs)的优先级、短路、分支切换和解析、绑定、求值各阶段的错误 |
| op/closure.t | [闭包](../../tests/perl/closures.rs)的同名遮蔽、跨层捕获、交错调用和失败后重用 |
| op/range.t | [范围与切片](../../tests/perl/ranges.rs)的降序、空区间、端点裁剪、整数极值与求值预算 |
| op/numconvert.t、op/infnan.t | [带符号零](../../tests/perl/zero.rs)的浮点位模式、条件判断和无穷运算 |
| op/int.t | [整数转换和余数](../../tests/perl/integer.rs)的向零截断、符号、整数极值和绑定输入 |
| op/numconvert.t | [混合精度](../../tests/perl/precision.rs)的相邻整数、浮点边界、成员查找、去重与稳定排序 |

### Perl 测试目录复核

按路径和内容关键词筛查 `ref/perl-5.42.0/` 下 2979 个 `.t` 文件，结合现有回归测试选取下表场景。
筛查范围包括核心测试和随 Perl 分发的模块。计数按 HelixExpr 可独立运行的用例统计，不代表逐条移植了 Perl 断言。
本轮新增 118 条，连同前面的 177 条共 295 条。每条都检查优化前后结果，错误用例还核对 UTF-8 字节范围。

| 来源与取舍 | 新增 | 对应测试 |
| --- | ---: | --- |
| t/op/cmpchain.t、dor.t、hash.t、defined.t 的运算优先级、缺失与空值。按公共规则拒绝连续比较 | 22 | [语法与按键访问](../../tests/perl/syntax.rs) |
| t/op/exp.t、infnan.t 和 Math-Complex 的实数函数边界。复数超出类型范围 | 12 | [数学函数](../../tests/perl/math.rs) |
| Scalar-List-Utils 的 sum、min、max、reduce、zip、uniq、head-tail。采用显式初值和公共配对规则 | 22 | [列表](../../tests/perl/lists.rs) |
| t/op/length.t、t/re/charset.t、pat.t、reg_fold.t 的字符、锚点和匹配顺序。环视按非法模式验证 | 17 | [Unicode 与正则](../../tests/perl/unicode.rs) |
| Time-Local 和 Time-Piece 的闰年、年内序号、偏移和同一时刻。按 UTC 验证 | 12 | [日期](../../tests/perl/dates.rs) |
| MIME-Base64、Digest-MD5、Digest-SHA 的字节长度、填充、NUL 和 UTF-8。用 Python 标准库独立计算预期，测试运行只需 Rust | 33 | [编码与摘要](../../tests/perl/bytes.rs) |

已有的闭包、短路、切片和格式化测试继续沿用。文件、进程、信号、线程、终端和操作系统接口留给宿主。
Perl 的符号表、上下文、引用别名、原地修改、模块加载、编译器内部结构和 XS 没有对应的公共表达式接口。
不采用依赖本机时区、语言环境、随机种子或外部网络的结果。摘要测试只覆盖公共库提供的文本接口。

## JSONata 测试分组复核

本地 `ref/jsonata/` 对应 jsonata-js/jsonata 提交 `8be5a9b5156c7daeb6f57da299a92ec3b067d565`，测试分组在该仓库的 `test/test-suite/groups/` 下。
按分组审核 103 组，1416 个 JSON 文件中共有 2030 条顶层用例。下表计数来自上游，各组只计一次。
前四个主题选取场景改写为[独立用例](../../tests/jsonata/main.rs)，运行 `cargo test --locked --test jsonata` 即可检查，无需 Node 或上游源码。
同一分组也可用于检查语法，下面单独列出这些场景。

| 主题 | 上游分组 | 组数 | 用例数 | 处理 |
| --- | --- | ---: | ---: | --- |
| 记录与集合 | `function-lookup`、`object-constructor`、`fields`、`missing-paths`、`null`、`function-distinct`、`inclusion-operator`、`comparison-operators` | 8 | 126 | 关联列表的顺序、查找、去重、缺键和空值 |
| 映射与归约 | `array-constructor`、`flattening`、`hof-filter`、`hof-map`、`hof-reduce`、`hof-zip-map`、`function-zip`、`predicates` | 8 | 131 | 显式映射、筛选、配对、归约与嵌套层数 |
| 组合与作用域 | `closures`、`higher-order-functions`、`lambdas`、`function-applications`、`blocks`、`variables` | 6 | 63 | 外层关联列表捕获、返回函数与变量遮蔽 |
| 排序 | `sorting`、`function-sort` | 2 | 37 | 复合键、相同键和排序后筛选 |
| 语法与运算 | `boolean-expresssions`、`comments`、`conditionals`、`default-operator`、`encoding`、`errors`、`literals`、`numeric-operators`、`parentheses`、`range-operator`、`string-concat` | 11 | 204 | 沿用公共语法、错误和 Perl 边界测试，补充[解析器用例](#从-perl-和-jsonata-借鉴的语法测试) |
| 沿用函数测试 | `function-abs`、`function-average`、`function-boolean`、`function-ceil`、`function-contains`、`function-count`、`function-floor`、`function-join`、`function-length`、`function-lowercase`、`function-max`、`function-number`、`function-power`、`function-replace`、`function-reverse`、`function-round`、`function-split`、`function-sqrt`、`function-string`、`function-substring`、`function-sum`、`function-trim`、`function-typeOf`、`function-uppercase`、`regex` | 25 | 363 | 现有测试覆盖对应操作，保留本语言的参数、数值和正则规则 |
| 路径和变换 | `context`、`descendent-operator`、`joins`、`multiple-array-selectors`、`parent-operator`、`quoted-selectors`、`simple-array-selectors`、`token-conversion`、`transform`、`transforms`、`wildcards` | 11 | 299 | 不引入隐式上下文、路径选择器或对象更新 |
| 格式方言 | `function-formatBase`、`function-formatInteger`、`function-formatNumber`、`function-fromMillis`、`function-parseInteger`、`function-tomillis`、`template-strings` | 7 | 565 | 保留 fmt 和日期格式规则，不移植专属模板 |
| 执行模型 | `function-eval`、`function-signatures`、`partial-application`、`tail-recursion`、`performance`、`matchers` | 6 | 86 | 动态执行、类型签名、部分应用和引擎性能假设不适用 |
| 其他专用接口 | `coalescing-operator`、`function-append`、`function-assert`、`function-decodeUrl`、`function-decodeUrlComponent`、`function-each`、`function-encodeUrl`、`function-encodeUrlComponent`、`function-error`、`function-exists`、`function-keys`、`function-merge`、`function-pad`、`function-shuffle`、`function-sift`、`function-spread`、`function-substringAfter`、`function-substringBefore`、`hof-single` | 19 | 156 | 没有直接对应的接口或调用约定，不添加别名 |

`function-lookup` 的四例见[按键查找测试](../../tests/jsonata/associations.rs)。带空格的键可以按文本查找，
值为 `null` 时可用 `assoc` 确认该键仍在。JSONata 可以沿对象数组取同名字段，HelixExpr 用
`map(@rows,r=>lookup(@r,@key))` 逐行查找，保留顺序和重复值。传入编号数组等结构不合的值时，
JSONata 的相应用例没有结果，HelixExpr 报 `Type`。

## 从 Perl 和 JSONata 借鉴的语法测试

补充语法测试前，借鉴 Perl 的测试有 295 项，借鉴 JSONata 的有 34 项，多从求值结果检查行为。
有些分组错误不改变结果，例如 `-3**3` 和 `(-3)**3` 都得到 −27。前者的语法树根节点是一元负号，后者是乘方。
测试直接比较 `ast::parse` 返回的语法树。[表达式显示](../../tests/syntax/display.rs)另查必要的括号和表头。

当时的语法测试保留原来 234 项的全部测试名，新增 528 项，合计 762 项。
下表只统计当时新增的语法测试。
原有用例中有一条对 `"hello\nworld"` 同时接受换行和字面上的 `\n`。现按[文本规则](../spec/syntax.md#文本)只接受换行，
另查 `q(\n)` 保留反斜杠和字母 n。`&&` 和 `||` 也补查了报错的具体位置。

| 测试 | 新增 | 参考用例 | 在 HelixExpr 中检查什么 |
| --- | ---: | --- | --- |
| [优先级与结合方向](../../tests/syntax/precedence.rs) | 417 | Perl `t/op/cmpchain.t`、`t/op/pow.t`，JSONata `numeric-operators`、`parentheses` | 20 种二元运算符两两组合，另查一元运算、乘方与后缀调用 |
| [分词](../../tests/syntax/tokens.rs) | 38 | Perl `t/base/lex.t`、`t/base/num.t`、`t/comp/multiline.t`，JSONata `literals`、`comments`、`boolean-expresssions`、`token-conversion` | 区分数字中的小数点与单独出现的点号、引号内外的注释、转义与原文、保留字与带引号的名字 |
| [分组与作用域](../../tests/syntax/grouping.rs) | 15 | Perl `t/op/closure.t`，JSONata `blocks`、`variables`、`function-applications`、`lambdas` | 核对括号改变的绑定范围、返回函数的调用顺序、字段与调用的结合，以及管道占位符的归属 |
| [错误定位](../../tests/syntax/diagnostics.rs) | 58 | Perl `t/comp/parser.t`，JSONata `errors`、`test/parser-recovery.js`、`test/implementation-tests.js` | 截断后再补全、错用定界符、重复声明、检查调用，以及模板中第二次插值的 UTF-8 字节范围 |

400 组二元运算符都检查显式左、右分组。去掉括号后，12 个比较符之间的 144 组组合须在第二个比较符处报 `Syntax`，
包括数值和文本比较混用的情形。其余 256 组按[优先级表](../spec/operators.md#分组规则)构造预期语法树，还比较优化前后的类型和值。

JSONata 的两个 JavaScript 文件在前述 2030 条 JSON 用例之外。HelixExpr 遇错即停止，借鉴其中的输入和定位方法，不生成带错误节点的语法树。
例如 `@订单:` 报 `Syntax`，范围为 `8..8`，补成 `@订单:价格` 后两个入口都能解析。
`ast::parse` 允许尚未注册的函数，`helixexpr::parse` 还检查函数名和参数数量。模板中的名字到绑定时才检查是否有对应输入。
运行 `cargo test --locked -p helixexpr --test syntax` 即可复核，无需两个上游的源码或运行时。

### 用临时改动检验测试

从 `76be236` 导出临时副本，将原语法测试改名为 `original`，并列放入本轮的 `syntax`。
每次只改 `src/parser.rs` 的一条规则，运行 `cargo test --workspace --locked --offline --no-fail-fast`，再恢复原实现。
下表是失败项数。两组都包含原有的 234 项语法测试，不能把两列相加。改动前及全部恢复后，两列均为零。

| 临时改动 | 原工作区 3071 项 | 新版语法测试 762 项 |
| --- | ---: | ---: |
| 将取余降到加减的优先级 | 0 | 4 |
| 报输入结束位置前先去掉末尾空白 | 0 | 2 |
| 构造语法树时退出嵌套管道后清空外层占位符状态 | 0 | 2 |
| 乘方改为左结合 | 6 | 3 |
| 将文本比较移到更高一级，连续比较检查仍只覆盖原来那一级 | 1 | 109 |
| 把 `q(\n)` 中的 `\n` 解释为换行 | 2 | 2 |
| 名字首字符后的字母和数字限于 ASCII | 8 | 15 |
| 重复形参和记录字段改报 `Syntax` | 4 | 3 |

## 优先级和求值顺序

[取消点号调用](tva.md#取消点号调用)后复查了[分组规则](../spec/operators.md#分组规则)。检查分组时先比较语法树，再用普通程序和优化后的程序核对结果、首次错误和实际执行的调用。
例如 `-5 * 2` 按两种顺序算都得 −10，只有语法树能直接看出负号作用在哪一项。换成 `+null * emit(2)`，正号先报错就不会调用 `emit`，而 `+(null * emit(2))` 会先调用它再在乘号报错。

| 参考项目与测试 | 取用的场景 | 本仓库的检查 |
| --- | --- | --- |
| Perl 5.42.0 的 `t/op/cmpchain.t`、`not.t`、`pow.t` | 在比较之间插入其他运算，改变逻辑非、负号和乘方的位置 | [运算符组合](../../tests/syntax/precedence.rs)同时检查比较能否分属不同层，以及两个比较显式分组后能否求值 |
| JSONata `8be5a9b` 的 `numeric-operators`、`parentheses`、`function-applications`、`lambdas` | 把字段放到运算符两侧，连续调用、传值和绑定 | [分组对照](../../tests/syntax/grouping.rs)移动括号，检查哪些写法改变结果，哪些写法必须加括号 |
| CEL 一致性用例 `0f664b3` 的 `integer_math`、`fp_math`、`logic` | 调整整数和浮点运算次序，改变条件的左右位置 | [分组对照](../../tests/syntax/grouping.rs)覆盖中间溢出、舍入和零的符号，[调用顺序](../../tests/conformance/evaluation.rs)按本语言从左到右的短路规则断言 |
| CEL-Go `114eca5` 的 `parser/unparser_test.go` 和 CEL-Java `986f0868` 的 `PrattParserTest` | 连续一元符号、混合运算、注释和长逻辑式 | [前缀和后缀](../../tests/syntax/precedence.rs)、[分词](../../tests/syntax/tokens.rs)与[诊断](../../tests/syntax/diagnostics.rs)区分 `4--4.1` 和 `4 - -4.1`，核对缺少操作数时报错的字节位置 |
| CEL-Go 的 `parser/parser_test.go` 和 CEL-C++ `f8d2a842` 的 `parser/parser_test.cc`、`parser/internal/pratt_parser_test.cc` | 改变链的方向和最深子项的位置，增减分组括号 | [长链与嵌套](../../tests/syntax/chains.rs)采用[本实现的深度上限](../spec/diagnostics.md#深度)，分开检查最后一个合法输入和再加一步的报错 |
| CEL-Rust `bf9d201` 的 `even_unary_operators_visit_child_once` | 连续嵌套成对的前缀 | [调用顺序](../../tests/conformance/evaluation.rs)用 30 对负号或 `not` 包围一次宿主调用，检查只执行一次。这里 `not not 7` 得布尔值 `true` |

### 怎样复测组合

[测试表](../../tests/syntax/precedence.rs)按手册独立列出全部二元运算符、优先级及用 5 和 2 计算时的预期值。新增 `BinaryOp` 变体时，穷举匹配会提示补表。
二元运算符两两排列有 400 项，再插入一个运算符得到 8,000 项。每项可单独运行。三运算符组合中，3,104 项按四个操作数的五种分组之一显式加括号对照，4,896 项在同一层的第二个比较符处报 `Syntax`。
例如 `5 < 3 + 2 < 1` 仍有两个同层比较，`5 < 3 and 2 < 1` 则是两个独立比较。前缀 `not` 也能引入新的比较层，另查 12 × 12 种内外比较符。

参考 CEL-Go 的 `parser/unparser_test.go`，在上述组合中加入显示后重新解析的检查。400 对运算符各检查两种分组和所需的括号。8,000 组三运算符各检查五种分组，共 40,000 棵树。对每棵树，先检查显示后能否解析回原树，再逐对去掉显示中的括号。每去掉一对，分组必须改变或表达式必须变成非法。
[单独的显示用例](../../tests/syntax/display.rs)覆盖负号、`not`、后缀、管道、重复绑定和 Lambda。[命令行测试](../../cli/tests/command/headers.rs)把生成的 TSV 交给第二个 hxe，检查行数和按名取列。

迁入的 `test_complex_nested_expr` 和 `test_lambda_with_complex_body` 保留原树和测试名。原预期省略了乘号右侧加法的括号，现按[已确认的列名规则](tva.md#自动生成的结果列名)保留，并重新解析核对语法树。

```sh
cargo test --locked -p helixexpr --test syntax precedence::
cargo test --locked -p helixexpr --test syntax _lt_add_lt_expects
cargo test --locked -p helixexpr --test syntax -- display:: grouping:: chains:: tokens:: diagnostics::
cargo test --locked -p hxe --test command headers::
cargo test --locked -p helixexpr --test conformance -- grouping_and_ nested_prefix_pairs
```

### 哪些错误能被发现

以已取消点号调用、补测前的工作区为基线，在临时副本中每次改错一条规则，复测后恢复。12 种改动都能被新增测试发现。
其中下列 5 种改动能通过基线的全部 5,507 项工作区测试。表中列出能分辨每种改动的示例。这些改动只用于检验测试。

| 临时改动 | 能区分的输入 | 正确分组或报错 |
| --- | --- | --- |
| 一元正号把乘除取余也读入操作数 | `+5 * 2` | `(+5) * 2` |
| 一元负号把乘除取余也读入操作数 | `-5 * 2` | `(-5) * 2` |
| 函数值调用的优先级低于乘方 | `5 ** (x=>@x)(2)` | `5 ** ((x=>@x)(2))` |
| 字段访问的优先级低于乘方 | `5 ** [['n',2]]:n` | `5 ** ([['n',2]]:n)` |
| 允许在未分组的管道后追加实参 | `[x=>@x+1] \| first()(2)` | 在 `(2)` 的左括号报 `Syntax`，调用返回的函数要先给管道加括号 |

其余 7 种改动也能被原有测试发现。它们涉及 `not` 在比较或逻辑与处提前或延后结束、绑定后直接接运算、管道后直接接逻辑运算、乘方改成左结合、Lambda 体在管道前结束，以及只用最后一项计算树深。
