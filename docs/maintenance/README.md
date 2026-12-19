# 维护与验证

[文档目录](../README.md) · [编写手册](handbook.md) · [维护核验用例](#维护核验用例) · [复核命令](#复核命令) · [复核记录](#复核记录) · [待审清单](#待审清单)

## 修改后怎样验证

先为改动选一组能独立判断结果的输入。规则有变化时，在[相应正文和例子](handbook.md#怎样划分文档)中一起更新。
要追溯旧版结果或核对测试来源，见[复核记录](#复核记录)。

| 改动 | 先查哪组测试 | 重点核对 |
| --- | --- | --- |
| 语法和求值 | [语法树和分组](../../tests/syntax.rs)、[规范用例](../../tests/conformance.rs) | 失败阶段、错误范围、普通程序与优化程序的值和类型 |
| 输入、会话和宿主函数 | [宿主测试](../../tests/conformance/hosts.rs)、[求值测试](../../tests/conformance/evaluation.rs) | 绑定与重绑、回调顺序、错误发生后保存的状态 |
| 函数和格式 | [函数测试](../../tests/functions.rs)、[手册测试](../../cli/tests/handbook.rs) | 签名与注册表、调用方式、实参数量、边界值和返回类型 |
| 命令行 | [进程测试](../../cli/tests/command.rs)、[手册中的命令](handbook.md#终端命令) | 退出码、标准输出和标准错误、输入文件和结果文件的字节。复核旧行为时另做 [TVA 对照](tva/cli.md#重跑命令行对照) |
| Rust 接口 | [接入指南的代码块](handbook.md#rust-程序)、[根目录 README](../../README.md#embed-in-rust) 和 Rustdoc | 从应用构建并运行，检查所有公开入口与示例的写法一致 |
| 章节、链接和在线程序 | [站点构建](../../tools/pages.py)、[网页测试](../../site/test.mjs) | 章节顺序、旧书签、在线程序的讲解位置、原生和 WebAssembly 的结果 |

## 维护核验用例

[核验用例附录](../spec/cases.md)按主题分组，二级标题以连续的两位组号和空格开头。每组先链接相关规则，在组末表格逐行写出源码、阶段、类型或错误、值或范围。表后不要再接正文。
[一致性测试](../../tests/conformance.rs)编译时直接读入附录，测试名中的 `ch05` 对应求值组。例如只核对[求值用例](../spec/cases.md#05-求值)，运行 `cargo test --locked -p helix-expr --test conformance ch05`。

按[一致性判据](../spec/README.md#如何判定一致)独立写出预期。附录使用无额外函数、无输入的核心环境。
例如 `2 | pow(3,_)` 在 hxe 中显示为 `9`，核验表要写出 `float` 和 `9.0`。表中的管道符写成 `\|`。
错误用例须注明首次失败的阶段以及原始源码中的 UTF-8 字节范围。

移动规范正文时，更新往返链接，保留组号和表格顺序。增删规范或 TVA 用例以及改变输入、类型和顺序后，按[测试入口维护步骤](../../AGENTS.md#测试与迁移)刷新对应清单。
涉及宿主回调、语法树或多次输入的用例放在[专项测试](../../tests/conformance)中。

## 复核命令

在 HelixExpr 根目录执行。先运行改动涉及的测试，交付前再运行全套。[本地构建说明](../../README.md#local-development)列出站点和 WASI 所需的工具。
`tools/regressions.py` 用 Node.js 在 `wasm32-wasip1` 上执行包括一致性用例在内的全部核心测试，再逐条比较原生与 WASI 的 TVA 回归结果。
两端共用 Rust 实现，其他实现也可以读取[同一份核验表](../spec/cases.md)独立检查预期。

```sh
cargo test --locked -p helix-expr --test syntax --test conformance
cargo test --locked -p hxe --test command --test handbook
cargo test --locked -p helix-expr --doc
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
| 脚本迁移 | [按旧写法查改法](../migration/expressions.md#改写表达式)、[按编号查已确认的决定](tva/decisions.md#已确认) |
| 迁自 TVA 的功能、手册和测试 | [原始来源](tva/README.md)、[原函数名](tva/README.md#按原函数名查阅)、[原测试名](tva/tests.md#原测试与公共接口的对应关系)、[原生命令](tva/cli.md) |
| 固定版本的差异及其处理经过 | [逐项审核清单](tva/differences.md)、[联测样本](tva/results.md)、[首轮审核和复验](tva/review.md) |
| 借鉴其他项目的测试 | [Perl 和 JSONata 用例来源](test-sources.md)，与从 TVA 迁入的测试分开统计 |

已完成的复核记录保留当时的版本、输入和计数。判断今天的行为时请查[现行规范](../spec/README.md#适用范围)和相应手册。

## 待审清单

本次规范核验没有剩余待审项。历史差异的逐项确认进度仍见[原版差异](tva/differences.md)。
