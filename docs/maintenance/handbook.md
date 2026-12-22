# 编写手册和可运行的示例

[维护与验证](README.md) · [正文归属](#怎样划分文档) · [运行示例](#可运行的示例) · [移动章节](#新增或移动章节)

## 怎样划分文档

先写下读者打开这页时想解决的问题。用下表判断是给现有小节补一个例子，还是要写一篇可以从头做完的练习。

| 读者的问题 | 写在哪里 | 例子要说明什么 |
| --- | --- | --- |
| 怎样统计词频，再给同频的词排序？ | [Rosetta Code](../examples/rosetta/text-and-groups.md#word-frequency) | 给出完整的输入和解法。说明怎样处理多余的空格、大小写和并列 |
| `as` 和 `;` 怎样配合？ | [绑定与分号](../spec/evaluation.md#绑定与分号) | 用最小输入展示绑定与返回值的关系。完整管道见[规范首页](../spec/README.md#读懂一条管道) |
| 缺列时怎样保留编号？ | [表格实例](../examples/fields.md#区分缺列空字段和缺失标记) | 给出可复用的完整命令，列出缺列、空字段和 `NA` 的输入和输出 |
| `Type` 是哪条数据引起的？ | [排错](../spec/troubleshooting.md#从报错找到输入记录) | 从一条真实诊断出发，缩成一行输入，说明如何验证改法 |
| `-2**2` 为什么得 −4？ | [运算符](../spec/operators.md#乘方和前缀) | 在同一处展示优先级、显式分组和结果。[文法](../spec/syntax.md#程序)保留产生式，用链接指向分组示例 |
| 管道里的 `_` 代表什么？ | [语言规范](../spec/functions.md#嵌套管道和回调) | 用最小例子区分管道值和匿名函数参数。精确预期放进[核验用例](conformance.md#维护核验用例) |
| `map` 和 `flat_map` 怎样选？ | [函数库](../functions/higher-order.md#flat_map) | 把同一输入交给两个函数，展示结果的层次。[回调规则](../functions/higher-order.md#实参和回调何时执行)集中说明 |
| 换文件后怎样重新找列？ | [hxe 输入](../cli/input.md#列顺序和行宽变化)或 [Rust 表格接口](../host/rows.md#行宽与列名) | 区分 hxe 自动处理的步骤和 Rust 调用方要显式传入的内容 |
| 开发时怎样复测历史差异？ | [兼容性复测用例](migration.md) | 按脚本来源给出旧写法、结果差别和改法。复现输入和测试见[规范核验](conformance.md#反查实现) |

[实例目录](../examples/README.md)按题目和表格任务组织。[Rosetta Code](../examples/rosetta/README.md)按主题索引完整程序，各主题页展示从输入到结果的解法。需要文件、表头、输出模式或会话的任务按实际数据分篇，见[给位置表追加距离列](../examples/positions.md)。基础写法和[排错指南](../spec/troubleshooting.md)在语言规范中查阅。

每条规则只定义一次，最小例子紧跟规则。别处引用时，直接链接说明差异的小节。
例如[会话提交](../spec/rows.md#会话)定义成功和失败时的状态，[条件累计](../examples/totals.md#只累计达标行)只需用具体数据说明为什么差了 2000。
设计理由写入[设计说明](../design/README.md)。

需要一起对照的内容留在一处，例如[关联列表](../spec/values.md#关联列表)的构造、按键读取和保留重名键。
需要分别查阅的内容可以拆开，例如[选择脚本](../cli/options.md#源码和路径)、[读取表头](../cli/input.md#表头和分隔符)与[结果文件保护](../cli/output.md#结果文件和退出码)。

### 维护函数条目

在[函数索引](../functions/README.md)里，内置函数和标准环境各按名字排序。签名链接到直接定义行为的小节。
同一张表也供[在线手册](../../site/manual.mjs)提取签名，显示在搜索结果和对应小节旁。
核对可选参数、可变参数和返回类型。在正文给出常见输入与结果，再列空值、边界与错误。

[核心库的签名测试](../../src/handbook.rs)将两张表分别与内置函数和标准环境的注册表对照，检查缺失、多余、重复或顺序错误的条目，再按每个签名的必需参数、可选参数和 `...` 核对参数数量。

```sh
cargo test --locked -p helixexpr --lib handbook
```

## 可运行的示例

### 终端命令

[手册测试](../../cli/tests/handbook.rs)逐条执行 `console` 代码块中的 `$ hxe` 命令。章节第一次加入这类例子时，把相对 `docs/` 的路径去掉扩展名，加入 `transcript_pages!`。测试会扫描所有章节，报告漏掉的路径。
表达式用单引号包围，放在 `-E` 或以 `E` 结尾的短开关之后。其他参数用空白分开。
成功时逐行写标准输出。保留字段间的制表符和行末空列。

对退出码为 1 的例子，先写已产生的标准输出，再在最后一行写完整的 `hxe: ` 诊断，见[输入记录出错的例子](../spec/troubleshooting.md#从报错找到输入记录)。
测试分别检查两个通道。需要 Shell 的管道、重定向、多步操作或没有输出的检查命令放到 `sh` 块，单独复核。

### 在线程序

1. 把源码放在讲解它的二级或三级标题下。在讲解段末用“试算”链接到稳定的示例标识，空一行接 `helixexpr` 代码块。参照[分号与返回值](../spec/syntax.md#多步计算和注释)。
2. Rosetta Code 的解法按主题放在[题目页](../examples/rosetta/README.md)。用英文题名作运行链接，标题与代码间有一段简短说明。按原文顺序写入[题目索引](../examples/README.md#rosetta-code)，左栏指向对应主题页，右栏使用同一个题名和运行链接。
3. 其他在线程序在[示例库标签](../../site/labels.json)中按标识填写英文名称。表格实例归入 `Table tasks`，基础用法按主题归到速查。讲解链接由构建工具根据代码块所在小节生成。
4. 在[预期结果](../../site/expected.json)中按标识写入独立预期。移动程序时保留标识。[位置脚本](../examples/positions.md#给缺失的位置留空)还用于终端测试，改动时请同时核对本节的 TSV 结果。

首页的六个按钮由[站点构建](../../tools/pages.py)中的 `featured` 按标识选出。源码和讲解链接来自手册，按钮名和顺序由 `featured` 决定。
预览时检查按钮运行结果与“Read the explanation”打开的小节，见[输出和返回值](../functions/environment.md#输出和返回值)中的实例。
[网页测试](../../site/test.mjs)逐行核对两份教学数据，包括筛选后看不到的记录。
位置脚本的 `// rows:` 对应 [positions.tsv](../data/positions.tsv) 的 `value` 列。
[hxe 入门](../cli/README.md#用同一张表比较五种模式)展示的原表和[筛选示例](../cli/README.md#filter-保留原行)的 `@rows` 都取自 [diamonds-example.tsv](../data/diamonds-example.tsv)。

[单行速查](../spec/quick.md)直接从表格取出表达式、类型和结果。小节标题链接到相关手册。管道符写成 `\|`。
在线标识取决于表达式原文，重新归类时保留原有空格和引号。语法变更导致表达式必须改写时，可在[站点构建](../../tools/pages.py)的 `published_ids` 中保留原链接。

### Rust 程序

[接入指南](../host/README.md)中的每个 `rust` 代码块都能独立作为应用的 `src/main.rs`。写出导入项、输入和可执行断言。
用 `cargo test --locked -p helixexpr --doc` 验证接入指南和[根目录 README](../../README.md#embed-in-rust) 的 Rust 代码。新增含 Rust 代码的接入章节时，在[库的文档测试](../../src/lib.rs)中引入该文件。

## 新增或移动章节

1. 手册的第一篇正文写在本目录的 `README.md` 里，按阅读顺序链接同目录各章。每章也要链接回入口。新子目录的入口与上一级的 `README.md` 同样互相链接。
2. [站点构建](../../tools/pages.py)按各章在入口中第一次出现的顺序排版。只有新增整本手册时才要更新 `topics`。在线手册不收录维护目录。TVA 的显著差异仅在[兼容性决定](tva.md)中记录，面向用户的章节直接说明现行用法。
3. 更新指向原小节的链接。用[书签测试](../../site/test.mjs)写出旧链接应当打开的新小节，再在[在线手册](../../site/manual.mjs)里记录去向。保留原例的运行链接。
4. 核对[手册测试](../../cli/tests/handbook.rs)涉及的章节路径，运行[相应测试和站点构建](README.md#复核命令)。按[开发说明](../../README.md#local-development)预览，试一次从目录进正文、从正文运行示例、从示例返回讲解。

### 浏览器复核

本机已有 Firefox 与 geckodriver 时，可用[浏览器复测脚本](../../tools/check_playground.py)检查建好的页面。它在本机临时启动静态站点，验证选例、编辑后执行、重置、带多字节字符的诊断选区，以及从编辑器进手册再回到原例。另用 375 像素宽检查编辑器和手册是否超出视口。其他布局和交互按改动手动核对。

```sh
python3 tools/pages.py
python3 tools/check_playground.py
```
