# 日期函数的名字空间与迁移计划

[设计原则](README.md) · [时刻与 UTC](README.md#时间值表示一个确定的时刻) · [列表与字符串的名字空间](language-review.md#列表与字符串的名字空间) · [现行日期手册](../functions/datetime.md) · [注册函数的全名](../spec/functions.md#注册函数的全名) · [标准环境](../host/functions.md#注册标准环境) · [借鉴 lubridate 的依据](#从-lubridate-取哪些经验)

**第一轮已实现，基线为 `f78e613`。** 前六节保留评审时的建议、拟用名字和对照预期，现行接口以[日期时间](../functions/datetime.md)和[函数索引](../functions/README.md)为准。第一轮迁入 `date:`、拆出 `date:from_rfc3339` 并启用 `date:now` 时钟。

**第二轮已实现五个纯函数。** [第七节](#七第二轮的日历函数)用月历和航班说明如何从 lubridate 取舍，用 [R 对照脚本](#怎样复跑日期对照)分别核对内置函数和早期脚本原型。

**[第三轮待实施，基线为 `6872c05`](#九第三轮提取-utc-字段)。** 一次补齐年、月、月内日、年内日序、时、分、秒七个整数读取函数。直接从第九节开始，前两轮不必重做。

例如，按指定格式读取时间，再按 UTC 日期分组，可把 `strptime(@s,"%F %R %z") | strftime("%F")` 改成 `date:parse(@s,"%F %R %z") | date:format("%F")`。输入 `2024-03-01 01:00 +0800` 时，分组键仍为 `"2024-02-29"`。

## 一、这次需要决定什么

| 决定 | 建议 | 对使用者的影响 |
| --- | --- | --- |
| A　公开名字 | `strptime` 改为 `date:parse`，`strftime` 改为 `date:format`。一次移除旧短名及 `std:` 写法 | 调用和传值都写全名，保留原来的实参顺序。用户脚本、宿主生成的表达式和自动表头都要检查 |
| B　文本入口 | 把 `strftime` 内部读取 RFC 3339 文本的能力独立为 `date:from_rfc3339`，`date:format` 只收时间值 | 可以直接 `map(@texts,date:from_rfc3339)`。格式化文本要先解析，错误位置、求值顺序和额度可能变化 |
| C　时钟 | 标准环境把 `now()` 改为 `date:now()`。仅接受固定零参数、无选项的[时钟注册](#时钟怎样启用) | hxe 和在线演示同步迁移。普通 `parse` 仍读不到时钟。自定义宿主需核对注册名、签名和回调，签名不符时按未启用处理 |
| D　名字归属 | 像 `str:` 一样保留整个 `date:`，只让 `date:now` 走宿主注册表 | 已经注册 `date:parse`、`date:custom` 等名字的宿主需先改用自己的前缀。详见[冲突实测](#四宿主和名字解析) |

建议 A 至 D 一起交付。A 可以独立于 B 审核，若只改名，`date:format` 将继续按首参类型选择是否解析文本。C 若暂缓，保留现有 `now()` 和时钟权限，D 也就无需例外。[第二轮](#七第二轮的日历函数)另行决定。

## 二、第一轮的函数契约

| 拟用签名 | 输入 → 输出 | 行为 |
| --- | --- | --- |
| `date:parse(s, format)` | 文本、文本 → datetime | 用指定格式读入时刻。没有偏移量按 UTC，非法偏移量报错，只有日期时不补零点 |
| `date:from_rfc3339(s)` | 文本 → datetime | 原样提取 `strftime` 的文本读取路径，要求有时区指示，换算到 UTC |
| `date:format(t, format)` | datetime、文本 → 文本 | 按 UTC 输出，保留现有格式说明符及输出上限 |
| `date:now()` | 无参数 → datetime | 标准环境提供当前 UTC 时刻，宿主也可以注入固定时钟。取函数值不读钟，每次实际调用才读取 |

`date:` 已说明处理对象，成员名用 `parse` 和 `format` 表示转换方向，不再另设 `date:strptime`、`date:strftime` 两组同义名。四项的位置参数数量固定，均可用全名传值。`format` 是必填位置参数。`date:now` 不接收位置参数或命名选项。

不引入格式猜测、隐式 `str` 转换或数组广播。前三项遇到类型不符（含 `null`）报 `Type`，无效日期、格式或偏移量报 `Domain`。需要保留空值时显式写 `if(is_null(@s),null,date:from_rfc3339(@s))`。

保留 `Value::DateTime(chrono::DateTime<chrono::Utc>)` 和 `type(@t)` 的结果 `"datetime"`。换算到 UTC 后不保留输入的原始偏移量与当地日期。需要时在转换前保存原字段或原文本。`str`、`fmt`、`len`、比较符、排序和分组沿用通用规则。此次不增加日期运算符、值类型和依赖。

**为什么暂不拆 `min` 和 `max`？** 两者对整组候选值执行同一种聚合，展开一层数组、跳过 `null`，再按已有顺序取极值。时间与数值混用报 `Type`。两个时间值本身已支持顺序比较，取最早与最晚时刻沿用[已确认的极值规则](../functions/numbers.md#min-和-max)。本轮不增设 `date:min`、`date:max` 或比较函数。

### 为什么保留两个读取入口

用同一份输入分别运行 `strptime(@s,"%+")` 与 `strftime(@s,"%F %T")`。下表把成功的时刻统一展示为 UTC 年月日及时分秒，最后一列应由 `date:format(date:from_rfc3339(@s),"%F %T")` 复现。

| 文本 `@s` | 按 `%+` 解析，迁移到 `date:parse` | 旧格式化内的解析，迁移到 `date:from_rfc3339` |
| --- | --- | --- |
| `2024-03-01T01:00:00+08:00` | `2024-02-29 17:00:00` | `2024-02-29 17:00:00` |
| `2024-03-01T01:00:00+0800` | `2024-02-29 17:00:00` | `Domain` |
| `2024-03-01T01:00:00UTC` | `2024-03-01 01:00:00` | `Domain` |
| `2024-03-01 01:00:00Z` | `2024-03-01 01:00:00` | `2024-03-01 01:00:00` |
| `2024-03-01T01:00:00+08` | `Domain` | `Domain` |

`Cargo.lock` 锁定的 chrono 0.4.46 在 `src/format/parse.rs` 对 `%+` 使用宽松解析，旧 `strftime` 调用 `DateTime::parse_from_rfc3339`。统一换成 `%+` 会让原本被拒绝的记录通过。新入口以这组可复测的输入为准，不额外承诺逐字验证 RFC 的全部语法。

## 三、旧脚本怎样改

下表按启用标准环境、没有同名自定义函数的 hxe 计算。旧名移除后，即使调用在未选分支里，完整解析也会检查名字。仅构建 `ast::Expr` 仍可保留这些拼写。

| 同一段源码 | 基线实测 | 迁移后原样执行 | 保留原意的改写 |
| --- | --- | --- | --- |
| `strptime("0","%s")` | `1970-01-01T00:00:00+00:00` | `UnknownName 0..8` | `date:parse("0","%s")` |
| `type(std:strptime)` | `"lambda"` | `UnknownName 5..17` | `type(date:parse)` |
| `std:strftime("2024-02-29T00:00:00Z","%j")` | `"060"` | `UnknownName 0..12` | `date:format(date:from_rfc3339("2024-02-29T00:00:00Z"),"%j")` |
| `strftime("broken","%F")` | `Domain 0..8` | `UnknownName 0..8` | `date:format(date:from_rfc3339("broken"),"%F")` 在内层报 `Domain 12..29` |
| `type(now())` | `"datetime"` | `UnknownName 5..8` | `type(date:now())` |
| `date:format("2024-02-29T00:00:00Z","%F")` | `UnknownName 0..11` | `Type 0..11` | 先经 `date:from_rfc3339`，得到 `"2024-02-29"` |
| `if(false,strptime("x","%Z"),1)` | `1` | `UnknownName 9..17` | `if(false,date:parse("x","%Z"),1)` 仍得 `1`，静态检查另有提示 |

**先判断数据从哪里来。**

- 原先由 `strptime`、`now` 产生的时间值，更新生产者的名字后直接交给 `date:format`。Rust 传入的时间值也可直接使用。
- 文本列走 `date:from_rfc3339` 或已知格式的 `date:parse`。批量处理时先解析一次，再用时间值排序、分组和显示。
- 混合输入只求值一次，绑定为 `@v`。若格式已知为文本，可在数据入口用 `std:if(std:is_string(@v),date:from_rfc3339(@v),@v)` 统一为时间值，再交给 `date:format`。

### 作为函数值传递时怎样保留首个错误

原先传 `std:strftime` 的地方，若调用方保证传入时间值，可直接传 `date:format`。若两个参数都保证是文本，可用 `(s,f)=>date:format(date:from_rfc3339(@s),@f)`。格式来自输入列，或第一个参数可能混用时间值和文本时，建议把 `std:strftime as @show` 改写为下面的绑定。

```text
((v,f) => date:format(
    std:if(std:is_string(@f) and std:is_string(@v),
        date:from_rfc3339(@v),
        @v),
    @f
)) as @show;
@show("2024-03-01T01:00:00+08:00","%F")
```

旧 `strftime` 先检查格式参数的类型。上例只在格式和输入都是文本时解析日期。格式类型不对时直接交给 `date:format` 报 `Type`，避免无效日期先报 `Domain`。`std:if` 和 `std:is_string` 写全名，宿主覆盖短名不会改变判断。

下表的基线以 `std:strftime as @show;` 开头，改写只替换上方代码块的最后一行。错误位置按整段源码的 UTF-8 字节计算。

| 绑定后调用 | 基线实测 | 改写后预期 |
| --- | --- | --- |
| `@show("2024-03-01T01:00:00+08:00","%F")` | `"2024-02-29"` | 仍得 `"2024-02-29"`，按 UTC 输出 |
| `@show(@t,"%F")`，`@t` 为 Unix 纪元时刻 | `"1970-01-01"` | 仍得 `"1970-01-01"`，直接格式化时间值 |
| `@show("bad",1)` | `Type 0..12` | `Type 10..21`，指向 `date:format`，不解析原文 |
| `@show("bad","%F")` | `Domain 0..12` | `Domain 83..100`，指向 `date:from_rfc3339` |

用临时宿主模拟两个新入口，对照以下 10 种输入与 7 种格式的全部组合。只检查 `@v` 时，8 组从 `Type` 变成 `Domain`。同时检查 `@f` 后，70 组的返回值或错误类别都与基线一致。改写会改变源码位置和工作额度，正式验收时分别核对。

- 输入取上表的带偏移文本和纪元时刻、`"bad"`、`"2024-03-01T01:00:00+0800"`、`"2016-12-31T23:59:60.250Z"`、`null`、`1`、`true`、`[]`、`x=>@x`。
- 格式取 `"%F"`、`"%Q"`、`"%+"`、`null`、`1`、`[]`、`true`。

### 有副作用时怎样保留求值顺序

实测 `strftime("broken",print("%Y"))` 先写出 `%Y` 和换行，再报 `Domain`。改成 `date:format(date:from_rfc3339("broken"),print("%Y"))` 后，内层失败，预期没有输出。`strftime("broken",int("bad"))` 原来报 `Type 18..21`，嵌套改写后先报 `Domain`。

上面的 `@show` 会先从左到右求出两个实参，再进入函数体。`@show("broken",print("%Y"))` 仍会打印，`@show("broken",int("bad"))` 仍在 `int` 处报 `Type`。若格式确定是文本，也可依次绑定原文和格式再解析，例如 `"broken" as @s; print("%Y") as @f; date:format(date:from_rfc3339(@s),@f)`。

## 四、宿主和名字解析

基线用 `parse_with_functions` 注册下列同名函数，回调一律返回整数 `99`。普通程序和 `optimized()` 的结果一致。

| 输入 | 注册后基线 | 建议迁移后 | 宿主处理 |
| --- | --- | --- | --- |
| `date:parse("0","%s")` | `99` | 内置函数返回 Unix 纪元时刻 | 自定义实现改用 `app:parse`，否则同一脚本会静默改义 |
| `date:custom()` 或 `date:custom as @f; @f()` | `99` | `UnknownName 0..11` | 注册名、调用、函数引用一并改用 `app:custom` |
| `date:now()` 或 `date:now as @clock; @clock()` | `99` | 注册为零参数、无选项时仍得 `99` | `99` 只用来识别回调。实际时钟应返回时间值，核心沿用宿主回调的返回值 |
| `strptime("0","%s")` | `99` | 仍得 `99` | 旧短名可由宿主自行定义。原来明确选择内置的 `std:strptime` 须改写 |

执行前先搜宿主注册表、允许列表、缓存的脚本文本和生成器。`date:` 当前可以自由注册，D 会影响整个前缀。若有冲突，先迁出宿主自有名字，再切换库版本。旧短名移除后，宿主提供的同名函数仍按原注册规则解析。

基线 `builtin_arity` 对 `strptime`、`strftime` 及两者的 `std:` 全名返回 `Some(2..=2)`。迁移后这四个名字都返回 `None`，`date:parse` 和 `date:format` 返回 `Some(2..=2)`，`date:from_rfc3339` 返回 `Some(1..=1)`。除 `date:now` 外，`date:` 成员均不查询宿主签名或选项，未知成员报 `UnknownName`。

### 时钟怎样启用

时钟由宿主提供。`builtin_arity` 对 `now`、`std:now`、`date:now` 始终返回 `None`。迁移后，`standard::arity("now")` 从 `Some(0..=0)` 变为 `None`，`standard::arity("date:now")` 从 `None` 变为 `Some(0..=0)`，`standard::named_arguments("date:now")` 仍返回 `None`。`std:now` 一直不可用。

建议只在宿主为全名 `date:now` 声明位置参数范围 `Some(0..=0)`、命名选项 `None` 时启用时钟。`Some(&[])` 也要拒绝，现有宿主接口会为它追加一个空列表，直接转交标准时钟会报 `Arity`。

缺少注册或签名不符时，调用、管道和函数引用都在完整解析阶段报 `UnknownName`，错误指向全名。解析器不回退到 `now`，也不执行回调。迁移前后，普通 `parse("date:now()")` 均报 `UnknownName 0..8`。宿主只注册短名 `now` 或只声明选项时，同一输入也报这个错误。

下表用 `Source::with_named_arguments` 和 `program_with_registry` 复测同名宿主。基线回调仍返回 `99`。

| 位置参数范围、命名选项 | 输入 | 基线实测 | 建议迁移后 | 宿主改法 |
| --- | --- | --- | --- | --- |
| `0..=1`、`None` | `date:now()` 或 `date:now as @f; @f()` | 直接调用得 `99`，取值报 `Type 0..8` | 均报 `UnknownName 0..8` | 固定为 `0..=0`，需要参数的函数移至 `app:now` |
| `1..=1`、`None` | `date:now(1)` | `99` | `UnknownName 0..8` | 注册和调用都改为 `app:now` |
| `0..=0`、`Some(&[])` | `date:now()` | `99`，回调收到一个空列表 | `UnknownName 0..8` | 选项声明改为 `None`，回调接收零个参数 |
| `0..=0`、`Some(&["zone"])` | `date:now(zone=1)` | `99`，回调收到选项列表 | `UnknownName 0..8` | 需要选项时改用 `app:now(zone=1)` |

签名符合要求时，按普通调用规则检查脚本。`date:now(1)` 报 `Arity 0..8`，`date:now(zone=1)` 报 `UnknownName 9..13`，指向选项名。仍先检查内层调用，`date:now(abs())` 无论时钟是否启用都先报 `Arity 9..12`。

### 语法和嵌入边界

沿用现有调用、管道和 `FunctionRef` 语法树，不改公开枚举。`ast::parse` 只检查写法，已能读 `date:parse("0","%s")` 和 `date:now()`。将残缺的 `date:` 与 `str:` 对齐，`Syntax` 从 `0..4` 移至 `5..5`。`@date:parse` 继续表示字段访问。

在基线的临时宿主注册表中声明第一轮的拟用签名以及 `date:year`、`date:month`、`date:weekday` 和 `date:day_of_year`。普通调用、管道、函数值和逐日筛选星期五的示例均能解析并绑定。[第二轮](#七第二轮的日历函数)另用月末倒推验证哪些函数值得引入。`Source::prefix_in` 能在 `date:parse(@s,"%+"):30` 的第二个冒号前停下，`sequence_with` 允许跨段绑定并调用 `@read`。第三节的回调和本节的时钟签名筛选都用临时宿主模拟，正式的内置分派、名字保留和标准环境仍待实现后验收。

## 五、执行顺序

### 第一步　锁定旧行为，先写用例

1. 在 `tests/functions/datetime.rs` 保留原来解析和格式化的每个边界。把文本直传分成两组，分别验证显式解析后的等价结果，以及直接把文本交给 `date:format` 的 `Type`。为第三节的回调分别断言错误类别和位置。在 `tests/functions/dispatch.rs` 按索引顺序给三个内置函数各加一例，复用普通调用、所有管道位置和函数值的检查。
2. 在 `tests/syntax/` 和 `tests/hosts/` 下的 `namespaces.rs`、`standard.rs`、`named_arguments.rs`、`inspection.rs`、`embedding.rs` 固定第二至四节的签名、冲突、引用位置和环境边界。按第四节逐项测试注册不符、只声明选项、完全未注册和签名正确的情况。模拟时钟按次返回已知时刻，记录实参、次数与顺序。
3. 在 `tests/language/work.rs`、`tests/perl/dates.rs` 和 `cli/tests/command/` 检查额度、首次错误、stdout、stderr、退出码和结果表头。先确认新名字在基线上按预期失败，原有输入的成功值和错误位置独立记录。

### 第二步　实现三个纯函数和可选时钟

1. 在 `src/builtin/mod.rs` 更新注册名、参数数量、`Resolved::lookup` 和分派。在 `src/parser.rs` 的 `Reader::named_callee` 统一判断保留前缀，精确匹配 `date:now` 时按第四节核对宿主签名。让普通调用、管道和取函数值共用同一判断，避免重复查询。检查 `std:date:parse`、`date:missing`、裸 `parse` 和 `format` 均没有意外别名。
2. 在 `src/transform.rs` 保留按格式解析的现有算法和 `parse_epoch`，抽出读取 RFC 3339 文本的一元入口。格式化只匹配时间值和文本，沿用 `format::bounded`。保持负秒、残余输入、偏移量校验、闰秒下界和 UTF-8 计费规则。
3. 在 `src/standard.rs` 同步调整标准签名与 `Environment::call`，复测 `call_with_options`。在 `src/inspect.rs` 只对两个带格式的内置调用检查第二个参数，不能对一元函数读取 `args[1]`。更新 `DateWarning`、`DateFormatError` 的 Rustdoc、`cli/src/diagnostic.rs` 和 `cli/src/args.rs` 的提示。
4. 在 `tests/hosts/` 用内置函数复测第四节的宿主边界。复核[绘图语句后接全名](../maintenance/test-sources.md#以函数全名开头的语句)的已知限制，分别记录 `date:parse(...)` 与 `(date:parse(...))` 的结果。HelixLang `9bdaf03` 的 `tests/expr_host/cases.tsv` 另有 10 条旧日期用例，本轮只提供对照，不改姊妹仓库。

### 第三步　迁移调用者，核对每一处预期

| 范围 | 需要完成的工作 |
| --- | --- |
| [规范用例](../spec/cases.md)与 TVA | 当前命中 10 条规范用例、60 条通用回归、9 条按行回归；`cli/tests/tva_cli/cli_expr_docs_functions.rs` 另有 `now()` 与两条 `strptime`/`strftime` 用例。逐条区分时间值、文本、错误输入和函数引用。保留原组号、顺序和原测试名。修改 `tests/fixtures/tva_cases.rs`、`tva_rows.rs` 后生成入口，不手改 `*_entries.rs`。同批更新 `tests/ported/datetime.rs`、`tests/functions/builtins.rs`、`tests/hosts/inspection.rs`、`tests/syntax/postfix.rs`、`tests/language/limits.rs`、`tests/functions/formatting.rs` 等其余旧名测试 |
| 手册与发布说明 | 签名只登记在[函数索引](../functions/README.md)的内置和标准环境两张表。更新日期、环境、极值、运算符、调用、静态检查、宿主接入、CLI、示例和速查。核对 README、Rustdoc 和 CHANGELOG。同步修订[维护目录](../maintenance/README.md)中关于日期函数仍属 `std` 的迁移说明，在[兼容性决定](../maintenance/tva.md#已确认)保留旧编号和决定依据 |
| 在线演示 | 迁移 `utc`、`environment`、`last-fridays` 和 `quick-a39ca6d875`、`quick-00742b1915`、`quick-840e5f2e96`。用 `tools/pages.py` 的 `published_ids` 保存旧链接。核对 `site/expected.json` 与 `site/test.mjs`，检查索引、高亮及错误选区。按 A 至 D，签名总数从 118 变成 119，其中 112 个内置、7 个环境函数，自动列出的 `std:` 全名从 78 减至 76 |
| 对照和性能工具 | 查 `tools/bench_cases.py`、`bench_rows.py`、`bench_keys.py`、`probes/keys/rosetta.py` 和 `compare_tva.py`。按被测版本选脚本，TVA 端保留旧写法，区分解析成本与已解析时刻的格式化成本。宿主语言的 `Date.now()`、`SystemTime::now()` 保持原样 |

第一至三步作为同一次迁移验收。执行中发现表外的不兼容行为，先补基线、影响和改写方式再审。合入前保证库、hxe、手册和演示使用同一套名字。回退时一并回退脚本和注册表。

## 六、第一轮验收

### 必须通过的场景

普通程序和 `optimized()` 要分别与独立预期比较。报错检查阶段、`Kind` 和原始 UTF-8 字节范围，成功检查类型、值和副作用。

| 场景 | 输入或做法 | 预期 |
| --- | --- | --- |
| 管道与函数值 | `date:parse as @read; "-1.250" \| @read("%s%.f") \| date:format("%F %T%.3f")` | `1969-12-31 23:59:59.250`，负整秒后加 250 毫秒 |
| 占位与回调 | `"%F" \| date:format(@t,_)`，`map(["2024-03-01T01:00:00+08:00"],date:from_rfc3339)` | 前者与直接调用同值。后者得到含一个时间值的列表，UTC 为 2 月 29 日 17 时 |
| 调用检查 | `date:parse("0")`、`date:parse("0","%s",x=1)`、`map([],date:parse)` | 分别静态报 `Arity 0..10`、`UnknownName 20..21`、`Arity 0..3`。错参放进未选分支也检查 |
| 类型与日期 | `"中"; date:parse("bad","%F")`、`"中"; date:format(1,"%F")`、`date:from_rfc3339(null)` | 分别在求值时报 `Domain 7..17`、`Type 7..18`、`Type 0..17` |
| 缺字段与边界 | `date:parse("2024-02-29","%F")`，补 `" 00:00"` 和 `" %R"` 再试 | 前者 `Domain`，后者为 UTC 零点。复测非法闰日、异常偏移、冲突字段、超界秒数和截断的多字节输入 |
| 闰秒 | `2016-12-31T23:59:60.250Z` 读入后以 `%S %f %s` 输出 | `60 250000000 1483228799`。`%+` 保留闰秒，`%s` 无法区分它和前一秒 |
| 字面格式检查 | `if(false,date:parse("x","%Z"),1)` | 求值得 `1`，`--inspect` 在 `24..28` 提示。输出 `%Z` 得 `UTC`，`%%Z` 表示字面量。`%Q` 和孤立 `%` 在两种格式中都提示 |
| 检查边界 | 直接调用、已知别名、动态格式、经 `_` 传入格式、用户包装函数 | 已知内置调用只检查直接可见的字面格式，每次取首个问题，按源码排序。对动态值不作推断，不调用时钟或输出函数 |
| 混合输入回调 | 第三节的 70 组输入，再加 `@show("broken",print("%Y"))` 和 `@show("broken",int("bad"))` | 与基线的值或错误类别一致。后两例分别先输出 `%Y` 和换行再报 `Domain`、在 `int` 处报 `Type`。宿主覆盖 `if` 和 `is_string` 短名不影响结果 |
| 时钟未启用或注册不符 | `date:now as @f; @f()`、`1 \| date:now()`、`if(false,date:now(),42)` | 完整解析分别报 `UnknownName 0..8`、`4..12`、`9..17`。未选分支也检查。仅给 `now` 注册不能启用 `date:now` |
| 时钟已启用，脚本传参有误 | `1 \| date:now(_)`、`date:now as @f; @f(1)`、`map([1],date:now)` | 分别静态报 `Arity 4..12`、`16..18`、`0..3`，均不读钟。另验第四节的位置参数和选项名错误 |
| 时钟已启用，调用合法 | `date:now as @clock; [@clock(),@clock()]`、`if(false,date:now(),42)`、`date:now() as @t; [@t,@t]` | 分别读钟 2、0、1 次，每次实参为空。首例得到两个依次返回的时刻，末例复用同一时刻。`--inspect` 对 `date:now()` 报告宿主引用 `0..8`。优化、绑定及传值均不提前读取 |
| 工作额度 | `strftime("2024-01-01T00:00:00Z","%Y")` 原需 `3 + 20 + 2 + 4 = 29` | 显式嵌套后多一个调用节点，预期 30 单位成功，29 报 `Limit`。另测读入、动态格式、输出扩张和超限位置 |

### 用实际数据验收

基线对[一月航班样本](../maintenance/test-sources.md#航班样本)的 `time_hour` 逐行取 UTC 月份。用固定列名区分表头变化和数据变化。下面两条分别在基线与迁移后的仓库根目录执行。

```sh
cargo run --locked --bin hxe -- -HE 'strftime(@time_hour,"%Y-%m") as @utc_month' docs/data/nyc-flights-2013-01.tsv
cargo run --locked --bin hxe -- -HE 'date:format(date:from_rfc3339(@time_hour),"%Y-%m") as @utc_month' docs/data/nyc-flights-2013-01.tsv
```

逐字节比较表头和 27,004 条结果。按原始 `year/month/day` 都在一月，按 UTC 应有 26,865 条在一月、139 条在二月。再以 `%F %H` 逐行核对，4,031 条的 UTC 日期与原始日期不同。另测省略 `as` 后自动列名随表达式改变，仍只占一个字段。

### 回归命令

先适配 `tools/probes/dates.rs`。`tools/check_eval.py` 把同一个探针复制到两个提交并逐字节比较 transcript。探针根据 `builtin_arity("date:parse")` 在 `strptime(@data,@fmt)` 与 `date:parse(@data,@fmt)` 之间选择写法，失败时在 transcript 中只写错误类别，成功时写完整值，使改名造成的调用处 span 变化不进入比较；普通与优化程序各写一行。另对 `'前🦊'; strptime(@data,@fmt)` 和新写法分别断言完整错误范围 `11..19` 和 `11..21`。基线实跑 63,896 组，616 组成功、63,280 组失败，须逐项相符。探针仍只覆盖解析入口；`strftime` 文本重载拆分为 `date:from_rfc3339` 与 `date:format` 的边界对照放在 `tests/functions/datetime.rs`。

```sh
UPDATE_SPEC_ENTRIES=1 cargo test --locked -p helixexpr --test conformance entry_list_matches_fixtures
UPDATE_TVA_ENTRIES=1 cargo test --locked -p helixexpr --test tva_cases --test tva_rows entry_list_matches_fixtures
cargo test --locked --test conformance --test tva_cases --test tva_rows
cargo test --locked --test syntax --test functions --test hosts --test language --test command --test tva_cli --test handbook
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --locked --no-default-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
python3 tools/pages.py
python3 tools/regressions.py
python3 tools/check_playground.py
```

候选版本形成 Git 提交后，执行 `python3 tools/check_eval.py dates --baseline f78e613 --candidate HEAD`。同时核对原生、WASI 和浏览器的时间结果。实际时钟只查类型与可用性，固定时钟才比较具体时刻。

## 七、第二轮的日历函数

### 从 lubridate 借鉴了哪些函数

[每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)原来枚举全年日期，筛出周五，再按年月分组。现在从月末倒推。给定年月，依次求当月天数、构造最后一天、取出星期编号。每月只需算一次星期。航班样本还需要按延误移动时刻，按周汇总并保留周一零点的时间值。

| 函数与返回类型 | 借鉴的 lubridate 函数 | 要解决的问题 |
| --- | --- | --- |
| `date:make(year, month, day) → datetime` | [`make_date`、`make_datetime`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L85-L136) | 直接把三列数字组成当天 UTC 零点，省去拼接和解析日期文本的步骤 |
| `date:days_in_month(year, month) → int` | [`days_in_month` 和内部的 `.days_in_month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L113-L133) | 已知年月就能求出 28 至 31 天，脚本不用维护月长表和闰年判断 |
| `date:weekday(t) → int` | [`wday(t, week_start=1)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L63-L109) | 按 UTC 取周一 1 至周日 7，可直接传给 `map`，也可用于筛选周末 |
| `date:add_seconds(t, n) → datetime` | [`dseconds(n)`、`dminutes(n)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/durations.r#L320-L328) 和[时刻加时长](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-addition.r#L16-L36) | 用计划时刻和延误计算实际时刻，允许提前、跨日和跨年，保留亚秒 |
| `date:floor(t, unit) → datetime` | [`floor_date`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/round.r#L187-L207) | 把时刻归到所在小时、日、周、月或年的起点，分组键仍能参与时间比较 |

五个函数的位置参数个数固定，均不读时钟或系统时区。年月日和秒数遵循[整数值规则](../functions/sequences.md#位置与数量)。具体参数和错误见[日期手册](../functions/datetime.md#构造时刻)。

### 从月末倒推最后一个星期五

[示例中的完整程序](../examples/records-and-statistics.md#last-friday-of-each-month)遍历十二个月。以 2024 年 2 月为例，可以在仓库根目录直接运行内置函数。

```sh
cargo run --locked --bin hxe -- -E '
date:days_in_month(2024,2) as @end;
date:make(2024,2,@end) | date:weekday() as @w;
@end - ((@w - 5 + 7) % 7) as @friday;
date:make(2024,2,@friday) | date:format("%F")'
```

2 月 29 日是周四，`@w` 为 4，距上一个周五 6 天，得到 `2024-02-23`。5 月 31 日恰好是周五，回退 0 天。先加 7 再[取余](../spec/operators.md#算术)，可以避免负余数把结果推到下个月。与逐日筛选的结果对照，2000 至 2399 年的 4,800 个月全部相符。

**为什么只给 `date:make` 三个参数？** 排班和月历需要指定哪一天，三个参数就能确定这一天的 UTC 零点。`date:make(2024,2,29)` 返回 `2024-02-29T00:00:00Z`，沿用现有的 `datetime`。`date:make(1900,2,29)`、`date:make(2024,4,31)` 和超出日历范围的年份报 `Domain`，不把越界日期进位到下月。[纯日期文本](#日期怎样变成时刻)仍按原规则解析。

lubridate 会把年月日转为整数，并循环使用较短的输入。实测 `make_date(2024,2.5,29)` 得 2 月 29 日，`make_date(2024,c(2,3),29)` 得两个日期。HelixExpr 对前者报 `Domain`，对月份数组报 `Type`。想得到两个时刻可以明确写 `map([2,3],m => date:make(2024,@m,29))`。

**为什么 `date:days_in_month` 直接接收年月？** lubridate 的公开 `days_in_month(t)` 先取月，再判闰年。它的内部函数 `.days_in_month(m,y)` 直接接收月和年。这里采用后者的思路，参数顺序与 `date:make` 一致，脚本可以直接传入年月两列。`date:days_in_month(1900,2)` 得 28，`date:days_in_month(2000,2)` 得 29，月份 0 或 13 报 `Domain`。上游也分别检查了[平年和闰年的十二个月](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-accessors.R#L689-L715)。

**从表格取星期时要先选日期。** 在[航班样本](../examples/flights.md#先查看几列)中，`date:weekday(date:make(@year,@month,@day)) >= 6` 用原始年月日判断当地排班，得到 6,033 班周末航班。`date:weekday(date:from_rfc3339(@time_hour)) >= 6` 用 UTC 日期判断，得到 6,052 班。两种判断有 1,101 条记录不同。前一种只借 UTC 零点计算给定日期的星期几，实际出发时刻仍要从时间列取得。

### 从计划整点还原出发时刻

`time_hour` 只精确到小时。先加上 `minute`，再加有正负号的 `dep_delay`。lubridate 的 `dminutes(n)` 把分钟数乘 60 存为秒数。这里让脚本显式换算，`date:add_seconds` 直接返回新时刻，省去时长类型和一组按单位命名的加法函数。下例保留没有实际出发时间的记录。

```sh
cargo run --locked --bin hxe -- -HE '
date:from_rfc3339(@time_hour) | date:add_seconds(60 * @minute) as @scheduled;
if(is_null(@dep_delay),null,date:add_seconds(@scheduled,60 * @dep_delay)) as @actual;
[@scheduled,@actual]' docs/data/nyc-flights-2013-01.tsv
```

例如 1 月 1 日的 MQ 3944 航班，计划整点为 `23:00Z`，加 35 分钟后为 `23:35Z`，再加 853 分钟得到次日 `13:48Z`。27,004 条记录中有 521 条缺少出发延误，其余 26,483 条换算回纽约钟点后与 `dep_time` 一致。按 UTC 计算，其中 719 班的实际出发日期与计划日期不同。

`date:add_seconds` 只移动整数秒。`1969-12-31T23:59:59.250Z` 加 1 秒得 `1970-01-01T00:00:00.250Z`。闰秒沿用 chrono 的处理。以 `2016-12-31T23:59:60.250Z` 为起点，加 0 保留原值，减 1 到 `23:59:59.250Z`，加 1 到次日 `00:00:00.250Z`。从普通秒出发不会推算历史闰秒。位移或所得时刻超出范围报 `Overflow`。这项运算不作[日历月的推算](#加一天加一个月和取整)。

### 为什么取整后仍返回时刻

只需周标签时，`date:format(@t,"%G-W%V")` 就够用。如果还要筛选、排序或比较各周的起点，用 `date:floor(@t,"week")` 得到时刻，由 [`collect_by`](../functions/higher-order.md#collect_by) 保留这个键。以[跨年周的分组](../functions/datetime.md#按-utc-取整)为例，2020 年 12 月 28 日和 2021 年 1 月 3 日归到同一周，1 月 4 日另开一组。最后才格式化，得到 `[["2020-12-28",2],["2021-01-04",1]]`。

取整单位限定为 `"hour"`、`"day"`、`"week"`、`"month"`、`"year"`，其余文本报 `Domain`。一律按 UTC，周从[周一零点](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-round.R#L693-L713)开始。恰好在边界上的值保持原样，向下取整超出时间范围报 `Overflow`。

### 实现和验收

- 在 [`src/builtin/mod.rs`](../../src/builtin/mod.rs) 按完整名字注册。用[分派测试](../../tests/functions/dispatch.rs)核对直接调用、管道、占位符和函数值。`2024 | date:make(2,29)` 和 `2.0 | date:make(2024,_,29)` 得到同一时刻。`map([date:make(2021,1,3),date:make(2021,1,4)],date:weekday)` 得到 `[7,1]`。
- [日历运算](../../src/transform.rs)用 `NaiveDate::from_ymd_opt` 同时检查年月日。求月长时先检查当月 1 日，再用 `Month::num_days`。这样兼容 chrono 0.4.40，也能拒绝所有月份的越界年份。单独调用 `Month::num_days` 只在二月检查年份。最大年份的十二月同样可以求天数，无需构造下一年。
- 星期用 `number_from_monday`。平移用 `TimeDelta::try_seconds` 和 `checked_add_signed`。周起点用 `checked_sub_days`，最早可表示的日期回退到周一会报 `Overflow`。`date:floor` 在两个参数通过类型检查后，按[单位名的 UTF-8 字节数](../spec/diagnostics.md#读取值和处理内容)计量，额度不足时先报 `Limit`。
- [日期测试](../../tests/functions/datetime.rs)和[核验用例](../spec/cases.md)覆盖闰年、跨年周、负位移、闰秒和时间边界。普通程序和 `optimized()` 都要保留原始错误位置，例如 `date:make(1900,2,29)` 在求值时报 `Domain 0..9`。原生和 WASI 回归独立运行，另用[日期对照](#怎样复跑日期对照)复核完整公历周期和航班样本。

## 八、参考实现与复测

### 从 lubridate 取哪些经验

**最值得借鉴的是把读取时刻、选择时区和提取字段分开。** 一班飞机可以按起飞地的周日排班，也可以计入 UTC 的下一周。先说清楚用哪个日历分组，才能决定该取哪些字段、哪些原始列要保留。

| 任务 | 从 lubridate 学到什么 | 在 HelixExpr 中怎样用 |
| --- | --- | --- |
| 逐行读表 | [从整列猜格式](#一行数据能否改变另一行的日期)时，同一行可能随样本改变含义 | 第一轮用本行的文本和指定格式确定结果。显式格式与 RFC 3339 的具体差异来自[迁移前的两个入口](#为什么保留两个读取入口) |
| 找每月最后一个星期五 | [按字段取整数](#取字段时怎样保持签名一致)，结合当月天数就能从月末倒推 | [第二轮](#七第二轮的日历函数)组合使用 `date:make`、`date:days_in_month`、`date:weekday`，用逐日筛选的算法校验 |
| 按出发地的日期汇总航班 | [换时区时可以保持时刻，也可以保持钟面读数](#同一班飞机落在哪一周) | 原始年月日和 UTC 时刻各有用途。只保存时刻会丢失分组所需的当地信息 |
| 用延误分钟数还原出发时刻 | [经过的秒数与日历上的变化](#加一天加一个月和取整)有不同的规则 | 用 `date:add_seconds` 处理固定时长。用周一起点作键时调用 `date:floor`。跨月结算日的进位与回退另议 |

`date:` 全名沿用[本项目的名字空间](language-review.md#列表与字符串的名字空间)，UTC 值、逐值调用、错误类别和[宿主时钟](#时钟怎样启用)也沿用 HelixExpr 的约定。下文源码和上游测试固定到本地 `ref/lubridate/` 对应的 [lubridate 1.9.5.9000](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/DESCRIPTION#L1-L4)，提交 `8e9f2b289ee8384d9499e2527fb1e449c97e5370`。

### 一行数据能否改变另一行的日期

lubridate 的 [`parse_date_time`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L624-L690) 接受一批文本和可能的字段顺序。默认先取样，[`.best_formats`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/guess.r#L241-L310) 从样本猜出带分隔符的格式，再按格式特征和匹配数排序。解析时[只把失败项交给下一种格式](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L777-L793)。一种格式先成功，后面就不会再改这条记录。

固定第一项和候选顺序，只换第二项。下面两次调用都能读出两条日期。

```r
library(lubridate)
first <- "01/02/2024 00:00"
orders <- c("mdy HM", "dmy HM")
parse_date_time(c(first, "12/31/2024 00:00"), orders)
parse_date_time(c(first, "31/12/2024 00:00"), orders)
```

| 第二项 | 能同时读出两项的顺序 | 第一项的 UTC 日期 |
| --- | --- | --- |
| `12/31/2024 00:00` | 月、日、年 | `2024-01-02` |
| `31/12/2024 00:00` | 日、月、年 | `2024-02-01` |

`train=FALSE` 跳过训练排序，仍会调用 `guess_formats`。`exact=TRUE` 才让调用者直接给出格式，仍可给多种。上游分别测试了[样本中有缺项](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-guess.R#L82-L93)和[显式指定多种格式](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-parsers.R#L1092-L1109)。

对 hxe，只要文本和格式相同，单独重跑、分批读取、调整行序都应得到相同的解析结果。对上表第一项写 `date:parse(@s,"%m/%d/%Y %R")` 得 1 月 2 日，写 `date:parse(@s,"%d/%m/%Y %R")` 得 2 月 1 日。混合来源的数据可以按来源列显式选格式。若来源未标明，两个格式都能成功，按尝试的先后也无法判定原意。

即使只读一个值，也要留意[只写小时的偏移量](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-parsers.R#L829-L842)。实测 `ymd_hms("2024-03-01T01:00:00+08")` 得到 `2024-02-29 17:00:00 UTC`，同一文本交给 `date:parse(@s,"%+")` 和 `date:from_rfc3339(@s)` 都报 `Domain`。第一轮以[原有脚本的接受范围](#为什么保留两个读取入口)为准。

lubridate 对解析失败的元素可返回 `NA` 并告警。HelixExpr 用 `map(@texts,date:from_rfc3339)` 时，非法文本在首次失败处报 `Domain`。若允许缺项，可写 `map(@texts,s=>if(is_null(@s),null,date:from_rfc3339(@s)))`，错误日期仍会暴露。

### 日期怎样变成时刻

[`ymd("2024-02-29")`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L70-L72) 默认得到 `Date`，[`ymd_hms("2024-02-29 00:00:00")`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L217-L219) 默认得到 UTC 时刻。若只给后者年月日，需要显式允许[省略末尾的时、分、秒](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/parse.r#L921-L952)，如 `ymd_hms("2024-02-29", truncated=3)`。反过来，[`today`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L38-L52) 先读 `now(tzone)`，再取该时区的日期。选定时区后才能回答“今天几号”。

HelixExpr 只有表示时刻的 `datetime`。`date:parse("2024-02-29","%F")` 报 `Domain`。业务约定 UTC 零点时可写 `date:parse("2024-02-29 00:00","%F %R")`。只需要当前 UTC 日期标签时，启用时钟后用 `date:format(date:now(),"%F")` 即可，结果为文本。

还要区分**检查日期**和**让越界字段进位**。lubridate 的 [`make_date` 和 `make_datetime`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/instants.r#L100-L136) 走两条路径。前者由 [`C_make_d`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/src/datetime.c#L160-L199) 核对月内日，后者把 `roll_month = "full"` 交给 `timechange::time_update`。上游也有[从月末进位到下月](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-instants.R#L76-L81)的测试。

| 年、月、日 | `make_date` | `make_datetime` 默认 UTC 零点 | HelixExpr 显式补 `00:00` 后按 `%F %R` 解析 |
| --- | --- | --- | --- |
| `1900, 2, 29` | `NA` | `1900-03-01` 零点 | `Domain` |
| `2000, 2, 29` | `2000-02-29` | `2000-02-29` 零点 | `2000-02-29` 零点 |

因此 `date:make` 借鉴 `make_date` 对年月日的检查，沿用 `make_datetime` 的 UTC 零点约定，避免把二月的坏记录记到三月。判闰年也要明确输入。[`leap_year`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/leap-years.r#L18-L25) 把数字当年份，其他值先取年。第二轮用给定年份的二月天数判断即可。

### 取字段时怎样保持签名一致

逐日筛选[每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)时，需要回答“全年迭代多少天”“哪几天是星期五”“哪些记录属于同一个月”。lubridate 的 [`yday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L135-L142) 从 1 数起，`yday(ymd("2024-12-31"))` 直接给出 366。[`wday`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L63-L109) 和 [`month`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-month.r#L32-L53) 既能返回编号，也能按语言环境给出标签。对筛选和分组，整数已经足够。月份键还要带上年份，最后输出才需要日期文本。

**同名的字段函数可以有不同的含义。** [`year`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L23-L35) 对时刻取公历年，对 `Period` 取年分量。`year(ymd("2024-02-29"))` 得 2024，`year(years(2))` 得 2。[第三轮](#九第三轮提取-utc-字段)沿用 `date:weekday` 的签名，只从单个 `datetime` 读取 UTC 字段，返回整数。遍历由 `map` 负责，文本标签交给 `date:format`。

**取秒要单独核对精度。** [`second`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-second.r#L20-L32) 从 `POSIXlt` 读取带小数的秒，`23:59:59.250` 得 `59.25`。这里建议的 `date:second` 取整数秒，与 `%S` 一致。对 `2016-12-31T23:59:60.250Z`，现有 `date:format(@t,"%S %f %s")` 得 `"60 250000000 1483228799"`。用 Unix 秒数除以 60 取余只能得到 59，会丢掉[闰秒](../functions/datetime.md#从文本读出时刻)。

### 星期几和一年中的第几周

**星期的起点会改变筛选结果。** `wday` 默认读全局选项 `lubridate.week.start`，未设置时周日为 1。直接照搬 `wday(t) == 5` 会筛出周四，2024 年一月最后一项会从 26 日变成 25 日。与现有 `%u` 相同的是 `wday(t, week_start = 1)`。`date:weekday` 固定周一为 1，原例的 `str:eq(date:format(@t,"%u"),"5")` 可以改写成 `date:weekday(@t) == 5`。

**周序号还要选定哪一天算第一周。** lubridate 的 [`week`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-week.r#L26-L28) 从 1 月 1 日起每七天分一组，1 月 1 日至 7 日总是第 1 周。[`isoweek`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-week.r#L36-L51) 和 [`isoyear`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-year.r#L73-L86) 都先找到本周的星期四。该星期四的公历年决定 ISO 周年，该年的第一个星期四所在周是第 1 周。

| UTC 日期 | `yday` | 默认 `wday` | 周一起算的 `wday` 与 `%u` | `week` | `isoyear` 与 `isoweek` 组成的 `%G-W%V` |
| --- | --- | --- | --- | --- | --- |
| 2018-12-31 | 365 | 2 | 1 | 53 | 2019-W01 |
| 2021-01-03 | 3 | 1 | 7 | 1 | 2020-W53 |
| 2021-01-04 | 4 | 2 | 1 | 1 | 2021-W01 |
| 2024-02-29 | 60 | 5 | 4 | 9 | 2024-W09 |

若把 `%Y` 和 `%V` 拼在一起，`2018-01-01` 和 `2018-12-31` 都会落入 `2018-W01`，两周相隔 364 天。现有脚本用 `date:format(@t,"%G-W%V")` 就能分开。若以后要取整数，应成对提供 `date:iso_year` 与 `date:iso_week`，避免用含义不明的 `date:week`。上游把[星期起点和跨年周](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-accessors.R#L79-L175)与[周年](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-accessors.R#L458-L469)分别测试。

### 同一班飞机落在哪一周

[一月航班样本](#用实际数据验收)中，B6 707 航班的计划出发时间是纽约当地 1 月 6 日 23:59。`time_hour` 记录计划出发时间所在的整点，值为 `2013-01-07T04:00:00Z`。把这个时刻记作 `t`，把 `"America/New_York"` 记作 `ny`。

| 操作 | 看到的日期和钟点 | 对应 UTC 时刻 | 按看到的日期分周 |
| --- | --- | --- | --- |
| 直接读取 `t` | 1 月 7 日周一 04:00 UTC | 1 月 7 日 04:00 UTC | 2013-W02 |
| `with_tz(t, ny)` | 1 月 6 日周日 23:00 纽约时间 | 1 月 7 日 04:00 UTC | 2013-W01 |
| `force_tz(t, ny)` | 1 月 7 日周一 04:00 纽约时间 | 1 月 7 日 09:00 UTC | 2013-W02 |

[`with_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L29-L52) 保持时刻不变，让调用者读到另一地区的日历字段。[`force_tz`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/time-zones.r#L110-L131) 把原来的钟面读数当成目标地区的时间，适合修正误标的时区。对这条时区正确的记录，后者会把时刻推迟五小时。两种操作的差异见[上游时区测试](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-time-zones.R#L1-L49)。

逐条核对 27,004 条航班，`with_tz` 得到的纽约日期全部符合原始 `year/month/day`。改用 UTC 后有 4,031 条换日，其中 541 条由周日跨到周一，连 ISO 周也变了。按出发地排班应保留原始日期列，按同一时间线比较航班则用 `date:from_rfc3339(@time_hour)`。UTC 的周键可直接用 `date:format(date:from_rfc3339(@time_hour),"%G-W%V")`。

数字偏移量只能说明某个时刻与 UTC 的差。纽约当地 `2024-03-10 02:30` 不存在，`2024-11-03 01:30` 出现两次。lubridate 的 `force_tz` 用 `roll_dst` 分别决定[跳过和重复的钟点](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-daylight-savings.R#L1-L26)怎样处理，默认前者得 `NA`，后者取切换后的一次。给 HelixExpr 明确传入 `-04:00` 和 `-05:00`，两条 01:30 记录就能分别读成 `05:30Z`、`06:30Z`。地区时区若要进入核心，还须确定这些选择和时区数据版本，并验证原生与 WASI 一致。

### 加一天、加一个月和取整

lubridate 用三类值区分经过的时间和日历上的变化。下表令 `t = ymd_hms("2024-03-09 12:00:00", tz="America/New_York")`。次日凌晨纽约进入夏令时。

| 要回答的问题 | lubridate 的表示 | 结果 |
| --- | --- | --- |
| 经过 24 小时是几点 | [`Duration`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/durations.r#L324-L330) 存秒数，`t + ddays(1)` 加 86,400 秒 | 3 月 10 日 13:00 |
| 明天同一钟点是什么时刻 | [`Period`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/periods.r#L520-L529) 保留日历单位，`t + days(1)` 将日期前进一天 | 3 月 10 日 12:00 |
| 从今天中午到明天中午过了多久 | [`Interval`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/intervals.r#L212-L240) 保留起点和有方向的秒数，`int_length(interval(t, t + days(1)))` 读取跨度 | 82,800 秒，即 23 小时 |

上游对[两种加法](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-addition.r#L16-L62)有[跨夏令时测试](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-ops-addition.R#L1-L22)。即使只用 UTC，月份长短和边界选择依然会改变结果。

- **目标月没有这一天。** 令 `d = ymd("2024-01-31")`。`d + months(1)` 得 `NA`。[`d %m+% months(1)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/ops-m+.r#L123-L151) 退到 2 月 29 日，再用 `%m-% months(1)` 回到 1 月 29 日。上游分别测试[加月时回退](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-ops-addition.R#L236-L249)和[退到月末](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-rollback.R#L1-L20)。采用回退就不能保证加减互逆。
- **正好落在月初。** [`ceiling_date(x, "month")`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/round.r#L236-L259) 默认根据输入类型决定是否前进。输入纯日期 `2024-03-01` 得 `2024-04-01`，输入 `2024-03-01 00:00:00 UTC` 保持原时刻。[边界测试](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/tests/testthat/test-round.R#L499-L555)还覆盖显式指定 `change_on_boundary` 的情况。

月报只需标签时用 `date:format(@t,"%Y-%m")`。需要当月起点参与时间比较时，用 [`date:floor(@t,"month")`](#为什么取整后仍返回时刻)。以后有推算截止时间的需求，再分别决定单位、越界处理和恰好在边界时是否前进。

### 怎样复跑日期对照

[对照脚本](../../tools/probes/lubridate.R)先复现两批数据对首项的不同解释，再将每批记录连同明确的格式按原序和逆序交给 hxe。随后用 lubridate 独立计算预期。对完整公历周期，既核对 `date:from_rfc3339` 和 `date:format` 的输出，又用年月日三列直接检验内置的 `date:make`、`date:weekday` 和 `date:floor`。

月历和航班计算还会分别运行内置函数与[脚本原型](../../tools/probes/date-candidates.hxe)。原型通过 `import` 加载，`@date:make` 读取库字段，`date:make` 调用内置函数。原型只供合法样本对照，参数检查、数值范围和错误位置以仓库测试为准。

| 输入 | 核对结果 |
| --- | --- |
| 2000 至 2399 年每天 UTC 零点 | 146,097 天的日期、年内日序、星期、ISO 周键和周一起点全部一致。其中 687 天的公历年与 ISO 周年不同 |
| [航班样本](../maintenance/test-sources.md#航班样本)中的 `time_hour` | 27,004 条全部一致。另用原始年月日与 UTC 日期分别计算周键，核对换日和跨周的记录数 |
| 2000 至 2399 年每月的年、月 | 4,800 个月的天数、月末星期和最后一个星期五全部一致。最后一个星期五由 R 逐日筛选得出 |
| 当地排班日期、计划整点、分钟和出发延误 | 逐行核对两种日期的星期、27,004 个计划时刻、26,483 个实际时刻、521 条缺项和每班所属的 UTC 周一起点 |
| 带偏移量、跨年周、恰在边界的时刻 | 五种取整结果与 `floor_date` 一致。闰秒和纳秒位移另用写明的预期值核对，避免用 R 的 `POSIXct` 表示闰秒 |

这项试验单独运行，常规构建和回归无需 R 或 `ref/`。本次用 R 4.4.2、上述 lubridate 提交和 timechange 0.4.0。已装好相应 R 包时，在仓库根目录执行以下命令。脚本会打印实际加载的版本。

```sh
cargo build --release --locked --bin hxe
Rscript --vanilla tools/probes/lubridate.R target/release/hxe
```

只传一个路径时，该程序必须同时能运行内置函数和原型。要对照第二轮之前的 hxe，按 `Rscript --vanilla tools/probes/lubridate.R 旧版路径 target/release/hxe` 的顺序传入两个路径。旧版运行第一轮的读取与格式化检查和脚本原型，第二个程序运行第二轮的内置函数。两者分别与独立预期比较。

## 九、第三轮提取 UTC 字段

**范围已定，尚未实现。** 第二轮从月末倒推星期五，输入里已经有年月。这次要处理相反的情形，手上只有一个时刻，需要整数参与比较、计算和分组。以判断当天是否为月末为例，基线 `6872c05` 需要三次格式化再转整数。

```text
int(date:format(@t,"%d")) ==
  date:days_in_month(int(date:format(@t,"%Y")),int(date:format(@t,"%m")))
```

实施后用下面的程序验收。预期为 `[false,true,true]`，同时覆盖平年和闰年的二月。

```text
[date:make(2024,2,28),date:make(2024,2,29),date:make(2023,2,28)]
  | map(t => date:day(@t) == date:days_in_month(date:year(@t),date:month(@t)))
```

### 七个函数的契约

每个函数只接收一个 `datetime` 位置参数，返回 `int`，无命名选项。按时刻的 UTC 日期和钟点取值，不读时钟、系统时区或原始偏移量。文本需先解析，其他类型（含 `null`、数组、函数）报 `Type`。保留缺项可写 `if(is_null(@t),null,date:year(@t))`，批量提取用 `map(@times,date:year)`。

| 拟用签名 | 整数含义与范围 | lubridate 对照 | 输出对照 | chrono 读取方式 |
| --- | --- | --- | --- | --- |
| `date:year(t)` | 公历年，`-262143` 至 `262142`，含 0 年 | `year(t)` | `%Y` | `year()` |
| `date:month(t)` | 月，1 至 12 | `month(t)` | `%m` | `month()` |
| `date:day(t)` | 月内日，1 至 31 | [`day(t)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-day.r#L52-L59) | `%d` | `day()` |
| `date:day_of_year(t)` | 年内日序，1 至 365 或 366 | `yday(t)` | `%j` | `ordinal()` |
| `date:hour(t)` | 24 小时制，0 至 23 | [`hour(t)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-hour.r#L20-L27) | `%H` | `hour()` |
| `date:minute(t)` | 分，0 至 59 | [`minute(t)`](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-minute.r#L20-L27) | `%M` | `minute()` |
| `date:second(t)` | 整秒，通常为 0 至 59，闰秒为 60 | `second(t)` 的整数部分 | `%S` | 见下文 |

**整秒不舍入。** 对齐 [`%S` 的闰秒规则](#取字段时怎样保持签名一致)。chrono 把闰秒多出的一秒放在纳秒字段里，用 `dt.second() + dt.nanosecond() / 1_000_000_000` 读取。`59.999999999` 得 59，`60.250` 得 60。只调用 `second()` 或对 Unix 秒数取余会漏掉闰秒。小数部分仍可用 `date:format(@t,"%f")` 读取。

### 先写这些用例

在 [`tests/functions/datetime.rs`](../../tests/functions/datetime.rs) 按下列顺序断言七个整数。带 `T` 的输入用 `date:from_rfc3339` 读取，年月日三列用 `date:make` 构造。预期直接写入测试，格式化结果只作交叉检查。

```text
[date:year(@t),date:month(@t),date:day(@t),date:day_of_year(@t),
 date:hour(@t),date:minute(@t),date:second(@t)]
```

| 输入 | 预期 | 验证重点 |
| --- | --- | --- |
| `2024-03-01T01:04:05.250+08:00` | `[2024,2,29,60,17,4,5]` | 换算 UTC 后回到闰日 |
| `2023-12-31T23:30:00-01:00` | `[2024,1,1,1,0,30,0]` | 跨年后日序归 1 |
| `2018-12-31T23:59:59.999999999Z` | `[2018,12,31,365,23,59,59]` | 已进入 ISO 周年 2019，公历年仍为 2018 |
| `2016-12-31T23:59:60.250Z` | `[2016,12,31,366,23,59,60]` | 保留闰秒和当天的年月日 |
| `1969-12-31T23:59:59.750Z` | `[1969,12,31,365,23,59,59]` | 纪元前取非负整秒 |
| `1900,3,1` 和 `2000,3,1` | `[1900,3,1,60,0,0,0]` 和 `[2000,3,1,61,0,0,0]` | 世纪年的闰年规则 |
| `0,2,29` | `[0,2,29,60,0,0,0]` | 0 年为闰年 |
| `-262143,1,1` 和 `262142,12,31` | `[-262143,1,1,1,0,0,0]` 和 `[262142,12,31,365,0,0,0]` | 日历两端 |

基线对七个全名都报 `UnknownName`。例如 `date:year(date:make(2024,2,29))` 在检查时指向 `0..9`，实施后应得整数 `2024`。下表是实施后的预期。分别验证普通程序与 `optimized()`，错误范围按原始 UTF-8 字节计算。

| 源码 | 阶段与预期 |
| --- | --- |
| `map([date:make(2023,12,31),date:make(2024,1,1)],date:year)` | 结果 `[2023,2024]` |
| `"中"; date:day_of_year(null)` | 求值 `Type 7..23` |
| `map([date:make(2024,2,29),null],date:day)` | 求值 `Type 32..40`，指向回调全名 |
| `date:year(date:from_rfc3339("bad"))` | 求值 `Domain 10..27`，保留内层解析错误 |
| `date:year(date:make(2024,2,29),zone=1)` | 检查 `UnknownName 31..35`，指向选项名 |
| `if(false,date:year(),42)` | 检查 `Arity 9..18` |
| `if(false,date:year(null),42)` | 结果 `42`，不执行未选分支 |

### 实施顺序与完成条件

1. **先固定调用和错误。** 在[分派测试](../../tests/functions/dispatch.rs)按函数索引的字母顺序为七项各加一例，覆盖直接调用、自动传入首参、`_` 占位和函数值。用同一组错误输入检查全部七项。先在基线上确认新名字报 `UnknownName`。
2. **注册和取值。** 在 [`src/builtin/mod.rs`](../../src/builtin/mod.rs) 登记七个 `1..=1` 的普通内置函数并接入分派。在 [`src/transform.rs`](../../src/transform.rs) 沿用 `date:weekday` 的类型检查，直接读取 chrono 字段并转换为 `Value::Int`。无需新依赖或语法树分支。
3. **核对宿主和额度。** 在[宿主测试](../../tests/hosts/namespaces.rs)确认全名跳过宿主注册表，`date:year(@t):30` 给宿主留下 `:30`。不添加短名或 `std:` 别名，`date:now` 仍是唯一的宿主例外。取字段不扫描或生成文本。在[工作量测试](../../tests/language/work.rs)中用 `exact_work("date:year(date:make(2024,2,29))", 5, "29")` 核对两次调用和三个字面量共 5 单位。少 1 单位时应在最后一个字面量 `29` 报 `Limit`。
4. **同步手册和演示。** 更新[函数索引](../functions/README.md)、[日期手册](../functions/datetime.md)、[语言评审](language-review.md)、README 和 CHANGELOG。把月末判断和跨时区取值写成可运行示例。[站点检查](../../site/test.mjs)核对完整签名和顺序。日期内置从 8 个增至 15 个，另有可选时钟。全站签名从 124 个增至 131 个，自动列出的 `std:` 全名仍为 76 个。
5. **补规范回归。** 在[第 07 组](../spec/cases.md#07-函数)末尾追加值、回调、类型和静态检查用例，按[维护步骤](../maintenance/conformance.md#维护核验用例)生成测试入口。下列命令覆盖入口刷新、专项测试和 WASI 回归。完成[仓库提交前检查](../../AGENTS.md#构建与验证)后，把文首和本节状态改为已实现。

```sh
UPDATE_SPEC_ENTRIES=1 cargo test --locked -p helixexpr --test conformance entry_list_matches_fixtures
cargo test --locked --test functions --test hosts --test language --test conformance --test handbook
python3 tools/regressions.py
```

**可选的独立对照。** 扩展[日期对照脚本](../../tools/probes/lubridate.R)时，把七字段表达式交给 `builtin_hxe`。2000 至 2399 年的 146,097 天用 lubridate 核对年月日和年内日序，另用航班计划时刻和带非零秒的样本核对时分秒。闰秒用上表的独立预期。常规测试继续脱离 R 和 `ref/` 运行。

### 其余日历字段怎样排期

本轮只做上表七项。按年月分组时使用 `[date:year(@t),date:month(@t)]` 作键，避免把两个年份的一月合并。[ISO 周年与周数](#星期几和一年中的第几周)已有 `%G`、`%V`，需要整数时再成对考虑 `date:iso_year` 和 `date:iso_week`。判闰年可以用 `date:days_in_month(@year,2) == 29`。`leap_year`、`today`、`quarter` 仍暂缓，季度还要区分[自然年和财年](https://github.com/tidyverse/lubridate/blob/8e9f2b289ee8384d9499e2527fb1e449c97e5370/R/accessors-quarter.r#L11-L40)。
