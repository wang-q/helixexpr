# 测试来源与复测

[维护与验证](README.md) · [钻石样本](#钻石样本) · [航班样本](#航班样本) · [日期对照](#用-lubridate-复核日期计算) · [函数与宿主](#函数共享值和宿主边界) · [库函数对照](#提取库函数后的求值和开销) · [HXS](#hxs-语法对照) · [TVA 回归](#从-tva-迁入的测试) · [Perl 边界](#perl-边界用例) · [JSONata 分组](#jsonata-测试分组复核) · [语法测试](#从-perl-和-jsonata-借鉴的语法测试) · [优先级](#优先级和求值顺序)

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

## 用 lubridate 复核日期计算

[日期测试](../../tests/functions/datetime.rs)检查返回值和错误位置，[宿主测试](../../tests/hosts/namespaces.rs)检查名字解析和时钟注册。常规测试无需 R 或 `ref/`。独立对照使用 R 4.4.2、[lubridate 1.9.5.9000](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/DESCRIPTION#L1-L4) 和 timechange 0.4.0。在仓库根目录运行以下命令，[脚本](../../tools/probes/lubridate.R)会打印实际版本。

```sh
cargo build --locked --release --bin hxe
Rscript --vanilla tools/probes/lubridate.R target/release/hxe
```

构造日期、求月长、取星期几、平移和取整这五项还会用[早期脚本原型](../../tools/probes/date-candidates.hxe)对照合法样本。传两个程序路径时，旧版（如 `bdb25ad`）在前，运行读取、格式化和原型。现版在后，运行内置日历运算和字段提取。

| 对照范围 | 独立预期和核对结果 |
| --- | --- |
| 2000 至 2399 年的 146,097 天 | 每天核对七个 UTC 字段、星期、ISO 周标签和周一起点。用 [`isoyear`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L73-L86) 和 [`isoweek`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-week.r#L36-L51) 组合周标签，有 687 天的 ISO 周年与公历年不同 |
| 同一周期的 4,800 个月 | R 逐日筛出每月最后一个周五，与[从月末倒推](../examples/records-and-statistics.md#last-friday-of-each-month)的结果一致。用 [`wday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L63-L109) 和 [`floor_date`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/round.r#L187-L207) 时显式指定 `week_start = 1` |
| 2024 年 3 月 1 日偏移量 `+05:45` 的 86,400 个整秒 | 前 20,700 个时刻落在 UTC 的 2 月 29 日。逐秒核对字段。`POSIXct` 无法保留闰秒，也可能把最后一纳秒舍入到次日，脚本为这些边界单独写出预期值 |
| [航班跨日和跨周](../examples/flights.md#航班跨日和跨周) | 核对 27,004 个计划时刻和每周起点，26,483 个实际时刻换算回纽约钟点后与 `dep_time` 一致，另有 521 条缺项。用 [`with_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L29-L52) 保持时刻不变，[`force_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L110-L131) 保留钟面读数会改变时刻 |

### 参考函数的取舍

- **读取格式。** [`parse_date_time`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L624-L690) 默认会[从样本猜格式](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/guess.r#L241-L310)。候选顺序为 `c("mdy HM","dmy HM")` 时，首行 `01/02/2024 00:00` 会随第二行是 `12/31/2024 00:00` 或 `31/12/2024 00:00` 分别读成 1 月 2 日或 2 月 1 日。脚本给 hxe 每行传入明确格式，再倒序复测。旧 `strftime` 的接受范围见[迁移对照](migration.md#将日期函数迁入-date)。
- **构造日期。** 对 1900 年 2 月 29 日，[`make_date` 和 `make_datetime`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L85-L136) 分别返回 `NA` 和 3 月 1 日零点。`date:make` 借鉴前者的[月内日检查](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/src/datetime.c#L160-L199)和后者的 UTC 零点约定，非法日期报 `Domain`。`date:days_in_month` 借鉴 [`.days_in_month(m,y)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L113-L133)，直接接收两列，参数按年、月排列。
- **读取字段。** [`year`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L23-L35) 也能取 `Period` 的年分量，[`month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L32-L53) 可以给出标签。HelixExpr 的[字段函数](../functions/datetime.md#提取-utc-字段)统一从一个时刻取整数。年内日序像 [`yday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L135-L142) 一样从 1 数起。对照整秒时，脚本只取 [`second`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-second.r#L20-L32) 结果的整数部分。
- **平移时刻。** [`dminutes`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/durations.r#L320-L328) 将分钟换成秒，再把[时长加到时刻上](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-addition.r#L16-L36)。`date:add_seconds` 适用于这类固定时长。推算当地次日同一钟点还要处理夏令时，[按月推算](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-m+.r#L123-L151)还要规定目标月缺少这一天时如何处理。
- **组合已有函数。** ISO 周年和周数配套格式化，闰年用二月天数判断。[今天](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L38-L52)取决于时钟和时区，[季度](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-quarter.r#L11-L40)还要选定财年起点。这五项沿用[常用日历计算](../functions/datetime.md#常用日历计算)中的组合写法，不增设函数。

## 函数、共享值和宿主边界

给每个内置函数选一组能看出实参顺序的输入，在[调用样例表](../../tests/functions/dispatch.rs)中逐个写出实参和预期值。
同一行会生成普通调用、管道省略首参和逐个位置填入 `_` 的写法。另将全名存进变量和数组后调用。短路分支另查参数数量上下界，宿主注册同名函数后再查签名和实际调用。
样例表与[函数索引](../functions/README.md)核对名字和顺序，[签名测试](../../src/handbook.rs)再把索引与注册表核对。

在 `afd68ed` 的 124 个内置函数中，116 个能[按全名传值](../spec/functions.md#注册函数的全名)，分别为 `std` 69 个、`str` 32 个、`date` 15 个。其余八个是短路的 `if`、`default` 和六个可变参数函数 `fmt`、`min`、`max`、`concat`、`str:concat`、`zip`。加上标准环境的 `print` 和 `eprint`，两个注册表共有八个可变参数函数。时钟 `date:now` 由宿主启用后可以传值。

| 参考测试 | 在 HelixExpr 中核对什么 |
| --- | --- |
| CEL-Java `986f0868` 的 `CelLateFunctionBindingsTest`，CEL-C++ `f8d2a842` 的 `function_registry_test.cc` | 同名宿主签名不符时不能退回内置函数。分别检查解析时查询签名的次数、运行时缺少实现的错误和回调收到的值 |
| CEL 的 `comparisons`、`conversions`、`timestamps`，CEL-Java 的 `ComparisonFunctionsTest` | [比较](../../tests/language/comparisons.rs)先写好等价组及顺序，再交换两侧，分别检查比较、排序、去重、成员判断和极值。保留大整数、负零和相差一纳秒的时间。[宿主取值](../../tests/hosts/inputs.rs)区分读取浮点数、数值转浮点数与转整数 |
| CEL-Go `114eca5` 的 `mutability_test.go`、`comprehension_slots_test.go`、`runtimecost_test.go` 和 `runtimememory_test.go` | [回调](../../tests/functions/callbacks.rs)保存每一步的旧值，核对遮蔽、短路和访问顺序。[工作量](../../tests/language/work.rs)分别耗尽在访问、执行和保存结果时的额度。[共享值](../../tests/hosts/sharing.rs)检查状态提交失败后能否重试 |
| CEL 的 `string_ext`、`regex_ext`，CEL-Rust `bf9d201` 的 `extensions/strings.rs`，JSONata 的 `function-substring`、`function-split` 和 `regex` | [文本](../../tests/functions/text.rs)区分空白和不可见字符，用更宽的整数算出截取区间。[正则](../../tests/functions/regex.rs)让同一个程序依次收到有效、无效和不匹配的模式 |
| Perl 5.42.0 的 `op/sprintf.t`、`op/range.t` 和 JSONata 的 `range-operator` | [格式化](../../tests/functions/formatting.rs)交叉检查类型码、值类型和三种括号。[浮点序列](../../tests/functions/sequences.rs)检查端点附近的舍入、步长失效和非有限输入 |
| Perl 5.42.0 的 `cpan/Scalar-List-Utils/lib/List/Util.pm` 中的 `minstr`、`maxstr` 和 `reduce` | [文本极值](../functions/text.md#strmin-和-strmax)按字典序选取，固定两个文本参数，便于直接传给 `reduce` 和 `scan`。[成对比较](../../tests/language/comparisons.rs)覆盖公共前缀、组合字符和混合类型 |
| Gleam 的[成员访问](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/type_/expression.rs#L1194-L1316)区分模块成员和记录字段 | [名字空间语法树](../../tests/syntax/namespaces.rs)区分注册全名 `str:len` 和字段 `@str:len`。[宿主分隔符](../../tests/hosts/namespaces.rs)核对 `str:len("上海"):30` 中两个冒号的归属 |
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

[`syntax` 探针](../../tools/probes/syntax.rs)按固定种子扩充输入，保留前面批次的顺序。最初的 180,000 条之后，每批再加 60,000 条，依次加入复合语句、字段管道、命名选项和调用签名检查。最后一批包含未注册函数、未声明或重复的选项、选项内的调用和管道占位符。移除中缀文本比较后，生成器用 `>=` 和 `<` 补齐六个比较符。用 `python3 tools/check_eval.py syntax` 跑完 420,000 条，普通解析和带结果树的解析均接受 264,273 条，纯语法树有 305,119 条可显示后重读。

[命名选项的求值测试](../../tests/language/options.rs)按四个选项的声明顺序独立计算预期。任选其中几项显式传入，连同省略全部选项共 65 种顺序。用三个位置实参值和七种调用写法组成 1,365 组输入，对照普通与优化程序。[宿主测试](../../tests/hosts/named_arguments.rs)用同一组调用对照 Rust 注册函数、直接绑定的 Lambda 和字段中的闭包。

复测[固定位置参数](migration.md#固定位置参数和命名选项)时运行 `python3 tools/check_eval.py work --baseline c93e3ef`。只对照签名检查顺序调整前后的求值时，基线换成 `ed7ffd6`。[`work` 探针](../../tools/probes/work.rs)在两版都写明起点，旧版和按位置接收步长的宿主用等长空格替代 `step=`，让实参的错误范围仍可逐字节比较。779 条脚本的 329,280 组记录完全一致。

用 `python3 tools/check_eval.py work --baseline 93c970e` 复测[字符串库](migration.md#字符串库的全名和文本参数)。新版内置调用写 `str:split` 和 `str:regex_*`，旧版及注册了同名函数的宿主使用短名。对照前按全名脚本的前缀位置换算错误和调用帧的字节范围。779 条脚本的 329,280 组记录一致，覆盖普通和优化程序的工作量、返回值、失败位置与宿主调用顺序。

以 `0c3109b` 为基线复测[数组和文本操作](migration.md#区分数组操作和文本操作)时，`work` 保留旧脚本以暴露语义变化。两版各自的 329,280 组记录中，普通程序与优化程序均一致。跨版本只有两条脚本的内置调用发生变化。`concat(null,[1,2])` 现在跳过缺失数组，额度足够时得到 `[1,2]`。`first(split(concat('',''),','))` 现在在 `concat` 报 `Type`，拼接空文本须用 `str:concat`。宿主覆盖时结果不变。

日期和额度对照打印完整记录的摘要，有差异时报告第一个不同的输入。额度探针依赖求值器的内部接口，改动内部结构后需同步调整对应探针。扩展批次不计入工作区测试数，日常复测用 `cargo test --locked -p helixexpr --lib eval::work::` 和相应的集成测试。

以下摘要用于核对复测输入。`work` 原始批次使用迁移前的探针。改用显式起点后，复测 `cfb8f1c` 与 `61b304c` 得到的摘要与新旧签名对照一致。

```text
dates  6e2596c1b645456ef2d4619238495fe18470bf47a11a5d4189aab2ff2ce37198
work   a41fda3f3faf88d4852438b96c257c5f4ebf7d77d9ae353bfa7c8d9898bfa2dd
work (original)  a2553fda645827098bf0f20c69ca8aa39cb9f75c0160dfb1f9d27d055fd34451
```

### 按键操作对照

[施瓦茨转换和按键极值探针](../../tools/probes/keys/)用同样四张成绩单检查排序、并列时选中的记录和实际取键顺序。进入 `tools/probes/keys/`，只需准备要复跑的那一行所用的运行时。工作区构建和测试不依赖这些工具。

| 实现和脚本 | 本次版本 | 命令 |
| --- | --- | --- |
| [Perl](../../tools/probes/keys/perl.pl) | 5.42.0 | `perl perl.pl` |
| [Racket CS](../../tools/probes/keys/racket.rkt) | 8.18 | `racket racket.rkt` |
| [Clojure](../../tools/probes/keys/clojure.clj) | 1.12.8 | `java -cp "$CLOJURE_CP" clojure.main clojure.clj` |
| [jq](../../tools/probes/keys/jq.jq) | 1.8.1 | `jq -nc -f jq.jq` |
| [Elixir](../../tools/probes/keys/elixir.exs) | 1.18.3 | `elixir elixir.exs` |

Clojure 的类路径见 [Lisp 容器对照](#lisp-容器对照)。原始输入顺序为 `BACD`，按数值升序得到 `CDBA`。jq 的标准错误应依次打印四轮 `BACD`，分别对应排序、取最小项、取最大项和去重。比较时反复调用取键函数的排序可能出现不同的调用次数，脚本只检查这类排序的结果。

[复测脚本](../../tools/probes/keys/rosetta.py)从在线目录读取最长递增子序列、Dijkstra、最长公共子串和最大连续子段和，以及最大连续子段和的线性扫描对照。在原生和 WASI 演示程序上对照独立算法。四题共用 2,549 组输入，包括为 Dijkstra 扩充的 68 组空图、单节点、不可达和有向图。最大子段和的两种写法分别核对相同的 1,094 组普通输入和单个最小整数，穷举写法还检查累加溢出的错误范围。最长递增子序列另与[前驱下标试验](../../tools/probes/storage/lis-predecessors.hxe)对照，覆盖 1,094 组小输入和 300、320 项的严格递增输入。两种写法在 300 项时均成功，320 项时只有保留路径的公开示例在额度内完成。

脚本还核对了[领先者和并列者](../../tools/probes/keys/selection-reduce.hxe)。按集合顺序给 20 个键预先标注 17 个等级，取空输入、所有单项和有序对，另从中选 9 个键组成全部有序三元组，共 1,150 组。对照排序首尾、最高组的首项与全部成员、逐步比较新旧两条记录的结果。只输出原下标，避免把 `NaN` 和时间转为 JSON 时改变类型。

```sh
python3 tools/pages.py
python3 tools/probes/keys/rosetta.py
```

用 `--compare-sort` 加测[四道旧例](../../tools/probes/keys/selection-sort.hxe)和[用闭包替换排序](../../tools/probes/keys/selection-reduce.hxe)的写法。这个对照保留原来的 2,481 组输入，并检查旧例对最小整数取负时的溢出。历史试验中的 `min_by` 和 `max_by` 未采用。手头有该试验版时，可以用 `--candidate` 复跑原来的对照。若要用另一份现行求值器复测，则使用 `--playground`。这两个选项都可重复传入原生程序或 `.wasm` 文件。

### 复用航班排序键

前七日的 6,099 条航班使用 `date:parse` 把时刻文本转为排序键。只排序时，直接用 `sort_by` 比单独保存键列更省空间。还要统计各时刻次数时，复用键列省去 6,099 次解析，两轮中位用时由 5.32、5.01 毫秒降至 4.15、3.82 毫秒，堆峰值从 1.35 MB 增至 1.48 MB。
用 [bench_keys.py](../../tools/bench_keys.py)核对每个行号、键和计数。数据来自[航班样本](#航班样本)，耗时包含进程启动、拆列、求值和输出。这组数字只适用于测过的时刻解析任务。

### 反复查航线对照

从前七日航班得到 186 个航线组，再比较查询 1、64 和 512 次时的反复 `lookup`、排序后二分和批量分组。后两组查询包含未命中的键，512 次覆盖全部航线并包含重复项。另用 256、1,024 和 4,096 个合成键比较重复查询。计时前逐字节核对查询的顺序和每一组的原行下标。Linux x86_64 上用 release 版 hxe 跑两轮，次序交错，每轮各预热三次，再取 21 次整进程测量的中位数。

```sh
cargo build --locked --release --bin hxe
python3 tools/bench_lookup.py
python3 tools/pages.py
python3 tools/probes/storage/lookup.py
```

[批量匹配](../../tools/probes/storage/lookup-batch.hxe)保留查询次序、重复查询和第一次取得的原键。原生与 WASI 对照检查嵌套数组、`NaN`、`null`、大整数和浮点键，以及未匹配和匹配到空值的区别。另验证 4,096 个键、256 次查询时逐次 `lookup` 超限，而批量分组能返回正确结果。

### 直接聚合对照

[点积示例](../examples/sequences-and-matrices.md#dot-product)对应的实测对照保存映射数组和直接累积的两个 release 版本。内存用 `heaptrack` 测量单次求值，耗时用相同的命令行和多行输入测量，记录整进程峰值和用时。复测时给 `--baseline` 传入改动前的二进制。

```sh
cargo build --locked --release --bin hxe
python3 tools/bench_rows.py --suite heap --case 'dot/*' --case 'mapped/*' --baseline /path/to/baseline/hxe
python3 tools/bench_rows.py --suite matrix --case 'aggregate/mapped-*' --rounds 17 --baseline /path/to/baseline/hxe
cargo test --locked -p helixexpr --test functions mapped_aggregates_match_materialized_arrays
cargo test --locked -p helixexpr --lib direct_map_aggregates_preserve_work_and_failures
```

数值对照按固定序列生成 4,096 组输入，覆盖宽整数、空值、浮点零与次正规数、中间溢出和无穷。比较 `sum`、`mean` 的结果类型和浮点位值，两个 NaN 视为相同结果。另一项测试在相同源码上强制先建数组，从零逐级增加工作额度，对照首次错误、原始字节范围、回调输出顺序和已使用的额度。

### 增长中的数组对照

沿用 [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers)的递推，对照单数组和分块数组。先构建站点，再复跑脚本。

```sh
python3 tools/pages.py
python3 tools/probes/storage/hamming.py
```

脚本从站点目录读取单数组示例，用[试验脚本](../../tools/probes/storage/chunked-hamming.hxe)执行分块写法。两者都与枚举 2、3、5 的幂的乘积所得的结果逐项比较。原生和 WASI 都要在 1,500 项时重现单数组超限，块宽 64 时核对 1,500、1,691、4,096 和 6,144 项。块宽 32 也核对 6,144 项，两种块宽均在 8,192 项时超限。用小块另外核对恰好填满、换块、从同一个旧值派生两个新值，以及闭包读取追加前的值。也可用 `--playground` 加测其他演示程序。

### 矩阵形状对照

多步矩阵试验用 `[列数,行数组]` 传递已验证的形状。[复测脚本](../../tools/probes/storage/matrix.py)把 `A B`、`(A B) C`、两次转置后的结果和 `Cᵀ (A B)ᵀ` 都与独立的下标算法比较。四个维度从 0 到 3 取遍，另测 14 组非法输入、维度不相容和混合整数与浮点的正常乘法。

```sh
python3 tools/pages.py
python3 tools/probes/storage/matrix.py
```

### 遍历终止对照

提前终止试验记录输入读取、步进和谓词的调用顺序，并比较停止时保留哪一个状态。下表的脚本均核对独立预期。

| 脚本 | 实测版本 | 复跑命令 |
| --- | --- | --- |
| [Elixir](../../tools/probes/stop/elixir.exs) | 1.18.3 | `elixir tools/probes/stop/elixir.exs` |
| [Clojure](../../tools/probes/stop/clojure.clj) | 1.12.8 | `java -cp "$CLOJURE_CP" clojure.main tools/probes/stop/clojure.clj` |
| [Rust](../../tools/probes/stop/iterator.rs) | 1.100.1 | `rustc --edition 2024 tools/probes/stop/iterator.rs -o target/stop-iterator && target/stop-iterator` |
| [Racket](../../tools/probes/stop/racket.rkt) | 8.18 | `racket tools/probes/stop/racket.rkt` |
| [jq](../../tools/probes/stop/jq.jq) | 1.7.1、1.8.1 | `jq -nce -f tools/probes/stop/jq.jq` |
| [Haskell](../../tools/probes/stop/Fold.hs) | GHC 9.10.3 | `runghc tools/probes/stop/Fold.hs` |
| [JavaScript](../../tools/probes/stop/iterator.mjs) | Node.js 24.22.2 | `node tools/probes/stop/iterator.mjs` |
| [Gleam](../../tools/probes/stop/gleam_fold.gleam) | 1.12.0，标准库 0.61.0 | 将脚本作为 `src/gleam_fold.gleam` 放入使用该标准库的项目，再运行 `gleam run -m gleam_fold` |

Clojure 的类路径见 [Lisp 容器对照](#lisp-容器对照)。jq 1.8.1 从 `4467af7` 构建。Rust 和 Racket 的脚本还核对停止时是否读了下一项。Haskell 和 jq 用会报错的尾部检验是否真的停止读取。

```sh
python3 tools/pages.py
python3 tools/probes/stop/rosetta.py
```

最后一条用 [Python 预期](../../tools/probes/stop/rosetta.py)核对终值及步数。511 组括号配对、289 组最大公约数和 1,705 组预算前缀使用[区间递归](../../tools/probes/stop/fold.hxe)。现版用 `scan` 接 `take_until` 另外核对这 511 组括号配对和 200 组冰雹数列。从 27 出发时，还核对全部 111 次步进的输出。另查 `take` 放在 `scan` 前后的步进顺序及错误范围，并用[按需读取的闭包](../../tools/probes/stop/pull.hxe)比较何时能跳过尾部。用 `--playground` 可指定原生或 WASI 演示程序。若有支持四实参候选语义的独立试验版，可以用 `--candidate` 指定其演示程序来复测所有题目和边界。两个选项均可重复，常规构建和测试无需安装参考语言。

### Scala 的遍历和递推

[ScalaStop.scala](../../tools/probes/stop/ScalaStop.scala) 用 Scala 2.13.18 复核了遍历、截取和递推。脚本核对普通数组式求值与按需求值的顺序，比较 `takeWhile` 和 `span` 对边界项的处理。用 `take(0)` 至 `take(6)` 检查 `Iterator.iterate` 和忽略输入值的 `scanLeft`，同时核对结果和步进次数。`List.unfold` 的用例验证完整递推是否保留初值和终值。

```sh
mkdir -p target/scala-stop
scalac -d target/scala-stop tools/probes/stop/ScalaStop.scala
scala -cp target/scala-stop ScalaStop
```

### 显式按需遍历

本节保留显式启用按需遍历的历史试验。现行语义由[条件截取](../functions/higher-order.md#提前截取管道结果)确定，此原型未采用。试验用 [Kotlin](../../tools/probes/stop/SequenceStop.kt)、[Java](../../tools/probes/stop/StreamStop.java)和 Python 对照已经存在的序列接口。实测 Kotlin 2.1.21、OpenJDK 8u442 和 Python 3.11.11。下面两组命令分别用 Kotlin 编译器和 JDK 8 复跑 JVM 对照。

```sh
kotlinc tools/probes/stop/SequenceStop.kt -include-runtime -d target/sequence-stop.jar
java -jar target/sequence-stop.jar

mkdir -p target/stream-stop
javac -d target/stream-stop tools/probes/stop/StreamStop.java
java -cp target/stream-stop StreamStop
```

[Python 入口](../../tools/probes/stop/sequence.py)同时核对 `itertools` 和 [HelixExpr 闭包试验](../../tools/probes/stop/sequence.hxe)。闭包试验让 `take`、`take_while`、`take_until` 直接返回数组。它用独立预期检查 1,705 组预算前缀与 128 条冰雹数列，并单独检查回调次序、截取后接数组操作、重复遍历、错误范围和额度。冰雹数列每轮最多比较 32 个起点，避免同一次程序为过多轨迹共用一份额度。无需修改求值器或安装参考语言即可复测闭包版本。

针对[逐项处理与截取](../spec/functions.md#逐项处理与截取)，入口还比较普通调用、管道、占位符和先绑定扫描结果的行为。内置调用和闭包原型同时核对预算前缀的 1,705 组预期，另查输入构造错误、尾部步进错误和取得谓词时的输出。带映射、筛选和展开的管道也用 Python 核对 1,705 组预期，包括空输入和截取在一次展开中途结束的情况。

```sh
python3 tools/pages.py
python3 tools/probes/stop/sequence.py
```

## 提取库函数后的求值和开销

从 `3c072d9` 开始的函数组合评审用两类任务检验已有机制。[历史查询](../examples/grouping.md#把历史查询放进一个库)用关联列表公开多个闭包，共享路径配置。[窗口统计](../examples/flights.md#每个窗口有几条观测)用命名选项传递步长，用定长解构检查结果行宽。这两项任务沿用普通数组和函数值，暂缓新增容器、扩展解构和专门的模块导出语法。

按需计算备用值时传入零参数函数，提前结束遍历时在库内截取。保留 `take` 对完整输入的检查，避免漏报尾部错误。这轮没有引入惰性参数、宏、新的短路运算符或序列类型。

在仓库根目录复测[提取函数](../spec/functions.md#提取函数时哪些行为会变化)前后的输出、首个错误和工作量。下面两组工作量由 [`expr_eval missing`](../../examples/expr_eval/missing.rs) 在 `afd68ed` 上复核，包含读取输入值和执行入口程序，不计文件读取、库初始化或宿主整理行序。程序在优化前后都要得到独立算出的预期结果，消耗的工作量也须相等。

```sh
cargo test --locked --test conformance -- invalid_field_call_order callback_selection closure_resolution overriding_default across_a_function_boundary extracting_a_pipeline
cargo test --locked --test hosts -- field_history sample_stats
cargo run --locked --release --example expr_eval -- missing
```

### 库内停止与返回后截取

[求值顺序测试](../../tests/conformance/evaluation.rs)用 `emit` 记录事件。对 `[1,2,3]` 逐项读取正数，谓词记录相反数，在 2 处停止。直接连接 `map` 和 `take_until` 或把两步一起封装时，顺序为 1、−1、2、−2。只封装 `map` 时，顺序为 1、2、3、−1、−2。把 3 换成无法转为整数的文本，前两种写法成功，后一种在第一次执行谓词前失败。另测[闭包跨注册表调用](../../tests/conformance/hosts.rs)时的目标选择和宿主覆盖。

[历史查询库](../examples/grouping.md#把历史查询放进一个库)在 5,000 条记录中查找最近一次填写的 `point`。除了指定的那一条写入 `null` 外，其余记录都缺键。前两种写法从新到旧读取，分别用 `@point:through(x=>true)` 和 `@point:values() | take_until(x=>true)`。最后一种传入原时间顺序，在库内反转。

| 从新到旧首次填写 | 库内停止 | 返回后截取 | 从旧到新传入 `latest` |
| --- | ---: | ---: | ---: |
| 第 1 条 | 5,177 | 145,142 | 10,176 |
| 第 2,500 条 | 75,149 | 145,142 | 80,148 |
| 第 5,000 条 | 145,149 | 145,142 | 150,148 |
| 全部缺键 | 145,127 | 145,123 | 150,130 |

命中越早，库内停止省去的字段查找越多。全部缺键时三种写法都要读完记录。选用早停前要确认业务允许跳过更早的坏记录，见[跨文件诊断和停止位置](../../tests/hosts/imports.rs)。

### 分窗计算的五种写法

按[航班样本](#航班样本)原行序取 27,004 项到达延误，保留缺值，窗口宽度为 10。Rust 用 `windows` 和 `step_by` 独立计算每窗的非空项数及平均值。五种写法都调用[统计库](../examples/flights.md#每个窗口有几条观测)，逐窗核对结果。后五列是整列的工作量。

| 步长 | 完整窗口 | 全部缺值 | 直接调用 | 传位置参数 | 传命名选项 | 传选项列表 | 逐窗切片 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 5,399 | 63 | 499,759 | 499,763 | 499,763 | 499,793 | 542,956 |
| 10 | 2,700 | 32 | 263,441 | 263,445 | 263,445 | 263,475 | 285,046 |
| 20 | 1,350 | 14 | 145,287 | 145,291 | 145,291 | 145,321 | 156,092 |

显式传入步长时，位置参数和命名选项的包装函数都只多用 4 个单位。传选项列表多用 34 个单位，还需用 `assoc` 取出整对字段，区分缺键和 `["step",null]`。对照程序遇到重名或未知键只返回 `null`。换用命名选项，调用检查能在出错的名字上分别报告 `Duplicate` 或 `UnknownName`。

逐窗切片用 `range(0,count(@xs)-@size+1,step=@step)` 生成起点，在 `map` 内取 `slice(@xs,@i,end=@i+@size)` 再统计。对照下面的边界可见，[内置窗口](../functions/collections.md#window)负责检查宽度、步长和总工作量，脚本只需决定每窗如何统计。

| 输入、宽度和步长 | 内置窗口 | 上述脚本 |
| --- | --- | --- |
| `null`、2、1 | `null` | `count` 报 `Type` |
| `[1,2,3]`、0、1 | `window` 报 `Domain` | 产生四个空窗口，各得 `[0,null]` |
| `[1]`、2、1.5 | `window` 报 `Domain` | 没有起点，不执行 `slice`，得 `[]` |
| `range(0,2000)`、1,000、1，接 `take_until(x=>true)` | `window` 报 `Limit` | 只切第一窗，得 `[[1000,499.5]]` |

[只取第一窗的测试](../../tests/hosts/imports.rs)核对最后一行。预先核算工作量无需同时保存所有窗口。用下列命令复测 [hxe 堆分配](README.md#跨版本和堆分配复测)，需要 `heaptrack`。本机对 8,192 个整数取宽度 49 的移动平均，`window` 直接接 `map` 时堆峰值约 341 KB，逐窗切片约 340 KB，先绑定全部窗口再映射约 7.44 MB。三种写法的输出逐字节一致。

```sh
cargo build --locked --release --bin hxe
python3 tools/bench_rows.py --suite heap --case 'moving-mean/*'
```

## 容器与宿主兼容性对照

### Lisp 容器对照

容器对照分别检查按位置读值、行宽检查、同名键处理和相等规则。SBCL 的 `destructuring-bind` 能检查普通列表的固定长度，Clojure 的向量解构在缺项时保留 `nil`，多项时丢掉剩余值。
Racket 的关联列表和哈希表可共用 `dict-ref`。关联列表保留原来的顺序和重名项，查找先命中第一项。Clojure 和 Janet 的字典构造会覆盖同名键。HelixExpr 保留[有序数组和定长解构](../spec/values.md#值的集合)，按名称取值时仍可区分键缺失与键存在但值为空。

脚本逐项打印并核对结果。以下是已核对的版本，常规构建和测试不需要安装它们。复跑某一行时，从仓库根目录进入 `tools/probes/collections/`，只需准备对应运行时。

| 实现和脚本 | 版本 | 命令 |
| --- | --- | --- |
| [PicoLisp](../../tools/probes/collections/picolisp.l) | 25.12.21 | `picolisp picolisp.l -bye` |
| [SBCL](../../tools/probes/collections/sbcl.lisp) | 2.6.0.debian | `sbcl --script sbcl.lisp` |
| [Racket CS](../../tools/probes/collections/racket.rkt) | 8.18 | `racket racket.rkt` |
| [Clojure](../../tools/probes/collections/clojure.clj) | 1.12.8 | `java -cp "$CLOJURE_CP" clojure.main clojure.clj` |
| [Janet](../../tools/probes/collections/janet.janet) | 1.43.1 | `janet janet.janet` |

PicoLisp 直接运行解释器，不加载启动库。Clojure 使用 Java 17，`CLOJURE_CP` 指向包含 Clojure、`spec.alpha` 0.5.238 和 `core.specs.alpha` 0.4.74 三个 JAR 的类路径。

### HXS 语法对照

以下记录固定在测试时的 HelixLang 版本。接入或更换公共求值器时，按[宿主约定](../host/README.md#嵌入-hxs)用实际版本复跑。

| 固定版本 | 原 HXS 的结果 | 接入时核对 |
| --- | --- | --- |
| `7b6a025` | `circle ([shift=(10,0)] 1,1) r=1;` 的横坐标是 11。把 `[2,5]` 写到 `let` 的算式位置时，在第一个 `[` 报错 | 保持坐标修饰的结果。表达式 `([x,y]=>@x*@y)([2,5])` 得 10，`[2,5] as [@x,@y] \| sum()` 得 7。传短行时错误应指向形参，给解构传标量时指向绑定目标 |
| `7b6a025` | `group at=(10,0) { circle (1,1) r=1; }` 的圆横坐标是 11。`let v={1;2};` 在左花括号报错 | 绘图组仍由宿主解释。`let v={1;2};` 的右侧得 2，`{1;2;}` 的右侧得 `null`。分号归属由配对的花括号确定 |
| `4a3e719` | 算式 `1++2` 和 `1--2` 都得 3，`1 != 2` 得数值 1，`sin(90)` 得 1 | 公共表达式用 `1 + +2` 和 `1 - -2`。比较结果是布尔值。按度计算用 `sin_deg(90)`。坐标中点、相对位移和渐变由宿主处理 |

在本仓库 `target/` 下展开 HelixLang `9bdaf03`，用 Cargo 的 `patch.crates-io.helixexpr.path` 指向本地源码。`ccc0269` 和字段管道版都通过原有 2,267 项，另有一项沿用 `default(1,int("bad"))` 求值失败的旧预期。两版实测均返回 1。字段管道版还核对了下面这幅图，直接调用、交换占位顺序、先绑定圆心等写法的 SVG 与 `draw circle([3,4],2);` 相同。

```text
[["单位",[["坐标",(x,y)=>[@x,@y]],["翻倍",x=>@x*2]]]] as @图;
draw circle(3 | @图:单位:坐标(4),1 | @图:单位:翻倍());
```

另取当时[核验附录](../spec/cases.md)的 427 个程序替换副本中 `tests/expr_host/cases.tsv` 的输入与阶段。按 222 条结果、205 条错误分别核对。`corpus.rs` 比较两次运行的闭包时，用同样的参数调用它们。新增用例中有闭包再次返回闭包，需要对返回值递归使用 `same_value`。按此方法复测，纯表达式和插入绘图后的结果、绑定、诊断均一致。`tools/check_expr_hosts.py` 中的 `check_commands` 对上述 427 条的 hxe、hxs 和插入绘图的 hxs 也均通过。日常构建无需检出姊妹仓库，可单独运行本仓库的[嵌入测试](../../tests/hosts/embedding.rs)。

#### 以函数全名开头的语句

**待 HelixLang 接入。** 2026-12-27 用 HelixLang `9bdaf03` 的独立副本链接本仓库 `afd68ed`，复测[核验附录](../spec/cases.md)的 629 条输入。将每条源码分别写入独立的 `.hxs` 文件和以 `draw circle([0,0],1);` 开头的文件。按附录核对成功或失败、错误类别，再比较两种位置成功返回的表达式结果。

| 执行位置 | 误报 `Unknown statement` | `str:` | `date:` | `std:` |
| --- | ---: | ---: | ---: | ---: |
| 单独执行 | 14 | 5 | 5 | 4 |
| 紧接绘图语句 | 123 | 66 | 45 | 12 |

绘图后误报的 123 条包含单独执行时误报的全部 14 条。其中 60 条本应成功，63 条本应报告表达式错误。例如 `str:len("上海")` 单独执行得 2，绘图后在 `str` 报错，改为 `(str:len("上海"))` 得 2。给受影响的语句加分组括号后，629 条在两种位置都通过上述检查。接入时用原始输入复测[宿主的语句识别](../host/README.md#嵌入-hxs)，同时覆盖调用和函数值。

用同一份 HelixLang `9bdaf03` 快照复测[文本比较修订](tva.md#文本比较修订)。单独运行 `str:lt("10","2")` 得 `true`，在前面加 `draw circle([0,0],1);` 后，宿主在 `str` 报 `Unknown statement`。`src/syntax/parse/drawing.rs` 的 `starts_expression` 判断函数调用时只看名字后是否紧跟左括号，漏掉了以全名开头的调用和函数值。HelixExpr `94895da` 上的 `str:len("10")` 已能复现。暂时可用分组括号，写作 `(str:lt("10","2"))` 或 `(str:lt) as @cmp; @cmp("10","2")`。

按上述命令行方法对照，`94895da` 的 567 条中有 70 条遇到这个问题，修订后 579 条中有 78 条，新增的 8 条来自文本比较。在本仓库 `target/` 下分两次复测。第一次只给这 78 条中以 `str:` 或 `std:` 开头的语句加分组括号。第二次保留全部原始输入，只在宿主副本中让 `starts_expression` 识别 `标识符 : 标识符`。两次的三种命令行运行方式均通过，Rust 宿主的 300 条结果和 279 条错误也全部通过。

同一份 HelixLang 快照接入 HelixExpr `b247fc2` 后，单独执行 `date:parse("0","%s")` 返回 Unix 纪元时刻。放在绘图语句后会报 `Unknown statement`，加括号写成 `(date:parse("0","%s"))` 即可。直接把两段表达式交给 [`Source::sequence_with`](../../tests/hosts/embedding.rs) 时，全名调用和跨段传值均可用。

这版[核验附录](../spec/cases.md)中包含 `date:` 或旧 `now()` 的 22 条输入里，绘图后有 13 条遇到这个问题。单独执行时，`date:parse("0")`、`date:parse("0","%s",x=1)`、`date:now()` 这 3 条的静态错误也被宿主显示成 `Unknown statement`。给受影响的表达式加括号后，22 条在两种位置的结果或错误类别都符合预期。快照的 `tests/expr_host/cases.tsv` 另有 10 条旧日期输入需要[同步改写](migration.md#将日期函数迁入-date)。

同一快照里还有四处旧的文本写法需要在接入时核对。

- `tests/expr_host/cases.tsv` 应与[核验附录](../spec/cases.md)同步。原 `"10" lt "2"` 改查语法错误，另用 `str:lt("10","2")` 查结果。
- `tests/expressions.rs` 的半径类型诊断用六个布尔结果。将 `1 eq 1` 等输入改为 `str:eq('1','1')` 等调用后，宿主仍在第 2 行第 8 列的 `circle` 报半径类型错误。
- `src/syntax/parse/slots.rs` 的解析测试用 `str:lt('a','b')`，同组拼接改为 `str:concat` 后通过。
- `tools/check_tva_expr.py` 的 TVA 端保留 `@cut eq q(Premium)`，hxe 端改为 `str:eq(@cut,q(Premium))`。在[钻石样本](#钻石样本)上两边都选出 40 行，`filter` 的结果逐字节相同，`skip-null` 的自动表头随写法改变。

另对照宿主的 `drawing_arguments`、`drawing_names`、`drawing_syntax`、`parse`、`embed`、`named_options`、`expressions` 和 `input_robustness` 八组测试。154 项中只有上述半径用例新增失败。迁移该用例后恢复到 `94895da` 的结果，142 项通过，12 项因更早的签名、函数名等变化仍失败。

## 从 TVA 迁入的测试

基线为 TVA `5cd509f`。[来源清单](../../tests/fixtures/tva_original_tests.tsv)按 `src/libs/expr/` 下的相对路径和函数名记录原版 935 个普通 `#[test]`，同名函数按路径区分。原版的 `#[test_case]` 和命令行用例另计。

查找时先看[迁移对应表](../../tests/fixtures/tva_test_map.tsv)，未列入的按原名查[语法](../../tests/syntax/main.rs)和[运行时与函数](../../tests/ported/main.rs)。改名、换模块或合并时更新对应表，保留来源清单。例如 `functions/datetime.rs` 中的 `test_now` 现在是 `host::test_now`，函数名没变也需要登记。多个来源可以指向同一测试。

[原生检查](../../tests/support/tva_names.rs)对照测试程序实际列出的名称，报告未知来源、重复登记和找不到的目标。修改去向时还要逐条核对断言。运行 `cargo test --locked -p helixexpr --test syntax --test ported every_original_test_has_a_target` 可复核，无需检出 TVA。

迁入的命令行用例保留在 [cli/tests/tva_cli](../../cli/tests/tva_cli) 的七份 `cli_expr*.rs` 中，用 `cargo test --locked --test tva_cli` 复跑。当前 hxe 的[进程行为](../../cli/tests/command/main.rs)和[手册命令](../../cli/tests/handbook.rs)各有独立入口。

[通用表](../../tests/fixtures/tva_cases.rs)有 896 条，[按行表](../../tests/fixtures/tva_rows.rs)有 505 条。编号从零开始，重复表达式按来源保留。用 `cargo test --locked --test tva_cases case_0000_` 单独运行第一条。短名只用于筛选，[生成器](../../tests/support/entries.rs)同时核对完整源码，按行表还核对表头和带类型的输入值。改动用例后[刷新测试入口](../../AGENTS.md#测试与迁移)。

[取消点号调用](tva.md#取消点号调用)后，按行表保留原 487 条的编号和输入。原来用点号调用的 18 条现在检查 `Syntax` 和点号位置。
编号 0487 至 0504 用相同的行和表头核对改写结果，其中 16 条返回原值，另两条仍因 `to_string` 未注册而报 `UnknownName`。
原先在多处重复的解析用例合并到[后缀测试](../../tests/syntax/postfix.rs)，同时核对原输入的报错和改写后的语法树。原有的格式化用例改查[普通调用与管道的表头](../../tests/syntax/ast.rs)，对应关系保留在迁移对应表。

按[结果列名修正](tva.md#自动生成的结果列名)更新了四个语法树测试，保留原名。浮点零显示为 `0.0`，文本换用能容纳内容的引号，普通引号中的换行显示为 `\n`。
[字面量测试](../../tests/syntax/display.rs)在每个有限的二进制浮点指数下取三个数，显示后重新解析，核对类型和值。文本测试在四种引号组合下逐对拼接反斜杠、括号、控制字符等，检查能否还原原文，并核对生成的列名。

### 重跑命令行对照

只在复查旧行为时使用上述提交构建的 TVA。原版的 `src/cmd_tva/expr.rs` 统一处理三种命令。hxe 用 [HelixTSV 读取记录和表头](../../cli/src/table.rs)，换文件或行宽变化时[重新绑定列](../../cli/src/layout.rs)，[结果文件](../../cli/src/output.rs)在首次写出或成功结束时才打开。

```sh
cargo build --locked --bin hxe
python3 tools/compare_tva.py --tva ../tva/target/debug/tva
```

[对照脚本](../../tools/compare_tva.py)检查退出码、标准输出、结果文件和诊断。已知差异包括[点号调用](tva.md#取消点号调用)、[末尾分号](tva.md#程序末尾的分号)、嵌套数组的显示方式、缺列时 `print` 是否执行，以及[浮点数、空结果字段和替换目标的修正](tva.md#命令行输出修正)。新差异按[兼容性决定](tva.md)和[进程测试](../../cli/tests/command/main.rs)复核。

HelixExpr `61b304c` 与上述 TVA 基线的 1,364 条对照中，899 条成功一致，254 条失败一致，211 条差异符合预期。对照覆盖缺失子串、缺失数组及无效的其他参数，以及表格处理中出错前已写出的记录。缺失值的[现行规则](tva.md#文本截取和查找中的缺失值)见兼容性决定。

现版保留 TVA 的位置参数输入，对 hxe 的 9 条正则组号和 2 条切片用例改传 `group=` 和 `end=`，仍核对两版的原有预期。另有 3 条[表头对照](tva.md#自动生成的结果列名)，分别检查 `filter`、`extend` 和 `mutate` 保留的输入列名含制表符时，两版的表头字节和数据行。

加入这 3 条表头对照和 1 条[同源计数对照](tva.md#函数全名与计数)后，共 1,368 条，899 条成功一致，254 条失败一致，215 条差异符合预期。六条文本转义用例在 hxe 一侧用 `str:len` 保留原字符数，预期列名也带 `str:`。

区分数组和文本后，原有 13 条缺失子串和筛选对照在 hxe 一侧改用 `str:contains`，覆盖有无缺失保护的正反两种筛选。另加 8 条同源对照，核对[六个函数](migration.md#区分数组操作和文本操作)及拼接时首参缺失的两种情况。共 1,376 条，899 条成功一致，255 条失败一致，222 条差异符合预期。

[回调检查与真假分组](tva.md#回调检查与真假分组)增加 3 条同源对照，包括 `partition` 的第一组、只接受布尔值 `true` 的兼容写法和未选分支中通过 `_` 传入的二元回调。共 1,379 条，900 条成功一致，255 条失败一致，224 条差异符合预期。

[字符串库](tva.md#字符串库和文本参数)迁移在 hxe 一侧使用 `str:` 全名。两条文本清理表达式的结果仍是 `ABC`，自动列名含新前缀。另增 `upper(true)`、`trim(123)` 和 `lower(null)` 的严格类型对照。共 1,382 条，898 条成功一致，255 条失败一致，229 条差异符合预期。

补入[字节数与字符数](tva.md#函数全名与计数)的混排文本对照后，共 1,383 条，899 条成功一致，255 条失败一致，229 条差异符合预期。

[极值参数修订](tva.md#极值参数修订)新增 4 条直接传入数字文本或布尔值的差异对照，另用 2 条验证显式数值转换与按 `lt`、`gt` 选取文本。共 1,389 条，901 条成功一致，255 条失败一致，233 条差异符合预期。

[文本比较修订](tva.md#文本比较修订)增加 18 条对照。六个旧中缀写法各核对一次原样运行和一次函数改写。数字和布尔值各核对一次直接传入和一次显式转换。另查筛选与跳过空值时的表头。共 1,407 条，910 条成功一致，255 条失败一致，242 条差异符合预期。

## Perl 边界用例

[独立测试](../../tests/perl/main.rs)借鉴 Perl 5.42.0 的 `t/op/` 和 `t/re/`，按本语言规范编写预期。运行 `cargo test --test perl` 可检查优化前后的结果，无须安装 Perl。

Perl 和 JSONata 的本地参考源码放在 HelixExpr 根目录的 `ref/` 下，Git 忽略此目录。两组测试都可以脱离参考源码运行。
Perl 源码来自 CPAN 的 `https://www.cpan.org/src/5.0/perl-5.42.0.tar.xz`。按同目录下的 `perl-5.42.0.tar.xz.sha256.txt` 核对压缩包后解压到 `ref/`。此次压缩包的 SHA-256 为 `73cf6cc1ea2b2b1c110a18c14bbbc73a362073003893ffcedc26d22ebdbdd0c3`。

| 参考文件 | 检查范围 |
| --- | --- |
| split.t、split_unicode.t、substr.t、index.t | [文本](../../tests/perl/text.rs)中的空字段、Unicode 标量、NUL 和区间交集。搜索通过 `str:contains` 检查是否匹配 |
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

当时的 400 组二元运算符都检查显式左、右分组。去掉括号后，12 个比较符之间的 144 组组合在第二个比较符处报 `Syntax`。
现版把[文本比较](../functions/text.md#文本比较)作为普通函数检查，保留[其余运算符的完整组合](#怎样复测组合)。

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
14 种二元运算符两两排列有 196 项，其中 36 项是不能直接连用的比较符。再插入一个运算符得到 2,744 项。每项可单独运行。三运算符组合中，1,736 项按四个操作数的五种分组之一显式加括号对照，1,008 项在同一层的第二个比较符处报 `Syntax`。
例如 `5 < 3 + 2 < 1` 仍有两个同层比较，`5 < 3 and 2 < 1` 则是两个独立比较。前缀 `not` 也能引入新的比较层，另查 6 × 6 种内外比较符。

参考 CEL-Go 的 `parser/unparser_test.go`，在上述组合中加入显示后重新解析的检查。196 对运算符各检查两种分组和所需的括号。2,744 组三运算符各检查五种分组，共 13,720 棵树。对每棵树，先检查显示后能否解析回原树，再逐对去掉显示中的括号。每去掉一对，分组必须改变或表达式必须变成非法。
[单独的显示用例](../../tests/syntax/display.rs)覆盖负号、`not`、后缀、管道、重复绑定和 Lambda。[命令行测试](../../cli/tests/command/headers.rs)把生成的 TSV 交给第二个 hxe，检查行数和按名取列。

迁入的 `test_complex_nested_expr` 和 `test_lambda_with_complex_body` 保留原树和测试名。原预期省略了乘号右侧加法的括号，现按[已确认的列名规则](tva.md#自动生成的结果列名)保留，并重新解析核对语法树。

```sh
cargo test --locked -p helixexpr --test syntax precedence::
cargo test --locked -p helixexpr --test syntax _lt_add_lt_expects
cargo test --locked -p helixexpr --test syntax -- display:: grouping:: chains:: tokens:: diagnostics::
cargo test --locked --test command headers::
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
