# 从 TVA 原生命令复用表格处理经验

[文档目录](README.md) · [项目分工](PROJECTS.md) · [重跑命令行对照](#重跑命令行对照) · [历史实验](#历史实验)

[章节来源与去向](#文档来源与章节对照)记录手册改编。命令行用法见 [hxe 手册](CLI.md)，旧脚本兼容性见[迁移清单](MIGRATION.md)。

对照 TVA 5cd509f 的 docs/conventions.md、src/libs/cli.rs、src/libs/io.rs 和 src/cmd_tva 下的 select、filter、uniq。目标是让按列计算沿用已有的输入、分列和表头约定。

## 先确定列，再处理记录

TVA 先在 83703c8 统一按表头解析字段，随后在 467f59c、e828dc8 将不同命令迁到 FieldResolver。7d0bde3 又集中处理分隔符。对应到 hxe，参数只解析一次，换文件或行宽变化时重新绑定，行循环只使用已确定的列号。表达式的名字仍由 Session 绑定。TVA 的字段范围和排除列表属于选列语法，不引入表达式解析器。

| 环节 | TVA 的做法 | hxe 的实现和验收 |
| --- | --- | --- |
| 参数 | header_args_with_columns 只提供能识别列名的两种模式 | 沿用 header_args 的四种互斥模式，另两种按 sort 处理元数据。沿用 get_delimiter 对文字 `\t` 的处理，文件输入也接受实际 CR 和 LF。HelixTSV 的 next_row 不接受这两个字节，分别用 read_chunk 和 append_remainder_to 读取原始数据 |
| 输入 | raw_reader 区分标准输入、普通文件和多成员 gzip | 沿用 raw_input_sources，求值前打开全部输入，避免后续文件打不开时产生部分结果。仅显式 stdin 读取管道，见[决策记录](DESIGN.md#为什么显式指定-stdin) |
| 表头 | select 使用 read_header_mode，按列名输出一次 | 直接用 HelixTSV。跳过注释和无列名的注释文件，保留数据区井号。用读取器位置标出物理行 |
| 换文件 | select 跳过后续表头 | hxe 每个文件重新绑定。保留原字段的模式按首表顺序回写，用列名索引避免逐列线性搜索 |
| 写出 | writer 用缓冲写出，filter 和 uniq 可逐行刷新 | 沿用 BufWriter 和 --line-buffered，延迟打开结果文件。退出前显式刷新并检查写入错误 |
| 错误 | 各命令向上传递 I/O 错误 | 保留文件名和行号、求值字节范围和失败前已写内容。测试同时检查退出码、标准输出和磁盘内容 |

## 对照方法

取 tests/cli_select.rs 的 hash1_select_by_name、hash1_no_column_names 等用例，比较以下两条命令的输出。输入包含多行注释、列名和数据时，两者都只输出选中的列名和数据。另测注释之后缺少引用列错误的物理行号及自定义分隔符。

```sh
tva select --header-hash1 -f x,y data.tsv
hxe --header-hash1 -E '[@x,@y]' data.tsv
```

样例应使用普通文本或无前导零的整数。hxe 对引用字段推断类型，select 保留原字节。前导零保留另用 filter 验证。非法 UTF-8 与 expr 一样替换为 U+FFFD。

## expr 兼容性复核

按 5cd509f 的 src/cmd_tva/expr.rs 复核参数优先级、空上下文、重名列重排和写出。固定行宽会阻止处理可选尾列，单值索引会丢掉同名列，统一重定向会把 print 混入结果文件。具体规则见 [CLI](CLI.md)，回归用例在 cli/tests/command.rs。

### 重跑命令行对照

在 HelixExpr 根目录执行。TVA 使用上述提交构建的本地二进制，日常 cargo test 不需要安装 TVA。

    cargo build --locked -p hxe
    python3 tools/compare_tva.py --tva ../tva/target/debug/tva

脚本分别统计成功与失败，逐例核对退出码、标准输出、重定向文件的存在性和字节。成功时也比较标准错误，失败时按两套诊断的含义归类，未识别的类别直接使对照失败。错误位置和具体诊断由 Rust 测试检查。

| 输入 | 成功一致 | 失败类别与输出一致 | 已确认差异 |
| --- | ---: | ---: | ---: |
| 无输入、内联、标准输入，交叉五种模式 | 470 | 60 | 20 |
| 双文件，含重名、重排、缺列、空文件、打不开的后续文件 | 410 | 190 | 0 |
| 指定结果路径，含多成员 gzip、脚本优先级和重复 stdin | 25 | 0 | 0 |
| 引号列名、实际 CR 和 LF、无效分隔符、目标校验和绑定顺序 | 50 | 17 | 0 |
| 空列名、分组、预绑定和多文件 mutate 的副作用 | 9 | 14 | 2 |

20 组嵌套数组采用紧凑文本，TVA 输出 Rust 调试格式。另有 2 组缺列时的 print 差异。TVA 逐项求值，先执行了 print。HelixExpr 会先绑定整个程序，缺列时还没有执行任何一项。这保证未选分支和多项表达式使用相同的列检查。脚本逐项核对这些差异的具体结果。

### 复核时容易遗漏的组合

- 输入身份和参数拼写分开验证。用超过读取缓冲区的临时文件，把同一路径、硬链接和符号链接分别交给 stdin 和 -o。检查退出码、print 和原文件全部字节。小文件可能在截断前已经读完，单看输出无法发现截断。TVA 本身会提前创建输出，覆盖保护只在 hxe 集成测试中验证。
- 把命令、文件和记录三个阶段分开。TVA 在换文件时先匹配整份表头，到实际行才求值、查找替换目标、重排列。保护首个输出文件的分支不能跳过后续表头检查。相同输入分别使用 stdout 和 -o，利用 print 验证哪些行实际执行了。
- 用同时违反两条约束的输入核对首个错误。曾有 6 组重排短行在两边都返回 1，检查错误类别才发现目标列和行宽的检查顺序相反。
- 没有列名、显式空列名和空字段分开造例。公共库单行入口、Session、内联行和文件都要覆盖，重新绑定失败后还要检查旧状态。
- 解析器按 TVA grammar.pest 的 bind 和 pipe 整条规则核对。对同一运算同时给出带括号和不带括号的输入，核对可执行解析、语法树、检查模式和 UTF-8 字节范围。参数互斥还要调换顺序并组合短选项，避免帮助或版本在互斥检查前退出。互斥检查通过后，单独核对 -h 的简短帮助和 --help 的完整示例。

### 只有表头且文件末尾没有 LF

单独用 printf x 产生一个字节的输入，传给带 -H 的命令，表达式取 @0。TVA 5cd509f 会输出表头 @0 和一条内容为 x 的记录。补上 LF 后只输出表头。原因是 src/libs/tsv/reader.rs 的 for_each_line_legacy 在 EOF 分支先调用回调，表头回调返回 Interrupted 时跳过了后面的缓冲区清空。hxe 沿用 HelixTSV 的读取位置，两种输入都只输出表头，避免把列名计入数据和执行脚本。此项由 command.rs 单独验证。

## 文档来源与章节对照

[语言手册](LANGUAGE.md)沿用本地 TVA 提交 `5cd509f09c506d164b26a2bf8a111ca4e32d8641` 的 `docs/SUMMARY.md` 编排。表中 `expr/` 和 `help/` 均相对于 TVA 的 `docs/`。七个主题的文件名和顺序不变，示例使用 hxe 或网页运行。原文及本仓库的改编均为 Copyright (c) 2026 Qiang Wang，适用[仓库的 MIT 许可](../LICENSE)。构建手册不读取 TVA 源码或历史快照。

| TVA 的来源 | 现在查阅 | 核对或修订内容 |
| --- | --- | --- |
| `docs/expr.md` | [总览](LANGUAGE.md)、[五种输出模式](CLI.md#用同一张表比较五种模式) | 快速示例、主题索引、输入和输出列对照、多文件表头。使用本仓库的三行样例 |
| `expr/literals.md` | [字面量与类型](expr/literals.md) | 类型表、转换、空字段、引号、q 字符串、数组、整数、浮点、布尔和 Lambda。新增关联列表用法并区分空值与 NaN |
| `expr/variables.md` | [列引用和变量](expr/variables.md) | 列名与列号、类型推断、绑定和遮蔽、参数作用域、分号、累计。换文件延续会话，内置只读名字为 `@__index`、`@__file` |
| `expr/operators.md` | [运算符](expr/operators.md) | 优先级、算术、文本、比较、短路、管道及分组。拼接用 `concat`，连续加号仍是算术 |
| `expr/functions.md` | [函数](expr/functions.md) | 保留原分类，在同一页查签名。订正 `int` 转换失败、`len` 字符计数、负下标、`if` 参数数量、日期和标准环境 |
| `expr/fmt.md` | [字符串格式化](expr/fmt.md) | 占位符、格式说明、列与变量、转义、GNU Parallel 和 Rust 对照。Lambda 参数也通过 `@` 引用 |
| `expr/syntax.md` | [表达式语法](expr/syntax.md) | 三种调用、组合、Lambda、复杂管道、多步计算、注释、输出和错误。加入闭包与预绑定 |
| `expr/rosetta.md` | [Rosetta Code](expr/rosetta.md) | 九道题保留输入、程序和结果说明，网页直接提取这里的程序 |
| `help/expr.md` 和 `--help-expr` | [命令行](CLI.md)、[速查](QUICK.md) | 输入选项、结果列名、表头、条件、选列和更新。以 hxe 帮助及实跑结果为准 |
| `docs/benchmarks.md` 第 7 节 | [历史实验](#历史实验) | 保留两个工作负载和原数据的测量范围，不推断当前版本的速度 |

## 历史实验

TVA 的过滤实验对完整 `diamonds.tsv` 同时要求 `carat > 1`、`cut eq "Premium"`、`price < 3000`，选列实验按顺序输出 carat、cut、price。原记录使用 hyperfine，预热 3 次，至少运行 50 次，丢弃标准输出。下表保留 TVA `5cd509f` 文档记录的均值和离散程度，单位为毫秒。该记录没有标明实际测量时的二进制提交。三行教学样例只用来核验结果，不参与计时。

| 工具及模式 | 过滤 | 选列 |
| --- | ---: | ---: |
| tsv-filter / tsv-select | 21.0 ± 1.2 | 21.0 ± 1.2 |
| xan filter / select | 63.3 ± 2.2 | 58.8 ± 2.7 |
| xan select -e | — | 69.2 ± 1.8 |
| tva expr skip-null | 54.5 ± 3.0 | — |
| tva expr filter / eval | 42.3 ± 2.2 | 57.3 ± 2.7 |
| tva filter / select | 21.0 ± 1.6 | 20.5 ± 1.3 |

重测时应使用同一份完整输入和发布构建，先核对表头、输出行数与字段值。选列时注意 hxe 会对数字字段推断类型，原生工具可以保留原始拼写。记录机器、工具版本和数据规模后再比较时间。原表没有测量 hxe。

## 实现与依赖

hxe 位于 `cli/`，以工作区成员身份依赖根目录的 `helix-expr`、clap、flate2 和 HelixTSV。命令行只解析一次程序，表头和替换目标从保留源码写法的语法树读取。`Session::eval_fields_with` 负责引用列的类型推断、错误范围和跨行提交，宿主按行宽重新绑定。读写保持输入顺序，复用缓冲区。工作区 CI 使用 `--workspace --locked`。网页构建只需要表达式库、原生演示和 WASM，使用工作区测试单独核对 hxe。

## 实施与验收

| 阶段 | TVA 测试来源 | hxe 需要验证的结果 |
| --- | --- | --- |
| 单次求值与脚本 | cli_expr.rs 的 basic、from_file、file_not_found 等 | 同一源码通过 -E 和 -F 得到相同结果和错误范围，参数冲突、空脚本和不可读文件返回非零，解析失败前不截断输出文件 |
| 输入与表头 | cli_expr.rs、cli_expr_headers.rs | 比较内联行、标准输入和文件，检查默认无表头与 -H、按名与按序取列、空表、缺列与多列、重复表头、换文件和表头输出次数、首文件顺序重排与不兼容头报错 |
| 五种输出模式 | cli_expr.rs | 比较结果字节，覆盖数组与空数组、空值、假值、空文本、原始行字段保留、追加列数、mutate 目标校验与数组展开、含制表符或换行的直接输出 |
| 跨行与多文件 | cli_expr_global_var.rs | 检查全局 @__index、@__file、累计、过滤、重新绑定及失败后状态，补测独立命令之间没有状态泄漏 |
| 标准环境与输出通道 | cli_expr_docs_functions.rs | 检查 version/platform/env/cwd/now，print/eprint 与结果行的顺序、重定向到 -o、失败行输出保留和写出失败退出 |
| 参数与文件保护 | CLI 新增用例 | 断言退出码 0、1、2，检查无输入模式、CR/LF 分隔符、输出与脚本或第二个文件重合及链接别名，核对原文件字节 |
| 输出边界 | CLI 新增用例 | 检查布尔文本、重复生成列名、追加列冲突、字段含制表符时按原文输出，以及多行累计超过预算仍成功、单次超限失败 |
| 示例与格式 | cli_expr_fmt.rs、cli_expr_docs.rs、cli_expr_docs_functions.rs、cli_expr_docs_rosetta.rs | 逐例核对新语法、数值显示、标准输出和退出状态，迁移差异关联到语言规则 |

原始集成测试的来源及数量见[迁移记录](MIGRATION.md#迁移与复核记录)。`cli/tests/handbook.rs` 逐章读取 `console` 代码块，以 `$ hxe` 开头的每一行是一条命令，后续各行为预期标准输出。`-E` 的表达式用单引号包围，其余选项和数据文件名用空格分隔。测试直接传递参数，不执行 Shell。带管道或重定向的例子另用 `sh` 代码块，行为由命令行集成测试覆盖。

[函数页](expr/functions.md)每组签名使用相同表头，测试核对函数名、必需参数、可选参数与可变参数。`tools/pages.py` 构建在线手册并验证[示例手册](EXAMPLES.md)、[单行速查](QUICK.md)和 [Rosetta 程序](expr/rosetta.md)。`site/test.mjs` 在原生和 WASM 两端核对结果，已有示例的链接标识保持不变。
