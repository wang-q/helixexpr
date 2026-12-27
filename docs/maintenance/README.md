# 维护与验证

[文档目录](../README.md) · [编写手册](handbook.md) · [规范核验](conformance.md) · [测试来源](test-sources.md) · [兼容性复测用例](migration.md) · [兼容性决定](tva.md)

## 项目分工

| 项目 | 职责 |
| --- | --- |
| HelixTSV | 共用的记录扫描、表头与字段拆分 |
| HelixExpr | 解析、绑定、求值、标准函数和会话机制 |
| hxe | 使用 HelixExpr 和 HelixTSV 运行用户脚本，管理输入、会话、诊断和输出 |
| TVA | 维护表格处理的专用原生算法 |
| HelixLang | 负责几何、布局与渲染，按所选版本接入公共表达式和表格能力 |

可脱离文件和记录独立使用的运算可以放进核心。由用户脚本定义的逐行处理交给 hxe，专用表格算法由 TVA 维护。涉及绘图符号时同时核对[宿主语法](../host/README.md#嵌入-hxs)和[固定版本的对照](test-sources.md#hxs-语法对照)。

决定新能力放在哪里时，先试着用[普通库函数](../spec/libraries.md#库返回什么)表达业务约定。例如 `window` 检查宽度、步长、深度和工作量，脚本决定每窗哪些观测参与平均。用脚本替换已有内置函数前，还要对照[求值顺序、首个错误和资源开销](test-sources.md#提取库函数后的求值和开销)。`if` 和 `default` 决定哪些实参会执行，依赖求值器的分支规则。

命名选项的第一轮验证见[试用计划](named-options-plan.md)。现行规则见[函数调用约定](../spec/functions.md#调用约定)和[宿主的命名参数](../host/functions.md#宿主的命名参数)。

## 核心实现

`ast::parse`、`parse` 和 `parse_with_result_ast` 共用[解析器](../../src/parser.rs)。
[语法树构造器](../../src/ast/builder.rs)按源码写法组合操作数，生成可执行代码时则允许复用函数节点、插入管道绑定和追加模板捕获。
`Reader::arguments` 按源码顺序保留位置实参和选项值，读取时检查选项写法。生成可执行程序时，`Arguments::check_signature` 先检查位置数量，再逐个核对选项名。已知的 Lambda 保存选项下标，宿主调用在检查通过后才把选项组成关联列表。
裸名字调用优先采用宿主声明。宿主覆盖 `if` 或 `default` 时，必须在解析实参前确定分支是否各有作用域。宿主覆盖 `fmt` 时，模板不产生隐藏参数。
词元只保存源码切片和起始字节。遇到第一个 `(`、`[` 或 `{` 时才分配配对表，注释在收集词元时丢弃。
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
- [按需生成序列](../../src/builtin/series.rs)适用于直接传给数组回调函数或 `len`、`count`、`is_empty`、`first`、`last` 的整数区间、滑动窗口和 `zip`。先检查整个结果的工作量和深度，再按需取值。筛选或取键后若还需原记录，复用当前行。绑定、返回、通过 `_` 传递或交给宿主时仍构造完整数组。
  - 整数区间的按需取值和展开共用 `i128` 偏移计算，展开时在循环外确定起点、步长和长度。浮点区间仍逐项检查能否前进。
  - [滑动窗口](../functions/collections.md#window)只计算完整窗口的深度，排除步长跳过的元素和不足一窗的尾部。首参缺失时，宽度和步长都合法才把 `null` 交给外层函数。
  - [按位置配对](../functions/collections.md#zip)先求出所有列，再检查类型。空列和 `null` 列都产生 `[]`。只检查各列共同前缀增加一层后的深度。在计算初值和回调之前，释放临时列用不到的尾部，其他读者持有的列仍共享完整存储。
  - 在[本地回调](../../src/higher_order.rs)中用数组形参接收 `zip` 或 `window` 的一行时，直接从各列或窗口把元素绑定到局部槽位。筛选、排序和分组需要返回整行时才构造这一行。检查[短路与额度](../../src/eval/work.rs)和[文本与子数组的共享](../../tests/hosts/sharing.rs)。
- [`str:split`](../../src/builtin/text.rs) 直接传给上述五种查询时，按从左到右的匹配顺序计算结果，无需保存整个数组。`first` 也要为最后一段计费。空分隔符可以用已缓存的字符数算出总开销，额度不足时仍逐段扣费。`str:split(@s,@d) | len()` 能直接计数，`len(_)` 形式先绑定管道左值，仍需生成数组。
- [数组拼接](../../src/builtin/sequences.rs)先检查所有参数和总长度，额度足够才一次扣费、一次分配。余额不足时按原顺序逐个数组扣费。后面的类型错误优先于前面数组的复制开销，`scan` 各步和闭包仍可保存原数组。

[小额度测试](../../src/eval/work.rs)逐步改变初始额度，核对首次执行、缓存复用、重绑和失败重试。复用数组或折叠结果时扣除记录的实际开销。余额或深度不足以保证成功时，按原树求值以定位首次错误。见[实现优化的对照用例](test-sources.md#实现优化的对照用例)。

[闭包捕获](../../src/function.rs)首次遍历函数体时记录要检查的槽号和访问的节点数。后续创建闭包仍从当前行读取值，只保存非空的捕获。额度不足以走完函数体时，重新按原顺序访问节点，精确定位超限处。旧函数值仍持有定义时的布局。

[共享值](../../src/shared.rs)在创建文本时记录字符数，在创建数组和闭包时汇总深度、输入大小和会话保留量。
数组还记录是否含有函数，比较排序键时无需逐层查找。汇总只读取直接子项的记录，各位置都计入，超出 `usize` 的总量按最大值处理。
[共享测试](../../tests/hosts/sharing.rs)检查共享存储、独立修改外层、状态回滚和重复嵌套。
[工作量测试](../../tests/language/work.rs)按[计量规则](../spec/diagnostics.md#工作量和容量)算出每个操作的开销，分别留出刚够和少 1 单位的额度。

新增普通内置函数时，在 [`builtin/mod.rs`](../../src/builtin/mod.rs) 的 `builtins!` 中一起登记名字、位置参数数量和可用的选项名，在 `Builtin::apply` 中指定实现。漏写分派时编译器会指出缺少的分支。
标准环境在 [`standard.rs`](../../src/standard.rs) 的 `environment_signatures!` 中登记。两个注册表都从同一条声明分别提供位置数量和选项名。宿主同名覆盖短名时整份签名一起替换，单独提供选项名不会覆盖内置实现。

[全名](../spec/functions.md#注册函数的全名)在解析时选定目标。`Resolved::lookup` 让 `std:` 复用短名表，`str:` 和 `date:` 按完整名字查内置签名。`str:` 的普通函数和正则函数都按全名登记。`str:len` 直接读取文本保存的 Unicode 标量数。

`Reader::named_callee` 对这三个保留名字空间跳过宿主查询，唯一例外是 [`date:now`](../host/functions.md#注册可传递的函数)。检查时钟注册时要比较完整的 `0..=0` 范围和命名选项 `None`。只比较范围端点会把已耗尽的范围当成零参数签名，导致直接调用与函数值的检查结果不同。其他名字空间按完整名字注册。
`Reader::function_ref` 把可传递的注册函数编译成无捕获的函数值。内置函数转发到原调用节点，带选项的函数分别保留省略和显式传入两种调用。宿主函数直接接收连续的参数槽，若声明了选项，最后一槽按实参顺序存放键值对。检查[函数值调用](../../tests/functions/options.rs)时要覆盖同一函数先指定选项、再省略选项和显式传入 `null`。

`Code::builtin_reference` 只识别内置函数引用。`Reader::check_callback` 在调用签名通过后检查回调。`Expression::builtin_calls` 用实际调用处的参数检查正则和日期字面量。两者都复用已解析的目标，避免把用户编写的转发函数当成内置调用。核对[检查时机](../../tests/functions/callbacks.rs)和[提示位置](../../tests/hosts/inspection.rs)。

正则调用单独登记在 `RegexOp` 中。解析器确认调用目标后，只有 `Plan::Regex` 保存模式来源。[求值器](../../src/eval.rs)的 `apply_eager` 按从左到右的顺序求实参，普通函数只接收值和额度。`Builtin::can_fold` 和 `Plan::folding` 分别决定能否预计算，以及复用前是否需要按最小额度复验。
算法按职责放在[数值](../../src/builtin/numeric.rs)、[序列](../../src/builtin/sequences.rs)、[文本](../../src/builtin/text.rs)或[正则、日期、编码和摘要](../../src/transform.rs)模块。同步更新[函数索引](../functions/README.md)、规则和用例。在[调用样例表](../../tests/functions/dispatch.rs)中按索引顺序填入各个实参和预期值，复查[普通调用、管道和宿主覆盖](test-sources.md#函数共享值和宿主边界)。

| 要核对的问题 | 从哪里查 |
| --- | --- |
| 怎样区分语句和结果表达式？ | [解析器](../../src/parser.rs)的 `Reader::sequence` 在顶层和块内都区分带分号的语句和可选的结果表达式。`Reader::compound` 在右花括号处恢复外层名字。[求值器](../../src/eval.rs)的 `run_sequence` 共用语句执行规则，块内没有结果表达式时返回 `null`。对照[语法树](../../tests/syntax/blocks.rs)和[调用顺序](../../tests/conformance/evaluation.rs)。 |
| 表达式显示时哪些括号必须保留？ | [解析器](../../src/parser.rs)和[显示代码](../../src/ast/display.rs)共用[运算符定义](../../src/ast.rs)中的优先级和结合方向。[优先级测试](test-sources.md#怎样复测组合)独立给出预期，检查显示后重新解析的分组。 |
| `str:replace` 如何限制扩展后的输出？ | `text::replace` 在分配前计算 UTF-8 字节数，空模式也要计入替换次数。 |
| 结构化输出怎样给引号内的文本计费？ | [格式化器](../../src/format.rs)整段写普通字符，余额不足时按 Unicode 标量扣费。引号和反斜杠的转义可一次写两个字节，只够一个字节时仍扣除开头的反斜杠。 |
| 日期格式解析和检查各做什么？ | [日期实现](../../src/transform.rs)成组解析相邻的日历字段，`%s` 单独处理有符号的纪元秒。日期提示只检查内置调用的字面量格式，见[静态报告](../cli/options.md#查看引用和检查列名)。 |
| `take` 怎样处理负数？ | `sequences::cut` 用 `clamped_index` 确定数组切分点。`str:take` 和 `str:drop` 复用 `text::substr`，按 Unicode 标量切分文本。文本、数组和正则的整数下标检查都在 [`value::exact_index`](../../src/value.rs)。 |
| 内置 `if` 为何跳过一个分支？ | [求值器](../../src/eval.rs)的 `Call::If` 先算条件，再求选中的一支。`Call::Default` 只在第一项为 `null` 时求备用值。`and` 和 `or` 也各按条件短路。普通内置函数的一两个实参用定长数组传递，与 `eval_args` 一样从左到右求值，遇到首个错误即停止。 |
| `fmt` 的位置参数能否读到捕获值？ | 不能。`format_call` 先记录模板和显式参数的总数，再按调用前的作用域追加捕获。[静态检查](../../src/inspect.rs)和[渲染](../../src/format.rs)都按 `Node::Format` 保存的分界确定可用的位置参数。 |
| 解构引入几个局部名字？ | [解析器](../../src/parser.rs)用 `Node::Unpack` 记录 `as` 引入的连续槽位，对数组形参另记实参序号、宽度和源码范围。[闭包](../../src/function.rs)按实参个数检查调用，计算捕获时排除全部形参槽位。`(acc,[x,y])` 接收两个实参，占用三个槽位。 |
| `map` 何时调用回调？ | [`higher_order.rs`](../../src/higher_order.rs) 的 `Signature` 指明回调的位置和形参数量。`Call::prepare` 依次求实参并检查输入。`Call::apply` 按数组顺序逐项调用回调，`any` 等操作的提前结束条件也在这里。 |
| 截取能停止哪些步骤？ | [调用计划](../../src/plan.rs)在名字解析后识别截取函数是否直接接收可逐项产生值的内置函数。[截取求值](../../src/higher_order/prefix.rs)先准备输入和各步实参，再沿相连调用传递每项。`flat_map` 用一组待访问的数组记录展开位置。普通扫描与逐项扫描共用 `Call::advance`，两种截取共用停止项的保留规则。 |

显式的花括号在公开语法树中始终保留。编译时，只有一个表达式且不直接写入绑定槽位的块可复用该表达式的节点，从而保留字面量模板和已知回调的静态信息。例如 `{ (x=>@x+1) as @f }` 中的普通别名沿用 Lambda 节点，宿主可以直接[取得函数](../host/functions.md#调用函数值)。
改用 `@__f` 时，单名绑定会生成 `Node::Bind`。这类绑定和解构产生的 `Node::Unpack` 都要保留在块内，以免被误识别成[跨行写入](../spec/rows.md#跨行变量)。有前置语句或末尾分号的块也保留原结构。
修改这条规则时，核对[语法树](../../tests/syntax/blocks.rs)、[闭包捕获与会话](../../tests/hosts/blocks.rs)、[执行及计量](../../tests/language/blocks.rs)和[自动表头](../../cli/tests/command/headers.rs)。[规范核验](conformance.md)还会给合法程序套块，检查返回值、输出和错误位置。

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
| 静态导入 | [虚拟源码与宿主](../../tests/hosts/imports.rs)、[hxe 文件入口](../../cli/tests/command/imports.rs) | 对照[规范](../spec/libraries.md)复核首次加载链、共享依赖、来源身份、额度、跨文件重绑和输出保护 |
| 输入、会话和宿主函数 | [宿主接口](../../tests/hosts/main.rs)、[宿主一致性](../../tests/conformance/hosts.rs) | 绑定与重绑、回调顺序、错误发生后保存的状态 |
| 函数和格式 | [函数测试](../../tests/functions/main.rs)、[签名测试](../../src/handbook.rs) | 签名与注册表、调用方式、实参数量、边界值和返回类型 |
| 命令行 | [进程测试](../../cli/tests/command/main.rs)、[手册中的命令](handbook.md#终端命令) | 退出码、标准输出和标准错误、输入文件和结果文件的字节 |
| Rust 接口 | [接入指南的代码块](handbook.md#rust-程序)、[根目录 README](../../README.md#embed-in-rust) 和 Rustdoc | 从应用构建并运行，检查所有公开入口与示例的写法一致 |
| 章节、链接和在线程序 | [站点构建](../../tools/pages.py)、[网页测试](../../site/test.mjs) | 章节顺序、旧书签、在线程序的讲解位置、原生和 WebAssembly 的结果 |

## 按模块复跑

分组测试的目录名是 Cargo 的 `--test` 入口，目录内的 `main.rs` 列出模块。原来单独跑的 `--test session_fields` 现在用 `--test hosts session_fields::`。去掉模块筛选条件即可跑整个入口。
根目录的 `Cargo.toml` 把 `cli/tests/` 下的 `command`、`handbook` 和 `tva_cli` 登记为需要 `cli` 特性的测试。默认运行时包含这三组。

```sh
cargo test --locked --test language bindings::
cargo test --locked --test functions sequences::
cargo test --locked --test functions dispatch::
cargo test --locked --test functions range_missing_end
cargo test --locked --test hosts session_fields::
cargo test --locked --test hosts --test command imports::
cargo test --locked --test command files::
cargo test --locked --test tva_cli cli_expr_headers::
```

上面的 `range_missing_end` 只检查 `range()` 缺少参数的情形。筛选条件没有命中时，Cargo 也会成功退出。核对输出中的测试数，或在命令末尾加 `-- --list` 查看完整名称。按来源复跑 TVA、Perl 和 JSONata 用例见[测试来源](test-sources.md)。

### 静态导入的跨宿主验证

本仓库用虚拟源码模拟 HXS 分段入口，在原生和 WASI 中验证图元回调、跨文件中文位置和共享工作量。库与入口各消耗约六十万单位时，入口应在实际超限处报 `LimitReason::Work`。hxe 另测单次求值和按行计费，检查模式和没有记录的输入都不应触发库输出。

HelixLang 的实际接入仍需在姊妹项目验证。库可以返回图元值，库内的 `draw`、`page`、`each` 等语句和入口空循环中的非法指令应在初始化前拒绝。一次编译的库、入口分段和绘图表达式共用额度。文件入口须保护所有依赖，整份图稿成功后才替换输出文件。

## 复核命令

在 HelixExpr 根目录执行。先运行改动涉及的测试，交付前再运行全套。[本地构建说明](../../README.md#local-development)列出站点和 WASI 所需的工具。
原生测试会[检查子模块](../../tests/support/discovery.rs)和 [TVA 测试去向](test-sources.md#从-tva-迁入的测试)。这两项需要读取目录或启动测试程序，仅在原生环境运行。
`tools/regressions.py` 用 Node.js 在 `wasm32-wasip1` 上执行核心行为和一致性测试，再逐条比较原生与 WASI 的[通用及按行回归结果](test-sources.md#从-tva-迁入的测试)。
两端共用 Rust 实现，其他实现也可以读取[同一份核验表](../spec/cases.md)独立检查预期。

```sh
cargo test --locked --test syntax --test conformance
cargo test --locked --lib handbook
cargo test --locked --test command --test handbook
cargo test --locked --doc
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo test --workspace --locked
cargo test --locked --no-default-features
cargo test --workspace --locked --release
python3 tools/pages.py
python3 tools/regressions.py
```

## 发布前核对

库和 `hxe` 同属 Cargo 包 `helixexpr`，版本只在根目录的 `Cargo.toml` 中声明。默认特性 `cli` 启用命令行及其依赖。网页演示、WASI 回归和[只用库的宿主](../host/README.md#通过-cratesio-引入)关闭默认特性。
`Cargo.toml` 将上传目标限定为 crates.io。用 `cargo release config` 核对生效的配置。完整发布时 `publish`、`tag` 和 `push` 均为 `true`。上传包由本地 cargo-release 执行，推送标签后 GitHub Actions 构建各平台的 `hxe`。

### 本地打包与安装

在干净的工作区运行下列命令。用解包后的清单测试库、命令行和手册，再把 `hxe` 安装到临时目录，核对版本。`build.yml` 的质量检查还会验证关闭默认特性后库的依赖树里没有 `clap`、`flate2` 和 `helixtsv`。

```sh
cargo package --locked -p helixexpr
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
package="target/package/helixexpr-$version"
cargo test --locked --manifest-path "$package/Cargo.toml"
prefix=$(mktemp -d)
cargo install --locked --path "$package" --root "$prefix"
test "$("$prefix/bin/hxe" --version)" = "hxe $version"
```

用 `cargo package --locked -p helixexpr --list` 复核文件清单。保留库和命令行的源码、示例、测试、手册和样本。命令行测试读取[航班样本](test-sources.md#航班样本)，手册测试会运行[筛选完整钻石表](../cli/README.md#筛选完整的钻石表)的命令，两份 TSV 都要随包分发。站点工具留在仓库中。

### 发布 Cargo 包与 GitHub 标签

1. 在根目录的 `CHANGELOG.md` 中整理未发布的变更，核对旧脚本的改写说明。提交相关改动后，在干净的 main 分支执行[复核命令](#复核命令)和[本地打包与安装](#本地打包与安装)。
2. 用 `cargo release minor -v` 预演次版本发布。修订版用 `patch`。核对目标版本、README、变更日期和标签名 `vX.Y.Z`。
3. 完整发布需要获得上传到 crates.io、打标签和推送的授权。只发布 GitHub 版本时加 `--no-publish`。只在本地生成发布提交和标签时，同时加 `--no-publish --no-push`。核对授权范围和预演结果后，保留预演时的选项并加 `--execute` 执行。单用 `--no-push` 仍会上传包。
4. 推送后用 `git ls-remote` 核对远端分支和标签指向的提交。核对发布提交中的 `Cargo.toml`、`Cargo.lock` 和文档，确认 `hxe --version` 与标签一致。

下游项目可以[按标签引用](../host/README.md#通过-git-标签引入)。在下游运行 `cargo check` 并核对锁文件中的提交。

### 核对 crates.io 上的包

完整发布后，将 `X.Y.Z` 换成发布版本，用 `cargo install --locked helixexpr --version X.Y.Z` 安装命令，核对 `hxe --version`。
在独立项目用[版本依赖](../host/README.md#通过-cratesio-引入)复跑宿主示例。HelixLang 更新依赖后，核对原生与 WASM 锁文件里的版本、来源和校验和。在 HelixLang 根目录运行 `cargo test --locked --test expr_host`，对照独立求值与图稿中的结果。

### 自动检查与发布产物

- 推送 `v*` 标签时，`publish.yml` 核对标签、包版本、README 和变更记录，运行库和命令行测试。检查通过后用本版变更记录创建 GitHub Release，重跑时复用已有发布。Linux、macOS 和 Windows 分别构建 hxe，打包后立即上传，单个平台失败不会取消其他平台的任务。三个平台都成功后再上传汇总校验文件 `SHA256SUMS`。失败时标签可能已经可用，先核对已有发布和附件。
- `codecov.yml` 在 main 收到推送时运行，也可手动执行。用 `cargo llvm-cov --workspace --locked --lcov --output-path target/lcov.info` 生成报告，保存为 Actions 产物。main 上还会向 Codecov 提交报告，请在仓库的 Actions secrets 中配置 `CODECOV_TOKEN`。
- `fuzz.yml` 每周一执行 `python3 tools/check_eval.py syntax`，用固定种子生成表达式与截断输入，复核优先级、解析入口和格式化往返。排查时从相同提交复跑。
- `bench.yml` 每周二构建 release 版 hxe，核对输出并为每个场景采集三轮耗时。下载 Actions 产物可查看样本、结果和运行环境。两项每周检查都允许手动执行。

## 性能复测

在仓库根目录执行。两组测试都先检查结果，计时不作为通过条件。

```sh
cargo run --locked --release --example expr_eval
cargo run --locked --release --example expr_eval -- layout
cargo run --locked --release --example expr_eval -- missing
cargo build --locked --release --bin hxe
python3 tools/bench_rows.py
```

[库基准](../../examples/expr_eval.rs)以纳秒报告每次操作的平均耗时。`prepare` 分开测解析、生成结果树、绑定和折叠。`first_optimization` 与 `first_eval` 使用各自独立的新程序，准备程序的时间另计。其余项目先预热。
`row` 输入已经拆成字段，分别引用第一列和整行。`regex` 对比固定布局和每行在两三列之间切换。`callbacks` 用 1、10、100 个元素比较直接回调、动态选择函数、创建闭包、创建后调用和单独调用已有闭包。`format` 对比字面量和动态模板。
`members` 用分别解析的程序测名单首次求值、重复命中首项和未命中。`range` 分开测首项命中、末项命中、先绑定再查找和只读长度。
另用绑定输入对照区间展开、数组拼接、切分和 Unicode 切片。先核对普通与优化程序的结果，再计普通程序的求值时间，不含输入生成和绑定。

[`missing` 专项](../../examples/expr_eval/missing.rs)核对[航班配对和嵌套字段查找](../design/list-conversion.md#先配对还是先删空)。它比较普通程序与优化程序的结果和求值工作量，输出不含耗时。

[`layout` 专项](../../examples/expr_eval/layout.rs)把小规模输入和容易出现重复扫描的大规模输入放在一起。`scope` 对照读取最近绑定和读取外部名字。`headers` 只测绑定，分别用窄表、重复读首列和查找宽表靠后的多列作对照。
`fold` 测新程序首轮折叠，条件分别由字面量和输入提供。`seeds` 只测逐行求值，对照有无只读初值及有无更新。造数据、建会话和核对预期均在相应计时之外。

[命令行基准](../../tools/bench_rows.py)默认运行 37 组带独立预期的用例，覆盖宽表、保留或丢弃整行、非法 UTF-8、正则重绑和遍历、名单筛选、混合字段及嵌套输出。各组先核对退出码、标准错误和输出字节。计时包括启动进程、读表、求值和写到空设备。每组默认取 7 轮中位数，单位为毫秒。
用 `--baseline /path/to/old/hxe` 加入已保存的基线程序，每轮打乱两个版本的顺序。用 `--hxe` 指定当前程序的路径，`--rounds` 设置轮数。用 `--list` 列出用例，`--case 'split/*'` 可以筛选，并可多次指定。只核对输出时加 `--check-only`。需要原始计时时加 `--samples` 并给一个新 CSV 路径，记录各轮进程顺序、纳秒、输出长度和摘要。
脚本在计时外对每个程序分别试跑 `range(0,2,1)`、`str:take("abc",1)`、`str:upper("a")`、`str:len("ab")` 和 `str:eq("a","a")`。旧签名去掉 `step=`、`end=`、`length=`，旧文本函数使用短名，字符数可用 `char_len`，旧文本比较用中缀。两侧都显式给出起点、把数字转换成文本。涉及改名的查询用 `as` 固定列名，检查正则字面量时用等长空格补齐前缀，再逐字节核对输出。

日期用 `date:format(date:parse("0","%s"),"%F")` 试跑，预期为 `1970-01-01`。旧版使用 `strptime` 和 `strftime`。对 RFC 3339 文本列，旧版直接调用 `strftime`，新版在 `date:format` 前显式调用 `date:from_rfc3339`，两边都计入了解析文本的成本。`flights/date` 用 `as @utc` 固定表头。[取键复测](../../tools/bench_keys.py)对 `--hxe` 指定的程序使用相同的探测和改写规则。

同一次构建保留以下对照。逐项加入改动，同时与最初的基线和上一步比较。若发现未改动的路径变慢，单独开关相关改动，确认哪些组合能复现。

| 组别 | 要分清的开销 |
| --- | --- |
| `range` | 直接求和与先保存数组再求平均都需要生成整数数组。只测 `len(range(...))` 会漏掉逐项取值 |
| `callback` | `map` 原样返回参数，`filter` 保留全部或一半元素。三条命令都不调用切分和拼接 |
| `concat` | 短数组、反复拼接的 `reduce` 和保留每步结果的 `scan` |
| `split` | 同一行分别直接计数、先绑定再计数、输出所有片段。另测长行取末项和空分隔符计数 |
| `control` | 长 Unicode 文本中段切片、短文本拼接和动态格式日期解析 |

### 跨版本和堆分配复测

[扩展用例](../../tools/bench_cases.py)中的 `matrix` 默认有 195 组，含 171 组合成输入、18 组[钻石样本](test-sources.md#钻石样本)和 6 组[航班样本](test-sources.md#航班样本)。读完整航班表时分别计量整行拆列、按名取列、筛选、追加列、时间格式化和逐行累计。可用 `--case 'flights/*'` 单独复测这 6 组。用 `--baseline` 指定基线，两个程序在同一输入上输出逐字节相等才开始计时。
`heap` 有 56 组独立预期，需要本机的 `heaptrack` 和 `heaptrack_print` 才进行分析。它统计整进程的分配调用与堆峰值，包括启动开销。加 `--check-only` 时只检查输出，可省去两项分析工具。用 `--list` 可在构建前核对各套用例的名称和数量。

```sh
python3 tools/bench_rows.py --suite matrix --list | wc -l
python3 tools/bench_rows.py --suite matrix --diamonds docs/data/diamonds.tsv --list | wc -l
python3 tools/bench_rows.py --suite heap --list | wc -l
```

复测直接计数时，词表使用三种重复率。移动平均分别用逐项切片、先保存全部窗口、直接把窗口传给 `map` 三种写法。
`route/*` 用[航班样本](test-sources.md#航班样本)的前七天比较[按数组键分组](../functions/higher-order.md#collect_by)的四种写法。`route/collect` 直接用出发和到达机场组成的数组作键。在 Python 中按文件顺序累计每条航线的里程和下标，逐字节核对组间顺序、组内顺序与总里程。
`farthest/*` 按文件顺序把全月里程放在同一条输入里，比较选出第一班最远航班的三种办法。全月 31 班同为最大里程 4,983，三种写法都选中从零计的第 162 行。排序和归约分别用整行和数组形参，后者的名字含 `pattern`。用 Python 的 `max` 和 `list.index` 独立求出最大里程和第一次出现的位置，核对并列时选中的原记录。复测未采用的排序首尾查询原型时，给下方的 `farthest/*` 命令加 `--baseline` 和基线 hxe 的路径。
`dot/*` 用两列等长整数做点积。第一组对照把两列交错排列，用宽度和步长均为 2 的窗口复核配对。第二组先绑定向量、核对长度，再对照普通形参、数组形参和按下标访问。`delta/*` 比较 `zip` 和 `window` 求相邻差时两种形参的分配次数。`zip/*` 单独检查取末行、首行命中和长短列配对。与 `42159d7` 的 hxe 对照时，用 `--case` 选择两版都支持的写法，跳过名字含 `pattern` 的数组形参用例。

[取键复测](../../tools/bench_keys.py)使用前七天的航班时刻，分别核对只排序和同时统计频数的输出。每种写法独立预热 3 次、计时 31 次，共跑两轮，结果见[复用航班排序键](test-sources.md#复用航班排序键)。省略 `--heap` 即可只测时间。可用 `--hxe` 指向日期迁移前的 `f78e613` 复跑全部 7 组。下文的 `cfb8f1c` 和 `61b304c` 适用于历史矩阵，尚不支持取键用例用到的 `frequency`、数组形参和复合语句。

```sh
cargo build --locked --release --bin hxe
python3 tools/bench_keys.py --heap
python3 tools/bench_rows.py --suite heap --case 'frequency/*' --case 'delta/*' --case 'moving-mean/*'
python3 tools/bench_rows.py --suite heap --case 'route/*'
python3 tools/bench_rows.py --suite heap --case 'farthest/*'
python3 tools/bench_rows.py --suite heap --case 'dot/*' --case 'zip/*'
```

下方命令重建旧对照的两个版本，用 `--diamonds` 复跑原来的 185 组。两个版本都不支持当前默认矩阵中 `aggregate/mapped-product` 使用的数组形参。分别使用独立的源码和 Cargo 目标目录。提交的文件时间可能早于上一轮产物，复用目录容易误用旧二进制。

```sh
scratch=$(mktemp -d)
for revision in cfb8f1c 61b304c; do
    mkdir "$scratch/$revision"
    git archive "$revision" | tar -x -C "$scratch/$revision"
    (cd "$scratch/$revision" && cargo build --locked --release --bin hxe --target-dir target)
done
baseline="$scratch/cfb8f1c/target/release/hxe"
current="$scratch/61b304c/target/release/hxe"
python3 tools/bench_rows.py --suite matrix --diamonds docs/data/diamonds.tsv \
  --hxe "$current" --baseline "$baseline" --rounds 17
python3 tools/bench_rows.py --suite heap --hxe "$current" --baseline "$baseline" --case 'split/*'
```

合成数据每次由脚本生成。测试所需的小样本按入口维护在 [CLI 测试数据](../../cli/tests/data/)和[核心测试数据](../../tests/fixtures/)中。样本仍可从现有用例确定时，无需保留生成的表格或输出。
比较时使用同一台机器、工具链和构建配置。回退随构建变化时，可对两版传入同一个 `--config 'profile.release.package.helixexpr.codegen-units=1'`，再筛选受影响用例和无关对照。单机耗时只用于复测。

### 区间、切分和转义的复测

从 `cfb8f1c` 到 `61b304c`，用同一台 Linux x86_64 主机（Ryzen 9 7945HX，Rust 1.100.1）比较默认 release 构建。185 组命令先核对退出状态、标准错误和输出字节，再交错执行 17 轮。下表为整条命令的中位耗时，单位是毫秒。

这 185 组包括 167 组合成输入和 18 组钻石用例。上面的 `--diamonds docs/data/diamonds.tsv` 指定[仓库中的全表](test-sources.md#钻石样本)，同时排除后来加入的 6 组航班用例和 4 组 `aggregate/mapped-*` 用例。
TVA 的 `diamonds.48.tsv` 是绘图示例用的子集，保留 `x` 和 `y` 都在 4 到 8 毫米之间（含端点）的 51,514 条记录。上述历史耗时使用 53,940 条记录的全表。

| 矩阵用例 | 行数 | 基线 | 改动后 |
| --- | ---: | ---: | ---: |
| `split/row-diamonds` 整行按制表符切分并计数 | 53,940 | 28.824 | 12.970 |
| `split/last-4096` 切分后取末项 | 220 | 63.844 | 7.494 |
| `split/bound` 先绑定再计数，每行六段 | 18,000 | 7.945 | 7.006 |
| `expand/reduce-int` 归约中逐项拼接 100 个整数 | 520 | 25.916 | 12.050 |
| `common/callback` 用算术回调映射 100 个整数 | 5,100 | 16.386 | 16.095 |
| `date/dynamic` 每行从输入读取日期格式 | 26,000 | 14.495 | 13.743 |
| `quote/quotes` 渲染 6,000 个交替的引号和反斜杠后取长度 | 320 | 22.934 | 8.978 |
| `replace/empty` 空模式替换 | 850 | 62.987 | 64.807 |

堆另行测量。`split/separated` 对 120,001 段取数量，整进程堆分配调用由 240,302 次降至 283 次。`parse/comments` 在 20 万行注释后求值，峰值堆由 9.46 MB 降至 1.08 MB。

单独试改分词时，`sum(range(1000))` 的耗时曾接近翻倍。采样在整数区间展开循环中找到逐项调用。改变编译单元数也能复现这个波动。这类回退要用无关对照才能发现。最终版在单编译单元下，长 Unicode 文本截断耗时仍增加约 22%，整数区间求和增加 6.5%。默认配置下两项均缩短。

### 哪些优化还需要实际负载

- 一份脚本中重复正则字面量的共享仍待真实负载验证。现有对照以生成的重复模式为主。即使共享编译结果，每次调用也要保留求值、扣费和字面量的诊断位置。
- 一般高阶结果省略需要保留尾部回调、输出深度和所有扣费。整数区间直接聚合也要保留区间与聚合的两份工作量。原型中的直接聚合曾拖慢先绑定区间再求均值的路径。
- 关联列表缓存只在复用同一数组的合成场景显著受益，订单示例出现回退。若再试验，原型可保留数组的 `Weak` 引用以保证分配地址在缓存期间不会复用。短文本内联的两个原型分别扩大了 `Value` 和增加了 UTF-8 校验。字面量日期缓存也曾拖慢简单日期格式化。

## 待审清单

目前没有待决定的规范问题。新增条目时记下最小输入、版本、两边的结果、对已有脚本的影响和改写方法。
已经确认的修改、旧 TVA 的缺陷、HelixLang 的兼容要求和复核后照旧的行为归入 [TVA 兼容性决定](tva.md)。历史差异保留[逐项确认进度](tva.md#逐项确认进度)。

可选访问可以在有具体用例时另行评估。现有脚本可以[用 `assoc` 或 `item` 区分缺项与空值](../design/README.md#区分缺失数据与失败)，用 `if` 跳过缺失输入。
