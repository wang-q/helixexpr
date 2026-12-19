# 维护与验证

[文档目录](../README.md) · [复核命令](#复核命令) · [复核记录](#复核记录) · [待审清单](#待审清单)

## 怎样划分文档

把读者需要一起看的内容放在同一页。例如，查 `substr` 时需要同时看到签名、负下标的含义和可运行的例子。
决定是否拆章时，先看两部分能否分别解决一个完整问题。hxe 的五种模式共用一张样例表，适合放在入门教程里连着读。
排查换文件后的列顺序和确认写出失败后文件中还剩哪些内容，可以分别查输入和输出两章。

同一条规则涉及几份文档时，只在一处维护完整定义，其他地方说明这条规则对当前任务的影响，再链接到定义。
例如，`map` 如何处理空值由[函数规范](../spec/07-functions.md#高阶函数)规定。
[函数手册](../expr/collections.md#高阶函数)给出能直接试算的例子，[设计原则](../DESIGN.md#取得回调与执行函数体)解释求值顺序，
[迁移指南](../MIGRATION.md#高阶函数的回调实参)说明旧脚本怎样改写。复现旧版本的问题时再查[核验记录](conformance.md#回调实参求值与绑定)。

## 修改后怎样验证

| 改动 | 规则和示例写在哪里 | 怎样检查 |
| --- | --- | --- |
| 语言行为 | [规范](../SPEC.md)相应章节和章末核验表，写法和例子放在[语言手册](../LANGUAGE.md#按任务查阅) | [一致性测试](../../tests/conformance.rs)直接读取核验表。多次输入、宿主事件和语法树由[专项测试](../../tests/conformance/)验证 |
| 函数和格式 | 按处理对象把签名和用例写在[通用与数值](../expr/functions.md)、[文本](../expr/text.md)或[集合](../expr/collections.md)中的一处。格式说明放在[格式化](../expr/fmt.md) | [手册测试](../../cli/tests/handbook.rs)核对注册名和实参数量，执行各章的命令 |
| 命令行 | [入门](../CLI.md)保留连贯的操作示例。[脚本和输入](../cli/input.md)说明绑定之前的处理与多文件行为，[输出](../cli/output.md)说明结果、文件和退出码 | 用[命令行测试](../../cli/tests/command.rs)核对退出码、文件和输出字节。复核旧行为时再做 [TVA 对照](tva/cli.md#重跑命令行对照) |
| Rust 接口 | [宿主接入](../HOST.md)说明如何组合各接口，公共类型和方法的约定写在 Rustdoc 中 | 运行[宿主测试](../../tests/conformance/hosts.rs)，编译示例和 Rustdoc，核对根目录 [README](../../README.md#embed-in-rust) 的接入示例 |
| 在线示例 | [示例手册](../EXAMPLES.md)保存可编辑程序，[速查表](../QUICK.md)保存单行输入与预期。[Rosetta Code](../expr/rosetta.md)的程序只保存一份 | [站点构建](../../tools/pages.py)读取源文件，调用[网页测试](../../site/test.mjs)核对原生和 WebAssembly 的结果 |

新增手册分章时，同步更新站点构建脚本里的主题和手册测试的输入文件。一个主题可包含多页。
签名表统一用“调用、返回、说明”三列。新增或移动签名表时，确保注册表检查也读取该页，核对必需、可选和可变参数。

`console` 代码块中每个 `$ hxe` 开始一条命令，后续各行为预期标准输出。测试直接传参，不执行 Shell。
`-E` 后的表达式用单引号包围，其他参数用空格分开。管道、重定向和多步操作放在 `sh` 块，另验结果。

改动规范或 TVA 用例表后，按[测试入口维护步骤](../../AGENTS.md#测试与迁移)刷新对应清单。在线示例保留原有链接标识，构建后按[开发说明](../../README.md#local-development)预览。

## 复核命令

在 HelixExpr 根目录执行。逐章检查时先运行相关测试，交付前再运行全套。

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
| 十章语言规范 | [每章的依据和测试](conformance.md#逐章审核)、[反查实现](conformance.md#反查实现)、[验收结果与范围](conformance.md#验收结果) |
| 迁自 TVA 的功能、手册和测试 | [原始来源](tva/README.md)、[原函数名](tva/README.md#按原函数名查阅)、[原测试名](tva/tests.md#原测试与公共接口的对应关系)、[原生命令](tva/cli.md) |
| 固定版本的差异及其处理经过 | [逐项审核清单](tva/differences.md)、[联测样本](tva/results.md)、[首轮审核和复验](tva/review.md) |
| 借鉴其他项目的测试 | [Perl 和 JSONata 用例来源](test-sources.md)，与从 TVA 迁入的测试分开统计 |

已完成的复核记录保留当时的版本、输入和计数。判断今天的行为时请查[现行规范](../SPEC.md#适用范围)和相应手册。

## 待审清单

本次规范核验没有剩余待审项。历史差异的逐项确认进度仍见[原版差异](tva/differences.md)。
