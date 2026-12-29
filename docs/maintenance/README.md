# 维护与验证

[文档目录](../README.md) · [规范核验](conformance.md) · [编写手册](handbook.md) · [测试来源](test-sources.md)

**怎样判断一次修改是否正确？** 先按[语言规范](../spec/README.md#如何判定一致)和[函数手册](../functions/README.md)写出预期，再用同一输入检查实现。宿主提供的能力另查 [Rust 接口](../host/README.md)和 [hxe 手册](../cli/README.md)。

本目录只收录维护规则、复核方法和样本来源。规则改变时，直接更新定义、示例和测试。历史变更可从 Git 查阅。

## 项目分工

| 项目 | 职责 |
| --- | --- |
| HelixTSV | 共用的记录扫描、表头与字段拆分 |
| HelixExpr | 解析、绑定、求值、标准函数和会话机制 |
| hxe | 使用 HelixExpr 和 HelixTSV 运行用户脚本，管理输入、会话、诊断和输出 |
| TVA | 维护表格处理的专用原生算法 |
| HelixLang | 负责几何、布局与渲染，按所选版本接入公共表达式和表格能力 |

可脱离文件和记录独立使用的运算可以放进核心。涉及绘图符号时，核对 [HXS 的语句边界](../host/README.md#嵌入-hxs)。

先试用[普通库函数](../spec/libraries.md#库返回什么)表达业务约定。例如 `window` 检查宽度、步长、深度和工作量，脚本决定每窗哪些观测参与平均。提取函数时核对[求值顺序、首个错误和资源开销](test-sources.md#提取库函数后的求值和开销)。`if` 和 `default` 决定哪些实参执行，依赖求值器的分支规则。

## 核心实现

| 修改位置 | 必须核对的行为 |
| --- | --- |
| [解析器](../../src/parser.rs)与[语法树显示](../../src/ast/display.rs) | `ast::parse` 保留源码分组和实参写法。完整解析另查静态调用。用独立预期核对语法树、显示后重读和自动表头 |
| [词法作用域](../../src/parser/scope.rs)与[闭包](../../src/function.rs) | 查找最近绑定，退出块后恢复外层定义。已创建的闭包保留捕获值。`fmt` 从调用前的作用域捕获名字，位置参数只能访问显式实参 |
| [程序](../../src/program.rs)与[列绑定](../../src/program/columns.rs) | 同一表达式可按不同布局绑定。按源码引用顺序报告首个绑定错误，按物理位置准备输入。重绑时重新解析列名和捕获位置 |
| [调用计划](../../src/plan.rs)与[求值器](../../src/eval.rs) | 先确定调用目标。普通实参从左到右求值，分支、管道和回调遵循各自的[求值顺序](../spec/functions.md)。静态查询不执行宿主函数 |
| [共享值](../../src/shared.rs)与[会话](../../src/session.rs) | 共享存储的各位置都计入容量。重绑失败时旧程序仍可用。整行成功且状态符合额度后才一起提交，筛选掉输出也会提交 |
| [静态导入](../../src/imports.rs) | 按[库规范](../spec/libraries.md)检查依赖图和初始化顺序。错误位置核对源码身份，区分同名文件，保留原始详细诊断 |

### 修改函数

1. 在 [`builtins!`](../../src/builtin/mod.rs) 或 [`environment_signatures!`](../../src/standard.rs) 登记名字、位置参数数量和选项名，核对实际分派。同步更新[索引和行为说明](handbook.md#维护函数条目)。
2. 按[全名解析规则](../spec/functions.md#注册函数的全名)核对函数引用、同名宿主和可选的 [`date:now`](../host/functions.md#注册可传递的函数)。宿主覆盖短名时整份签名一起替换。区分省略选项和显式传入 `null`。
3. 为内置函数按索引顺序填写[调用样例表](../../tests/functions/dispatch.rs)，为标准环境补充[宿主测试](../../tests/hosts/standard.rs)。选能分辨实参顺序的输入，核对直接调用、管道自动补首参、`_` 的各个位置和函数值。另测未选分支中的静态错误和[回调检查时机](../../tests/functions/callbacks.rs)。

### 修改优化和计量

- 用同一输入对照普通程序与 `optimized()` 的类型、值、首次错误的位置、输出、宿主调用顺序和状态。缓存和常量折叠必须遵守[优化约束](../spec/evaluation.md#优化约束)。
- 按[计量规则](../spec/diagnostics.md#工作量和容量)独立计算开销。测试[刚好够和少一个单位](../../tests/language/work.rs)，再用[小额度测试](../../src/eval/work.rs)复核首次求值、缓存复用、重绑和失败重试。余额或深度不足以安全复用时按原树执行。
- 区分[按需取项](../../src/builtin/series.rs)与[逐项截取](../../src/higher_order/prefix.rs)。例如 `first(window(…))` 仍检查完整窗口结果的额度，直接接在 `map` 后的 `take_until` 可以停止后续回调。先绑定中间数组再截取时，前一步已执行完毕。

## hxe 执行流程

1. [命令入口](../../cli/src/main.rs)读取脚本和导入图。`-c` 和 `--inspect` 做静态检查后返回。正常执行时先检查[输出路径](../../cli/src/output.rs)，保护脚本、库和数据源，再检查脚本和调用。
2. [表格执行](../../cli/src/table.rs)在输出前打开全部输入文件。`Stream` 跨文件保留会话和 `@__index`。每个文件单独建立 [`Layout`](../../cli/src/layout.rs)，表头不参与求值或计数。没有数据源时只求值一次。
3. 首行或行宽变化时依次检查替换目标、绑定表达式、检查文本列，再执行脚本。HelixTSV 确定列界，[字段读取](../../cli/src/record.rs)按绑定位置取值。核对空表、短行、重名列、尾空列和非法字节。
4. [输出模式](../../cli/src/mode.rs)决定是否写出结果，过滤后才检查重排所需的行宽。[结果字段](../../cli/src/mode/fields.rs)转换失败时不能留下半行。分开检查 `print` 和 [`-o` 的结果](../cli/output.md#标准环境与输出通道)。
5. 首次写出时才打开结果文件，截断前再核对文件身份。成功结束时即使没有结果也要创建或清空文件，检查最终刷新错误。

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
| 章节、链接和在线程序 | [站点构建](../../tools/pages.py)、[网页测试](../../site/test.mjs) | 章节顺序、书签、在线程序的讲解位置、原生和 WebAssembly 的结果 |

## 按模块复跑

分组测试用目录名作 `--test` 入口，目录内的 `main.rs` 列出模块。去掉筛选条件可以跑整个入口。没有命中时 Cargo 也会成功退出，注意核对测试数，或在末尾加 `-- --list` 查名称。

```sh
cargo test --locked --test syntax precedence::
cargo test --locked --test language bindings::
cargo test --locked --test functions dispatch::
cargo test --locked --test hosts session_fields::
cargo test --locked --test hosts --test command imports::
cargo test --locked --test command files::
```

## 复核命令

在 HelixExpr 根目录执行。按实际改动选择检查。同一改动涉及多类任务时，重复的检查只做一次。[本地构建说明](../../README.md#local-development)列出站点和 WASI 所需的工具。

| 任务 | 核对范围 |
| --- | --- |
| 讨论、咨询或只读审核 | 查相关源码、测试和文档。行为有疑问时用最小输入复现 |
| 设计稿、维护说明或纯文字修改 | 核对结论、引用和链接，按需复算关键数值。未实施的提案无需搭建临时实现 |
| 手册签名、命令或 Rust 示例 | 函数索引用 `cargo test --locked --lib handbook`，命令示例用 `cargo test --locked --test handbook`，Rustdoc 示例用 `cargo test --locked --doc`。核对[对应章节](handbook.md) |
| 在线示例、章节目录、站点生成或界面 | 运行 `python3 tools/pages.py`。显示或交互有变化时再预览相关页面 |
| 实现、测试或构建配置 | 开发中[按模块复跑](#按模块复跑)，提交前运行[代码验收](#代码验收)。工具或工作流有变化时直接核对受影响的命令 |
| 发布 | 执行[发布前核对](#发布前核对)，包括跨平台回归、打包和安装 |

按文件的用途判断检查范围。例如 `docs/spec/cases.md` 的表格是测试输入，改动用例要按[维护核验用例](conformance.md#维护核验用例)刷新入口并复测。只改同一页的说明文字时，核对受影响的段落和链接即可。

同一轮在最终内容上每种配置验收一次。输入、配置和工具链都没变时复用已通过的结果。若检查失败，先复现首个错误，修复后重跑受影响的检查，补齐尚未运行的项目。长日志按命令保存在 `target/`，核对退出状态、通过数、失败数和忽略数。筛选结果为零时先查测试名。

### 代码验收

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --locked --no-default-features
python3 tools/pages.py
```

原生测试会[检查子模块](../../tests/support/discovery.rs)和[测试来源对应表](test-sources.md#从-tva-迁入的测试)。这两项需要读取目录或启动测试程序，仅在原生环境运行。

修改规范用例、求值器、回归数据或 WASM 入口时另跑 `python3 tools/regressions.py`。它用 Node.js 在 `wasm32-wasip1` 上执行核心行为和一致性测试，再逐条比较原生与 WASI 的[通用及按行回归结果](test-sources.md#从-tva-迁入的测试)。两端共用 Rust 实现，其他实现也可以读取[同一份核验表](../spec/cases.md)独立检查预期。

改动特性开关或可选函数时，另跑以下组合。用 `cargo tree --locked --no-default-features --edges normal --prefix none` 加和不加 `--features probability` 对比运行依赖，包名和版本应相同。第二个 WASM 目标只检查纯库构建，实际执行由 WASI 回归覆盖。

```sh
cargo test --locked --no-default-features --features cli
cargo test --locked --no-default-features --features probability
cargo build --locked --lib --target wasm32-unknown-unknown --no-default-features --features probability
```

## 发布前核对

库和 `hxe` 同属 Cargo 包 `helixexpr`，版本只在根目录的 `Cargo.toml` 中声明。默认特性 `cli` 启用命令行及其依赖，`probability` 启用不增加依赖的[分布与统计函数](test-sources.md#概率分布和统计计算)。网页演示和需要这些函数的[纯库宿主](../host/README.md#选择概率和统计函数)只选 `probability`。WASI 先跑无特性回归，再单独运行概率和统计测试。
`Cargo.toml` 将上传目标限定为 crates.io。用 `cargo release config` 核对生效的配置。完整发布时 `publish`、`tag` 和 `push` 均为 `true`。上传包由本地 cargo-release 执行，推送标签后 GitHub Actions 构建各平台的 `hxe`。

在待发布内容上完成[代码验收](#代码验收)和以下检查，再做[本地打包与安装](#本地打包与安装)。同一轮已通过的项目无需重复运行。

```sh
cargo check --workspace --locked --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo test --workspace --locked --release
python3 tools/regressions.py
```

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

1. 整理 [CHANGELOG](../../CHANGELOG.md) 和 README。在干净的 main 分支完成[发布前核对](#发布前核对)。
2. 用 `cargo release minor -v` 预演次版本发布，修订版用 `patch`。核对目标版本、日期和标签 `vX.Y.Z`。
3. 按授权范围决定是否上传包、打标签和推送。只发 GitHub 时加 `--no-publish`，只生成本地发布提交和标签时再加 `--no-push`。单用 `--no-push` 仍会上传包。执行时在核对过的预演命令上加 `--execute`。
4. 推送后用 `git ls-remote` 核对分支和标签。用 `cargo install --locked helixexpr --version X.Y.Z` 验证已发布的包和 `hxe --version`。[发布工作流](../../.github/workflows/publish.yml)按标签生成各平台二进制和 `SHA256SUMS`。若发布中断，先核对已有提交、包、标签和附件，避免重复升版。

## 性能复测

先检查结果，再比较相同负载下的耗时。区分首次准备、重复求值、整条命令和工作量计数。

```sh
cargo run --locked --release --example expr_eval
cargo run --locked --release --example expr_eval -- layout
cargo run --locked --release --example expr_eval -- missing
cargo build --locked --release --bin hxe
python3 tools/bench_rows.py --list
python3 tools/bench_rows.py --case 'split/*' --check-only
python3 tools/bench_rows.py --suite matrix --list
```

- [库基准](../../examples/expr_eval.rs)区分解析、绑定、优化和求值。[`layout`](../../examples/expr_eval/layout.rs)侧重作用域、宽表重绑和会话。[`missing`](../../examples/expr_eval/missing.rs)核对缺失值、字段查找和分窗计算的结果与工作量，不计时。
- [命令行基准](../../tools/bench_rows.py)先查退出码、标准错误和输出字节，再计进程启动、读表、求值和写到空设备的总耗时。用 `--rounds` 控制轮数，`--samples` 保存原始样本。运行 `--suite matrix` 需要用 `--baseline /path/to/hxe` 指定对照程序，单独列出用例无需基线。
- 测量堆分配需要 `heaptrack` 和 `heaptrack_print`。例如用 `python3 tools/bench_rows.py --suite heap --case 'moving-mean/*'` 对比分窗统计的分配次数和峰值。
