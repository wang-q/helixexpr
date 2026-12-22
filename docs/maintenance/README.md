# 维护与验证

[文档目录](../README.md) · [编写手册](handbook.md) · [规范核验](conformance.md) · [测试来源](test-sources.md) · [改写旧脚本](migration.md) · [兼容性决定](tva.md)

## 核心实现

`ast::parse`、`parse` 和 `parse_with_result_ast` 共用[解析器](../../src/parser.rs)。
[语法树构造器](../../src/ast/builder.rs)按源码写法组合操作数，生成可执行代码时则允许复用函数节点、插入管道绑定和追加模板捕获。
命名调用先查宿主声明。宿主覆盖 `if` 时，必须在解析实参前确定分支是否各有作用域。宿主覆盖 `fmt` 时，模板不产生隐藏参数。
词元只保存源码切片和起始字节。没有左圆括号时不分配配对表，注释在收集词元时丢弃。
[作用域](../../src/parser/scope.rs)优先查最近绑定。大量查找需要反复扫描较长的作用域时，才建立名字索引。退出作用域时恢复被遮蔽的定义。`fmt` 仍按调用前的作用域查找。

| 复用范围 | 保存的数据 | 改动时重点检查 |
| --- | --- | --- |
| 一份 `Expression` | [`Code`](../../src/program.rs) 中的节点、源码范围、外部引用、内置调用的执行方式、字面量数组与正则、格式模板和可选的常量折叠结果 | 同一份脚本可绑定多次。源码标签按调用方保存。动态模式和动态模板不能把行数据留给下一次求值 |
| 一种 `Program` 输入布局 | 每次外部引用对应的内部槽号、按物理位置去重后的输入、各函数的捕获位置 | 按解析顺序报告绑定错误，按物理顺序准备输入。两个名字可以指向同一列，重绑后也可能指向不同列 |
| 一个 [`Session`](../../src/session.rs) | 初值、已提交的跨行值、更新目标、可写状态的保留额度和当前程序 | 创建时先扣除只读初值的份额。成功重绑只替换布局，失败仍可用旧程序。整行成功且更新值都符合额度后才一起提交，筛选掉输出也会提交 |
| 一次[求值](../../src/eval.rs) | 实际输入、局部变量、剩余工作量和可选诊断 | 输入槽只为引用列分配。公开的参数数量、列号和已保存函数的调用额度仍按完整布局计算 |
| 一次多项[遍历](../../src/higher_order.rs) | 直接读输入的正则调用最近使用的一份模式文本和编译结果 | 嵌套回调共享，按实际文本核对。正常返回、短路和失败都释放，相邻遍历各自开始 |

[列绑定](../../src/program/columns.rs)在表头较宽且累计扫描足够多时，才为脚本用到的名字建索引。同名列保留最左位置，按解析时记录的引用顺序报告首个绑定错误。绑定结束后只留下槽号，重绑会重新查找。
会话只在成功行之间复用容量至多 64 个值槽的缓冲。复用前清空其中的值，失败行和较大缓冲都会释放。已返回的闭包始终持有自己的捕获值。

[调用准备](../../src/plan.rs)只检查已解析的内置函数，保留原参数和源码范围。注册的同名宿主函数仍收到实际值。以下情况尤其需要核对错误顺序。

- `contains` 的第一个实参直接写成数组且各项都是字面量时，首次构造成功后按原顺序保存。每份脚本最多预留 1,000,000 个位置，每个数组自身也占一个。超出的调用照常求值。较长名单反复扫描后才排序下标，首项命中不推动建索引。每次仍求第二个参数并检查完整的键。
- [整数区间](../../src/builtin/range.rs)直接传给数组回调函数或 `len`、`count`、`is_empty`、`first`、`last` 时，先计入整个区间的工作量，再按需取值。绑定、返回或传给宿主时构造数组。按需取值和展开共用 `i128` 偏移计算，展开时在循环外确定起点、步长和长度。浮点区间仍逐项检查能否前进。
- [`split`](../../src/builtin/text.rs) 直接传给上述五种查询时，按从左到右的匹配顺序计算结果，无需保存整个数组。`first` 也要为最后一段计费。空分隔符可以用已缓存的字符数算出总开销，额度不足时仍逐段扣费。`split(@s,@d) | len()` 能直接计数，`len(_)` 形式先绑定管道左值，仍需生成数组。
- [数组拼接](../../src/builtin/sequences.rs)先检查所有参数和总长度，额度足够才一次扣费、一次分配。余额不足时按原顺序逐个数组扣费。后面的类型错误优先于前面数组的复制开销，`scan` 各步和闭包仍可保存原数组。

[小额度测试](../../src/eval/work.rs)逐步改变初始额度，核对首次执行、缓存复用、重绑和失败重试。复用数组或折叠结果时扣除记录的实际开销。余额或深度不足以保证成功时，按原树求值以定位首次错误。见[实现优化的对照用例](test-sources.md#实现优化的对照用例)。

[闭包捕获](../../src/function.rs)首次遍历函数体时记录要检查的槽号和访问的节点数。后续创建闭包仍从当前行读取值，只保存非空的捕获。额度不足以走完函数体时，重新按原顺序访问节点，精确定位超限处。旧函数值仍持有定义时的布局。

[共享值](../../src/shared.rs)在创建文本时记录字符数，在创建数组和闭包时汇总深度、输入大小和会话保留量。
数组还记录是否含有函数，比较排序键时无需逐层查找。汇总只读取直接子项的记录，各位置都计入，超出 `usize` 的总量按最大值处理。
[共享测试](../../tests/hosts/sharing.rs)检查共享存储、独立修改外层、状态回滚和重复嵌套。
[工作量测试](../../tests/language/work.rs)按[计量规则](../spec/diagnostics.md#工作量和容量)算出每个操作的开销，分别留出刚够和少 1 单位的额度。

新增普通内置函数时，在 [`builtin/mod.rs`](../../src/builtin/mod.rs) 的 `builtins!` 中登记名字和参数数量，在 `Builtin::apply` 中指定实现。漏写分派时编译器会指出缺少的分支。
正则调用单独登记在 `RegexOp` 中。解析器确认调用目标后，只有 `Plan::Regex` 保存模式来源。[求值器](../../src/eval.rs)的 `apply_eager` 按从左到右的顺序求实参，普通函数只接收值和额度。`Builtin::can_fold` 和 `Plan::folding` 分别决定能否预计算，以及复用前是否需要按最小额度复验。
算法按职责放在[数值](../../src/builtin/numeric.rs)、[序列](../../src/builtin/sequences.rs)、[文本](../../src/builtin/text.rs)或[正则、日期、编码和摘要](../../src/transform.rs)模块。同步更新[函数索引](../functions/README.md)、规则和用例。在[调用样例表](../../tests/functions/dispatch.rs)中按索引顺序填入各个实参和预期值，复查[普通调用、管道和宿主覆盖](test-sources.md#函数共享值和宿主边界)。

| 要核对的问题 | 从哪里查 |
| --- | --- |
| 怎样区分语句和结果表达式？ | [解析器](../../src/parser.rs)的 `Reader::program` 把每个分号前的顶层表达式记入 `statements`，只有未加分号的表达式进入 `result`。[求值器](../../src/eval.rs)先执行语句，再求可选的结果。对照[语法树](../../tests/syntax/grouping.rs)和[调用顺序](../../tests/conformance/evaluation.rs)。 |
| 表达式显示时哪些括号必须保留？ | [解析器](../../src/parser.rs)和[显示代码](../../src/ast/display.rs)共用[运算符定义](../../src/ast.rs)中的优先级和结合方向。[优先级测试](test-sources.md#怎样复测组合)独立给出预期，检查显示后重新解析的分组。 |
| `replace` 如何限制扩展后的输出？ | `text::replace` 在分配前计算 UTF-8 字节数，空模式也要计入替换次数。 |
| 结构化输出怎样给引号内的文本计费？ | [格式化器](../../src/format.rs)整段写普通字符，余额不足时按 Unicode 标量扣费。引号和反斜杠的转义可一次写两个字节，只够一个字节时仍扣除开头的反斜杠。 |
| 日期格式解析和检查各做什么？ | [日期实现](../../src/transform.rs)成组解析相邻的日历字段，`%s` 单独处理有符号的纪元秒。日期提示只检查内置调用的字面量格式，见[静态报告](../cli/options.md#查看引用和检查列名)。 |
| `take` 怎样处理负数？ | `sequences::cut` 对文本按字符、对数组按元素计数，共用 `clamped_index`。文本、数组和正则的整数下标检查都在 [`value::exact_index`](../../src/value.rs)。 |
| 内置 `if` 为何跳过一个分支？ | [求值器](../../src/eval.rs)的 `Call::If` 先算条件，再求选中的一支。`and` 和 `or` 也各按条件短路。普通内置函数的一两个实参用定长数组传递，与 `eval_args` 一样从左到右求值，遇到首个错误即停止。 |
| `fmt` 的位置参数能否读到捕获值？ | 不能。`format_call` 先记录模板和显式参数的总数，再按调用前的作用域追加捕获。[静态检查](../../src/inspect.rs)和[渲染](../../src/format.rs)都按 `Node::Format` 保存的分界确定可用的位置参数。 |
| `map` 何时调用回调？ | [`higher_order.rs`](../../src/higher_order.rs) 的 `Signature` 指明回调的位置和形参数量。`Call::eval` 先求实参，再检查输入。`Call::apply` 按数组顺序逐项调用回调，`any` 等操作的提前结束条件也在这里。 |

静态查询不执行函数。字面量正则和模板的缓存只在求值或常量折叠时填充。`fmt` 最多缓存 512 处占位符和 `%%` 的位置及格式说明。更多时仍可执行，和动态模板一样逐段扫描。准备失败也走逐段扫描，避免靠后的语法错误盖过前面的输出错误。
[常量折叠](../host/README.md#预先计算常量)时，从语句和结果逆序查找仍可能执行的节点。每个用到的 Lambda 继续检查函数体。仅字面量能确定跳过的分支才排除。
剩余候选项共用一份工作量额度，限制为动态分支准备大量 `fmt` 等常量的开销。
比较普通程序与 `optimized()` 时，同时核对类型、首次错误的源码范围、输出顺序和[资源额度](../../src/diagnostic.rs)。剩余额度或深度不足以复用折叠结果时，求值器会按原表达式执行，保留实际失败的位置。

## hxe 执行流程

[命令入口](../../cli/src/main.rs)的 `run` 读取选定的脚本，遇到 `-c` 或 `--inspect` 就在静态检查或输出报告后返回。
正常执行时，`execute` 先检查输出路径，再由 `Script::parse` 检查语法和静态调用。需要命名表头或替换目标时，同一次解析还会保留结果表达式的语法树。
hxe 默认按执行路径求值。Rust 宿主主动调用 `optimized()` 时，依赖输入的条件分支也可能预先编译正则。复测时把首轮准备成本和逐行开销分开。

| 要核对的问题 | 从哪里查 |
| --- | --- |
| 哪些文件会读，哪些路径受保护？ | [参数处理](../../cli/src/args.rs)用 `Source` 和 `Rows` 选定脚本与数据。指定结果文件时，`Options::output` 还会保护因 `-E` 而跳过的脚本文件和因 `-r` 而跳过的数据文件，前提是这些文件已存在。[输出端](../../cli/src/output.rs)在执行前和截断前核对文件身份。 |
| 换文件后为何要重绑，累计值又为何还在？ | [表格执行](../../cli/src/table.rs)先打开全部输入文件，再逐个处理表头和记录。`Stream` 保留会话和 `@__index`。每个文件有自己的 [`Layout`](../../cli/src/layout.rs)，即使首条记录与上一文件的末条等宽，也要按新列名重绑。表头不参与求值或计数。 |
| 一行要读多少列？ | HelixTSV 确定列界。[`Fields`](../../cli/src/record.rs) 按绑定的位置提供文本。`@0` 和保留原列的输出能共用一份制表符记录。合法时借用原文，遇到非法字节时整行替换，制表符保证相邻字段的编码不会连在一起。输出在筛选通过后才处理，重排或替换时按列写出。 |
| 短行会在 `print` 之前报错吗？ | 首条记录或行宽变化时，`Layout::bind` 依次检查替换字段、绑定表达式、检查文本列位置。通过后 `Stream::record` 才执行脚本。重排所需的行宽在筛选和结果渲染后检查，已过滤的行跳过这项检查。 |
| 单次求值和逐行求值如何共用输出规则？ | 两条路径都调用 [`Mode::write_result`](../../cli/src/mode.rs)。`skip-null` 只跳过顶层的 `null`，`filter` 只判断真假。无数据源时传入的记录为 `None`，因此筛选通过时只写一个换行。 |
| 宽行的末列报错会留下半行吗？ | [字段写出](../../cli/src/mode/fields.rs)先在行缓冲中格式化普通结果。首次需要分段写出时，先校验余下字段。追加和替换先准备结果字段，再按输入布局拼接。各字段转换通过后才向输出端写入。 |

`Output::line` 在首次写出时打开结果文件。两条路径成功结束后都调用 `Output::finish`，即使没有结果也会创建或清空文件并检查刷新错误。测试时单独核对脚本的 `print` 和 [`-o` 写出的内容](../cli/output.md#标准环境与输出通道)。

## 修改后怎样验证

先为改动选一组能独立判断结果的输入。规则有变化时，一起更新[相应正文和例子](handbook.md#怎样划分文档)及[核验用例](conformance.md#维护核验用例)。

| 改动 | 先查哪组测试 | 重点核对 |
| --- | --- | --- |
| 语法和求值 | [语法树和分组](../../tests/syntax/main.rs)、[语言语义](../../tests/language/main.rs)、[按用例组查专项测试](conformance.md#逐章审核) | 失败阶段、错误范围、普通程序与优化程序的值和类型 |
| 输入、会话和宿主函数 | [宿主接口](../../tests/hosts/main.rs)、[宿主一致性](../../tests/conformance/hosts.rs) | 绑定与重绑、回调顺序、错误发生后保存的状态 |
| 函数和格式 | [函数测试](../../tests/functions/main.rs)、[签名测试](../../src/handbook.rs) | 签名与注册表、调用方式、实参数量、边界值和返回类型 |
| 命令行 | [进程测试](../../cli/tests/command/main.rs)、[手册中的命令](handbook.md#终端命令) | 退出码、标准输出和标准错误、输入文件和结果文件的字节 |
| Rust 接口 | [接入指南的代码块](handbook.md#rust-程序)、[根目录 README](../../README.md#embed-in-rust) 和 Rustdoc | 从应用构建并运行，检查所有公开入口与示例的写法一致 |
| 章节、链接和在线程序 | [站点构建](../../tools/pages.py)、[网页测试](../../site/test.mjs) | 章节顺序、旧书签、在线程序的讲解位置、原生和 WebAssembly 的结果 |

## 按模块复跑

分组测试的目录名是 Cargo 的 `--test` 入口，目录内的 `main.rs` 列出模块。原来单独跑的 `--test session_fields` 现在用 `--test hosts session_fields::`。去掉模块筛选条件即可跑整个入口。

```sh
cargo test --locked -p helixexpr --test language bindings::
cargo test --locked -p helixexpr --test functions sequences::
cargo test --locked -p helixexpr --test functions dispatch::
cargo test --locked -p helixexpr --test functions range_missing_end
cargo test --locked -p helixexpr --test hosts session_fields::
cargo test --locked -p hxe --test command files::
cargo test --locked -p hxe --test tva_cli cli_expr_headers::
```

上面的 `range_missing_end` 只检查 `range()` 缺少参数的情形。筛选条件没有命中时，Cargo 也会成功退出。核对输出中的测试数，或在命令末尾加 `-- --list` 查看完整名称。按来源复跑 TVA、Perl 和 JSONata 用例见[测试来源](test-sources.md)。

## 复核命令

在 HelixExpr 根目录执行。先运行改动涉及的测试，交付前再运行全套。[本地构建说明](../../README.md#local-development)列出站点和 WASI 所需的工具。
原生测试会[检查子模块](../../tests/support/discovery.rs)和 [TVA 测试去向](test-sources.md#从-tva-迁入的测试)。这两项需要读取目录或启动测试程序，仅在原生环境运行。
`tools/regressions.py` 用 Node.js 在 `wasm32-wasip1` 上执行核心行为和一致性测试，再逐条比较原生与 WASI 的[通用及按行回归结果](test-sources.md#从-tva-迁入的测试)。
两端共用 Rust 实现，其他实现也可以读取[同一份核验表](../spec/cases.md)独立检查预期。

```sh
cargo test --locked -p helixexpr --test syntax --test conformance
cargo test --locked -p helixexpr --lib handbook
cargo test --locked -p hxe --test command --test handbook
cargo test --locked -p helixexpr --doc
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo test --workspace --locked
cargo test --workspace --locked --release
python3 tools/pages.py
python3 tools/regressions.py
```

## 性能复测

在仓库根目录执行。两组测试都先检查结果，计时不作为通过条件。

```sh
cargo run --locked --release --example expr_eval
cargo run --locked --release --example expr_eval -- layout
cargo build --locked --release -p hxe
python3 tools/bench_rows.py
```

[库基准](../../examples/expr_eval.rs)以纳秒报告每次操作的平均耗时。`prepare` 分开测解析、生成结果树、绑定和折叠。`first_optimization` 与 `first_eval` 使用各自独立的新程序，准备程序的时间另计。其余项目先预热。
`row` 输入已经拆成字段，分别引用第一列和整行。`regex` 对比固定布局和每行在两三列之间切换。`callbacks` 用 1、10、100 个元素比较直接回调、动态选择函数、创建闭包、创建后调用和单独调用已有闭包。`format` 对比字面量和动态模板。
`members` 用分别解析的程序测名单首次求值、重复命中首项和未命中。`range` 分开测首项命中、末项命中、先绑定再查找和只读长度。
另用绑定输入对照区间展开、数组拼接、切分和 Unicode 切片。先核对普通与优化程序的结果，再计普通程序的求值时间，不含输入生成和绑定。

[`layout` 专项](../../examples/expr_eval/layout.rs)把小规模输入和容易出现重复扫描的大规模输入放在一起。`scope` 对照读取最近绑定和读取外部名字。`headers` 只测绑定，分别用窄表、重复读首列和查找宽表靠后的多列作对照。
`fold` 测新程序首轮折叠，条件分别由字面量和输入提供。`seeds` 只测逐行求值，对照有无只读初值及有无更新。造数据、建会话和核对预期均在相应计时之外。

[命令行基准](../../tools/bench_rows.py)生成临时 TSV，核对退出码、标准错误和输出字节，覆盖宽表、保留或丢弃整行、非法 UTF-8、正则重绑和遍历、名单筛选、混合字段及嵌套输出。计时包括启动进程、读表、求值和写到空设备。每组默认取 7 轮中位数，单位为毫秒。
用 `--baseline /path/to/old/hxe` 加入已保存的基线程序，每轮打乱两个版本的顺序。用 `--hxe` 指定当前程序的路径，`--rounds` 设置轮数。比较时使用同一台机器、工具链和构建配置，记录输入规模。合成数据只代表相应的工作负载。

同一次构建保留以下对照。逐项加入改动，同时与最初的基线和上一步比较。若发现未改动的路径变慢，单独开关相关改动，确认哪些组合能复现。

| 组别 | 要分清的开销 |
| --- | --- |
| `range` | 直接求和与先保存数组再求平均都需要生成整数数组。只测 `len(range(...))` 会漏掉逐项取值 |
| `callback` | `map` 原样返回参数，`filter` 保留全部或一半元素。三条命令都不调用切分和拼接 |
| `concat` | 短数组、反复拼接的 `reduce` 和保留每步结果的 `scan` |
| `split` | 同一行分别直接计数、先绑定再计数、输出所有片段。另测长行取末项和空分隔符计数 |
| `control` | 长 Unicode 文本中段切片、短文本拼接和动态格式日期解析 |

分配次数和堆峰值要另测。对同一输入运行内存分析工具时保留一次完整进程的统计，计时则关掉分析工具。回退随构建变化时，可在临时副本对照不同编译单元数，并查看受影响函数的采样和生成代码。单机耗时只用于复测，不设为 CI 通过条件。

## 待审清单

目前没有待决定的规范问题。新增条目时记下最小输入、版本、两边的结果、对已有脚本的影响和改写方法。
已经确认的修改、旧 TVA 的缺陷、HelixLang 的兼容要求和复核后照旧的行为归入 [TVA 兼容性决定](tva.md)。历史差异保留[逐项确认进度](tva.md#逐项确认进度)。

可选访问可以在有具体用例时另行评估。现有脚本可以[用 `assoc` 或 `item` 区分缺项与空值](../design/README.md#区分缺失数据与失败)，用 `if` 跳过缺失输入。
