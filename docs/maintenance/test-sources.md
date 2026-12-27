# 测试来源与复测

[维护与验证](README.md) · [回归测试](#从-tva-迁入的测试) · [样本](#钻石样本) · [日期](#用-lubridate-复核日期计算) · [嵌入](#以函数全名开头的语句) · [扩展验证](#扩展验证)

常规构建和测试只需本仓库。参考项目提供边界输入，预期按 [HelixExpr 的规则](../spec/README.md#如何判定一致)独立确定。新增回归时把能触发问题的最小输入和断言一起放进测试。

## 从 TVA 迁入的测试

[来源清单](../../tests/fixtures/tva_original_tests.tsv)用 TVA `5cd509f` 的 `src/libs/expr/` 下的相对路径和测试名标识来源。查找时先看[对应表](../../tests/fixtures/tva_test_map.tsv)，未列出的按原名查[语法](../../tests/syntax/main.rs)和[运行时与函数](../../tests/ported/main.rs)。改名、换模块或合并用例时更新对应表。[原生检查](../../tests/support/tva_names.rs)会核对目标是否存在。

[通用用例](../../tests/fixtures/tva_cases.rs)和[按行用例](../../tests/fixtures/tva_rows.rs)也用于原生与 WASI 对照。命令行用例在 [tva_cli](../../cli/tests/tva_cli) 中，均使用本次构建的 hxe。

```sh
cargo test --locked --test syntax --test ported every_original_test_has_a_target
cargo test --locked --test tva_cases --test tva_rows --test tva_cli
```

编辑通用或按行用例后，用 `UPDATE_TVA_ENTRIES=1 cargo test --locked -p helixexpr --test tva_cases --test tva_rows entry_list_matches_fixtures` [刷新测试入口](../../tests/support/entries.rs)，再运行上面的测试。条数有变化时核对 [WASI 回归脚本](../../tools/regressions.py)的计数。

仅在追查一条命令的来源时，可用 [`compare_tva.py`](../../tools/compare_tva.py) 的 `--tva` 和 `--hxe` 指定两个程序。日常验证直接跑本仓库的[进程测试](../../cli/tests/command/main.rs)。

## 其他参考用例

| 参考来源 | 复核内容 |
| --- | --- |
| Perl 5.42.0 的 `t/op/`、`t/re/`、`t/io/` 和 `List::Util` | [整数、闭包、正则和 Unicode](../../tests/perl/main.rs)、[格式化](../../tests/functions/formatting.rs)、[文本极值](../../tests/language/comparisons.rs)、[命令行输入](../../cli/tests/command/input.rs) |
| jsonata-js/jsonata `8be5a9b` 的 `test/test-suite/groups/` | [数组形状、空值和高阶函数](../../tests/jsonata/main.rs)、[分组和错误位置](../../tests/syntax/main.rs) |
| cel-spec `18643d3` 与 cel-conformance `0f664b3` 的 `tests/simple/testdata/` | [按组核验](conformance.md)、[比较](../../tests/language/comparisons.rs)、[文本](../../tests/functions/text.rs)和[正则](../../tests/functions/regex.rs) |
| CEL-Java `986f0868`、CEL-C++ `f8d2a842` 的函数注册测试和 CEL-Go `114eca5` 的可变性、计量测试 | [宿主覆盖](../../tests/functions/dispatch.rs)、[回调顺序](../../tests/functions/callbacks.rs)、[共享与回滚](../../tests/hosts/sharing.rs)、[工作量](../../tests/language/work.rs) |
| Gleam 的[成员访问](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/type_/expression.rs#L1194-L1316)区分模块成员和记录字段 | [名字空间语法树](../../tests/syntax/namespaces.rs)区分注册全名 `str:len` 和字段 `@str:len`。[宿主分隔符](../../tests/hosts/namespaces.rs)核对 `str:len("上海"):30` 中两个冒号的归属 |

```sh
cargo test --locked --test perl --test jsonata
```

## 钻石样本

[完整钻石 TSV](../data/diamonds.tsv) 从 TVA 提交 `5cd509f09c506d164b26a2bf8a111ca4e32d8641` 的 `docs/data/diamonds.tsv` 原样复制。文件含一行表头和 53,940 条记录，每行 10 列，大小为 2,448,483 字节，SHA-256 为 `206d846ce4cbedad7f5c129f62d2cbfa5f705d50056e6cca48eab3de8ca56569`。将各列读成数值或文本后，与 [ggplot2 4.0.3 的 diamonds 数据](https://github.com/tidyverse/ggplot2/blob/v4.0.3/data/diamonds.rda)逐行一致。字段含义见 [ggplot2 手册](https://ggplot2.tidyverse.org/reference/diamonds.html)，授权文本见 [diamonds.LICENSE](../data/diamonds.LICENSE)。

[整表筛选示例](../cli/README.md#筛选完整的钻石表)和[性能矩阵](README.md#性能复测)直接读取本仓库的全表。[三行钻石表](../data/diamonds-example.tsv)用于入门、在线演示和便于手算的示例。

## 航班样本

[航班 TSV](../data/nyc-flights-2013-01.tsv)由[命令行实例](../examples/flights.md)、[进程测试](../../cli/tests/command/flights.rs)和[性能矩阵](README.md#性能复测)共用。文件含一行表头和 27,004 条记录，27,005 行均为 19 列。进程测试用 Rust 按列读取原表，独立计算筛选和追加列的预期，再逐行核对 hxe 的结果。输入列反序的副本在临时目录生成，用来检查跨文件的列绑定、输出列顺序和连续行号。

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

[日期测试](../../tests/functions/datetime.rs)检查返回值和错误位置，[宿主测试](../../tests/hosts/namespaces.rs)检查名字解析和时钟注册。独立对照需安装 R 和 lubridate。下面的命令会打印 R、lubridate 和 timechange 的实际版本。

```sh
cargo build --locked --release --bin hxe
Rscript --vanilla tools/probes/lubridate.R target/release/hxe
```

[对照脚本](../../tools/probes/lubridate.R)逐日核对 2000 至 2399 年的 UTC 字段、星期、ISO 周和周一起点，逐月枚举最后一个周五。另用 `+05:45` 的全天整秒检查闰日边界，用[航班样本](#航班样本)检查当地日期和 UTC 日期。闰秒和纳秒边界直接给出预期，避免 `POSIXct` 的精度限制。

### 参考函数的取舍

- **读取格式。** [`parse_date_time`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L624-L690) 默认会[从样本猜格式](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/guess.r#L241-L310)。候选顺序为 `c("mdy HM","dmy HM")` 时，首行 `01/02/2024 00:00` 会随第二行是 `12/31/2024 00:00` 或 `31/12/2024 00:00` 分别读成 1 月 2 日或 2 月 1 日。脚本给 hxe 每行传入明确格式，再倒序复测。
- **构造日期。** 对 1900 年 2 月 29 日，[`make_date` 和 `make_datetime`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L85-L136) 分别返回 `NA` 和 3 月 1 日零点。`date:make` 借鉴前者的[月内日检查](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/src/datetime.c#L160-L199)和后者的 UTC 零点约定，非法日期报 `Domain`。`date:days_in_month` 借鉴 [`.days_in_month(m,y)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L113-L133)，直接接收两列，参数按年、月排列。
- **读取字段。** [`year`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L23-L35) 也能取 `Period` 的年分量，[`month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L32-L53) 可以给出标签。HelixExpr 的[字段函数](../functions/datetime.md#提取-utc-字段)统一从一个时刻取整数。年内日序像 [`yday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L135-L142) 一样从 1 数起。对照整秒时，脚本只取 [`second`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-second.r#L20-L32) 结果的整数部分。
- **平移时刻。** [`dminutes`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/durations.r#L320-L328) 将分钟换成秒，再把[时长加到时刻上](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-addition.r#L16-L36)。`date:add_seconds` 适用于这类固定时长。推算当地次日同一钟点还要处理夏令时，[按月推算](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-m+.r#L123-L151)还要规定目标月缺少这一天时如何处理。
- **组合已有函数。** ISO 周年和周数配套格式化，闰年用二月天数判断。[今天](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L38-L52)取决于时钟和时区，[季度](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-quarter.r#L11-L40)还要选定财年起点。这五项沿用[常用日历计算](../functions/datetime.md#常用日历计算)中的组合写法，不增设函数。

## 以函数全名开头的语句

按 [HXS 嵌入约定](../host/README.md#嵌入-hxs)，将同一表达式单独执行，再放在 `draw circle([0,0],1);` 后执行。两处都要识别 `标识符 : 标识符`，并保留表达式自身的诊断。例如 `str:len("上海")` 应得 2，`str:lt as @cmp; @cmp("10","2")` 应得 `true`，`date:parse("0")` 应报 `Arity`。若只有绘图后报 `Unknown statement`，先查宿主区分绘图语句和表达式的入口。

本仓库用[分段解析](../../tests/hosts/embedding.rs)、[全名与分隔符](../../tests/hosts/namespaces.rs)和[虚拟源码导入](../../tests/hosts/imports.rs)检查宿主接口。图稿的语句识别、绘图指令和输出文件由 HelixLang 验证。

## 扩展验证

[解析探针](../../tools/probes/syntax.rs)用独立运算符栈推导分组，并用固定种子生成完整和截断的输入，核对解析入口、UTF-8 字节范围和显示后重读。`python3 tools/check_eval.py syntax` 默认取 Git 的 `HEAD`，用 `--candidate` 指定其他提交。`dates` 和 `work` 另需 `--baseline`，分别用于排查日期解析、工作量和宿主调用顺序。

以下示例对照使用 `python3 tools/pages.py` 构建的原生和 WASI 演示程序。脚本从仓库根目录运行。

### 按键操作对照

[取键测试](../../tools/probes/keys/rosetta.py)用独立算法核对最长递增子序列、最短路、最长公共子串和最大连续子段和。最长递增子序列另与[只存前驱下标](../../tools/probes/storage/lis-predecessors.hxe)的写法对照，检查路径、并列顺序和额度边界。

```sh
python3 tools/probes/keys/rosetta.py
```

### 增长中的数组对照

[Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers)的单数组和[分块写法](../../tools/probes/storage/chunked-hamming.hxe)都与枚举 2、3、5 的幂的乘积所得结果逐项比较。另查换块时的共享、闭包捕获和工作量。

```sh
python3 tools/probes/storage/hamming.py
```

同目录还有[批量查找](../../tools/probes/storage/lookup.py)和[矩阵形状](../../tools/probes/storage/matrix.py)的复测脚本。[遍历测试](../../tools/probes/stop/rosetta.py)核对停止位置和回调次数。[容器](../../tools/probes/collections/)、[按键操作](../../tools/probes/keys/)和[遍历](../../tools/probes/stop/)中的其他语言示例可在各自的运行时独立执行。

## 提取库函数后的求值和开销

按[提取函数的检查项](../spec/functions.md#提取函数时哪些行为会变化)核对参数准备、错误顺序、输出和计量。[`expr_eval missing`](../../examples/expr_eval/missing.rs)用独立预期检查普通与优化程序，计入读取输入和执行入口的工作量，排除文件读取、库初始化和宿主整理行序。

```sh
cargo test --locked --test conformance -- invalid_field_call_order callback_selection closure_resolution overriding_default across_a_function_boundary extracting_a_pipeline
cargo test --locked --test hosts -- field_history sample_stats
cargo run --locked --release --example expr_eval -- missing
```

### 库内停止与返回后截取

[求值顺序测试](../../tests/conformance/evaluation.rs)用 `emit` 记录事件。对 `[1,2,3]` 逐项读取正数，谓词记录相反数，在 2 处停止。直接连接 `map` 和 `take_until` 或把两步一起封装时，顺序为 1、−1、2、−2。只封装 `map` 时，顺序为 1、2、3、−1、−2。把 3 换成无法转为整数的文本，前两种写法成功，后一种在第一次执行谓词前失败。另测[闭包跨注册表调用](../../tests/conformance/hosts.rs)时的目标选择和宿主覆盖。

[历史查询库](../examples/grouping.md#把历史查询放进一个库)的测试把命中位置分别放在开头、中间和末尾，再查全部缺键。只有允许跳过更早的坏记录时，才适合在库内提前停止。工作量检查要包含反转输入的代价。

### 分窗计算

[窗口统计](../examples/flights.md#每个窗口有几条观测)按原行序读取到达延误，保留缺值。对宽度 10 和步长 5、10、20，用 Rust 的 `windows` 和 `step_by` 独立计算每窗的有效项数及平均值。对照直接调用、传位置参数、传命名选项、传选项列表和逐窗切片，另查[堆分配](README.md#性能复测)。
