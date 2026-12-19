# 维护与验证

[文档目录](../README.md) · [复核命令](#复核命令) · [复核记录](#复核记录) · [待审清单](#待审清单)

要改语言、命令行或 Rust 接口，先查[改动与测试的对应关系](#修改后怎样验证)。核对以前的结论，查[复核记录](#复核记录)。

## 怎样划分文档

每条规则只在一个地方定义。把能说明这条规则的最小例子放在旁边。其他页面需要它时，链接到对应小节。

| 读者要解决的问题 | 正文放在哪里 |
| --- | --- |
| 怎样给一组位置减去同一个起点？ | [六步入门](../TUTORIAL.md#对每个位置做同一件事)沿用上一步的数据，一次引入一种写法 |
| `map` 的回调里，`@x` 和 `_` 分别指什么？ | [名字的作用域](../spec/evaluation.md#名字查找与函数参数)和[管道的传参规则](../spec/functions.md#嵌套管道和回调)各自配有例子 |
| `map` 和 `flat_map` 怎样选？如果输入是空数组，回调会不会执行？ | 从[函数签名](../functions/README.md#内置函数)进入[高阶函数](../functions/higher-order.md)，在本章查[空值、空数组和回调](../functions/higher-order.md#实参和回调何时执行) |
| 为何跳过空结果后累计值还包含这一行？ | [筛选与累计](../examples/totals.md#只累计达标行)用同一批价格对照数组、逐行输入和累计。何时提交状态由[会话规则](../spec/rows.md#会话)定义 |
| 缺列时怎样保留编号，还能把空字段和 `NA` 一起处理？ | [表格处理实例](../examples/fields.md#区分缺列空字段和缺失标记)给出可改用文件的完整命令，列号和转换顺序见[表格输入](../spec/rows.md#表格输入) |
| 脚本报 `Type`，怎样找到读错的那一项？ | [排错指南](../TROUBLESHOOTING.md#找到管道中出错的一步)演示逐段试算。类别和位置见[错误与资源限制](../spec/diagnostics.md) |
| 为什么旧脚本的结果不同？ | [迁移指南](../MIGRATION.md#高阶函数的回调实参)给出影响和改写方法。复现过往行为查[核验记录](conformance.md#回调实参求值与绑定) |

需要组合多个操作才能完成的任务，放在[示例库](../examples/README.md#表格处理实例)。让读者从一份输入走到结果，再链接所用的规则。
决定是否拆章时，先看各部分能否分别解决一个完整问题。构造关联列表、按键读取和保留重名键需要放在[同一节](../spec/values.md#关联列表)里对照。
换文件时的列顺序和写出失败时的文件内容可以分别查询，归入输入和输出两章。按名字或编号检索的表格即使很长，也应保留在一起，例如函数签名和 [TVA 差异](tva/differences.md)。

[函数索引](../functions/README.md#内置函数)在一处维护签名和返回类型。把每条签名链接到直接说明该函数的小节。
[在线手册](../../site/manual.mjs)从索引提取签名，供搜索和正文共用。函数的典型输入、结果和例外情况放在正文。

每本手册把第一篇正文放在本目录的 `README.md`，从这里直接链接同目录各章。总目录让读者选择手册，常用入口可以直接指向小节。
[设计](../design/README.md)解释取舍，[核验用例](../spec/cases.md)给出独立预期。适用范围和一致性判据见[语言规范](../spec/README.md#适用范围)。

## 修改后怎样验证

| 改动 | 规则和示例写在哪里 | 怎样检查 |
| --- | --- | --- |
| 语言行为 | 在[语言规范](../spec/README.md)相应小节一起维护规则和示例。同步更新[核验用例](../spec/cases.md)对应组 | [一致性测试](../../tests/conformance.rs)直接读取核验表。多次输入、宿主事件和语法树由[专项测试](../../tests/conformance)验证 |
| 函数和格式 | 在[函数索引](../functions/README.md)的内置或标准环境表中按字母顺序添加签名，链接到定义该函数行为的小节。模板规则见[格式化](../functions/fmt.md) | [手册测试](../../cli/tests/handbook.rs)核对注册名、排序和实参数量，执行各章的命令 |
| 命令行 | [入门](../cli/README.md)保留连贯的操作示例。[参数表](../cli/options.md)收录开关和缩写。[脚本和输入](../cli/input.md)说明绑定之前的处理与多文件行为，[输出](../cli/output.md)说明结果、文件和退出码 | 用[命令行测试](../../cli/tests/command.rs)核对退出码、文件和输出字节。复核旧行为时再做 [TVA 对照](tva/cli.md#重跑命令行对照) |
| Rust 接口 | [接入](../host/README.md)、[程序复用](../host/programs.md)、[表格与会话](../host/rows.md)、[扩展函数](../host/functions.md)演示怎样组合接口。公共类型和方法的约定写在 Rustdoc 中 | `cargo test --locked -p helix-expr --doc` 执行指南里的 Rust 代码块。另查[宿主测试](../../tests/conformance/hosts.rs)和根目录 [README](../../README.md#embed-in-rust) |
| 在线示例 | [示例索引](../examples/README.md)列出讲解位置和运行链接，[速查表](../examples/quick.md)保存单行输入与预期 | [站点构建](../../tools/pages.py)读取源文件，调用[网页测试](../../site/test.mjs)核对原生和 WebAssembly 的结果 |

## 可运行的示例

- 手册的 `console` 块里，每个 `$ hxe` 开始一条命令，后续各行为预期标准输出。测试直接传参，不执行 Shell。
  `-E` 后的表达式用单引号包围，其他参数用空格分开。管道、重定向和多步操作放在 `sh` 块，另验结果。
- 每个在线程序的源码只保留一份。在讲解段末用“试算”链接到稳定的示例标识，空一行接 `helixexpr` 代码块。参照[教程第一步](../TUTORIAL.md#第一条表达式)。
  [Rosetta Code](../examples/rosetta.md)用题名作链接，标题与代码之间保留一段简短说明。
- [示例索引](../examples/README.md)左栏指向源码所在的小节，右栏使用英文示例名和相同的运行链接。Rosetta Code 保留原题顺序。
  在[预期结果](../../site/expected.json)中按标识写入独立预期。移动程序时保留标识，更新索引左栏。
- [单行速查](../examples/quick.md)按用途分组，小节标题链接到相关手册。表格中的管道符写成 `\|`。在线标识取决于表达式原文，重新归类时保留原有空格和引号。

## 新增或移动章节

1. 在新章节所在目录的 `README.md` 链接这一章，章节开头保留回到本手册的链接。新增子目录时，从上一级的 `README.md` 链接它的入口，在入口中链接回上一级。
2. [站点构建](../../tools/pages.py)把各目录的 `README.md` 放在最前面，其余章节按入口中第一次链接到它们的顺序排列。只有整本新手册才需要更新 `topics`。维护资料保留在仓库中。
3. 移动已有小节时更新指向它的链接，尽量保留小节标题。在[在线手册](../../site/manual.mjs)中记录旧路径的去向，并用[书签测试](../../site/test.mjs)核对原链接会跳到正确的小节。
4. 有 `console` 命令的章节加入[手册测试](../../cli/tests/handbook.rs)，有 Rust 示例的接入章节加入[文档测试](../../src/lib.rs)。在线程序另按[示例规则](#可运行的示例)登记，章节次序和示例分类各自独立。

在线示例保留原有链接标识，构建后按[开发说明](../../README.md#local-development)预览。

### 维护核验用例

[核验用例附录](../spec/cases.md)按主题分组，每个二级标题以两位组号和空格开头。每组先链接相关规则，最后一张表逐行写出源码、阶段、类型或错误、值或范围。
[一致性测试](../../tests/conformance.rs)编译时直接读入附录，测试名中的 `ch05` 对应求值组。例如只核对[求值用例](../spec/cases.md#05-求值)，运行 `cargo test --locked -p helix-expr --test conformance ch05`。

移动规范正文时，更新往返链接，保留组号和表格顺序。增删规范或 TVA 用例以及改变输入、类型和顺序后，按[测试入口维护步骤](../../AGENTS.md#测试与迁移)刷新对应清单。
涉及宿主回调、语法树或多次输入的用例放在[专项测试](../../tests/conformance)中。

## 复核命令

在 HelixExpr 根目录执行。先运行改动涉及的测试，交付前再运行全套。
`tools/regressions.py` 用 Node.js 在 `wasm32-wasip1` 上执行包括一致性用例在内的全部核心测试，再逐条比较原生与 WASI 的 TVA 回归结果。
两端共用 Rust 实现，其他实现也可以读取[同一份核验表](../spec/cases.md)独立检查预期。

```sh
cargo test --locked -p helix-expr --test syntax --test conformance
cargo test --locked -p hxe --test handbook
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo test --workspace --locked
cargo test --workspace --locked --release
python3 tools/pages.py
python3 tools/regressions.py
```

## 复核记录

| 核对对象 | 查阅位置 |
| --- | --- |
| 语言规范 | [按原章号查现行规则和测试](conformance.md#逐章审核)、[反查实现](conformance.md#反查实现)、[验收结果与范围](conformance.md#验收结果) |
| 脚本迁移 | [按旧写法查改法](../MIGRATION.md#改写表达式)、[按编号查已确认的决定](tva/decisions.md#已确认) |
| 迁自 TVA 的功能、手册和测试 | [原始来源](tva/README.md)、[原函数名](tva/README.md#按原函数名查阅)、[原测试名](tva/tests.md#原测试与公共接口的对应关系)、[原生命令](tva/cli.md) |
| 固定版本的差异及其处理经过 | [逐项审核清单](tva/differences.md)、[联测样本](tva/results.md)、[首轮审核和复验](tva/review.md) |
| 借鉴其他项目的测试 | [Perl 和 JSONata 用例来源](test-sources.md)，与从 TVA 迁入的测试分开统计 |

已完成的复核记录保留当时的版本、输入和计数。判断今天的行为时请查[现行规范](../spec/README.md#适用范围)和相应手册。

## 待审清单

本次规范核验没有剩余待审项。历史差异的逐项确认进度仍见[原版差异](tva/differences.md)。
