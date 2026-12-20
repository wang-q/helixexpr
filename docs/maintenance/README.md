# 维护与验证

[文档目录](../README.md) · [编写手册](handbook.md) · [规范核验](conformance.md) · [测试来源](test-sources.md) · [改写旧脚本](migration.md) · [兼容性决定](tva.md)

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

运行 `cargo run --locked --release --example expr_eval`。[基准程序](../../examples/expr_eval.rs)分别测量求值、函数注册与查询、列绑定。比较前先核对输入和结果，区分每行重新绑定和复用已绑定程序的耗时。

## 待审清单

目前没有待决定的规范问题。新增条目时记下最小输入、版本、两边的结果、对已有脚本的影响和改写方法。
已经确认的修改、旧 TVA 的缺陷、HelixLang 的兼容要求和复核后照旧的行为归入 [TVA 兼容性决定](tva.md)。历史差异保留[逐项确认进度](tva.md#逐项确认进度)。

可选访问和模板静态提示可以在有具体用例时另行评估。现有脚本可以[用 `assoc` 或 `item` 区分缺项与空值](../design/README.md#区分缺失数据与失败)，用 `if` 跳过缺失输入。`hxe --inspect -E 'fmt("%(",1)'` 当前不提示模板分隔符错误，普通运行时会报告[具体原因](tva.md#命令行诊断原因)。
