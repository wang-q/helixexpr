# helixexpr 开发约定

- 与用户交流和 `docs/` 正文用中文。README、源码注释、报错、演示界面和提交信息用英文。
- 公共库只处理表达式。绘图、表头、文件和跨行状态由宿主管理。保持独立检出可构建。
- 新能力先写用例，核对优化前后的类型、结果、错误类别和 UTF-8 字节范围。不使用 unsafe，不自行增加依赖。
- 提交前运行 `cargo fmt --all --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked` 和 `python3 tools/pages.py`。改界面后用浏览器检查示例、编辑、错误定位和窄屏布局。
- 修改公共语义时同步更新 `docs/LANGUAGE.md`。HelixLang 的工作区副本由宿主按提交同步。
- 不提交构建产物。检查 git status 后用英文消息文件执行 git commit -F。未经用户授权不推送、不发布。
- 测试按语义组织。同类参数优先用 `#[test_case]` 共享断言，每条输入可独立运行和报告。不同语义和错误路径分别测试。
- 迁移默认保留原测试名、断言和边界条件。合并或删除时记录理由，按新规范改变预期时注明依据。测试代码以可读性和可追溯性为先。
