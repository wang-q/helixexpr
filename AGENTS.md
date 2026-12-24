# HelixExpr 仓库工作准则

适用于表达式库、hxe、在线演示、测试、文档和构建配置。用户明确指定的任务范围优先。

## 语言与工作方式

- 与用户交流、本文件和 `docs/` 正文使用中文。README、代码注释、Rustdoc、报错、命令行帮助、演示界面和 Git 提交信息使用英文。
- 开始前检查 `git status`，阅读相关实现、测试和文档。多步工作先列出要改什么、怎样验证。只改与任务有关的文件，保留用户已有修改。
- 新能力先写用例。修缺陷先用最小输入复现，记录实际结果和预期，再修实现。
- 遵守已确认的迁移决定和例外。新增不兼容变更前，列出同一输入在原版和现版的结果、对已有脚本的影响及改写方式，请用户决定。
- 不使用 `unsafe`。优先使用标准库和已有依赖。增加运行或开发依赖前，先说明现有方案的限制、哪个包需要它并征得同意。
- 保持独立检出可构建、可测试。常规构建和测试不依赖姊妹仓库、`ref/` 或本机已安装的 hxe。未经授权不改其他仓库。

## 项目边界

HelixExpr 从 TVA 的表达式引擎迁出，用 Chumsky 重写解析器，保留通用函数和语言能力。
Cargo 包名和 Rust 引用名都是 `helixexpr`。同一个包用默认特性 `cli` 构建 `cli/` 下的命令行程序 `hxe` 和进程测试。只用库的宿主可设置 `default-features = false`。

- 核心负责解析、绑定、求值和诊断。通用运算即使只有一个宿主在用，也可进入核心。`Session` 提供跨行状态机制，宿主决定会话何时创建、重绑和重置。
- hxe 按顺序执行用户脚本，管理文件、解压、表头、记录和输出。共用的 TSV 读取交给 HelixTSV，专用原生算法由 TVA 维护。参见[项目分工](docs/maintenance/README.md#项目分工)。
- HXS 的设计目标是成为 HelixExpr 的语法超集。新增符号先查[宿主兼容性](docs/host/README.md#嵌入-hxs)，核对同一表达式的分组、顺序和结果。
  绘图单位、几何和布局归 HelixLang。HelixLang 通过 crates.io 引入库，关闭默认特性。
- 普通 `parse` 不启用标准环境。时钟、进程环境和输出由宿主选择注册。区分原生命令与浏览器可用的能力，见[宿主接口](docs/host/README.md)。

## 源码导航

| 位置 | 职责 |
| --- | --- |
| `src/lib.rs`、`src/diagnostic.rs` | 公开导出、错误类型、资源额度与可选诊断 |
| `src/parser.rs`、`src/ast.rs`、`src/ast/display.rs`、`src/inspect.rs` | 分词、优先级、作用域、调用检查与解析缓存，公开语法树、表达式显示和静态查询 |
| `src/program.rs`、`src/eval.rs` | 可执行表示、输入绑定、常量折叠和求值顺序 |
| `src/value.rs` | 值表示、运算符、转换、比较和整数下标检查 |
| `src/builtin/` | 内置函数的签名与分派，数值、序列和文本操作 |
| `src/format.rs`、`src/transform.rs` | 模板扫描和渲染、正则、日期、编码和摘要 |
| `src/function.rs`、`src/higher_order.rs` | 闭包捕获和调用，数组回调的签名与遍历 |
| `src/session.rs`、`src/standard.rs` | 跨行状态、可选标准环境 |
| `cli/src/args.rs` | Clap 参数与帮助、脚本和数据源选择、输出模式别名、受保护的输入路径 |
| `cli/src/main.rs`、`cli/src/diagnostic.rs` | 读取脚本、静态检查与引用报告、调度求值、诊断和退出码 |
| `cli/src/table.rs`、`cli/src/layout.rs` | 读取表头和记录、跨文件会话、文本列与替换目标、列重排和行宽重绑 |
| `cli/src/mode.rs`、`cli/src/output.rs` | 行筛选、表头与结果字段组合、输出路径保护、延迟打开和刷新 |
| `examples/playground.rs`、`site/`、`tools/pages.py` | 原生和 WASI 共用的演示入口、浏览器和静态站点构建 |

模块之间的调用边界和验证依据见[核心实现](docs/maintenance/README.md#核心实现)和 [hxe 执行流程](docs/maintenance/README.md#hxe-执行流程)。

## 修改表达式与函数

先查[语言规范与示例](docs/spec/README.md)对应主题。涉及具体函数时，按[签名](docs/functions/README.md)进入该函数的规则与示例。涉及旧脚本时，再查[迁移决定](docs/maintenance/tva.md#已确认)和[设计依据](docs/design/README.md)。[待审清单](docs/maintenance/README.md#待审清单)中的实测结果不作为已确认的语义。

1. 保持表达式语义。`as @x` 绑定结果，`@x` 读取名字，再次绑定遮蔽旧值。检查先前创建的闭包是否仍读原值。
   数值精度按表格计算的需求确定，避免为绘图方便提前把整数转为浮点数。
2. 改语法时用 `ast::parse` 直接检查语法树。用显式分组、去掉括号和截断输入对照。用独立预期检查分组，再核对 `Expr::format()` 是否保留必要括号和[自动列名](docs/cli/output.md#表头怎样生成)是否仍占一个字段。
   `helixexpr::parse` 还检查函数名和参数数量。区分解析、绑定和求值阶段的错误。
3. 改函数时核对 `builtin_arity` 或 `standard::arity`、实际分派和手册签名。按适用范围测试普通调用、管道和函数值。管道覆盖自动传入首参与 `_` 占位符。
   短路分支也要检查语法和静态调用，未选分支不得提前产生副作用。
4. 对照普通程序和 `optimized()` 的类型、值、首次错误和输出顺序。错误断言同时检查 `Kind` 与原始源码中的 UTF-8 字节范围，起点从零计，终点不包含在内。
   覆盖多字节字符、空值、数值边界及资源上限。畸形输入不得触发 panic。
5. 公共语义变化同步更新对应小节的规则、示例和[核验用例](docs/spec/cases.md)。语言构造写在 `docs/spec/`，具体函数的行为写在签名链接到的小节。签名表统一放在[函数索引](docs/functions/README.md)，格式说明保留在 `docs/functions/fmt.md`。Rust 接口变化核对 `docs/host/`、Rustdoc、README 及示例。
   设计取舍写入 `docs/design/` 的对应主题，用户文档直接说明现行用法。完整承接 TVA `expr` 的功能，显著差异仅供开发复核，记录在[兼容性决定](docs/maintenance/tva.md)和[复测用例](docs/maintenance/migration.md)，不放入在线手册。

## 修改 hxe 与表格处理

- 先查 [TVA 实现对照](docs/maintenance/test-sources.md#重跑命令行对照)，再看原生命令、公共模块、设计说明、提交历史和测试。记录原方案解决的问题。优先调用 HelixTSV 的公开接口，迁移适用的 TVA 实现和用例，说明偏离原因与验证依据。
- [显式 stdin](docs/cli/input.md#为什么显式指定-stdin) 已定。没有数据源只求值一次，读取管道必须写 `stdin`。标准输出写作 `stdout`。
  按[输入示例](docs/cli/input.md#命令参数与输入)核对空管道和两行输入。不把自动探测、`-` 别名或脚本 shebang 列为待补功能。
- 保留[单行命令](docs/cli/README.md#从-perl-单行命令出发)的短开关，模式和表头的互斥交给 Clap。
  检查五种输出模式、四种表头模式、`-E`、`-F` 和位置脚本。核对参数优先级、错误先后和 `--help`，同步更新 [CLI 手册](docs/cli/README.md)。
- 区分命令、文件与记录的状态。换文件或行宽变化时检查列绑定、重名和重排，区分物理行号与 `@__index`。
  检查空文件、仅表头、尾空列、非法字段、连续求值、失败和重试。求值成功后才提交跨行绑定，过滤输出不撤销更新。
- 进程测试用 `env!("CARGO_BIN_EXE_hxe")` 定位程序。简单调用复用 `cli/tests/common/`，管道和文件行为见 `cli/tests/command/` 下的 `input.rs` 和 `files.rs`。
  同时核对退出码、stdout、stderr、原始输入和结果文件字节。`print` 与 `-o` 的结果分开检查。
- 修改输出路径时覆盖只读文件、符号链接、硬链接和重定向输入。分别验证首次写出前失败、已有部分输出、成功但没有结果。
  检查写入与最终刷新错误，避免提前截断文件。见[输出保护](docs/cli/output.md#结果文件和退出码)。

## 测试与迁移

- 公共行为放在 `tests/`，进程行为放在 `cli/tests/`。仅参数不同的用例优先用 `#[test_case]` 共享断言，每条输入可独立运行和报告。不同语义和错误路径分别命名。
- 语言语义、函数和宿主接口分别放在 `tests/language/`、`tests/functions/` 和 `tests/hosts/`。hxe 的进程行为放在 `cli/tests/command/`，迁入的命令行回归放在 `cli/tests/tva_cli/`。
  新增测试模块时在同目录的 `main.rs` 登记。共用辅助函数放在入口或 `tests/support/`、`cli/tests/common/`。按模块复跑见[维护与验证](docs/maintenance/README.md#按模块复跑)。
- 对语义相同的入口使用同一组输入。除行覆盖外，按公开约定复核语义、状态转换与接口一致性。发现遗漏时把最小复现留作回归测试。
- 迁移以 TVA 已有功能和测试为基线。保留原测试名、断言与边界条件，不按当前样例裁减能力。
  合并或删除时记录理由，改变预期时注明依据。保留 [TVA 原测试清单](tests/fixtures/tva_original_tests.tsv)，改名、换模块或归并时更新 [迁移对应表](tests/fixtures/tva_test_map.tsv)。
- `tests/conformance/main.rs` 读取[核验用例附录](docs/spec/cases.md)各组末尾的表格。移动正文时保留[组号和用例顺序](docs/maintenance/conformance.md#维护核验用例)。按[一致性判据](docs/spec/README.md#如何判定一致)独立写出预期，涉及宿主、调用顺序和多次输入的场景放在 `tests/conformance/`。增删用例或改变源码、阶段、类型、错误类别或顺序后，按下列命令刷新独立测试入口。
- `tests/syntax/` 检查分词、语法树和诊断，`tests/ported/` 保留迁入的运行时与函数用例。`tests/perl/`、`tests/jsonata/` 及语法用例借鉴上游场景，按 HelixExpr 规则断言。本地参考包括 `ref/perl-5.42.0/`、`ref/jsonata/`、`ref/cel-spec/` 和 `ref/cel-conformance/`。
- [原版差异](docs/maintenance/tva.md#逐项确认进度)可按编号查到固定提交的实测结果。保留审核编号及用户确认进度。新发现注明复现输入、版本、预期和验证范围，区分已确认决定与待审问题。
- 改 `tests/fixtures/tva_cases.rs` 或 `tva_rows.rs` 后，用下列命令刷新并复测入口。`*_entries.rs` 随源码提交，由 `tests/support/entries.rs` 生成，禁止手改。输入条数变化时核对 `tools/regressions.py` 的计数及迁移记录。

```sh
UPDATE_SPEC_ENTRIES=1 cargo test --locked -p helixexpr --test conformance entry_list_matches_fixtures
cargo test --locked -p helixexpr --test conformance
UPDATE_TVA_ENTRIES=1 cargo test --locked -p helixexpr --test tva_cases --test tva_rows entry_list_matches_fixtures
cargo test --locked -p helixexpr --test tva_cases --test tva_rows
```

## 手册与在线演示

- `src/handbook.rs` 核对函数索引与两个注册表的名字、分组、顺序和参数数量。`cli/tests/handbook.rs` 检查命令行选项，直接运行手册 `console` 块里的 `$ hxe` 命令并核对输出。按现有格式给表达式加单引号，保留制表符和换行。依赖 Shell 的管道、重定向和多步命令用 `sh` 块并单独验证。
- `docs/examples/` 按 Rosetta Code 编程题和实际表格任务组织。基础写法跟随 `docs/spec/` 的对应规则，`docs/spec/quick.md` 的表格提供单行表达式、类型和结果。每段在线程序只写在讲解处，格式见[维护说明](docs/maintenance/handbook.md#可运行的示例)。Rosetta Code 与实际任务共用主题文档，题目和运行链接统一在[示例索引](docs/examples/README.md#按主题选示例)登记。其他程序的英文名称和分组见 `site/labels.json`。核对 `site/expected.json` 和 `site/test.mjs` 的预期，变更时说明依据。
- `tools/pages.py` 构建 `target/pages/`，对照原生和 WASM 示例，验证示例链接与诊断。修改 `site/` 或文档源，重新构建后预览。界面改动用浏览器验证选例、编辑、运行、错误高亮和窄屏布局，尤其检查 UTF-8 字节位置到 UTF-16 选区的转换。

## 构建与验证

在仓库根目录运行。最低 Rust 版本见 `Cargo.toml` 和 `.github/workflows/build.yml`。演示构建需要 Python 3、Node.js 和 `wasm32-wasip1` 目标，安装与本地预览见 [README](README.md#local-development)。

```sh
cargo run --locked --bin hxe -- -E 'map([1,2,3], x => @x * 2)'
printf 'a\t3\nb\t7\n' | cargo run --locked --bin hxe -- -fE '@2 > 5' stdin
cargo test --locked --test syntax --test conformance
cargo test --locked --test command --test handbook
```

提交前运行以下检查。局部测试通过后仍需验证整个工作区。

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --locked --no-default-features
python3 tools/pages.py
```

- `build.yml` 在 Linux、macOS 和 Windows 测试并执行 `cargo check --workspace --locked --examples`。质量任务另跑 `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps`，检查纯库依赖、解包测试和 hxe 安装。调整工具链或检查范围时核对 `Cargo.toml`、README 和工作流。
- `pages.yml` 还运行 `python3 tools/regressions.py`，先在 WASI 执行核心行为和一致性测试，再逐条比较原生与 WASI 的通用及按行回归用例。目录和迁移登记检查只在原生环境运行。修改规范用例、求值器、回归数据或 WASM 入口时用它复核。区分交叉编译、实际运行和浏览器验证。
- 复核 CLI 兼容性时按 [TVA 对照步骤](docs/maintenance/test-sources.md#重跑命令行对照)使用指定版本的二进制。性能复测见[维护说明](docs/maintenance/README.md#性能复测)，先核对结果和计时范围。

## Git 与发布

- 提交根目录 `Cargo.lock`，保留库和命令行的锁定构建。`target/`、`ref/`、本机临时文件和演示产物不进提交。不要强制添加被忽略的参考源码。
- 审核和实验结束后，将仍有用的结论并入现有文档，可复跑的脚本放进 `tools/`。大批合成数据按需生成。独立回归所需的小样本放进对应测试目录。手册、测试和基准共用的实际样本可放在 `docs/data/`，记录数据出处和导出条件，见[航班样本](docs/maintenance/test-sources.md#航班样本)。`target/` 可随时清理。
- 文本用 LF。示例 TSV 的行尾制表符和空记录可能是数据。测试 CRLF、无效 UTF-8 或压缩输入时，可直接构造字节或使用 `.bin`、`.gz` 样本，避免 Git 换行转换。改忽略规则和文件属性时用 `git check-ignore -v`、`git check-attr` 和 `git ls-files --eol` 核实。
- 收尾检查 `git status`、暂存文件清单和 `git diff --cached --check`。一个主题一次提交，英文标题和正文之间留空行，写成消息文件后用 `git commit -F` 提交。保留用户的未提交修改，不重写历史。
- `helixexpr` 同时包含库和 `hxe`，上传目标限定为 crates.io。`cargo release` 默认预演，加 `--execute` 后会上传包并推送发布提交和标签。只发 GitHub 时加 `--no-publish`。`main` 上的 Pages 工作流会部署站点。未经用户授权不推送、不打标签、不发布。
- 只要求推送时，确认推送成功，并核对远端分支指向预期提交后立即汇报。把 CI 和部署留给 GitHub，无需轮询、等待或重跑。只问 CI 状态时，查询一次并汇报当时的结果。仅在用户要求跟到结束，或 CI 结果是当前交付的必要条件时，才继续等待。旧任务的跟进要求不沿用到后续推送。
