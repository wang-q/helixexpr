# 日期函数的名字空间与迁移计划

[设计原则](README.md) · [时刻与 UTC](README.md#时间值表示一个确定的时刻) · [列表与字符串的名字空间](language-review.md#列表与字符串的名字空间) · [现行日期手册](../functions/datetime.md) · [注册函数的全名](../spec/functions.md#注册函数的全名) · [标准环境](../host/functions.md#注册标准环境)

**第一轮已实现，基线为 `f78e613`。** 下文保留评审时的建议、拟用名字和对照预期，现行接口以[日期时间](../functions/datetime.md)和[函数索引](../functions/README.md)为准。第一轮迁入 `date:`、拆出 `date:from_rfc3339` 并启用 `date:now` 时钟；第二轮字段仍待实际脚本评估。

例如，按指定格式读取时间，再按 UTC 日期分组，可把 `strptime(@s,"%F %R %z") | strftime("%F")` 改成 `date:parse(@s,"%F %R %z") | date:format("%F")`。输入 `2024-03-01 01:00 +0800` 时，分组键仍为 `"2024-02-29"`。

## 一、这次需要决定什么

| 决定 | 建议 | 对使用者的影响 |
| --- | --- | --- |
| A　公开名字 | `strptime` 改为 `date:parse`，`strftime` 改为 `date:format`。一次移除旧短名及 `std:` 写法 | 调用和传值都写全名，保留原来的实参顺序。用户脚本、宿主生成的表达式和自动表头都要检查 |
| B　文本入口 | 把 `strftime` 内部读取 RFC 3339 文本的能力独立为 `date:from_rfc3339`，`date:format` 只收时间值 | 可以直接 `map(@texts,date:from_rfc3339)`。格式化文本要先解析，错误位置、求值顺序和额度可能变化 |
| C　时钟 | 标准环境把 `now()` 改为 `date:now()`。仅接受固定零参数、无选项的[时钟注册](#时钟怎样启用) | hxe 和在线演示同步迁移。普通 `parse` 仍读不到时钟。自定义宿主需核对注册名、签名和回调，签名不符时按未启用处理 |
| D　名字归属 | 像 `str:` 一样保留整个 `date:`，只让 `date:now` 走宿主注册表 | 已经注册 `date:parse`、`date:custom` 等名字的宿主需先改用自己的前缀。详见[冲突实测](#四宿主和名字解析) |

建议 A 至 D 一起交付。A 可以独立于 B 审核，若只改名，`date:format` 将继续按首参类型选择是否解析文本。C 若暂缓，保留现有 `now()` 和时钟权限，D 也就无需例外。[第二轮](#七第二轮候选)另行决定。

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

在基线的临时宿主注册表中声明第一轮的拟用签名和第七节示例用到的候选字段签名，调用、管道、函数值和第七节的完整示例均能解析并绑定。候选字段仍留到第二轮。`Source::prefix_in` 能在 `date:parse(@s,"%+"):30` 的第二个冒号前停下，`sequence_with` 允许跨段绑定并调用 `@read`。第三节的回调和本节的时钟签名筛选都用临时宿主模拟，正式的内置分派、名字保留和标准环境仍待实现后验收。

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

## 七、第二轮候选

**优先考虑按 UTC 取日历字段。** [每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month)为了拿到整数，先把日期格式化成文本，再转整数或做文本比较。这个例子能检验哪些函数值得增加。下表各项单独接收一个 `datetime`，返回整数，其他类型含 `null` 报 `Type`。先用现有格式化结果交叉核对，再让 Rust 直接读取字段。

| 优先级 | 候选函数 | 约定与验收 |
| --- | --- | --- |
| 先做真实示例需要的四项 | `date:year`、`date:month`、`date:weekday`、`date:day_of_year` | 公历年、月 1 至 12、周一 1 至周日 7、年内第 1 至 366 天。`2024-02-29` 为周四、第 60 天。对应 `%Y`、`%m`、`%u`、`%j` |
| 有拆列需求再补 | `date:day`、`date:hour`、`date:minute`、`date:second` | 月内日 1 至 31，时 0 至 23，分 0 至 59，整秒与 `%S` 一致。闰秒 `60.250` 要读出 `60`，小数部分仍可经 `%f` 输出 |
| 有按周汇总需求再成对引入 | `date:iso_year`、`date:iso_week` | `2018-12-31` 属于 `2019-W01`，`2021-01-03` 属于 `2020-W53`。成对对照 `%G` 和 `%V`，避免把公历年和 ISO 周数组合 |

若采纳首组，可把该例改成下列写法。第一轮只改解析与输出，保留原有 `%j`、`%u` 和 `%Y-%m` 算法，便于分开验证。

```text
2024 as @year;
fmt("%(@year)-12-31T00:00:00Z") | date:from_rfc3339() | date:day_of_year() as @days;
range(1, @days + 1)
  | map(d => date:parse(fmt("%(@year)-%(@d:03) 00:00"), "%Y-%j %R"))
  | filter(t => date:weekday(@t) == 5)
  | chunk_by(t => [date:year(@t), date:month(@t)])
  | map(month => date:format(last(@month), "%F"))
```

逐项核对现有 12 个日期，首项 `2024-01-26`，末项 `2024-12-27`。再用两个年份的一月检查分组键，不能只按月号合并。另用航班样本验证跨日、跨月后的年份和月份。

### 从 lubridate 取哪些经验

对照本地 `ref/lubridate/`，`DESCRIPTION` 版本 `1.9.5.9000`，提交 `8e9f2b289ee8384d9499e2527fb1e449c97e5370`。下表源码相对其 `R/`，测试相对 `tests/testthat/`。日常构建和回归只依赖本仓库。

| 源码与测试 | 参考项目的做法 | 对 HelixExpr 的取舍 |
| --- | --- | --- |
| `parse.r`、`guess.r`，`test-parsers.R`、`test-guess.R` | `ymd` 默认返回日期，`ymd_hms` 默认使用 UTC。`parse_date_time` 可从一批数据猜格式，关闭训练仍可能猜测，`exact=TRUE` 可以指定确切格式 | 逐行求值时不能让其他行改变本行解释。保留显式格式和独立 RFC 3339 入口。固定输入打乱顺序后每行结果应相同 |
| `instants.r`，`test-instants.R` | `now`、`today` 依赖时区，`make_date` 和 `make_datetime` 分别从字段构造日期与时刻 | 时钟由宿主启用。仅有年月日的输入若要落在 UTC 零点，应另审专用构造函数。先确定 `1900-02-29` 报错、`2000-02-29` 有效等边界 |
| `accessors-day.r`、`accessors-week.r`、`accessors-year.r`、`accessors-second.r`，`test-accessors.R` | `wday` 默认周日起算，`week` 从年初每七天分段，`isoweek` 与 `isoyear` 另算，`second` 带小数 | 借鉴按字段取值，星期编号沿用现有 `%u`。区分公历年和 ISO 周年，显式说明秒的精度 |
| `leap-years.r` | `leap_year` 遇到数字直接当年份，遇到日期则先读年 | 若将来需要判闰年，建议只收年份整数。时间值先显式取年，避免按首参类型切换含义 |
| `time-zones.r`，`test-time-zones.R`、`test-daylight-savings.R` | `with_tz` 保持同一时刻，`force_tz` 保持钟面读数，两者在跨日和夏令时转换时结果不同 | 只保留 UTC 时刻。引入地区时区前须解决时区数据版本、重复或不存在的当地时间，以及原生与 WASI 的一致性 |
| `round.r`、`timespans.r`、`durations.r`、`periods.r`、`intervals.r`、`ops-m+.r`，`test-round.R`、`test-rollback.R` | 区分经过的秒数、日历单位与起止区间。日期取整有边界选择，`%m+%` 在目标月份没有对应日时可退到月末 | 暂缓取整和日期加减。先决定恰好落在边界如何取整、1 月 31 日加一月如何处理、回退后再减一个月是否可逆 |

本次审核只决定第一节的 A 至 D。字段读取、纯日期、日历运算和地区时区均不随第一轮迁入。
